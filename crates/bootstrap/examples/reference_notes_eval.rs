//! Reference notes eval (`evals/reference-notes-v1`, ADR 0022): the same
//! questions with and without the notes, through the app's own search, prompt
//! and storage, with the real local models. Qwen3.5-9B judges.
//!
//!   cargo run --release -p pai-bootstrap --example reference_notes_eval -- \
//!     evals/reference-notes-v1/cases.json models evals/reference-notes-v1/runs/run.json
//!
//! A question for which no note is close enough gets the same prompt in both
//! arms, so its answer is reused.

use std::path::Path;

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::agent::{AgentAnswer, AgentDeps, QueryPersonalAgent};
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::notes::{IndexPendingNotes, SaveNotes};
use pai_application::ports::{
    ChatMessage, GenerationOptions, InferenceModel, LibraryKey, NoteRepository, StreamControl,
};
use pai_application::search::IndexPendingChunks;
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::agent::Persona;
use pai_domain::note::NoteInput;
use pai_domain::privacy::Authorship;
use pai_domain::time::LocalDate;
use serde_json::{Value, json};

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// Noon UTC of a day, in Unix ms.
fn noon(date: &str) -> i64 {
    let epoch: LocalDate = "1970-01-01".parse().expect("epoch");
    let day: LocalDate = date.parse().expect("date");
    epoch.days_until(day) * 86_400_000 + 43_200_000
}

fn judge(model: &dyn InferenceModel, q: &Value, answer: &str) -> bool {
    let prompt = format!(
        "You grade an answer from a personal assistant.\n\nQuestion: {}\n\nThe answer PASSES if: {}\n\
         The answer FAILS if: {}\n\nAnswer:\n{answer}\n\nDoes the answer pass? Reply yes or no.",
        s(q, "question"),
        s(q, "pass_if"),
        s(q, "fail_if")
    );
    let mut out = String::new();
    let options = GenerationOptions {
        max_tokens: 3,
        temperature: 0.0,
        seed: 1,
        grammar: Some("root ::= \"yes\" | \"no\"".into()),
    };
    model
        .generate(&[ChatMessage::user(prompt)], &options, &mut |p| {
            out.push_str(p);
            StreamControl::Continue
        })
        .expect("judge");
    out.trim() == "yes"
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data: Value = serde_json::from_str(&std::fs::read_to_string(&args[0]).expect("cases")).expect("JSON");
    let models = Path::new(&args[1]);
    let tmp = tempfile::tempdir().expect("temp dir");
    let lib = Library::open(
        &tmp.path().join("eval.db"),
        &LibraryKey::from_bytes([42; 32]),
        OpenMode::CreateIfMissing,
    )
    .expect("library");
    let (clock, ids, audit) = (
        FixedClock::new(0, 60),
        SequentialIds::default(),
        RecordingAudit::default(),
    );
    let embedder = LlamaEmbedder::start(EmbedderSpec::bge_m3(models)).expect("bge-m3");
    for e in data["journal"].as_array().expect("journal") {
        clock.set(noon(s(e, "date")), 60);
        let deps = JournalDeps {
            repo: &lib,
            clock: &clock,
            ids: &ids,
            audit: &audit,
        };
        CaptureJournalEntry::new(deps)
            .execute(s(e, "text"))
            .expect("entry");
    }
    let notes: Vec<NoteInput> = data["notes"]
        .as_array()
        .expect("notes")
        .iter()
        .map(|n| NoteInput {
            path: s(n, "path").into(),
            title: s(n, "title").into(),
            text: s(n, "text").into(),
            author: match n["author"].as_str() {
                Some("user") => Authorship::User,
                Some(_) => Authorship::ThirdParty,
                None => Authorship::Unknown,
            },
            modified_ms: Some(noon(s(n, "edited"))),
        })
        .collect();
    SaveNotes {
        notes: &lib,
        ids: &ids,
    }
    .execute("eval", &notes, &[])
    .expect("notes");
    let index = IndexPendingChunks {
        vectors: &lib,
        embedder: &embedder,
    };
    while index.execute(64).expect("index").remaining > 0 {}
    let index = IndexPendingNotes {
        notes: &lib,
        embedder: &embedder,
    };
    while index.execute(64).expect("index notes").remaining > 0 {}
    clock.set(noon(s(&data, "today")), 60);

    let questions = data["questions"].as_array().expect("questions");
    let mut rows = Vec::new();
    {
        let chat = LlamaChat::start(ChatSpec::for_eval(models)).expect("chat model");
        let ask = |question: &str, with: bool| -> AgentAnswer {
            QueryPersonalAgent {
                deps: AgentDeps {
                    journal: &lib,
                    keywords: &lib,
                    vectors: &lib,
                    embedder: Some(&embedder),
                    chat: &chat,
                    conversations: &lib,
                    memories: None,
                    dates: Some(&lib),
                    notes: with.then_some(&lib as &dyn NoteRepository),
                    clock: &clock,
                    ids: &ids,
                    audit: &audit,
                },
                persona: Persona::default(),
                options: GenerationOptions {
                    temperature: 0.0,
                    ..GenerationOptions::default()
                },
                voice: None,
            }
            .execute(None, question, &mut |_| StreamControl::Continue)
            .expect("answer")
        };
        for q in questions {
            let with = ask(s(q, "question"), true);
            let without = if with.notes.is_empty() {
                with.clone()
            } else {
                ask(s(q, "question"), false)
            };
            assert_eq!(
                with.evidence, without.evidence,
                "notes must not change the entries"
            );
            let given: Vec<&str> = with.notes.iter().map(|n| n.note.title.as_str()).collect();
            let listed: Vec<&str> = with.listed_notes.iter().map(|n| n.title.as_str()).collect();
            eprintln!("{} given: {given:?} listed: {listed:?}", s(q, "id"));
            rows.push(json!({
                "id": s(q, "id"), "category": s(q, "category"), "question": s(q, "question"),
                "notes_given": given, "notes_listed": listed, "notes_cited": with.cited_notes,
                "with": with.text, "without": without.text,
                "ms_with": with.stats.total_ms, "ms_without": without.stats.total_ms,
            }));
        }
    }
    let judge_model = LlamaChat::start(ChatSpec::qwen3_5_9b(models)).expect("judge");
    for (row, q) in rows.iter_mut().zip(questions) {
        for arm in ["with", "without"] {
            let answer = s(row, arm).to_owned();
            row[format!("judge_{arm}")] = json!(judge(&judge_model, q, &answer));
        }
    }
    for cat in ["journal", "notes", "trap"] {
        let count = |arm: &str| {
            rows.iter()
                .filter(|r| r["category"] == cat && r[format!("judge_{arm}")] == true)
                .count()
        };
        let of = rows.iter().filter(|r| r["category"] == cat).count();
        println!(
            "{cat}: without {} with {} of {of}",
            count("without"),
            count("with")
        );
    }
    std::fs::write(&args[2], serde_json::to_string_pretty(&rows).expect("JSON")).expect("write run");
}
