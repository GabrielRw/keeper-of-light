//! Search use cases (M2).
//!
//! - [`SearchPersonalLibrary`]: keyword + meaning, fused by reciprocal rank.
//! - [`IndexPendingChunks`]: embed chunks that have no vector yet.

use std::collections::HashMap;

use pai_domain::ids::JournalEntryId;
use pai_domain::search::{ScopeFilter, SearchQuery};

use crate::AppError;
use crate::journal::JournalEntryView;
use crate::ports::{EmbeddingModel, JournalRepository, KeywordSearch, SnippetPart, VectorIndex};

/// Reciprocal-rank-fusion constant. The literature's 60 makes adjacent ranks
/// nearly equal (1/61 vs 1/62), so a small keyword boost reorders meaning
/// results; 10 keeps meaning first and lets keyword hits break ties.
/// 2026-11-20 (evals/night-2026-11-20/REPORT.md): tiny 10-entry libraries
/// hit@1 0.87 vs 0.81 at 60; journal-v1 recall@5 0.82 vs 0.80; LongMemEval-S
/// all@10 453 vs 456 of 470.
pub const RRF_K: f64 = 10.0;

/// Vector hits below this cosine similarity are dropped: every query has
/// *some* nearest neighbour, but not every neighbour is relevant. Unrelated
/// FR/EN pairs score up to ~0.5 with bge-m3, but so do long chat sessions that
/// hold the answer: at 0.5, LongMemEval-S fused search lost answer sessions
/// that meaning search alone found (2026-11-19, 28 disputed questions:
/// all@10 5/28 at 0.5, 25/28 at 0.3 with keyword weight 0.1).
pub const MIN_SIMILARITY: f32 = 0.3;

/// Weight of keyword ranks in fusion (meaning = 1.0). Keyword (BM25) hits
/// add rare exact words; at higher weights incidental word matches outrank
/// the right entry. 2026-11-19 grid: journal-v1 recall@5 0.80 at 0.1 vs 0.73
/// at 0.3 (floor 0.3); LongMemEval-S all@10 25/28 vs 20/28 on the disputed set.
pub const KEYWORD_WEIGHT: f64 = 0.1;

/// Passages fetched per list, per entry wanted. Lists hold passages and an
/// entry counts once, so a long entry used to fill most of the list
/// (LongMemEval-S 2026-11-18: 20 passages gave ~5 distinct sessions, and
/// fused search lost answer sessions that meaning search alone found).
pub const PASSAGES_PER_ENTRY: u32 = 4;

/// Snippet length for meaning-only hits (no highlighted words to centre on).
const PREVIEW_CHARS: usize = 220;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchedBy {
    pub keyword: bool,
    pub meaning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub entry: JournalEntryView,
    pub snippet: Vec<SnippetPart>,
    pub matched_by: MatchedBy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    /// `false` when no embedding model was available or it failed: the
    /// results are keyword-only.
    pub used_meaning: bool,
}

/// How the keyword and meaning lists are merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fusion {
    /// Reciprocal rank fusion: only ranks count, never score sizes.
    Rrf,
    /// Each list's best score per entry, min-max scaled to [0, 1] within the list.
    MinMax,
    /// Keyword score divided by max(best keyword score, 1), so weak lexical
    /// matches in a small library stay small; meaning uses raw cosine similarity.
    CappedKeyword,
}

/// How keyword and meaning results are combined (tuned on the journal eval).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchTuning {
    pub fusion: Fusion,
    /// RRF constant: lower values keep first and second place further apart.
    pub rrf_k: f64,
    /// Weight of the keyword list in fusion (meaning has weight 1).
    pub keyword_weight: f64,
    /// Meaning hits below this cosine similarity are dropped.
    pub min_similarity: f32,
    /// Passages fetched per list for each entry wanted (see [`PASSAGES_PER_ENTRY`]).
    pub passages_per_entry: u32,
    /// Meaning hits more than this below the best hit's similarity are
    /// dropped (0 = off). Search otherwise fills every slot, and loosely
    /// related short entries take them (evals/premise-check-v1/RESULTS.md).
    pub relative_floor: f32,
    /// When search by meaning ran, at most this many entries found only by
    /// keyword are kept (`None` = no limit).
    pub keyword_only_limit: Option<u32>,
}

impl Default for SearchTuning {
    fn default() -> Self {
        Self {
            fusion: Fusion::Rrf,
            rrf_k: RRF_K,
            keyword_weight: KEYWORD_WEIGHT,
            min_similarity: MIN_SIMILARITY,
            passages_per_entry: PASSAGES_PER_ENTRY,
            relative_floor: 0.0,
            keyword_only_limit: None,
        }
    }
}

pub struct SearchPersonalLibrary<'a> {
    journal: &'a dyn JournalRepository,
    keywords: &'a dyn KeywordSearch,
    vectors: &'a dyn VectorIndex,
    /// `None` when no embedding model is loaded: keyword-only search.
    embedder: Option<&'a dyn EmbeddingModel>,
    tuning: SearchTuning,
}

#[derive(Default)]
struct Candidate {
    score: f64,
    /// Best keyword score and meaning similarity of the entry, for score fusion.
    keyword_raw: Option<f64>,
    meaning_raw: Option<f64>,
    keyword_snippet: Option<Vec<SnippetPart>>,
    preview: Option<String>,
    matched_by_keyword: bool,
    matched_by_meaning: bool,
}

impl<'a> SearchPersonalLibrary<'a> {
    pub fn new(
        journal: &'a dyn JournalRepository,
        keywords: &'a dyn KeywordSearch,
        vectors: &'a dyn VectorIndex,
        embedder: Option<&'a dyn EmbeddingModel>,
    ) -> Self {
        Self {
            journal,
            keywords,
            vectors,
            embedder,
            tuning: SearchTuning::default(),
        }
    }

    pub fn with_tuning(mut self, tuning: SearchTuning) -> Self {
        self.tuning = tuning;
        self
    }

    pub fn execute(&self, query: &str, scopes: &ScopeFilter, limit: u32) -> Result<SearchResults, AppError> {
        let query = SearchQuery::parse(query)?;
        let limit = limit.clamp(1, 50);
        // Fetch more than needed per list: fusion reorders them, and several
        // passages of one entry count once.
        let per_list = limit * 2 * self.tuning.passages_per_entry.max(1);

        let mut candidates: HashMap<JournalEntryId, Candidate> = HashMap::new();
        let mut order: Vec<JournalEntryId> = Vec::new();

        // Keyword list: several chunks of one entry count once, at their best rank.
        let mut rank = 0usize;
        let mut seen = std::collections::HashSet::new();
        for hit in self.keywords.search_keywords(&query, scopes, per_list)? {
            if !seen.insert(hit.entry_id) {
                continue;
            }
            rank += 1;
            let c = candidate(&mut candidates, &mut order, hit.entry_id);
            c.score += self.tuning.keyword_weight / (self.tuning.rrf_k + rank as f64);
            c.keyword_raw.get_or_insert(hit.score);
            c.matched_by_keyword = true;
            c.keyword_snippet = Some(hit.snippet);
        }

        let mut used_meaning = false;
        if let Some(embedder) = self.embedder {
            // A failing model degrades to keyword-only instead of failing the search.
            if let Ok(vector) = embedder.embed_query(query.text()) {
                used_meaning = true;
                let mut rank = 0usize;
                let mut seen = std::collections::HashSet::new();
                let near = self.vectors.nearest(&vector, scopes, per_list)?;
                let best = near
                    .iter()
                    .map(|h| h.similarity)
                    .fold(f32::NEG_INFINITY, f32::max);
                for hit in near {
                    if hit.similarity < self.tuning.min_similarity
                        || (self.tuning.relative_floor > 0.0
                            && hit.similarity < best - self.tuning.relative_floor)
                        || !seen.insert(hit.entry_id)
                    {
                        continue;
                    }
                    rank += 1;
                    let c = candidate(&mut candidates, &mut order, hit.entry_id);
                    c.score += 1.0 / (self.tuning.rrf_k + rank as f64);
                    c.meaning_raw.get_or_insert(f64::from(hit.similarity));
                    c.matched_by_meaning = true;
                    c.preview.get_or_insert(hit.text);
                }
            }
        }

        if self.tuning.fusion != Fusion::Rrf {
            score_fusion(&mut candidates, self.tuning);
        }
        // Stable sort: ties keep first-seen order (keyword hits first).
        order.sort_by(|a, b| candidates[b].score.total_cmp(&candidates[a].score));

        let mut hits = Vec::new();
        let mut keyword_only = 0u32;
        for id in order {
            if hits.len() == limit as usize {
                break;
            }
            if used_meaning
                && let Some(max) = self.tuning.keyword_only_limit
                && !candidates[&id].matched_by_meaning
            {
                if keyword_only >= max {
                    continue;
                }
                keyword_only += 1;
            }
            // Erased between the index query and now: skip.
            let Some(record) = self.journal.get_entry(id)? else {
                continue;
            };
            let c = candidates.remove(&id).expect("candidate exists");
            let snippet = c.keyword_snippet.unwrap_or_else(|| {
                vec![SnippetPart {
                    text: preview(c.preview.as_deref().unwrap_or(&record.text)),
                    highlight: false,
                }]
            });
            hits.push(SearchHit {
                entry: record.into(),
                snippet,
                matched_by: MatchedBy {
                    keyword: c.matched_by_keyword,
                    meaning: c.matched_by_meaning,
                },
            });
        }
        Ok(SearchResults { hits, used_meaning })
    }
}

/// Replaces rank scores with score fusion. An entry missing from a list
/// scores 0 there.
fn score_fusion(candidates: &mut HashMap<JournalEntryId, Candidate>, tuning: SearchTuning) {
    let range = |f: fn(&Candidate) -> Option<f64>| {
        let vals: Vec<f64> = candidates.values().filter_map(f).collect();
        let lo = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    };
    let (klo, khi) = range(|c| c.keyword_raw);
    let (mlo, mhi) = range(|c| c.meaning_raw);
    let minmax = |v: f64, lo: f64, hi: f64| if hi > lo { (v - lo) / (hi - lo) } else { 1.0 };
    for c in candidates.values_mut() {
        let (k, m) = match tuning.fusion {
            Fusion::Rrf => continue,
            Fusion::MinMax => (
                c.keyword_raw.map_or(0.0, |v| minmax(v, klo, khi)),
                c.meaning_raw.map_or(0.0, |v| minmax(v, mlo, mhi)),
            ),
            Fusion::CappedKeyword => (
                c.keyword_raw.map_or(0.0, |v| v / khi.max(1.0)),
                c.meaning_raw.unwrap_or(0.0),
            ),
        };
        c.score = tuning.keyword_weight * k + m;
    }
}

/// The fusion entry for `id`, created (and its first-seen order recorded) on first use.
fn candidate<'m>(
    candidates: &'m mut HashMap<JournalEntryId, Candidate>,
    order: &mut Vec<JournalEntryId>,
    id: JournalEntryId,
) -> &'m mut Candidate {
    if !candidates.contains_key(&id) {
        order.push(id);
    }
    candidates.entry(id).or_default()
}

fn preview(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= PREVIEW_CHARS {
        return text.to_owned();
    }
    let cut: String = text.chars().take(PREVIEW_CHARS).collect();
    let at = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    format!("{}…", cut[..at].trim_end())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexProgress {
    pub stored: u32,
    pub remaining: u64,
}

pub struct IndexPendingChunks<'a> {
    pub vectors: &'a dyn VectorIndex,
    pub embedder: &'a dyn EmbeddingModel,
}

impl IndexPendingChunks<'_> {
    /// Embed up to `budget` pending chunks. Embedding happens between storage
    /// calls, so storage is never locked while the model runs.
    pub fn execute(&self, budget: u32) -> Result<IndexProgress, AppError> {
        self.vectors
            .use_model(self.embedder.model_id(), self.embedder.dimensions())?;
        let pending = self.vectors.pending_chunks(budget)?;
        let mut vectors = Vec::with_capacity(pending.len());
        for chunk in pending {
            let v = self
                .embedder
                .embed_document(&chunk.text)
                .map_err(|e| AppError::ModelUnavailable(e.to_string()))?;
            vectors.push((chunk.chunk_id, v));
        }
        let stored = self.vectors.store_vectors(&vectors)?;
        Ok(IndexProgress {
            stored,
            remaining: self.vectors.stats()?.pending,
        })
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::privacy::PrivacyScope;

    use super::*;
    use crate::journal::{CaptureJournalEntry, JournalDeps};
    use crate::testing::{FakeEmbedder, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds};

    struct World {
        lib: InMemoryLibrary,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
        embedder: FakeEmbedder,
    }

    impl World {
        fn new() -> Self {
            Self {
                lib: InMemoryLibrary::default(),
                clock: FixedClock::new(1_794_823_200_000, 60),
                ids: SequentialIds::default(),
                audit: RecordingAudit::default(),
                // "sleep" and "nuit" mean related things to this fake model.
                embedder: FakeEmbedder::with_synonyms(&[&["sleep", "slept", "nuit", "dormi", "insomnie"]]),
            }
        }
        fn capture(&self, text: &str) -> JournalEntryView {
            let deps = JournalDeps {
                repo: &self.lib,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            };
            CaptureJournalEntry::new(deps).execute(text).unwrap()
        }
        fn index_all(&self) {
            let r = IndexPendingChunks {
                vectors: &self.lib,
                embedder: &self.embedder,
            }
            .execute(100)
            .unwrap();
            assert_eq!(r.remaining, 0);
        }
        fn search(&self, q: &str, embed: bool) -> SearchResults {
            SearchPersonalLibrary::new(
                &self.lib,
                &self.lib,
                &self.lib,
                embed.then_some(&self.embedder as &dyn EmbeddingModel),
            )
            .execute(q, &ScopeFilter::all(), 10)
            .unwrap()
        }
    }

    #[test]
    fn keyword_only_without_a_model() {
        let w = World::new();
        w.capture("Réunion budget avec l'équipe");
        w.capture("Promenade au bord de la rivière");
        let r = w.search("budget", false);
        assert!(!r.used_meaning);
        assert_eq!(r.hits.len(), 1);
        assert!(r.hits[0].matched_by.keyword && !r.hits[0].matched_by.meaning);
        assert!(r.hits[0].snippet.iter().any(|p| p.highlight));
    }

    #[test]
    fn meaning_finds_entries_without_shared_words_and_both_lists_fuse() {
        let w = World::new();
        let night = w.capture("Encore une nuit agitée, dormi trois heures.");
        let other = w.capture("Réunion budget avec l'équipe");
        w.index_all();

        let r = w.search("why do I sleep badly", true);
        assert!(r.used_meaning);
        assert_eq!(r.hits[0].entry.id, night.id, "found by meaning, no shared word");
        assert!(r.hits[0].matched_by.meaning && !r.hits[0].matched_by.keyword);
        // The unrelated entry (similarity ~0.37 with this fake model) may follow, never lead.
        assert!(r.hits.iter().skip(1).all(|h| h.entry.id != night.id));

        // A stricter floor drops it altogether.
        let strict =
            SearchPersonalLibrary::new(&w.lib, &w.lib, &w.lib, Some(&w.embedder as &dyn EmbeddingModel))
                .with_tuning(SearchTuning {
                    min_similarity: 0.5,
                    ..SearchTuning::default()
                })
                .execute("why do I sleep badly", &ScopeFilter::all(), 10)
                .unwrap();
        assert!(
            strict.hits.iter().all(|h| h.entry.id != other.id),
            "unrelated entry filtered by similarity"
        );
    }

    #[test]
    fn a_long_entry_does_not_crowd_out_the_others() {
        let w = World::new();
        // About 30 passages, every one matching: fetched first, they used to
        // fill the whole list and leave room for no other entry.
        let paragraph = format!(
            "Budget du trimestre, encore. {}",
            "Des chiffres et des tableaux. ".repeat(35)
        );
        let long = w.capture(&vec![paragraph; 30].join("\n\n"));
        let short: Vec<_> = (1..=3)
            .map(|i| w.capture(&format!("Point budget numéro {i} avec Léa.")))
            .collect();
        let r = w.search("budget", false);
        let found: Vec<_> = r.hits.iter().map(|h| h.entry.id).collect();
        assert!(found.contains(&long.id));
        for s in &short {
            assert!(found.contains(&s.id), "short entry {:?} missing", s.id);
        }
    }

    #[test]
    fn the_relative_floor_and_the_keyword_only_limit_drop_weak_hits() {
        let w = World::new();
        let night = w.capture("Encore une nuit agitée, dormi trois heures.");
        let other = w.capture("Réunion budget avec l'équipe");
        let kw = w.capture("why the budget meeting ran late");
        w.index_all();
        let search = |tuning: SearchTuning| -> Vec<JournalEntryId> {
            SearchPersonalLibrary::new(&w.lib, &w.lib, &w.lib, Some(&w.embedder as &dyn EmbeddingModel))
                .with_tuning(tuning)
                .execute("why do I sleep badly", &ScopeFilter::all(), 10)
                .unwrap()
                .hits
                .into_iter()
                .map(|h| h.entry.id)
                .collect()
        };
        let plain = search(SearchTuning::default());
        assert!(plain.contains(&other.id) && plain.contains(&kw.id));
        let tight = search(SearchTuning {
            relative_floor: 0.05,
            keyword_only_limit: Some(0),
            ..SearchTuning::default()
        });
        assert_eq!(tight.first(), Some(&night.id));
        assert!(!tight.contains(&other.id), "far below the best meaning hit");
        assert!(!tight.contains(&kw.id), "found only by the word \"why\"");
    }

    #[test]
    fn an_entry_matched_both_ways_ranks_first() {
        let w = World::new();
        let both = w.capture("Insomnie : la nuit a été courte.");
        let kw_only = w.capture("Nuit blanche au bureau pour le budget.");
        w.index_all();
        let r = w.search("insomnie nuit", true);
        assert_eq!(r.hits[0].entry.id, both.id);
        assert!(r.hits[0].matched_by.keyword && r.hits[0].matched_by.meaning);
        assert!(r.hits.iter().any(|h| h.entry.id == kw_only.id));
    }

    #[test]
    fn narrower_scope_never_returns_private_entries() {
        let w = World::new();
        w.capture("Insomnie et nuit difficile");
        w.index_all();
        let r = SearchPersonalLibrary::new(&w.lib, &w.lib, &w.lib, Some(&w.embedder))
            .execute(
                "nuit",
                &ScopeFilter::only([PrivacyScope::Professional]).unwrap(),
                10,
            )
            .unwrap();
        assert!(r.hits.is_empty());
    }

    #[test]
    fn indexing_resumes_where_it_stopped() {
        let w = World::new();
        for i in 0..5 {
            w.capture(&format!("entrée numéro {i}"));
        }
        let index = IndexPendingChunks {
            vectors: &w.lib,
            embedder: &w.embedder,
        };
        assert_eq!(index.execute(2).unwrap().remaining, 3);
        assert_eq!(index.execute(2).unwrap().remaining, 1);
        assert_eq!(
            index.execute(2).unwrap(),
            IndexProgress {
                stored: 1,
                remaining: 0
            }
        );
    }

    #[test]
    fn empty_query_is_invalid_input() {
        let w = World::new();
        let err = SearchPersonalLibrary::new(&w.lib, &w.lib, &w.lib, None)
            .execute("  ** ", &ScopeFilter::all(), 10)
            .unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }
}
