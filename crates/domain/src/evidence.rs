//! Fit retrieved entries into the model's context budget.
//!
//! Short entries go in whole (the caller checks). When the entries together
//! are longer than the budget, every passage (chunk) of every entry is ranked
//! once, globally, by meaning and keywords ([`rank_passages`]), and taken
//! best first while it fits; an entry's chosen passages are shown in reading
//! order, with "[…]" where text was left out ([`render_passages`]).

/// Shown between passages of one entry when text between them was left out.
pub const GAP: &str = "\n[…]\n";

/// One passage (chunk) of an entry, for [`rank_passages`].
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    /// Byte range in the entry's text.
    pub start: usize,
    pub end: usize,
    /// Cosine similarity to the question.
    pub similarity: f32,
    /// Keyword (BM25) score; `None` when no question word matches.
    pub keyword: Option<f64>,
}

/// How [`rank_passages`] weighs its signals. Defaults tuned 2026-11-24 on
/// 200 LongMemEval-S questions (`evals/longmemeval/tune_packing.py`): every
/// answer turn in a 20,000-character context for 0.745 of questions, against
/// 0.530 for per-session round-robin by meaning; the entry's search rank added
/// nothing, keywords added 6.5 points over meaning alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PackTuning {
    /// Reciprocal-rank-fusion constant.
    pub rrf_k: f64,
    /// Weight of the keyword ranking (meaning has weight 1).
    pub keyword_weight: f64,
    /// Weight of the entry's search rank, as a third ranking.
    pub entry_weight: f64,
    /// Give every entry its best passage before the global order.
    pub best_of_each_first: bool,
}

impl Default for PackTuning {
    fn default() -> Self {
        Self {
            rrf_k: 30.0,
            keyword_weight: 0.5,
            entry_weight: 0.0,
            best_of_each_first: false,
        }
    }
}

/// Choose passages across all `entries` (search order, best first) for
/// about `budget` bytes: every passage is ranked once, globally, by
/// reciprocal-rank fusion of its similarity rank, its keyword rank and its
/// entry's rank, and taken best first while it fits.
///
/// Returns, per entry, the indices of its chosen passages in reading order
/// (possibly none).
pub fn rank_passages(entries: &[Vec<Passage>], budget: usize, tuning: PackTuning) -> Vec<Vec<usize>> {
    let all: Vec<(usize, usize)> = entries
        .iter()
        .enumerate()
        .flat_map(|(e, ps)| (0..ps.len()).map(move |p| (e, p)))
        .collect();
    let get = |&(e, p): &(usize, usize)| &entries[e][p];
    let k = tuning.rrf_k;
    let mut score = vec![0.0f64; all.len()];
    let mut by_meaning: Vec<usize> = (0..all.len()).collect();
    by_meaning.sort_by(|&a, &b| get(&all[b]).similarity.total_cmp(&get(&all[a]).similarity));
    for (rank, &i) in by_meaning.iter().enumerate() {
        score[i] += 1.0 / (k + rank as f64 + 1.0);
    }
    let mut by_keyword: Vec<usize> = (0..all.len())
        .filter(|&i| get(&all[i]).keyword.is_some())
        .collect();
    by_keyword.sort_by(|&a, &b| {
        let (x, y) = (
            get(&all[a]).keyword.unwrap_or(0.0),
            get(&all[b]).keyword.unwrap_or(0.0),
        );
        y.total_cmp(&x)
    });
    for (rank, &i) in by_keyword.iter().enumerate() {
        score[i] += tuning.keyword_weight / (k + rank as f64 + 1.0);
    }
    for (i, &(e, _)) in all.iter().enumerate() {
        score[i] += tuning.entry_weight / (k + e as f64 + 1.0);
    }
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&a, &b| score[b].total_cmp(&score[a]));

    let gap = GAP.len();
    let mut chosen: Vec<Vec<usize>> = vec![Vec::new(); entries.len()];
    let mut used = 0usize;
    let mut take = |i: usize, chosen: &mut Vec<Vec<usize>>| {
        let (e, p) = all[i];
        if chosen[e].contains(&p) {
            return;
        }
        let len = get(&all[i]).end.saturating_sub(get(&all[i]).start) + gap;
        if used + len <= budget {
            used += len;
            chosen[e].push(p);
        }
    };
    if tuning.best_of_each_first {
        let mut seen = vec![false; entries.len()];
        for &i in &order {
            let e = all[i].0;
            if !seen[e] {
                seen[e] = true;
                take(i, &mut chosen);
            }
        }
    }
    for &i in &order {
        take(i, &mut chosen);
    }
    for (e, list) in chosen.iter_mut().enumerate() {
        list.sort_by_key(|&p| entries[e][p].start);
    }
    chosen
}

/// The chosen passages of `text` in reading order: neighbours that touch
/// (only whitespace between them) are joined as written, others with [`GAP`].
pub fn render_passages(text: &str, passages: &[Passage], chosen: &[usize]) -> String {
    let mut out = String::new();
    let mut last_end: Option<usize> = None;
    for &p in chosen {
        let Some(ps) = passages.get(p) else { continue };
        let (start, end) = (ps.start.min(text.len()), ps.end.min(text.len()));
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) || start >= end {
            continue;
        }
        match last_end {
            Some(le) if le <= start && text[le..start].trim().is_empty() => out.push_str(&text[le..start]),
            Some(_) => out.push_str(GAP),
            None => {}
        }
        out.push_str(&text[start..end]);
        last_end = Some(end);
    }
    out
}

/// BM25 keyword scores of `texts` for the query `terms` (lowercase, as
/// `SearchQuery::terms` gives them), with document frequencies taken from
/// `texts` themselves. Matching ignores case and accents, and a term of 4+
/// letters also matches words it starts, as the keyword index does. `None`
/// when no term matches.
pub fn keyword_scores(terms: &[String], texts: &[&str]) -> Vec<Option<f64>> {
    const K1: f64 = 1.2;
    const B: f64 = 0.75;
    let terms: Vec<String> = terms.iter().map(|t| fold(t)).filter(|t| !t.is_empty()).collect();
    let docs: Vec<Vec<String>> = texts.iter().map(|t| words(t)).collect();
    let n = docs.len() as f64;
    let avg = docs.iter().map(Vec::len).sum::<usize>() as f64 / n.max(1.0);
    let matches =
        |term: &str, word: &str| word == term || (term.chars().count() >= 4 && word.starts_with(term));
    let df: Vec<f64> = terms
        .iter()
        .map(|t| docs.iter().filter(|d| d.iter().any(|w| matches(t, w))).count() as f64)
        .collect();
    docs.iter()
        .map(|d| {
            let len = d.len() as f64;
            let score: f64 = terms
                .iter()
                .zip(&df)
                .map(|(t, &df)| {
                    let f = d.iter().filter(|w| matches(t, w)).count() as f64;
                    if f == 0.0 {
                        return 0.0;
                    }
                    let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
                    idf * f * (K1 + 1.0) / (f + K1 * (1.0 - B + B * len / avg.max(1.0)))
                })
                .sum();
            (score > 0.0).then_some(score)
        })
        .collect()
}

fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(start: usize, end: usize, similarity: f32, keyword: Option<f64>) -> Passage {
        Passage {
            start,
            end,
            similarity,
            keyword,
        }
    }

    #[test]
    fn passages_are_ranked_across_entries_not_per_entry() {
        // Entry 0 is ranked first but its passages are poor; entry 1 holds the two best.
        let entries = vec![
            vec![p(0, 10, 0.1, None), p(10, 20, 0.2, None)],
            vec![p(0, 10, 0.9, Some(5.0)), p(10, 20, 0.8, Some(4.0))],
        ];
        let tuning = PackTuning {
            entry_weight: 0.0,
            ..PackTuning::default()
        };
        let chosen = rank_passages(&entries, 2 * (10 + GAP.len()), tuning);
        assert_eq!(chosen, vec![vec![], vec![0, 1]]);
    }

    #[test]
    fn a_keyword_match_lifts_a_passage() {
        let entries = vec![vec![
            p(0, 10, 0.5, None),
            p(10, 20, 0.4, Some(9.0)),
            p(20, 30, 0.45, None),
        ]];
        let chosen = rank_passages(&entries, 10 + GAP.len(), PackTuning::default());
        assert_eq!(chosen, vec![vec![1]]);
    }

    #[test]
    fn best_of_each_first_keeps_every_entry() {
        let entries = vec![
            vec![p(0, 10, 0.9, None), p(10, 20, 0.85, None)],
            vec![p(0, 10, 0.1, None)],
        ];
        let tuning = PackTuning {
            best_of_each_first: true,
            ..PackTuning::default()
        };
        let chosen = rank_passages(&entries, 2 * (10 + GAP.len()), tuning);
        assert_eq!(chosen, vec![vec![0], vec![0]]);
    }

    #[test]
    fn touching_passages_render_as_written_others_with_a_gap() {
        let text = "aaaa bbbb cccc";
        let ps = vec![p(0, 4, 0.0, None), p(5, 9, 0.0, None), p(10, 14, 0.0, None)];
        assert_eq!(render_passages(text, &ps, &[0, 1]), "aaaa bbbb");
        assert_eq!(render_passages(text, &ps, &[0, 2]), format!("aaaa{GAP}cccc"));
    }

    #[test]
    fn keyword_scores_favour_rare_words_and_ignore_accents() {
        let terms = vec!["café".to_owned(), "panisses".to_owned()];
        let texts = [
            "Un cafe et des panisses à l'Estaque",
            "Un café le matin",
            "Rien à voir",
        ];
        let s = keyword_scores(&terms, &texts);
        assert!(s[0].unwrap() > s[1].unwrap());
        assert_eq!(s[2], None);
    }

    #[test]
    fn a_long_term_matches_words_it_starts() {
        let s = keyword_scores(&["guitar".to_owned()], &["two guitars", "a piano"]);
        assert!(s[0].is_some());
        assert_eq!(s[1], None);
    }
}
