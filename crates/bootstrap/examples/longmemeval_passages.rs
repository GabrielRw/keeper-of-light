//! LongMemEval (S), passage candidates: for each question, everything the
//! evidence packing could choose from, so packing can be tuned offline
//! without the chat model (`evals/longmemeval/tune_packing.py`).
//!
//!   cargo run --release -p pai-bootstrap --example longmemeval_passages -- \
//!     evals/longmemeval/data/longmemeval_s_cleaned.json \
//!     evals/longmemeval/data/longmemeval_oracle.json models out.json [--ids file]
//!
//! Per question: the top sessions from the app's search (up to `--top`,
//! default 10) plus the sessions on or mentioning the days the question
//! names, as the answer eval adds them. Per session: its search rank, whether
//! it holds the answer, the byte ranges of the answer turns (the oracle
//! file's `has_answer`), and every chunk with its byte range, cosine
//! similarity to the question and BM25 keyword score (null when no query
//! word matches). Indexing (about 45 s per question) is the slow part.
//! Rerunning with the same output file resumes.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{EmbedderSpec, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::dates::{IndexDateMentions, MAX_DATED_EVIDENCE, dated_entries, question_dates};
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{
    Clock, EmbeddingModel, JournalRepository, KeywordSearch, LibraryKey, VectorIndex,
};
use pai_application::search::{IndexPendingChunks, SearchPersonalLibrary};
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::ids::JournalEntryId;
use pai_domain::search::{ScopeFilter, SearchQuery};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Turn {
    role: String,
    content: String,
    #[serde(default)]
    has_answer: bool,
}

#[derive(Deserialize)]
struct Item {
    question_id: String,
    question_type: String,
    question: String,
    question_date: String,
    answer_session_ids: Vec<String>,
    haystack_dates: Vec<String>,
    haystack_session_ids: Vec<String>,
    haystack_sessions: Vec<Vec<Turn>>,
}

/// "2023/05/20 (Sat) 02:21" → unix ms (UTC; the dataset has no timezone).
fn parse_date(s: &str) -> i64 {
    let (date, rest) = s.split_once(' ').expect("date");
    let time = rest.rsplit(' ').next().expect("time");
    let mut d = date.split('/').map(|p| p.parse::<i64>().unwrap());
    let (y, m, day) = (d.next().unwrap(), d.next().unwrap(), d.next().unwrap());
    let (h, min) = time.split_once(':').unwrap();
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400_000 + h.parse::<i64>().unwrap() * 3_600_000 + min.parse::<i64>().unwrap() * 60_000
}

/// A session as one journal entry, as the answer eval writes it.
fn session_text(session: &[Turn]) -> String {
    session
        .iter()
        .map(|t| {
            format!(
                "{}: {}",
                if t.role == "user" { "User" } else { "Assistant" },
                t.content.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Byte ranges of the turns marked `has_answer` in the oracle's copy of the
/// session, located in the S session's text by their content.
fn answer_ranges(text: &str, oracle_turns: &[Turn]) -> Vec<(usize, usize)> {
    oracle_turns
        .iter()
        .filter(|t| t.has_answer)
        .filter_map(|t| {
            let c = t.content.trim();
            text.find(c).map(|s| (s, s + c.len()))
        })
        .collect()
}

fn main() {
    let mut a = std::env::args().skip(1);
    let data = a.next().expect("dataset json");
    let oracle_data = a.next().expect("oracle json");
    let models = a.next().unwrap_or_else(|| "models".into());
    let out = a.next().expect("output json");
    let mut top_n: u32 = 10;
    let mut only: Option<HashSet<String>> = None;
    while let Some(flag) = a.next() {
        match flag.as_str() {
            "--top" => top_n = a.next().unwrap().parse().unwrap(),
            "--ids" => {
                let list = std::fs::read_to_string(a.next().unwrap()).unwrap();
                only = Some(
                    list.lines()
                        .map(|l| l.trim().to_owned())
                        .filter(|l| !l.is_empty())
                        .collect(),
                );
            }
            other => panic!("unknown option {other}"),
        }
    }
    let mut items: Vec<Item> = serde_json::from_slice(&std::fs::read(&data).unwrap()).unwrap();
    if let Some(only) = &only {
        items.retain(|q| only.contains(&q.question_id));
    }
    let oracle: Vec<Item> = serde_json::from_slice(&std::fs::read(&oracle_data).unwrap()).unwrap();
    // question id → session id → the oracle's turns (with has_answer).
    let oracle_sessions: HashMap<String, HashMap<String, Vec<Turn>>> = oracle
        .into_iter()
        .map(|q| {
            let by_id = q
                .haystack_session_ids
                .into_iter()
                .zip(q.haystack_sessions)
                .collect();
            (q.question_id, by_id)
        })
        .collect();

    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(Path::new(&models))).expect("bge-m3"));
    let (clock, ids, audit) = (
        FixedClock::new(0, 0),
        SequentialIds::default(),
        RecordingAudit::default(),
    );
    let all = ScopeFilter::all();
    let mut results: Vec<serde_json::Value> = std::fs::read(&out)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["questions"].as_array().cloned())
        .unwrap_or_default();
    let done: HashSet<String> = results
        .iter()
        .filter_map(|r| r["question_id"].as_str().map(str::to_owned))
        .collect();
    eprintln!("{} questions, {} already done", items.len(), done.len());

    for q in &items {
        if done.contains(&q.question_id) {
            continue;
        }
        let t = Instant::now();
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("q.db"),
            &LibraryKey::from_bytes([42; 32]),
            OpenMode::CreateIfMissing,
        )
        .expect("library");
        let mut session_of: HashMap<JournalEntryId, usize> = HashMap::new();
        for (i, session) in q.haystack_sessions.iter().enumerate() {
            let text = session_text(session);
            if text.trim().is_empty() {
                continue;
            }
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
        IndexDateMentions {
            repo: &lib,
            clock: &clock,
            audit: &audit,
        }
        .execute(u32::MAX)
        .expect("date index");
        let index = IndexPendingChunks {
            vectors: &lib,
            embedder: embedder.as_ref(),
        };
        while index.execute(64).unwrap().remaining > 0 {}

        // Sessions: the search's top, then the dated ones it missed.
        let top: Vec<JournalEntryId> = SearchPersonalLibrary::new(&lib, &lib, &lib, Some(embedder.as_ref()))
            .execute(&q.question, &all, top_n)
            .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
            .unwrap_or_default();
        clock.set(parse_date(&q.question_date), 0);
        let wanted = question_dates(&q.question, clock.now().local_date());
        let dated = dated_entries(&lib, &wanted, &all, &top, MAX_DATED_EVIDENCE).unwrap_or_default();

        // Every chunk's similarity and keyword score.
        let qv = embedder.embed_query(&q.question).unwrap();
        let near = lib.nearest(&qv, &all, 4096).unwrap();
        let keyword: HashMap<i64, f64> = SearchQuery::parse(&q.question)
            .ok()
            .and_then(|sq| lib.search_keywords(&sq, &all, 4096).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|h| (h.chunk_id.0, h.score))
            .collect();
        let mut chunks_of: HashMap<JournalEntryId, Vec<(i64, f32, String)>> = HashMap::new();
        for h in near {
            chunks_of
                .entry(h.entry_id)
                .or_default()
                .push((h.chunk_id.0, h.similarity, h.text));
        }

        let mut order: Vec<JournalEntryId> = top.clone();
        for id in &dated {
            if !order.contains(id) {
                order.push(*id);
            }
        }
        let oracle_of = oracle_sessions.get(&q.question_id);
        let sessions: Vec<serde_json::Value> = order
            .iter()
            .filter_map(|id| {
                let i = *session_of.get(id)?;
                let record = lib.get_entry(*id).ok()??;
                let text = record.text;
                let sid = &q.haystack_session_ids[i];
                let gold = q.answer_session_ids.contains(sid);
                let ranges = oracle_of
                    .and_then(|o| o.get(sid))
                    .map(|turns| answer_ranges(&text, turns))
                    .unwrap_or_default();
                let mut chunks = chunks_of.remove(id).unwrap_or_default();
                // Reading order: by position in the entry.
                let mut located: Vec<(usize, usize, i64, f32, String)> = chunks
                    .drain(..)
                    .map(|(cid, sim, t)| {
                        let s = text.find(t.as_str()).unwrap_or(usize::MAX);
                        (s, s.saturating_add(t.len()), cid, sim, t)
                    })
                    .collect();
                located.sort_by_key(|c| c.0);
                Some(json!({
                    "session": i,
                    "search_rank": top.iter().position(|x| x == id),
                    "dated": dated.contains(id),
                    "gold": gold,
                    "written_at": record.entry.created_at.unix_ms(),
                    "chars": text.chars().count(),
                    "answer_ranges": ranges,
                    "chunks": located.iter().map(|(s, e, cid, sim, t)| json!({
                        "start": s, "end": e, "cosine": sim,
                        "bm25": keyword.get(cid),
                        "text": t,
                    })).collect::<Vec<_>>(),
                }))
            })
            .collect();
        let gold_total = q.answer_session_ids.len();
        results.push(json!({
            "question_id": q.question_id,
            "type": q.question_type,
            "abstention": q.question_id.ends_with("_abs"),
            "question": q.question,
            "gold_sessions": gold_total,
            "sessions": sessions,
            "seconds": t.elapsed().as_secs_f64(),
        }));
        eprintln!(
            "{} {} ({:.0} s)",
            results.len(),
            q.question_id,
            t.elapsed().as_secs_f64()
        );
        let doc = json!({
            "embedder": embedder.model_id(),
            "top_sessions": top_n,
            "questions": results,
        });
        std::fs::write(&out, serde_json::to_vec(&doc).unwrap()).unwrap();
    }
}
