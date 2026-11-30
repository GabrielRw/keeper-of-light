//! Tiny-library search eval: how fusion behaves when the journal is nearly
//! empty, as it is for every new user. With a few entries, keyword (BM25)
//! scores are mostly noise (every word is common), and score scaling can
//! stretch that noise into a confident wrong first hit.
//!
//!   cargo run --release -p pai-bootstrap --example tiny_store_eval -- evals/journal-v1 models
//!
//! For each journal-v1 question and each library size (3, 10, 30 entries),
//! a fresh temporary library holds the question's relevant entries plus
//! random other entries (3 seeds). Fusion methods are compared on hit@1 and
//! MRR. Prints Markdown; nothing is kept.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use pai_adapters_model::{EmbedderSpec, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{EmbeddingModel, LibraryKey, VectorIndex};
use pai_application::search::{Fusion, IndexPendingChunks, SearchPersonalLibrary, SearchTuning};
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::ids::JournalEntryId;
use pai_domain::search::ScopeFilter;
use serde::Deserialize;

#[derive(Deserialize)]
struct Entry {
    id: String,
    text: String,
}

#[derive(Deserialize)]
struct Question {
    question: String,
    relevant: Vec<String>,
}

const SIZES: [usize; 3] = [3, 10, 30];
const SEEDS: [u64; 3] = [1, 2, 3];

/// Deterministic shuffle (xorshift), so every method sees the same libraries.
fn shuffled<T: Clone>(items: &[T], seed: u64) -> Vec<T> {
    let mut v = items.to_vec();
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
    v
}

#[derive(Default, Clone, Copy)]
struct Score {
    n: f64,
    hit1: f64,
    mrr: f64,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let data = args.next().unwrap_or_else(|| "evals/journal-v1".into());
    let models = args.next().unwrap_or_else(|| "models".into());
    let data = Path::new(&data);
    let entries: Vec<Entry> =
        serde_json::from_slice(&std::fs::read(data.join("entries.json")).unwrap()).unwrap();
    let questions: Vec<Question> =
        serde_json::from_slice(&std::fs::read(data.join("questions.json")).unwrap()).unwrap();
    let text_of: HashMap<&str, &str> = entries.iter().map(|e| (e.id.as_str(), e.text.as_str())).collect();
    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(Path::new(&models))).expect("bge-m3"));
    let all = ScopeFilter::all();

    let d = SearchTuning::default();
    let methods: Vec<(&str, Option<SearchTuning>)> = vec![
        ("keyword (BM25) only", None),
        ("meaning only", None),
        (
            "RRF kw×0.3 sim≥0.5 (before 2026-11-19)",
            Some(SearchTuning {
                keyword_weight: 0.3,
                min_similarity: 0.5,
                ..d
            }),
        ),
        ("RRF kw×0.1 sim≥0.3 k=60 (2026-11-19)", Some(d)),
        (
            "RRF kw×0.1 sim≥0.3 k=20",
            Some(SearchTuning {
                keyword_weight: 0.1,
                min_similarity: 0.3,
                rrf_k: 20.0,
                ..d
            }),
        ),
        (
            "RRF kw×0.1 sim≥0.3 k=10",
            Some(SearchTuning {
                keyword_weight: 0.1,
                min_similarity: 0.3,
                rrf_k: 10.0,
                ..d
            }),
        ),
        (
            "RRF kw×0.1 sim≥0.3 k=5",
            Some(SearchTuning {
                keyword_weight: 0.1,
                min_similarity: 0.3,
                rrf_k: 5.0,
                ..d
            }),
        ),
        (
            "RRF kw×0.3 sim≥0.3 k=10",
            Some(SearchTuning {
                keyword_weight: 0.3,
                min_similarity: 0.3,
                rrf_k: 10.0,
                ..d
            }),
        ),
        (
            "RRF kw×0.3 sim≥0.5 k=10",
            Some(SearchTuning {
                keyword_weight: 0.3,
                min_similarity: 0.5,
                rrf_k: 10.0,
                ..d
            }),
        ),
        (
            "RRF kw×0.1 sim≥0.0 k=10",
            Some(SearchTuning {
                keyword_weight: 0.1,
                min_similarity: 0.0,
                rrf_k: 10.0,
                ..d
            }),
        ),
        (
            "min-max 50/50 sim≥0.3",
            Some(SearchTuning {
                fusion: Fusion::MinMax,
                keyword_weight: 1.0,
                ..d
            }),
        ),
        (
            "capped BM25 50/50 sim≥0.3",
            Some(SearchTuning {
                fusion: Fusion::CappedKeyword,
                keyword_weight: 1.0,
                ..d
            }),
        ),
        (
            "capped BM25 kw×0.5 sim≥0.3",
            Some(SearchTuning {
                fusion: Fusion::CappedKeyword,
                keyword_weight: 0.5,
                ..d
            }),
        ),
    ];
    let mut totals: BTreeMap<(usize, usize), Score> = BTreeMap::new();

    for &size in &SIZES {
        for &seed in &SEEDS {
            for q in &questions {
                if q.relevant.len() >= size {
                    continue;
                }
                let relevant: HashSet<&str> = q.relevant.iter().map(String::as_str).collect();
                let others: Vec<&str> = entries
                    .iter()
                    .map(|e| e.id.as_str())
                    .filter(|id| !relevant.contains(id))
                    .collect();
                let mut store: Vec<&str> = q.relevant.iter().map(String::as_str).collect();
                store.extend(
                    shuffled(&others, seed ^ (size as u64) << 8)
                        .into_iter()
                        .take(size - q.relevant.len()),
                );
                // Mix the order so capture order (keyword tie-break) says nothing.
                let store = shuffled(&store, seed + 17);

                let tmp = tempfile::tempdir().unwrap();
                let lib = Library::open(
                    &tmp.path().join("t.db"),
                    &LibraryKey::from_bytes([42; 32]),
                    OpenMode::CreateIfMissing,
                )
                .expect("library");
                let (clock, ids, audit) = (
                    FixedClock::new(1_790_841_600_000, 60),
                    SequentialIds::default(),
                    RecordingAudit::default(),
                );
                let mut gold: HashSet<JournalEntryId> = HashSet::new();
                for id in &store {
                    let deps = JournalDeps {
                        repo: &lib,
                        clock: &clock,
                        ids: &ids,
                        audit: &audit,
                    };
                    let view = CaptureJournalEntry::new(deps)
                        .execute(text_of[id])
                        .expect("capture");
                    if relevant.contains(id) {
                        gold.insert(view.id);
                    }
                }
                let index = IndexPendingChunks {
                    vectors: &lib,
                    embedder: embedder.as_ref(),
                };
                while index.execute(64).unwrap().remaining > 0 {}

                for (mi, (_, tuning)) in methods.iter().enumerate() {
                    let ranking: Vec<JournalEntryId> = match (mi, tuning) {
                        (0, _) => SearchPersonalLibrary::new(&lib, &lib, &lib, None)
                            .execute(&q.question, &all, 10)
                            .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                            .unwrap_or_default(),
                        (1, _) => {
                            let v = embedder.embed_query(&q.question).unwrap();
                            let mut seen = HashSet::new();
                            lib.nearest(&v, &all, 80)
                                .unwrap()
                                .into_iter()
                                .map(|h| h.entry_id)
                                .filter(|e| seen.insert(*e))
                                .collect()
                        }
                        (_, Some(t)) => SearchPersonalLibrary::new(&lib, &lib, &lib, Some(embedder.as_ref()))
                            .with_tuning(*t)
                            .execute(&q.question, &all, 10)
                            .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                            .unwrap_or_default(),
                        _ => unreachable!(),
                    };
                    let first = ranking.iter().position(|e| gold.contains(e));
                    let s = totals.entry((size, mi)).or_default();
                    s.n += 1.0;
                    s.hit1 += f64::from(u8::from(first == Some(0)));
                    s.mrr += first.map_or(0.0, |r| 1.0 / (r + 1) as f64);
                }
            }
            eprintln!("size {size} seed {seed} done");
        }
    }

    println!("# Tiny-library search eval (journal-v1 questions)\n");
    println!(
        "Each question's relevant entries plus random other entries, {} seeds per size. Model: {}.\n",
        SEEDS.len(),
        embedder.model_id()
    );
    let n_of = |size| totals.get(&(size, 0)).map_or(0.0, |s| s.n) as usize;
    print!("| Method |");
    for size in SIZES {
        print!(" hit@1, {size} entries | MRR, {size} |");
    }
    println!();
    print!("| --- |");
    for _ in SIZES {
        print!(" ---: | ---: |");
    }
    println!();
    for (mi, (name, _)) in methods.iter().enumerate() {
        print!("| {name} |");
        for size in SIZES {
            let s = totals[&(size, mi)];
            print!(" {:.2} | {:.3} |", s.hit1 / s.n, s.mrr / s.n);
        }
        println!();
    }
    println!(
        "\nSearches per size: {}.",
        SIZES.map(|s| format!("{s} entries: {}", n_of(s))).join(", ")
    );
}
