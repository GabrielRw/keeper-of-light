//! LongMemEval (S), retrieval only: does our search find the sessions that
//! hold the answer? Each question's chat history (about 48 sessions) goes into
//! a fresh, temporary encrypted library, one journal entry per session, dated
//! as in the dataset. Nothing is kept. No chat model and no judge are needed.
//!
//!   cargo run --release -p pai-bootstrap --example longmemeval_retrieval -- \
//!     evals/longmemeval/data/longmemeval_s_cleaned.json models \
//!     evals/longmemeval/runs/retrieval-s60.json --sample 60
//!
//! `--ids a,b,c` keeps only those questions (after sampling; use with `--sample 0`).
//! `--sample n` takes a stratified sample (by question type, abstention
//! questions excluded, as in the paper's retrieval evaluation); 0 = all.
//! Metrics are at session level: recall_any@k (at least one answer session in
//! the top k), recall_all@k (all of them), and MRR. Rerunning with the same
//! output file resumes: questions already in it are skipped.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{EmbedderSpec, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{EmbeddingModel, LibraryKey, VectorIndex};
use pai_application::search::{IndexPendingChunks, SearchPersonalLibrary, SearchTuning};
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::ids::JournalEntryId;
use pai_domain::search::ScopeFilter;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Turn {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct Item {
    question_id: String,
    question_type: String,
    question: String,
    answer_session_ids: Vec<String>,
    haystack_dates: Vec<String>,
    haystack_session_ids: Vec<String>,
    haystack_sessions: Vec<Vec<Turn>>,
}

const KS: [usize; 3] = [1, 5, 10];

/// "2023/05/20 (Sat) 02:21" → unix ms (UTC; the dataset has no timezone).
fn parse_date(s: &str) -> i64 {
    let (date, rest) = s.split_once(' ').expect("date");
    let time = rest.rsplit(' ').next().expect("time");
    let mut d = date.split('/').map(|p| p.parse::<i64>().unwrap());
    let (y, m, day) = (d.next().unwrap(), d.next().unwrap(), d.next().unwrap());
    let (h, min) = time.split_once(':').unwrap();
    // Days from civil (Howard Hinnant's algorithm).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400_000 + h.parse::<i64>().unwrap() * 3_600_000 + min.parse::<i64>().unwrap() * 60_000
}

/// Deterministic stratified sample: per type, a share proportional to its size.
fn sample(items: &[Item], n: usize) -> Vec<&Item> {
    let pool: Vec<&Item> = items
        .iter()
        .filter(|q| !q.question_id.ends_with("_abs"))
        .collect();
    if n == 0 || n >= pool.len() {
        return pool;
    }
    let mut by_type: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for q in &pool {
        by_type.entry(q.question_type.as_str()).or_default().push(q);
    }
    let mut out = Vec::new();
    for qs in by_type.values_mut() {
        // Stable pseudo-random order: a hash of the id, not the file order.
        qs.sort_by_key(|q| {
            q.question_id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            })
        });
        let take = ((qs.len() * n) as f64 / pool.len() as f64).round().max(1.0) as usize;
        out.extend(qs.iter().take(take));
    }
    out
}

fn main() {
    let mut a = std::env::args().skip(1);
    let data = a.next().expect("dataset json");
    let models = a.next().unwrap_or_else(|| "models".into());
    let out = a.next().expect("output json");
    let mut n = 60;
    let mut only: Option<HashSet<String>> = None;
    while let Some(flag) = a.next() {
        match flag.as_str() {
            "--sample" => n = a.next().unwrap().parse().unwrap(),
            // Comma-separated question ids, e.g. the ones where two settings disagreed.
            "--ids" => only = Some(a.next().unwrap().split(',').map(str::to_owned).collect()),
            other => panic!("unknown option {other}"),
        }
    }
    let items: Vec<Item> = serde_json::from_slice(&std::fs::read(&data).unwrap()).unwrap();
    let mut picked = sample(&items, n);
    if let Some(only) = &only {
        picked.retain(|q| only.contains(&q.question_id));
    }
    eprintln!("{} questions", picked.len());

    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(Path::new(&models))).expect("bge-m3"));
    let (clock, ids, audit) = (
        FixedClock::new(0, 0),
        SequentialIds::default(),
        RecordingAudit::default(),
    );
    let all = ScopeFilter::all();
    let t0 = Instant::now();
    // Resume: keep questions already measured in the output file.
    let mut results: Vec<serde_json::Value> = std::fs::read(&out)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["questions"].as_array().cloned())
        .unwrap_or_default();
    let done: HashSet<String> = results
        .iter()
        .filter_map(|r| r["question_id"].as_str().map(str::to_owned))
        .collect();
    if !done.is_empty() {
        eprintln!("resuming: {} questions already measured", done.len());
    }

    for (qi, q) in picked.iter().enumerate() {
        if done.contains(&q.question_id) {
            continue;
        }
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("q.db"),
            &LibraryKey::from_bytes([42; 32]),
            OpenMode::CreateIfMissing,
        )
        .expect("library");
        let mut session_of: HashMap<JournalEntryId, usize> = HashMap::new();
        let mut chars = 0usize;
        for (i, session) in q.haystack_sessions.iter().enumerate() {
            let text: String = session
                .iter()
                .map(|t| {
                    format!(
                        "{}: {}",
                        if t.role == "user" { "User" } else { "Assistant" },
                        t.content.trim()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            if text.trim().is_empty() {
                continue;
            }
            chars += text.chars().count();
            clock.set(parse_date(&q.haystack_dates[i]), 0);
            let deps = JournalDeps {
                repo: &lib,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            };
            let view = CaptureJournalEntry::new(deps).execute(&text).expect("capture");
            session_of.insert(view.id, i);
        }
        let t = Instant::now();
        let index = IndexPendingChunks {
            vectors: &lib,
            embedder: embedder.as_ref(),
        };
        while index.execute(64).unwrap().remaining > 0 {}
        let index_s = t.elapsed().as_secs_f64();
        let chunks = lib.stats().unwrap().indexed;

        let answers: HashSet<usize> = q
            .haystack_session_ids
            .iter()
            .enumerate()
            .filter(|(_, id)| q.answer_session_ids.contains(id))
            .map(|(i, _)| i)
            .collect();
        // Session ranking from an entry ranking, first occurrence wins.
        let sessions = |entries: Vec<JournalEntryId>| -> Vec<usize> {
            let mut seen = HashSet::new();
            entries
                .into_iter()
                .filter_map(|e| session_of.get(&e).copied())
                .filter(|s| seen.insert(*s))
                .collect()
        };
        let keyword = sessions(
            SearchPersonalLibrary::new(&lib, &lib, &lib, None)
                .execute(&q.question, &all, 10)
                .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                .unwrap_or_default(),
        );
        let qv = embedder.embed_query(&q.question).unwrap();
        let meaning = sessions(
            lib.nearest(&qv, &all, 80)
                .unwrap()
                .into_iter()
                .map(|h| h.entry_id)
                .collect(),
        );
        let fused_with = |tuning: SearchTuning| {
            sessions(
                SearchPersonalLibrary::new(&lib, &lib, &lib, Some(embedder.as_ref()))
                    .with_tuning(tuning)
                    .execute(&q.question, &all, 10)
                    .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                    .unwrap_or_default(),
            )
        };
        let d = SearchTuning::default();
        let fused = fused_with(d);
        // Fusion grid, 2026-11-19: keyword weight × similarity floor; 2026-11-20: RRF k.
        let grid: Vec<(String, Vec<usize>)> = [
            (0.3, 0.3, 60.0),
            (0.3, 0.0, 60.0),
            (0.1, 0.5, 60.0),
            (0.1, 0.3, 60.0),
            (0.1, 0.0, 60.0),
            (0.3, 0.5, 60.0),
            (0.1, 0.3, 20.0),
            (0.1, 0.3, 10.0),
            (0.1, 0.3, 5.0),
            (0.3, 0.3, 10.0),
            (0.1, 0.0, 10.0),
        ]
        .into_iter()
        .map(|(w, f, k): (f64, f32, f64)| {
            let k_label = if k == 60.0 {
                String::new()
            } else {
                format!("_k{k}")
            };
            (
                format!("kw{w}_sim{f}{k_label}"),
                fused_with(SearchTuning {
                    keyword_weight: w,
                    min_similarity: f,
                    rrf_k: k,
                    ..d
                }),
            )
        })
        .collect();
        let mut row = json!({
            "question_id": q.question_id,
            "type": q.question_type,
            "sessions": q.haystack_sessions.len(),
            "answer_sessions": answers.len(),
            "chars": chars,
            "chunks": chunks,
            "index_seconds": index_s,
        });
        let mut modes: Vec<(String, &Vec<usize>)> = vec![
            ("keyword".into(), &keyword),
            ("meaning".into(), &meaning),
            ("fused".into(), &fused),
        ];
        modes.extend(grid.iter().map(|(n, r)| (n.clone(), r)));
        for (name, ranking) in modes {
            let mut m = serde_json::Map::new();
            for k in KS {
                let top: HashSet<usize> = ranking.iter().take(k).copied().collect();
                m.insert(format!("any@{k}"), json!(answers.iter().any(|s| top.contains(s))));
                m.insert(format!("all@{k}"), json!(answers.iter().all(|s| top.contains(s))));
            }
            let first = ranking.iter().position(|s| answers.contains(s));
            m.insert("rr".into(), json!(first.map_or(0.0, |r| 1.0 / (r + 1) as f64)));
            row[name.as_str()] = serde_json::Value::Object(m);
        }
        eprintln!(
            "[{}/{}] {} {}: {} chunks indexed in {:.0}s; fused any@5 {}",
            qi + 1,
            picked.len(),
            q.question_id,
            q.question_type,
            chunks,
            index_s,
            row["fused"]["any@5"]
        );
        results.push(row);
        // Write as we go, so an interrupted run keeps what it measured.
        if let Some(dir) = Path::new(&out).parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        let run = json!({
            "dataset": Path::new(&data).file_name().unwrap().to_string_lossy(),
            "embedder": embedder.model_id(),
            "sample": n,
            "total_seconds": t0.elapsed().as_secs_f64(),
            "questions": results,
        });
        std::fs::write(&out, serde_json::to_string_pretty(&run).unwrap() + "\n").unwrap();
    }
    eprintln!("wrote {out}");
}
