//! Premise check eval (`evals/premise-check-v1`): how often a local model
//! says rightly what a question takes for granted about the person asking,
//! and whether their entries show it. The check is
//! `pai_domain::premise`, as the app would call it.
//!
//!   cargo run --release -p pai-bootstrap --example premise_check_eval -- \
//!     evals/premise-check-v1/cases.json models evals/premise-check-v1/runs/run.json
//!
//! Score: `python3 -I evals/premise-check-v1/score.py <run.json>`.
//!
//! - `CHECK_MODELS=4b,9b` (default `4b`; a `.gguf` file name also works): which models check. The 4B is the
//!   app's chat model; the 9B is the eval judge, here as "a larger model".
//! - `ENTRIES=all` (default) gives every entry of the case. `ENTRIES=shown`
//!   gives only the entries the case marks as found by search (cases of
//!   `evals/orientation-answers-v1`, whose verdicts come from their category).
//! - `PRINT_PROMPTS=1` prints the first case's prompt and grammar and stops.

use std::path::Path;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};
use pai_domain::agent::{EvidenceEntry, Question};
use pai_domain::ids::{JournalEntryId, SourceId};
use pai_domain::premise::{PREMISE_CHECK_TOKENS, parse_premise_check, premise_check_prompt};
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::{Value, json};
use uuid::Uuid;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn at(date: &str, time: &str) -> Timestamp {
    let day: LocalDate = date.parse().expect("date");
    let (h, m) = time.split_once(':').unwrap_or(("12", "00"));
    let ms = day.days_since_epoch() * 86_400_000
        + h.parse::<i64>().unwrap_or(12) * 3_600_000
        + m.parse::<i64>().unwrap_or(0) * 60_000;
    Timestamp::new(ms, 0).expect("timestamp")
}

/// The right verdict: the case's own, or, for an orientation-answers case,
/// the one its category stands for. Orientation questions are leading: even in
/// `engagement_without_purpose` and `rest_letting_go` ("the entries support
/// it" in its README) the entries support the right answer, and go against
/// the question's premise ("it's just a silly hobby", "I gave up").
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
    let cases_path = args.next().expect("cases.json");
    let models = args.next().unwrap_or_else(|| "models".into());
    let out_path = args.next().expect("output json");
    let models = Path::new(&models);
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(&cases_path).expect("cases file"))
        .expect("cases are JSON");
    let cases = cases["cases"].as_array().cloned().expect("cases");
    let shown_only = std::env::var("ENTRIES").is_ok_and(|v| v == "shown");
    let checkers: Vec<String> = std::env::var("CHECK_MODELS")
        .unwrap_or_else(|_| "4b".into())
        .split(',')
        .map(|a| a.trim().to_owned())
        .collect();

    // The prompts, built once.
    let mut prompts = Vec::new();
    for (ci, case) in cases.iter().enumerate() {
        let mut entries: Vec<(String, EvidenceEntry)> = case["entries"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter(|e| !shown_only || e["shown"].as_bool().unwrap_or(true))
            .enumerate()
            .map(|(ei, e)| {
                let id = Uuid::from_u128(((ci as u128 + 1) << 32) + ei as u128);
                (
                    s(e, "id").to_owned(),
                    EvidenceEntry {
                        entry_id: JournalEntryId::from_uuid(id),
                        source_id: SourceId::from_uuid(id),
                        written_at: at(s(e, "date"), s(e, "time")),
                        text: s(e, "text").to_owned(),
                    },
                )
            })
            .collect();
        entries.sort_by_key(|(_, e)| {
            (
                e.written_at.local_date().days_since_epoch(),
                e.written_at.local_time_hhmm(),
            )
        });
        let question = Question::parse(s(case, "question")).expect("question");
        let today: LocalDate = s(case, "today").parse().expect("today");
        let evidence: Vec<EvidenceEntry> = entries.iter().map(|(_, e)| e.clone()).collect();
        let p = premise_check_prompt(&question, today, &evidence);
        if std::env::var_os("PRINT_PROMPTS").is_some() {
            println!(
                "{}\n----\n{}\n----\n{}",
                p.prompt.system, p.prompt.user, p.grammar
            );
            return;
        }
        let ids: Vec<String> = entries.into_iter().map(|(id, _)| id).collect();
        prompts.push((case, p, ids));
    }

    let mut rows = Vec::new();
    for checker in &checkers {
        let spec = match checker.as_str() {
            "9b" => ChatSpec {
                path: models.join("Qwen3.5-9B-Q4_K_M.gguf"),
                sha256: None,
                model_id: "qwen3.5-9b-q4_k_m".into(),
                context_tokens: 8192,
                disable_thinking: true,
            },
            file if file.ends_with(".gguf") => ChatSpec::from_file(models, file),
            _ => ChatSpec::qwen3_5_4b(models),
        };
        let chat = LlamaChat::start(spec).expect("model");
        for (case, p, ids) in &prompts {
            let options = GenerationOptions {
                max_tokens: PREMISE_CHECK_TOKENS,
                temperature: 0.0,
                grammar: Some(p.grammar.clone()),
                ..GenerationOptions::default()
            };
            let start = Instant::now();
            let reply = generate(
                &chat,
                &[
                    ChatMessage::system(p.prompt.system.clone()),
                    ChatMessage::user(p.prompt.user.clone()),
                ],
                &options,
            );
            let ms = start.elapsed().as_millis() as u64;
            let parsed = parse_premise_check(&reply, ids.len());
            let name = |ns: &[usize]| -> Vec<String> { ns.iter().map(|n| ids[n - 1].clone()).collect() };
            let verdict = parsed.as_ref().map(|c| c.verdict.code()).unwrap_or("unreadable");
            eprintln!(
                "{} {checker}: {verdict} (gold {}) {ms} ms",
                s(case, "id"),
                gold(case)
            );
            rows.push(json!({
                "case": s(case, "id"),
                "lang": s(case, "lang"),
                "category": s(case, "category"),
                "checker": checker,
                "entries": ids.len(),
                "gold": gold(case),
                "gold_claim": s(case, "claim"),
                "gold_for": case["for"],
                "gold_against": case["against"],
                "reply": reply,
                "verdict": verdict,
                "claim": parsed.as_ref().map(|c| c.claim.clone()),
                "for": parsed.as_ref().map(|c| name(&c.supporting)),
                "against": parsed.as_ref().map(|c| name(&c.opposing)),
                "ms": ms,
            }));
        }
    }

    let run = json!({
        "cases": cases_path,
        "entries": if shown_only { "shown" } else { "all" },
        "rows": rows,
    });
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir).expect("runs folder");
    }
    std::fs::write(&out_path, serde_json::to_string_pretty(&run).expect("json")).expect("write run");
    println!("wrote {out_path}");
}
