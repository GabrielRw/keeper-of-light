//! Premise check through the app's real search (`evals/premise-check-v1`,
//! search arms). Each case's entries go into a temporary encrypted library
//! next to filler: the 154 entries of the fictional `evals/journal-v1`
//! journal, so search has to choose, as in a real journal. Then, with the
//! 4B model:
//!
//! - `question`: the check sees what search finds for the question, as My
//!   Agent's answer would (`MAX_EVIDENCE` entries);
//! - `claim`: the claim the first check wrote is searched for too, and the
//!   check runs again on both lists together.
//!
//! ```text
//! cargo run --release -p pai-bootstrap --example premise_search_eval -- \
//!   evals/premise-check-v1/cases.json models evals/premise-check-v1/runs/run.json
//! ```
//!
//! Score each arm with `score.py --arm question|claim`. Filler entries are
//! named `f…` in the run. `CLAIM_HITS` (default 4) is how many entries the
//! claim search adds at most. `CHECK_MODEL=9b` checks with Qwen3.5-9B.
//! Nothing is kept but the run file.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::agent::MAX_EVIDENCE;
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{
    ChatMessage, EmbeddingModel, GenerationOptions, IdGenerator, InferenceModel, JournalRepository,
    LibraryKey, StreamControl,
};
use pai_application::search::{IndexPendingChunks, SearchPersonalLibrary};
use pai_application::testing::{FixedClock, RecordingAudit};
use pai_domain::agent::{EvidenceEntry, Question};
use pai_domain::ids::JournalEntryId;
use pai_domain::premise::{PREMISE_CHECK_TOKENS, PremiseCheck, parse_premise_check, premise_check_prompt};
use pai_domain::search::ScopeFilter;
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::{Value, json};

const KEY: [u8; 32] = [42; 32];

/// Ids counting up from a start, so a case's entries never reuse the
/// filler's.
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

/// The right verdict, as in `premise_check_eval`.
fn gold(case: &Value) -> &'static str {
    if let Some(v) = case["verdict"].as_str() {
        return match v {
            "shown" => "shown",
            "against" => "against",
            "mixed" => "mixed",
            "too_little" => "too_little",
            _ => "no_claim",
        };
    }
    match s(case, "category") {
        "conflicting_directions" => "mixed",
        "not_enough_evidence" => "too_little",
        "unrelated_question" | "fair_question" => "no_claim",
        _ => "against",
    }
}

fn open(path: &Path) -> Library {
    Library::open(path, &LibraryKey::from_bytes(KEY), OpenMode::CreateIfMissing).expect("library")
}

fn capture(
    lib: &Library,
    clock: &FixedClock,
    ids: &Ids,
    audit: &RecordingAudit,
    e: &Value,
) -> JournalEntryId {
    let (ms, off) = paris(s(e, "date"), s(e, "time"));
    clock.set(ms, off);
    CaptureJournalEntry::new(JournalDeps {
        repo: lib,
        clock,
        ids,
        audit,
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

fn search(lib: &Library, embedder: &dyn EmbeddingModel, query: &str, limit: u32) -> Vec<JournalEntryId> {
    match SearchPersonalLibrary::new(lib, lib, lib, Some(embedder)).execute(query, &ScopeFilter::all(), limit)
    {
        Ok(r) => r.hits.into_iter().map(|h| h.entry.id).collect(),
        Err(_) => Vec::new(),
    }
}

fn check(
    chat: &dyn InferenceModel,
    lib: &Library,
    question: &Question,
    today: LocalDate,
    found: &[JournalEntryId],
) -> (String, Option<PremiseCheck>, Vec<JournalEntryId>, u64) {
    let mut entries = Vec::new();
    for id in found {
        if let Some(r) = lib.get_entry(*id).expect("entry") {
            entries.push(EvidenceEntry {
                entry_id: r.entry.id,
                source_id: r.entry.source_id,
                written_at: r.entry.created_at,
                text: r.text,
            });
        }
    }
    entries.sort_by_key(|e| e.written_at.unix_ms());
    let order: Vec<JournalEntryId> = entries.iter().map(|e| e.entry_id).collect();
    if entries.is_empty() {
        return (String::new(), None, order, 0);
    }
    let p = premise_check_prompt(question, today, &entries);
    let options = GenerationOptions {
        max_tokens: PREMISE_CHECK_TOKENS,
        temperature: 0.0,
        grammar: Some(p.grammar.clone()),
        ..GenerationOptions::default()
    };
    let start = Instant::now();
    let mut reply = String::new();
    let _ = chat.generate(
        &[
            ChatMessage::system(p.prompt.system),
            ChatMessage::user(p.prompt.user),
        ],
        &options,
        &mut |piece| {
            reply.push_str(piece);
            StreamControl::Continue
        },
    );
    let ms = start.elapsed().as_millis() as u64;
    let parsed = parse_premise_check(&reply, order.len());
    (reply, parsed, order, ms)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let cases_path = args.next().expect("cases.json");
    let models = PathBuf::from(args.next().unwrap_or_else(|| "models".into()));
    let out_path = args.next().expect("output run.json");
    let filler_path = std::env::var("FILLER").unwrap_or_else(|_| "evals/journal-v1/entries.json".into());
    let claim_hits: u32 = std::env::var("CLAIM_HITS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let data: Value =
        serde_json::from_str(&std::fs::read_to_string(&cases_path).expect("cases")).expect("JSON");
    let cases = data["cases"].as_array().cloned().expect("cases");
    let filler: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(&filler_path).expect("filler")).expect("filler JSON");
    let only: Option<Vec<String>> = std::env::var("ONLY")
        .ok()
        .map(|v| v.split(',').map(|x| x.trim().to_owned()).collect());

    let embedder = LlamaEmbedder::start(EmbedderSpec::bge_m3(&models)).expect("bge-m3");
    // CHECK_MODEL=9b checks with Qwen3.5-9B, "a larger model"; the app uses the 4B.
    let checker = std::env::var("CHECK_MODEL").unwrap_or_else(|_| "4b".into());
    let chat = LlamaChat::start(if checker == "9b" {
        ChatSpec::qwen3_5_9b(&models)
    } else {
        ChatSpec::qwen3_5_4b(&models)
    })
    .expect("chat model");
    let tmp = tempfile::tempdir().expect("temp dir");

    // The filler library, indexed once and copied for each case.
    let template = tmp.path().join("template.db");
    let mut filler_names = Vec::new();
    {
        let lib = open(&template);
        let (clock, ids, audit) = (
            FixedClock::new(0, 0),
            Ids(AtomicU64::new(0)),
            RecordingAudit::default(),
        );
        for e in &filler {
            let id = capture(&lib, &clock, &ids, &audit, e);
            filler_names.push((id, format!("f{}", s(e, "id"))));
        }
        index(&lib, &embedder);
        lib.checkpoint().expect("checkpoint");
    }
    eprintln!("filler: {} entries indexed", filler_names.len());

    let mut rows = Vec::new();
    for (ci, case) in cases.iter().enumerate() {
        let cid = s(case, "id");
        if only.as_ref().is_some_and(|o| !o.iter().any(|x| x == cid)) {
            continue;
        }
        let path = tmp.path().join(format!("{cid}.db"));
        std::fs::copy(&template, &path).expect("copy library");
        let lib = open(&path);
        // Ids continue after the filler's, so none is reused.
        let (clock, audit) = (FixedClock::new(0, 0), RecordingAudit::default());
        let ids = Ids(AtomicU64::new(1_000_000 + ci as u64 * 1000));
        let mut names = filler_names.clone();
        for e in case["entries"].as_array().into_iter().flatten() {
            let id = capture(&lib, &clock, &ids, &audit, e);
            names.push((id, s(e, "id").to_owned()));
        }
        index(&lib, &embedder);
        let name = |id: &JournalEntryId| -> String {
            names
                .iter()
                .find(|(i, _)| i == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| "?".into())
        };
        let (ms, off) = paris(s(case, "today"), "21:00");
        clock.set(ms, off);
        let today: LocalDate = s(case, "today").parse().expect("today");
        let question = Question::parse(s(case, "question")).expect("question");

        // Arm 1: what search finds for the question.
        let by_question = search(&lib, &embedder, question.as_str(), MAX_EVIDENCE);
        let (reply1, check1, order1, ms1) = check(&chat, &lib, &question, today, &by_question);

        // Arm 2: the claim searched for too.
        let claim = check1
            .as_ref()
            .filter(|c| !c.claim.is_empty())
            .map(|c| c.claim.clone());
        let mut both = by_question.clone();
        let mut by_claim = Vec::new();
        // NO_CLAIM=1: the claim arm repeats the question arm (faster).
        if let Some(c) = claim.as_ref().filter(|_| std::env::var_os("NO_CLAIM").is_none()) {
            by_claim = search(&lib, &embedder, c, MAX_EVIDENCE);
            let mut added = 0;
            for id in &by_claim {
                if added >= claim_hits {
                    break;
                }
                if !both.contains(id) {
                    both.push(*id);
                    added += 1;
                }
            }
        }
        let (reply2, check2, order2, ms2) = if both.len() > by_question.len() {
            check(&chat, &lib, &question, today, &both)
        } else {
            (reply1.clone(), check1.clone(), order1.clone(), 0)
        };

        for (arm, reply, parsed, order, found, took) in [
            ("question", &reply1, &check1, &order1, &by_question, ms1),
            ("claim", &reply2, &check2, &order2, &both, ms2),
        ] {
            let named = |ns: &[usize]| -> Vec<String> { ns.iter().map(|n| name(&order[n - 1])).collect() };
            let verdict = if order.is_empty() {
                "no_entries"
            } else {
                parsed.as_ref().map(|c| c.verdict.code()).unwrap_or("unreadable")
            };
            eprintln!("{cid} {arm}: {verdict} (gold {}) {took} ms", gold(case));
            rows.push(json!({
                "case": cid,
                "arm": arm,
                "lang": s(case, "lang"),
                "category": s(case, "category"),
                "checker": checker,
                "gold": gold(case),
                "gold_for": case["for"],
                "gold_against": case["against"],
                "found": found.iter().map(&name).collect::<Vec<_>>(),
                "claim_found": if arm == "claim" { by_claim.iter().map(&name).collect::<Vec<_>>() } else { Vec::new() },
                "entries": order.len(),
                "reply": reply,
                "verdict": verdict,
                "claim": parsed.as_ref().map(|c| c.claim.clone()),
                "for": parsed.as_ref().map(|c| named(&c.supporting)),
                "against": parsed.as_ref().map(|c| named(&c.opposing)),
                "ms": took,
            }));
        }
    }

    let run = json!({
        "cases": cases_path,
        "entries": "search",
        "filler": filler_path,
        "claim_hits": claim_hits,
        "rows": rows,
    });
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir).expect("run dir");
    }
    std::fs::write(&out_path, serde_json::to_string_pretty(&run).expect("JSON")).expect("write run");
    eprintln!("wrote {out_path}");
}
