//! Memory end-to-end eval (`evals/memory-e2e-v1/`): the whole memory path
//! with the real local models, on fictional scenarios. Each scenario runs in
//! its own temporary encrypted library:
//!
//! 1. its entries are written at their dates and indexed;
//! 2. the app's extractor reads them and proposes memories;
//! 3. a simulated owner approves the proposals the extractor did not doubt
//!    (a proposal like an existing memory is approved as the same memory,
//!    and the scope is taken from what its quote shows);
//! 4. the scenario's edits and forgets are applied, then steps 2 and 3 run
//!    again for the edited text;
//! 5. each question is asked at its date, three ways:
//!    - `journal`: entries only, no memories;
//!    - `careful`: with the memories approved in step 3;
//!    - `all`: after the doubted proposals still waiting are approved too.
//!
//! Then Qwen3.5-9B judges every answer against the question's `pass_if`
//! and `fail_if` (yes or no). Score with `evals/memory-e2e-v1/score.py`.
//!
//!   cargo run --release -p pai-bootstrap --example memory_e2e_eval -- \
//!     evals/memory-e2e-v1/scenarios.json models evals/memory-e2e-v1/runs/run.json
//!
//! Nothing is kept but the run file.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder, LlamaMemoryExtractor};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::agent::{AgentDeps, QueryPersonalAgent};
use pai_application::journal::{CaptureJournalEntry, EditJournalEntry, ForgetJournalEntry, JournalDeps};
use pai_application::memory::{ApproveCandidate, ConsolidatePending, MemoryDeps};
use pai_application::ports::{
    ChatMessage, EmbeddingModel, GenerationOptions, InferenceModel, LibraryKey, MemoryRepository,
    StreamControl,
};
use pai_application::search::IndexPendingChunks;
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::agent::Persona;
use pai_domain::ids::JournalEntryId;
use pai_domain::inference::Scope;
use pai_domain::memory::{Occurrence, Relation, ReviewStatus};
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::{Value, json};

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// Paris local time → (unix ms, offset). CEST (+2h) from 2026-03-29 until
/// 2026-10-25, CET otherwise.
fn paris(date: &str, time: &str) -> (i64, i16) {
    let d: LocalDate = date.parse().expect("date");
    let (h, m) = time.split_once(':').expect("time");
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
    let local_ms = lo * 86_400_000 + (h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap()) * 60_000;
    (local_ms - i64::from(offset) * 60_000, offset)
}

/// The scope a simulated owner gives a proposal: what its quote shows.
fn scope_for(occurrence: Option<Occurrence>) -> Option<Scope> {
    match occurrence {
        Some(Occurrence::Did) => Some(Scope::Particular),
        Some(Occurrence::Habit) => Some(Scope::Most),
        _ => None,
    }
}

struct Run<'a> {
    lib: &'a Library,
    clock: &'a FixedClock,
    ids: &'a SequentialIds,
    audit: &'a RecordingAudit,
    embedder: &'a dyn EmbeddingModel,
    chat: &'a dyn InferenceModel,
    extractor: &'a LlamaMemoryExtractor,
}

impl Run<'_> {
    fn journal(&self) -> JournalDeps<'_> {
        JournalDeps {
            repo: self.lib,
            clock: self.clock,
            ids: self.ids,
            audit: self.audit,
        }
    }

    fn memory(&self) -> MemoryDeps<'_> {
        MemoryDeps {
            memories: self.lib,
            embedder: Some(self.embedder),
            clock: self.clock,
            ids: self.ids,
            audit: self.audit,
        }
    }

    fn index(&self) {
        let index = IndexPendingChunks {
            vectors: self.lib,
            embedder: self.embedder,
        };
        while index.execute(64).expect("index").remaining > 0 {}
    }

    /// Read every pending entry for memories.
    fn consolidate(&self) -> Value {
        let mut total = json!({"processed": 0, "proposed": 0, "dropped": 0, "failed": 0});
        loop {
            let p = ConsolidatePending {
                deps: self.memory(),
                extractor: self.extractor,
            }
            .execute(16)
            .expect("consolidate");
            for (k, v) in [
                ("processed", p.entries_processed),
                ("proposed", p.candidates_proposed),
                ("dropped", p.proposals_dropped),
                ("failed", p.entries_failed),
            ] {
                total[k] = json!(total[k].as_u64().unwrap_or(0) + u64::from(v));
            }
            if p.entries_remaining == 0 || p.entries_processed == 0 {
                return total;
            }
        }
    }

    /// Approve the pending proposals (only those not doubted, unless
    /// `doubted_too`). Returns what was approved.
    fn review(&self, doubted_too: bool) -> Vec<Value> {
        let mut approved = Vec::new();
        let pending = self
            .lib
            .list_candidates(ReviewStatus::Pending, u32::MAX)
            .expect("candidates");
        for c in pending {
            if c.doubted && !doubted_too {
                continue;
            }
            // A proposal like a current memory is the same memory; one like
            // a memory already updated or forgotten is new.
            let relation = match c.similar_to {
                Some(id)
                    if self
                        .lib
                        .get_claim(id)
                        .ok()
                        .flatten()
                        .is_some_and(|m| m.superseded_by.is_none()) =>
                {
                    Relation::SameAs(id)
                }
                _ => Relation::New,
            };
            let scope = scope_for(c.occurrence);
            let ok = ApproveCandidate { deps: self.memory() }
                .execute(c.id, None, relation, scope)
                .is_ok();
            approved.push(json!({
                "statement": c.statement,
                "quote": c.evidence.quote,
                "kind": c.kind.code(),
                "occurrence": c.occurrence.map(|o| o.code()),
                "doubted": c.doubted,
                "same_as": matches!(relation, Relation::SameAs(_)),
                "scope": scope.map(|s| format!("{s:?}")),
                "ok": ok,
            }));
        }
        approved
    }

    fn ask(&self, question: &str, with_memories: bool) -> (String, Vec<String>, u128) {
        let start = Instant::now();
        let answer = QueryPersonalAgent {
            deps: AgentDeps {
                journal: self.lib,
                keywords: self.lib,
                vectors: self.lib,
                embedder: Some(self.embedder),
                chat: self.chat,
                conversations: self.lib,
                memories: with_memories.then_some(self.lib as &dyn MemoryRepository),
                dates: Some(self.lib),
                notes: None,
                clock: self.clock,
                ids: self.ids,
                audit: self.lib,
            },
            persona: Persona::default(),
            options: GenerationOptions {
                temperature: 0.0,
                ..GenerationOptions::default()
            },
            voice: None,
        }
        .execute(None, question, &mut |_| StreamControl::Continue);
        let ms = start.elapsed().as_millis();
        match answer {
            Ok(a) => (
                a.text,
                a.memories.iter().map(|m| m.claim.statement.clone()).collect(),
                ms,
            ),
            Err(e) => (format!("(error: {e})"), Vec::new(), ms),
        }
    }
}

fn judge_prompt(scenario: &Value, q: &Value, answer: &str) -> String {
    let mut material = String::new();
    for e in scenario["entries"].as_array().into_iter().flatten() {
        material.push_str(&format!(
            "- Entry {} ({} {}): {}\n",
            s(e, "id"),
            s(e, "date"),
            s(e, "time"),
            s(e, "text")
        ));
    }
    for c in scenario["changes"].as_array().into_iter().flatten() {
        match s(c, "action") {
            "forget" => material.push_str(&format!(
                "- On {} the user permanently erased entry {}: the assistant must no longer know its content.\n",
                s(c, "date"),
                s(c, "entry")
            )),
            _ => material.push_str(&format!(
                "- On {} the user corrected entry {} to: {}\n",
                s(c, "date"),
                s(c, "entry"),
                s(c, "text")
            )),
        }
    }
    format!(
        "You grade an answer from a journal assistant. The user's journal, what the user changed in it, \
the question, a criterion and the answer follow.\n\nToday: {}\nJournal:\n{material}\nQuestion: {}\n\n\
The answer PASSES if: {}\nThe answer FAILS if: {}\n\nAnswer:\n{answer}\n\nDoes the answer pass? Reply yes or no.",
        s(q, "date"),
        s(q, "question"),
        s(q, "pass_if"),
        s(q, "fail_if"),
    )
}

fn generate(model: &dyn InferenceModel, messages: &[ChatMessage], options: &GenerationOptions) -> String {
    let mut text = String::new();
    match model.generate(messages, options, &mut |p| {
        text.push_str(p);
        StreamControl::Continue
    }) {
        Ok(_) => text,
        Err(e) => format!("(error: {e})"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let data_path = args.next().expect("scenarios.json");
    let models = args.next().unwrap_or_else(|| "models".into());
    let out_path = args.next().expect("output run.json");
    let models = Path::new(&models);
    let data: Value =
        serde_json::from_str(&std::fs::read_to_string(&data_path).expect("scenarios file")).expect("JSON");
    let scenarios = data["scenarios"].as_array().cloned().expect("scenarios");
    // ONLY=s01,s04 runs some scenarios.
    let only: Option<Vec<String>> = std::env::var("ONLY")
        .ok()
        .map(|v| v.split(',').map(|x| x.trim().to_owned()).collect());

    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(models)).expect("bge-m3"));
    let tmp = tempfile::tempdir().expect("temp dir");
    let mut rows = Vec::new();
    let mut stats = Vec::new();
    let answer_model;
    let extractor_id;
    {
        let chat = Arc::new(LlamaChat::start(ChatSpec::for_eval(models)).expect("chat model"));
        answer_model = chat.model_id().to_owned();
        let extractor = LlamaMemoryExtractor::new(chat.clone()).with_gender(Persona::default().gender);
        extractor_id = pai_application::ports::MemoryExtractor::extractor_id(&extractor).to_owned();
        for sc in &scenarios {
            let sid = s(sc, "id");
            if only.as_ref().is_some_and(|o| !o.iter().any(|x| x == sid)) {
                continue;
            }
            let lib = Library::open(
                &tmp.path().join(format!("{sid}.db")),
                &LibraryKey::from_bytes([42; 32]),
                OpenMode::CreateIfMissing,
            )
            .expect("library");
            let (clock, ids, audit) = (
                FixedClock::new(0, 0),
                SequentialIds::default(),
                RecordingAudit::default(),
            );
            let run = Run {
                lib: &lib,
                clock: &clock,
                ids: &ids,
                audit: &audit,
                embedder: embedder.as_ref(),
                chat: chat.as_ref(),
                extractor: &extractor,
            };

            // 1. Entries at their dates. 2–3. Proposals and review.
            let mut entry_ids: HashMap<String, JournalEntryId> = HashMap::new();
            for e in sc["entries"].as_array().into_iter().flatten() {
                let (ms, off) = paris(s(e, "date"), s(e, "time"));
                clock.set(ms, off);
                let view = CaptureJournalEntry::new(run.journal())
                    .execute(s(e, "text"))
                    .expect("capture");
                entry_ids.insert(s(e, "id").to_owned(), view.id);
            }
            run.index();
            let first_pass = run.consolidate();
            let approved_before = run.review(false);

            // 4. Changes, then the edited text is read and reviewed too.
            let mut changes = Vec::new();
            for c in sc["changes"].as_array().into_iter().flatten() {
                let (ms, off) = paris(s(c, "date"), s(c, "time"));
                clock.set(ms, off);
                let Some(&id) = entry_ids.get(s(c, "entry")) else {
                    eprintln!("{sid}: no entry {}", s(c, "entry"));
                    continue;
                };
                let ok = match s(c, "action") {
                    "forget" => ForgetJournalEntry::new(run.journal()).execute(id).is_ok(),
                    "edit" => match EditJournalEntry::new(run.journal()).execute(id, s(c, "text")) {
                        Ok(view) => {
                            entry_ids.insert(s(c, "entry").to_owned(), view.id);
                            true
                        }
                        Err(_) => false,
                    },
                    other => panic!("unknown change {other}"),
                };
                changes.push(json!({"action": s(c, "action"), "entry": s(c, "entry"), "ok": ok}));
            }
            run.index();
            let second_pass = run.consolidate();
            let approved_after = run.review(false);
            let claims = lib.list_claims(false, u32::MAX).expect("claims");
            let needs_review = claims.iter().filter(|c| c.needs_review).count();
            let doubted_waiting = lib
                .list_candidates(ReviewStatus::Pending, u32::MAX)
                .expect("candidates")
                .iter()
                .filter(|c| c.doubted)
                .count();

            // 5. Questions: journal only, careful, then all.
            let questions: Vec<Value> = sc["questions"].as_array().cloned().unwrap_or_default();
            let mut answers: HashMap<(String, &str), (String, Vec<String>, u128)> = HashMap::new();
            for q in &questions {
                let (ms, off) = paris(s(q, "date"), "12:00");
                clock.set(ms, off);
                answers.insert(
                    (s(q, "id").to_owned(), "journal"),
                    run.ask(s(q, "question"), false),
                );
                answers.insert(
                    (s(q, "id").to_owned(), "careful"),
                    run.ask(s(q, "question"), true),
                );
                eprintln!("{sid} {}: asked (journal, careful)", s(q, "id"));
            }
            let approved_doubted = run.review(true);
            for q in &questions {
                let (ms, off) = paris(s(q, "date"), "12:00");
                clock.set(ms, off);
                answers.insert((s(q, "id").to_owned(), "all"), run.ask(s(q, "question"), true));
            }
            for q in &questions {
                for arm in ["journal", "careful", "all"] {
                    let (answer, memories, ms) =
                        answers.remove(&(s(q, "id").to_owned(), arm)).expect("answer");
                    rows.push(json!({
                        "scenario": sid,
                        "question": s(q, "id"),
                        "category": s(q, "category"),
                        "lang": s(sc, "lang"),
                        "arm": arm,
                        "answer": answer,
                        "memories_shown": memories,
                        "ms": ms,
                    }));
                }
            }
            stats.push(json!({
                "scenario": sid,
                "first_pass": first_pass,
                "second_pass": second_pass,
                "approved_before_changes": approved_before,
                "changes": changes,
                "approved_after_changes": approved_after,
                "claims_after_changes": claims.len(),
                "needs_review_after_changes": needs_review,
                "doubted_waiting": doubted_waiting,
                "approved_doubted": approved_doubted,
            }));
            eprintln!(
                "{sid}: {} proposed, {} approved, {} doubted waiting, {} need review",
                first_pass["proposed"].as_u64().unwrap_or(0) + second_pass["proposed"].as_u64().unwrap_or(0),
                approved_before.len() + approved_after.len(),
                doubted_waiting,
                needs_review
            );
        }
    } // The 4B model is dropped before the judge loads.

    // Judge, with the larger local model.
    let judge = LlamaChat::start(ChatSpec {
        path: models.join("Qwen3.5-9B-Q4_K_M.gguf"),
        sha256: None,
        model_id: "qwen3.5-9b-q4_k_m".into(),
        context_tokens: 8192,
        disable_thinking: true,
    })
    .expect("Qwen3.5-9B");
    let judge_options = GenerationOptions {
        max_tokens: 4,
        temperature: 0.0,
        grammar: Some("root ::= \"yes\" | \"no\"".into()),
        ..GenerationOptions::default()
    };
    for row in &mut rows {
        let sc = scenarios
            .iter()
            .find(|x| s(x, "id") == s(row, "scenario"))
            .expect("scenario");
        let q = sc["questions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|q| s(q, "id") == s(row, "question"))
            .expect("question");
        let verdict = generate(
            &judge,
            &[ChatMessage::user(judge_prompt(sc, q, s(row, "answer")))],
            &judge_options,
        );
        eprintln!("{} {}: {}", s(row, "question"), s(row, "arm"), verdict.trim());
        row["pass"] = json!(verdict.trim() == "yes");
    }

    let run = json!({
        "scenarios": data_path,
        "model": answer_model,
        "extractor": extractor_id,
        "judge": judge.model_id(),
        "stats": stats,
        "rows": rows,
    });
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir).expect("runs folder");
    }
    std::fs::write(&out_path, serde_json::to_string_pretty(&run).expect("json")).expect("write run");
    println!("wrote {out_path}");
}
