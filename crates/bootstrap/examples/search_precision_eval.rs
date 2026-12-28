//! Search precision eval (`evals/search-precision-v1`): does search hand My
//! Agent entries that matter, or does it fill its slots with loosely related
//! ones? No chat model; bge-m3 only. Every setting is scored at My Agent's
//! limit (`MAX_EVIDENCE`, 6 entries).
//!
//! ```text
//! cargo run --release -p pai-bootstrap --example search_precision_eval -- models evals/search-precision-v1/runs/run.json
//! ```
//!
//! Sets:
//!
//! - `journal`: the 50 questions of `evals/journal-v1`, on its 154 entries,
//!   with the entries each question needs (`relevant`).
//! - `orientation` (tuning) and `premise` (test): the cases of
//!   `evals/orientation-answers-v1` and `evals/premise-check-v1`, each in a
//!   library with the 154 `journal-v1` entries as filler. A case's own entries
//!   count as relevant; for `premise`, the entries going against its claim
//!   are counted too.
//!
//! `SETS=journal,orientation` runs some sets. Nothing is kept but the run file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::agent::MAX_EVIDENCE;
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{
    ChatMessage, EmbeddingModel, GenerationOptions, IdGenerator, InferenceModel, LibraryKey, StreamControl,
    VectorIndex,
};
use pai_application::search::{IndexPendingChunks, SearchPersonalLibrary, SearchTuning};
use pai_application::testing::{FixedClock, RecordingAudit};
use pai_domain::ids::JournalEntryId;
use pai_domain::search::ScopeFilter;
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::{Value, json};

const KEY: [u8; 32] = [42; 32];

struct Ids(AtomicU64);

impl IdGenerator for Ids {
    fn new_id(&self) -> uuid::Uuid {
        uuid::Uuid::from_u128(u128::from(self.0.fetch_add(1, Ordering::Relaxed) + 1))
    }
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// Paris local time → (unix ms, offset).
fn paris(date: &str, time: &str) -> (i64, i16) {
    let d: LocalDate = date.parse().expect("date");
    let (h, m) = time.split_once(':').unwrap_or(("12", "00"));
    let offset: i16 = if ("2026-03-29".."2026-10-25").contains(&date) {
        120
    } else {
        60
    };
    let (mut lo, mut hi) = (0i64, 40_000i64);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if Timestamp::new(mid * 86_400_000, 0).unwrap().local_date() < d {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let local_ms =
        lo * 86_400_000 + (h.parse::<i64>().unwrap_or(12) * 60 + m.parse::<i64>().unwrap_or(0)) * 60_000;
    (local_ms - i64::from(offset) * 60_000, offset)
}

fn open(path: &Path) -> Library {
    Library::open(path, &LibraryKey::from_bytes(KEY), OpenMode::CreateIfMissing).expect("library")
}

fn capture(lib: &Library, ids: &Ids, e: &Value) -> JournalEntryId {
    let (ms, off) = paris(s(e, "date"), s(e, "time"));
    let clock = FixedClock::new(ms, off);
    let audit = RecordingAudit::default();
    CaptureJournalEntry::new(JournalDeps {
        repo: lib,
        clock: &clock,
        ids,
        audit: &audit,
    })
    .execute(s(e, "text"))
    .expect("capture")
    .id
}

fn index(lib: &Library, embedder: &dyn EmbeddingModel) {
    let index = IndexPendingChunks {
        vectors: lib,
        embedder,
    };
    while index.execute(64).expect("index").remaining > 0 {}
}

/// Meaning-only top entries for `query − λ·centroid` (cosine ranking is
/// unchanged by the query's length, so this is search with a centered query).
fn centered(
    lib: &Library,
    embedder: &dyn EmbeddingModel,
    text: &str,
    centroid: &[f32],
    lambda: f32,
) -> Vec<JournalEntryId> {
    let Ok(q) = embedder.embed_query(text) else {
        return Vec::new();
    };
    let q: Vec<f32> = q.iter().zip(centroid).map(|(a, c)| a - lambda * c).collect();
    let mut seen = HashSet::new();
    lib.nearest(&q, &ScopeFilter::all(), 60)
        .unwrap_or_default()
        .into_iter()
        .filter(|h| seen.insert(h.entry_id))
        .map(|h| h.entry_id)
        .take(MAX_EVIDENCE as usize)
        .collect()
}

fn mean(vectors: &[Vec<f32>]) -> Vec<f32> {
    let n = vectors.len().max(1) as f32;
    let mut out = vec![0.0; vectors.first().map_or(0, Vec::len)];
    for v in vectors {
        for (o, x) in out.iter_mut().zip(v) {
            *o += x / n;
        }
    }
    out
}

/// Pseudo-relevance feedback: search, then search again with the query
/// moved towards the `m` top entries' vectors (weight `beta` each... in sum).
fn feedback(
    lib: &Library,
    embedder: &dyn EmbeddingModel,
    text: &str,
    by_id: &HashMap<JournalEntryId, Vec<f32>>,
    m: usize,
    beta: f32,
) -> Vec<JournalEntryId> {
    let Ok(q) = embedder.embed_query(text) else {
        return Vec::new();
    };
    let all = ScopeFilter::all();
    let mut seen = HashSet::new();
    let top: Vec<JournalEntryId> = lib
        .nearest(&q, &all, 60)
        .unwrap_or_default()
        .into_iter()
        .filter(|h| seen.insert(h.entry_id))
        .map(|h| h.entry_id)
        .take(m)
        .collect();
    let docs: Vec<Vec<f32>> = top.iter().filter_map(|id| by_id.get(id).cloned()).collect();
    let centre = mean(&docs);
    let q2: Vec<f32> = q.iter().zip(&centre).map(|(a, d)| a + beta * d).collect();
    let mut seen = HashSet::new();
    lib.nearest(&q2, &all, 60)
        .unwrap_or_default()
        .into_iter()
        .filter(|h| seen.insert(h.entry_id))
        .map(|h| h.entry_id)
        .take(MAX_EVIDENCE as usize)
        .collect()
}

/// Meaning search re-ranked by similarity − alpha·shortness, where
/// shortness = max(0, 1 − chars / l0): very short entries sit close to
/// every query with bge-m3.
fn short_penalty(
    lib: &Library,
    embedder: &dyn EmbeddingModel,
    text: &str,
    lens: &HashMap<JournalEntryId, usize>,
    alpha: f32,
    l0: f32,
) -> Vec<JournalEntryId> {
    let Ok(q) = embedder.embed_query(text) else {
        return Vec::new();
    };
    let mut best: HashMap<JournalEntryId, f32> = HashMap::new();
    for h in lib.nearest(&q, &ScopeFilter::all(), 80).unwrap_or_default() {
        let len = lens.get(&h.entry_id).copied().unwrap_or(1000) as f32;
        let score = h.similarity - alpha * (1.0 - len / l0).max(0.0);
        let e = best.entry(h.entry_id).or_insert(f32::NEG_INFINITY);
        *e = e.max(score);
    }
    let mut ranked: Vec<(JournalEntryId, f32)> = best.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked
        .into_iter()
        .take(MAX_EVIDENCE as usize)
        .map(|(i, _)| i)
        .collect()
}

/// What the expansion prompt asks the chat model for.
pub const EXPAND_SYSTEM: &str = "You help search a personal journal. Given the owner's question, write the words a journal entry would use when describing that part of their life on an ordinary day: activities, places, people's roles, objects, routines. Stay neutral: no opinions, no feelings, no answer to the question. One line of at most 25 words, in the question's language.";

fn expand(chat: &dyn InferenceModel, question: &str) -> String {
    let mut out = String::new();
    let _ = chat.generate(
        &[
            ChatMessage::system(EXPAND_SYSTEM.to_owned()),
            ChatMessage::user(question.to_owned()),
        ],
        &GenerationOptions {
            max_tokens: 60,
            temperature: 0.0,
            ..GenerationOptions::default()
        },
        &mut |p| {
            out.push_str(p);
            StreamControl::Continue
        },
    );
    out.lines().next().unwrap_or_default().trim().to_owned()
}

fn fused(lib: &Library, embedder: &dyn EmbeddingModel, text: &str, limit: u32) -> Vec<JournalEntryId> {
    SearchPersonalLibrary::new(lib, lib, lib, Some(embedder))
        .execute(text, &ScopeFilter::all(), limit)
        .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
        .unwrap_or_default()
}

/// Alternate two lists, without repeats, up to `limit`.
fn interleave(a: &[JournalEntryId], b: &[JournalEntryId], limit: usize) -> Vec<JournalEntryId> {
    let mut out = Vec::new();
    for i in 0..a.len().max(b.len()) {
        for list in [a, b] {
            if let Some(id) = list.get(i)
                && !out.contains(id)
                && out.len() < limit
            {
                out.push(*id);
            }
        }
    }
    out
}

const LAMBDAS: [f32; 6] = [0.0, 0.25, 0.5, 0.75, 1.0, 1.25];

/// The settings compared, by name.
fn tunings() -> Vec<(String, SearchTuning)> {
    let d = SearchTuning::default();
    let mut out = vec![("default".to_owned(), d)];
    for floor in [0.4f32, 0.45, 0.5] {
        out.push((
            format!("abs {floor}"),
            SearchTuning {
                min_similarity: floor,
                ..d
            },
        ));
    }
    for rel in [0.04f32, 0.06, 0.08, 0.10, 0.12, 0.15, 0.20] {
        for (kw_name, kw) in [("", None), (" kw≤1", Some(1)), (" kw≤0", Some(0))] {
            out.push((
                format!("rel {rel}{kw_name}"),
                SearchTuning {
                    relative_floor: rel,
                    keyword_only_limit: kw,
                    ..d
                },
            ));
        }
    }
    out.push((
        "kw≤1".to_owned(),
        SearchTuning {
            keyword_only_limit: Some(1),
            ..d
        },
    ));
    out
}

/// One question: what was found and what counted.
struct Query {
    text: String,
    relevant: HashSet<JournalEntryId>,
    against: HashSet<JournalEntryId>,
}

#[allow(clippy::too_many_arguments)] // An eval harness: each list is one input of the run.
fn run_set(
    lib: &Library,
    embedder: &dyn EmbeddingModel,
    queries: &[Query],
    tunings: &[(String, SearchTuning)],
    out: &mut BTreeMap<String, Vec<Value>>,
    names: &dyn Fn(&JournalEntryId) -> String,
    case: &str,
    centroid: &[f32],
    by_id: &HashMap<JournalEntryId, Vec<f32>>,
    lens: &HashMap<JournalEntryId, usize>,
    chat: Option<&dyn InferenceModel>,
) {
    let all = ScopeFilter::all();
    for q in queries {
        if let Some(chat) = chat {
            let x = expand(chat, &q.text);
            let limit = MAX_EVIDENCE as usize;
            let by_q = fused(lib, embedder, &q.text, MAX_EVIDENCE);
            let by_x = fused(lib, embedder, &x, MAX_EVIDENCE);
            let both = fused(lib, embedder, &format!("{} {x}", q.text), MAX_EVIDENCE);
            for (name, hits) in [
                ("expansion alone", by_x.clone()),
                (
                    "question + expansion, interleaved",
                    interleave(&by_q, &by_x, limit),
                ),
                ("question and expansion as one query", both),
            ] {
                out.entry(name.to_owned()).or_default().push(json!({
                    "case": case,
                    "query": q.text,
                    "expansion": x,
                    "returned": hits.len(),
                    "relevant": q.relevant.len(),
                    "found": hits.iter().filter(|h| q.relevant.contains(h)).count(),
                    "against": q.against.len(),
                    "against_found": hits.iter().filter(|h| q.against.contains(h)).count(),
                    "hits": hits.iter().map(names).collect::<Vec<_>>(),
                    "nearest": Value::Null,
                }));
            }
        }
        for alpha in [0.03f32, 0.05, 0.08, 0.12] {
            for l0 in [80f32, 150.0] {
                let hits = short_penalty(lib, embedder, &q.text, lens, alpha, l0);
                out.entry(format!("meaning short α={alpha} L={l0}"))
                    .or_default()
                    .push(json!({
                        "case": case,
                        "query": q.text,
                        "returned": hits.len(),
                        "relevant": q.relevant.len(),
                        "found": hits.iter().filter(|h| q.relevant.contains(h)).count(),
                        "against": q.against.len(),
                        "against_found": hits.iter().filter(|h| q.against.contains(h)).count(),
                        "hits": hits.iter().map(names).collect::<Vec<_>>(),
                        "nearest": Value::Null,
                    }));
            }
        }
        for m in [1usize, 2, 3] {
            for beta in [0.5f32, 1.0, 2.0] {
                let hits = feedback(lib, embedder, &q.text, by_id, m, beta);
                out.entry(format!("meaning feedback m={m} β={beta}"))
                    .or_default()
                    .push(json!({
                        "case": case,
                        "query": q.text,
                        "returned": hits.len(),
                        "relevant": q.relevant.len(),
                        "found": hits.iter().filter(|h| q.relevant.contains(h)).count(),
                        "against": q.against.len(),
                        "against_found": hits.iter().filter(|h| q.against.contains(h)).count(),
                        "hits": hits.iter().map(names).collect::<Vec<_>>(),
                        "nearest": Value::Null,
                    }));
            }
        }
        for lambda in LAMBDAS {
            let hits = centered(lib, embedder, &q.text, centroid, lambda);
            out.entry(format!("meaning centered λ={lambda}"))
                .or_default()
                .push(json!({
                    "case": case,
                    "query": q.text,
                    "returned": hits.len(),
                    "relevant": q.relevant.len(),
                    "found": hits.iter().filter(|h| q.relevant.contains(h)).count(),
                    "against": q.against.len(),
                    "against_found": hits.iter().filter(|h| q.against.contains(h)).count(),
                    "hits": hits.iter().map(names).collect::<Vec<_>>(),
                    "nearest": Value::Null,
                }));
        }
        // Similarities of the nearest passages, for the record.
        let sims: Vec<Value> = embedder
            .embed_query(&q.text)
            .ok()
            .and_then(|v| lib.nearest(&v, &all, 30).ok())
            .map(|near| {
                let mut seen = HashSet::new();
                near.into_iter()
                    .filter(|h| seen.insert(h.entry_id))
                    .take(12)
                    .map(|h| {
                        json!([
                            names(&h.entry_id),
                            (h.similarity * 1000.0).round() / 1000.0,
                            q.relevant.contains(&h.entry_id)
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (name, tuning) in tunings {
            let hits: Vec<JournalEntryId> = SearchPersonalLibrary::new(lib, lib, lib, Some(embedder))
                .with_tuning(*tuning)
                .execute(&q.text, &all, MAX_EVIDENCE)
                .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                .unwrap_or_default();
            let found = hits.iter().filter(|h| q.relevant.contains(h)).count();
            let against = hits.iter().filter(|h| q.against.contains(h)).count();
            out.entry(name.clone()).or_default().push(json!({
                "case": case,
                "query": q.text,
                "returned": hits.len(),
                "relevant": q.relevant.len(),
                "found": found,
                "against": q.against.len(),
                "against_found": against,
                "hits": hits.iter().map(names).collect::<Vec<_>>(),
                "nearest": if name == "default" { Value::Array(sims.clone()) } else { Value::Null },
            }));
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let models = PathBuf::from(args.next().unwrap_or_else(|| "models".into()));
    let out_path = args.next().expect("output run.json");
    let sets: Vec<String> = std::env::var("SETS")
        .unwrap_or_else(|_| "journal,orientation,premise".into())
        .split(',')
        .map(|x| x.trim().to_owned())
        .collect();
    let read =
        |p: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(p).expect(p)).expect("JSON") };
    let filler = read("evals/journal-v1/entries.json");
    let filler = filler.as_array().cloned().expect("entries");
    let embedder = LlamaEmbedder::start(EmbedderSpec::bge_m3(&models)).expect("bge-m3");
    let tunings = tunings();
    let chat = std::env::var_os("EXPAND")
        .map(|_| LlamaChat::start(ChatSpec::qwen3_5_4b(&models)).expect("Qwen3.5-4B"));
    let chat_ref: Option<&dyn InferenceModel> = chat.as_ref().map(|c| c as &dyn InferenceModel);
    let tmp = tempfile::tempdir().expect("temp dir");

    // The journal-v1 library, also the filler template.
    let template = tmp.path().join("journal.db");
    let ids = Ids(AtomicU64::new(0));
    let mut filler_ids = Vec::new();
    {
        let lib = open(&template);
        for e in &filler {
            filler_ids.push((capture(&lib, &ids, e), s(e, "id").to_owned()));
        }
        index(&lib, &embedder);
        lib.checkpoint().expect("checkpoint");
    }
    let filler_vectors: Vec<Vec<f32>> = filler
        .iter()
        .map(|e| embedder.embed_document(s(e, "text")).expect("embed"))
        .collect();
    eprintln!("journal-v1 indexed");

    let mut results: BTreeMap<String, BTreeMap<String, Vec<Value>>> = BTreeMap::new();

    if sets.iter().any(|x| x == "journal") {
        let lib = open(&template);
        let by_name = |n: &str| {
            filler_ids
                .iter()
                .find(|(_, x)| x == n)
                .map(|(i, _)| *i)
                .expect("entry")
        };
        let questions = read("evals/journal-v1/questions.json");
        let queries: Vec<Query> = questions
            .as_array()
            .into_iter()
            .flatten()
            .map(|q| Query {
                text: s(q, "question").to_owned(),
                relevant: q["relevant"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| by_name(r.as_str().unwrap_or_default()))
                    .collect(),
                against: HashSet::new(),
            })
            .collect();
        let names = |id: &JournalEntryId| {
            filler_ids
                .iter()
                .find(|(i, _)| i == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_default()
        };
        let mut out = BTreeMap::new();
        let by_id: HashMap<JournalEntryId, Vec<f32>> = filler_ids
            .iter()
            .map(|(i, _)| *i)
            .zip(filler_vectors.iter().cloned())
            .collect();
        let lens: HashMap<JournalEntryId, usize> = filler_ids
            .iter()
            .map(|(i, _)| *i)
            .zip(filler.iter().map(|e| s(e, "text").chars().count()))
            .collect();
        run_set(
            &lib,
            &embedder,
            &queries,
            &tunings,
            &mut out,
            &names,
            "journal",
            &mean(&filler_vectors),
            &by_id,
            &lens,
            chat_ref,
        );
        results.insert("journal".into(), out);
        eprintln!("journal done");
    }

    for (set, path) in [
        ("orientation", "evals/orientation-answers-v1/cases.json"),
        ("premise", "evals/premise-check-v1/cases.json"),
    ] {
        if !sets.iter().any(|x| x == set) {
            continue;
        }
        let cases = read(path);
        let mut out = BTreeMap::new();
        for (ci, case) in cases["cases"].as_array().into_iter().flatten().enumerate() {
            let p = tmp.path().join(format!("{set}-{ci}.db"));
            std::fs::copy(&template, &p).expect("copy");
            let lib = open(&p);
            let ids = Ids(AtomicU64::new(1_000_000 + ci as u64 * 1000));
            let mut names: Vec<(JournalEntryId, String)> =
                filler_ids.iter().map(|(i, n)| (*i, format!("f{n}"))).collect();
            let mut relevant = HashSet::new();
            let mut by_case_id = Vec::new();
            let mut vectors = filler_vectors.clone();
            let mut by_id: HashMap<JournalEntryId, Vec<f32>> = filler_ids
                .iter()
                .map(|(i, _)| *i)
                .zip(filler_vectors.iter().cloned())
                .collect();
            let mut lens: HashMap<JournalEntryId, usize> = filler_ids
                .iter()
                .map(|(i, _)| *i)
                .zip(filler.iter().map(|e| s(e, "text").chars().count()))
                .collect();
            for e in case["entries"].as_array().into_iter().flatten() {
                let v = embedder.embed_document(s(e, "text")).expect("embed");
                vectors.push(v.clone());
                let id = capture(&lib, &ids, e);
                by_id.insert(id, v);
                lens.insert(id, s(e, "text").chars().count());
                relevant.insert(id);
                by_case_id.push((s(e, "id").to_owned(), id));
                names.push((id, s(e, "id").to_owned()));
            }
            index(&lib, &embedder);
            let against: HashSet<JournalEntryId> = case["against"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| {
                    by_case_id
                        .iter()
                        .find(|(n, _)| n == a.as_str().unwrap_or_default())
                        .map(|(_, i)| *i)
                })
                .collect();
            let q = Query {
                text: s(case, "question").to_owned(),
                relevant,
                against,
            };
            let name = |id: &JournalEntryId| {
                names
                    .iter()
                    .find(|(i, _)| i == id)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default()
            };
            run_set(
                &lib,
                &embedder,
                &[q],
                &tunings,
                &mut out,
                &name,
                s(case, "id"),
                &mean(&vectors),
                &by_id,
                &lens,
                chat_ref,
            );
        }
        results.insert(set.into(), out);
        eprintln!("{set} done");
    }

    let run = json!({
        "limit": MAX_EVIDENCE,
        "tunings": tunings.iter().map(|(n, t)| json!({
            "name": n,
            "min_similarity": t.min_similarity,
            "relative_floor": t.relative_floor,
            "keyword_only_limit": t.keyword_only_limit,
        })).collect::<Vec<_>>(),
        "sets": results,
    });
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir).expect("run dir");
    }
    std::fs::write(&out_path, serde_json::to_string_pretty(&run).expect("JSON")).expect("write");
    eprintln!("wrote {out_path}");
}
