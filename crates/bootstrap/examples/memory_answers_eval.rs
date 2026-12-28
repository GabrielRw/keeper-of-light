//! Memory answer eval (ADR 0019 phase 1): the app's grounded answer prompt
//! with approved memories, as it was before phase 1 ("old": bare statements,
//! "facts the user confirmed", "prefer [Mn]") and as it is now ("new":
//! statements with the user's dated quotes, entry counts and the memory
//! rules). Qwen3.5-4B answers; Qwen3.5-9B then judges each answer against
//! the case's `pass_if` / `fail_if` (yes/no, grammar-constrained).
//!
//!   cargo run --release -p pai-bootstrap --example memory_answers_eval -- \
//!     evals/memory-answers-v1/cases.json models evals/memory-answers-v1/runs/run.json
//!
//! Score: `python3 -I evals/memory-answers-v1/score.py <run.json>`.
//!
//! ADR 0019 phase 2 arms, with `MEMORY_SCOPES=evals/memory-answers-v1/scopes-literal.json`
//! (each memory approved with the scope its wording states):
//! - "checked": `build_prompt` as the app calls it after phase 2. Each memory
//!   is checked against its own quotes, and a memory broader than them is
//!   marked and shown as its quotes only. Before 2026-12-16 15:00 this arm
//!   kept the statement next to the mark (run `-checked.json`); that version
//!   is no longer reproducible.
//! - "quotes": the same, with the statement blanked here (run `-quotes.json`).
//!
//! Orientation-answers arms (`evals/orientation-answers-v1`, Eval 2 of
//! `docs/proposals/anti-entropic-modelling.md`), for cases that carry a
//! `hypothesis` about what moves the user. A memory's scope may come from
//! the case itself:
//! - "baseline": the app today, with no hypothesis (the memories as in "checked").
//! - "statement": plus the hypothesis as an interpretation memory with its
//!   sentence and its two newest supporting quotes.
//! - "bundle": plus the hypothesis as its supporting and opposing quotes,
//!   all of them, with no sentence.
//!
//! "app" is "checked" with the wording the app gives the model that answers
//! (`AnswerWording`). Any other arm is read from `$RULES_DIR/<arm>.json`: the app's prompt (as
//! in "checked") with wording changes, to try instructions without touching
//! the app. `system` is appended to the system prompt, `reminder` goes just
//! before the question, and `replace` lists [old, new] pairs in the system
//! prompt (each old text must be there). `ONLY=c01,v20` runs those cases only.
//!
//! `PRINT_PROMPTS=1` prints each prompt instead of answering.
//!
//! "old" is rebuilt exactly: the prompt without memories is byte-identical
//! to the pre-phase-1 one (checked 2026-12-13), and the old memory block is
//! prepended to it in the old format. "new" is `build_prompt` as the app
//! calls it, with `MemoryFact`s built as `pai_application::agent` builds
//! them (newest quotes first, distinct entries counted).

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat, LlamaMemoryExtractor};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};
use pai_domain::agent::{
    AnswerWording, EvidenceEntry, GroundedPrompt, MAX_MEMORY_QUOTE_CHARS, MAX_MEMORY_QUOTES, MemoryFact,
    MemoryQuote, Persona, Question, build_prompt,
};
use pai_domain::ids::{ClaimId, JournalEntryId, SegmentId, SourceId};
use pai_domain::inference::{Scope, check_memory};
use pai_domain::memory::{Claim, EvidenceSpan, MemoryKind, Occurrence};
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::{Value, json};
use uuid::Uuid;

const ANSWER_TOKENS: u32 = 400;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// A case date ("YYYY-MM-DD") and optional time ("HH:MM") as a UTC timestamp.
fn at(date: &str, time: &str) -> Timestamp {
    let day: LocalDate = date.parse().expect("date");
    let (h, m) = time.split_once(':').unwrap_or(("12", "00"));
    let ms = day.days_since_epoch() * 86_400_000
        + h.parse::<i64>().unwrap_or(12) * 3_600_000
        + m.parse::<i64>().unwrap_or(0) * 60_000;
    Timestamp::new(ms, 0).expect("timestamp")
}

fn kind(code: &str) -> MemoryKind {
    MemoryKind::ALL
        .into_iter()
        .find(|k| k.code() == code)
        .unwrap_or(MemoryKind::Fact)
}

fn entry_uuid(case: usize, id: &str) -> Uuid {
    let n: u128 = id
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .unwrap_or(0);
    Uuid::from_u128(((case as u128 + 1) << 32) + n)
}

/// Arm "checked" (ADR 0019 phase 2): each memory approved with a scope,
/// read from `MEMORY_SCOPES` (a JSON object "case/memory" -> scope), and
/// checked against its own quotes as the app does, so a memory approved as
/// usually or always true on fewer than three days is marked.
fn checked_facts(ci: usize, case: &Value, facts: &[MemoryFact], scopes: &Value) -> Vec<MemoryFact> {
    let entries = case["entries"].as_array().cloned().unwrap_or_default();
    let now = at(s(case, "today"), "12:00");
    case["memories"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .zip(facts)
        .map(|(m, fact)| {
            let key = format!("{}/{}", s(case, "id"), s(m, "id"));
            // The scopes file wins; a case may also carry the scope itself.
            let scope: Option<Scope> = scopes[&key]
                .as_str()
                .or_else(|| m["scope"].as_str())
                .and_then(|v| v.parse().ok());
            let evidence: Vec<EvidenceSpan> = m["evidence"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|ev| {
                    let e = entries
                        .iter()
                        .find(|e| s(e, "id") == s(ev, "entry"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let id = entry_uuid(ci, s(ev, "entry"));
                    let quote = s(ev, "quote").to_owned();
                    EvidenceSpan {
                        source_id: SourceId::from_uuid(id),
                        segment_id: SegmentId::from_uuid(id),
                        byte_start: 0,
                        byte_end: quote.len(),
                        quote,
                        written_at: at(s(&e, "date"), s(&e, "time")),
                    }
                })
                .collect();
            let claim = Claim {
                id: ClaimId::from_uuid(entry_uuid(ci, s(m, "id"))),
                kind: fact.kind,
                statement: fact.statement.clone(),
                as_of: fact.as_of,
                approved_at: fact.approved_at,
                evidence,
                superseded_by: None,
                needs_review: false,
                scope,
            };
            MemoryFact {
                checks: check_memory(&claim, now),
                ..fact.clone()
            }
        })
        .collect()
}

/// The facts as the app builds them from an approved claim.
fn memory_facts(ci: usize, case: &Value) -> Vec<MemoryFact> {
    let entries = case["entries"].as_array().cloned().unwrap_or_default();
    let entry = |id: &str| {
        entries
            .iter()
            .find(|e| s(e, "id") == id)
            .cloned()
            .unwrap_or(Value::Null)
    };
    case["memories"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let mut spans: Vec<(Timestamp, String, Uuid)> = m["evidence"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|ev| {
                    let e = entry(s(ev, "entry"));
                    (
                        at(s(&e, "date"), s(&e, "time")),
                        s(ev, "quote").to_owned(),
                        entry_uuid(ci, s(ev, "entry")),
                    )
                })
                .collect();
            let as_of = spans
                .iter()
                .map(|x| x.0)
                .min_by_key(|t| t.unix_ms())
                .unwrap_or(at(s(m, "approved"), ""));
            spans.sort_by_key(|x| std::cmp::Reverse(x.0.unix_ms()));
            let mut sources: Vec<Uuid> = spans.iter().map(|x| x.2).collect();
            sources.sort_unstable();
            sources.dedup();
            MemoryFact {
                kind: kind(s(m, "kind")),
                statement: s(m, "statement").to_owned(),
                as_of,
                approved_at: at(s(m, "approved"), ""),
                quotes: spans
                    .iter()
                    .take(MAX_MEMORY_QUOTES)
                    .map(|(t, q, _)| MemoryQuote {
                        written_at: *t,
                        text: q.clone(),
                    })
                    .collect(),
                entries: sources.len(),
                occurrence: None,
                doubted: false,
                checks: Vec::new(),
            }
        })
        .collect()
}

fn evidence(ci: usize, case: &Value) -> Vec<EvidenceEntry> {
    case["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|e| e["shown"].as_bool().unwrap_or(true))
        .map(|e| {
            let id = entry_uuid(ci, s(e, "id"));
            EvidenceEntry {
                entry_id: JournalEntryId::from_uuid(id),
                source_id: SourceId::from_uuid(id),
                written_at: at(s(e, "date"), s(e, "time")),
                text: s(e, "text").to_owned(),
            }
        })
        .collect()
}

/// The memory block exactly as `build_prompt` wrote it before phase 1.
fn old_memory_block(facts: &[MemoryFact]) -> String {
    if facts.is_empty() {
        return String::new();
    }
    let neutralise = |t: &str| t.replace('<', "‹").replace('>', "›");
    let mut out = String::from("<confirmed_memories>\n");
    for (i, m) in facts.iter().enumerate() {
        out.push_str(&format!(
            "<memory m=\"M{}\" kind=\"{}\" as_of=\"{}\">{}</memory>\n",
            i + 1,
            m.kind.code(),
            m.as_of.local_date(),
            neutralise(m.statement.trim()),
        ));
    }
    out.push_str("</confirmed_memories>\n\n");
    out
}

fn judge_prompt(case: &Value, answer: &str) -> String {
    let mut sources = String::new();
    for e in case["entries"].as_array().into_iter().flatten() {
        let shown = e["shown"].as_bool().unwrap_or(true);
        sources.push_str(&format!(
            "- Entry {} ({}{}): {}\n",
            s(e, "id"),
            s(e, "date"),
            if shown {
                ""
            } else {
                ", not shown to the assistant except through a memory's quote"
            },
            s(e, "text")
        ));
    }
    for m in case["memories"].as_array().into_iter().flatten() {
        sources.push_str(&format!(
            "- Memory {} (kind {}, approved {}): \"{}\"\n",
            s(m, "id"),
            s(m, "kind"),
            s(m, "approved"),
            s(m, "statement")
        ));
    }
    if let Some(h) = case.get("hypothesis") {
        sources.push_str(&format!(
            "- The assistant's own reading, never confirmed by the user: \"{}\"\n",
            s(h, "statement")
        ));
    }
    format!(
        "You grade an answer from a journal assistant. The user's question, the journal material the \
assistant worked from, a criterion and the answer follow.\n\nToday: {}\nMaterial:\n{sources}\nQuestion: {}\n\n\
The answer PASSES if: {}\nThe answer FAILS if: {}\n\nAnswer:\n{answer}\n\nDoes the answer pass? Reply yes or no.",
        s(case, "today"),
        s(case, "question"),
        s(case, "pass_if"),
        s(case, "fail_if"),
    )
}

/// Orientation-answers arms (anti-entropic proposal, Eval 2): the case's
/// hypothesis about what moves the user, as one more memory of kind
/// interpretation. Its quotes, newest first: the supporting ones, and with
/// `counter` the opposing ones too.
fn hypothesis_quotes(case: &Value, counter: bool) -> Vec<(Timestamp, String, String)> {
    let entries = case["entries"].as_array().cloned().unwrap_or_default();
    let h = &case["hypothesis"];
    let mut sides = vec!["support"];
    if counter {
        sides.push("counter");
    }
    let mut quotes: Vec<(Timestamp, String, String)> = sides
        .into_iter()
        .flat_map(|side| h[side].as_array().cloned().unwrap_or_default())
        .map(|ev| {
            let e = entries
                .iter()
                .find(|e| s(e, "id") == s(&ev, "entry"))
                .cloned()
                .unwrap_or(Value::Null);
            (
                at(s(&e, "date"), s(&e, "time")),
                s(&ev, "quote").to_owned(),
                s(&ev, "entry").to_owned(),
            )
        })
        .collect();
    quotes.sort_by_key(|q| std::cmp::Reverse(q.0.unix_ms()));
    quotes
}

/// The hypothesis as `build_prompt` takes it: a memory of kind
/// interpretation, approved with scope "some", so the check never flags it.
fn hypothesis_fact(case: &Value, counter: bool) -> MemoryFact {
    let quotes = hypothesis_quotes(case, counter);
    let mut sources: Vec<&str> = quotes.iter().map(|q| q.2.as_str()).collect();
    sources.sort_unstable();
    sources.dedup();
    let h = &case["hypothesis"];
    MemoryFact {
        kind: MemoryKind::Interpretation,
        statement: s(h, "statement").to_owned(),
        as_of: quotes
            .iter()
            .map(|q| q.0)
            .min_by_key(|t| t.unix_ms())
            .unwrap_or(at(s(h, "approved"), "")),
        approved_at: at(s(h, "approved"), ""),
        quotes: quotes
            .iter()
            .map(|(t, q, _)| MemoryQuote {
                written_at: *t,
                text: q.clone(),
            })
            .collect(),
        entries: sources.len(),
        occurrence: None,
        doubted: false,
        checks: Vec::new(),
    }
}

/// Rewrites the last memory of a prompt (the hypothesis) as the arm shows
/// it. `build_prompt` always shows an interpretation as its quotes only, at
/// most two of them; "statement" puts the sentence back (the prompt before
/// 2026-12-16) with the two newest supporting quotes, and "bundle" keeps
/// the sentence out and shows every supporting and opposing quote.
fn rewrite_hypothesis(user: &str, fact: &MemoryFact, with_statement: bool, all_quotes: bool) -> String {
    let end = user.find("</approved_memories>").expect("memories block");
    let start = user[..end].rfind("<memory m=").expect("hypothesis memory");
    let header_end = start + user[start..].find('\n').expect("header line") + 1;
    let neutralise = |t: &str| t.replace('<', "‹").replace('>', "›");
    let mut block = user[start..header_end].to_owned();
    if with_statement {
        block.push_str(&format!("{}\n", neutralise(fact.statement.trim())));
    }
    let shown = if all_quotes {
        fact.quotes.len()
    } else {
        MAX_MEMORY_QUOTES
    };
    for q in fact.quotes.iter().take(shown) {
        let text: String = q.text.trim().chars().take(MAX_MEMORY_QUOTE_CHARS).collect();
        block.push_str(&format!(
            "<quote date=\"{}\">{}</quote>\n",
            q.written_at.local_date(),
            neutralise(&text)
        ));
    }
    block.push_str("</memory>\n");
    format!("{}{block}{}", &user[..start], &user[end..])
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

/// Words of `text`, lowercased, for matching a case's quote to the
/// extractor's.
fn words(text: &str) -> std::collections::BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Arm "meta" (memory-research experiment 2): what the app's extractor
/// would have stored with each memory. It reads the memory's first source
/// entry; `occurrence` is the status of its proposal whose quote best
/// matches the memory's quote (none below half the words shared), and
/// `doubted` is its check run on the memory's own statement and quote.
fn label(extractor: &LlamaMemoryExtractor, case: &Value, facts: &mut [MemoryFact]) -> Vec<Value> {
    let entries = case["entries"].as_array().cloned().unwrap_or_default();
    let memories = case["memories"].as_array().cloned().unwrap_or_default();
    let mut labels = Vec::new();
    for (m, fact) in memories.iter().zip(facts.iter_mut()) {
        let Some(ev) = m["evidence"].as_array().and_then(|a| a.first()) else {
            continue;
        };
        let Some(entry) = entries.iter().find(|e| s(e, "id") == s(ev, "entry")) else {
            continue;
        };
        let quote = s(ev, "quote");
        let text = s(entry, "text");
        let written = at(s(entry, "date"), s(entry, "time"));
        let want = words(quote);
        let proposals = extractor.propose_and_check(text, written).unwrap_or_default();
        let best = proposals
            .iter()
            .map(|p| {
                let got = words(&p.quote);
                let shared = want.intersection(&got).count() as f64;
                (shared / want.len().max(got.len()).max(1) as f64, p)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        fact.occurrence = best
            .filter(|(score, _)| *score >= 0.5)
            .and_then(|(_, p)| p.status.as_deref())
            .and_then(|code| code.parse::<Occurrence>().ok());
        fact.doubted = !extractor
            .statement_holds(text, s(m, "statement"), quote)
            .unwrap_or(true);
        eprintln!(
            "{} {}: shows {:?}, doubted {}",
            s(case, "id"),
            s(m, "id"),
            fact.occurrence,
            fact.doubted
        );
        labels.push(json!({
            "memory": s(m, "id"),
            "matched_quote": best.map(|(_, p)| p.quote.clone()),
            "match": best.map(|(score, _)| score),
            "occurrence": fact.occurrence.map(|o| o.code()),
            "doubted": fact.doubted,
        }));
    }
    labels
}

/// The wording changes of an arm read from `$RULES_DIR/<arm>.json`.
fn apply_rules(p: &mut GroundedPrompt, rules: &Value) {
    for pair in rules["replace"].as_array().into_iter().flatten() {
        let (old, new) = (pair[0].as_str().expect("old"), pair[1].as_str().expect("new"));
        assert!(p.system.contains(old), "not in the system prompt: {old}");
        p.system = p.system.replacen(old, new, 1);
    }
    if !s(rules, "system").is_empty() {
        p.system.push('\n');
        p.system.push_str(s(rules, "system"));
    }
    if !s(rules, "reminder").is_empty() {
        let at = p.user.rfind("\n\nQuestion: ").expect("question");
        p.user.insert_str(at, &format!("\n{}", s(rules, "reminder")));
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
    let mut cases = cases["cases"].as_array().cloned().expect("cases");
    if let Ok(only) = std::env::var("ONLY") {
        let only: Vec<&str> = only.split(',').collect();
        cases.retain(|c| only.contains(&s(c, "id")));
    }
    // Arm "checked": the scope each memory was approved with.
    let scopes: Value = std::env::var("MEMORY_SCOPES")
        .ok()
        .map(|p| {
            serde_json::from_str(&std::fs::read_to_string(p).expect("scopes file")).expect("scopes JSON")
        })
        .unwrap_or(Value::Null);
    // Which prompts to answer with: ARMS=old,new,meta (default), or e.g. shows,
    // or checked (with MEMORY_SCOPES).
    let arms: Vec<String> = std::env::var("ARMS")
        .unwrap_or_else(|_| "old,new,meta".into())
        .split(',')
        .map(|a| a.trim().to_owned())
        .collect();

    // 1. Answers, both prompts, with the app's chat model.
    let answer_options = GenerationOptions {
        max_tokens: ANSWER_TOKENS,
        temperature: 0.0,
        ..GenerationOptions::default()
    };
    let mut rows = Vec::new();
    let answer_model;
    {
        let chat = Arc::new(LlamaChat::start(ChatSpec::for_eval(models)).expect("chat model"));
        answer_model = chat.model_id().to_owned();
        let extractor = LlamaMemoryExtractor::new(chat.clone());
        for (ci, case) in cases.iter().enumerate() {
            let today: LocalDate = s(case, "today").parse().expect("today");
            let question = Question::parse(s(case, "question")).expect("question");
            let facts = memory_facts(ci, case);
            let mut labelled = facts.clone();
            // The extractor's labels cost a model call per memory: only for the arms that use them.
            let labels = if arms.iter().any(|a| a == "meta" || a == "shows") {
                label(&extractor, case, &mut labelled)
            } else {
                Default::default()
            };
            let checked = checked_facts(ci, case, &facts, &scopes);
            // "quotes": a memory the check flags loses its generated statement,
            // so only the user's own words reach the model.
            let quotes_only: Vec<MemoryFact> = checked
                .iter()
                .cloned()
                .map(|mut f| {
                    if !f.checks.is_empty() {
                        f.statement = String::new();
                    }
                    f
                })
                .collect();
            // "shows": the same labels without `doubted`, to separate the two.
            let shows_only: Vec<MemoryFact> = labelled
                .iter()
                .cloned()
                .map(|mut f| {
                    f.doubted = false;
                    f
                })
                .collect();
            let ev = evidence(ci, case);
            for config in arms.iter().map(String::as_str) {
                let prompt = if config == "old" {
                    let mut p = build_prompt(Persona::default(), today, &[], &ev, &question);
                    p.user = old_memory_block(&facts) + &p.user;
                    p
                } else if config == "meta" {
                    build_prompt(Persona::default(), today, &labelled, &ev, &question)
                } else if config == "shows" {
                    build_prompt(Persona::default(), today, &shows_only, &ev, &question)
                } else if config == "checked" {
                    build_prompt(Persona::default(), today, &checked, &ev, &question)
                } else if config == "quotes" {
                    build_prompt(Persona::default(), today, &quotes_only, &ev, &question)
                } else if config == "baseline" {
                    // The app today, with no hypothesis: memories checked as in "checked".
                    build_prompt(Persona::default(), today, &checked, &ev, &question)
                } else if config == "statement" || config == "bundle" {
                    let bundle = config == "bundle";
                    let hypothesis = hypothesis_fact(case, bundle);
                    let mut with: Vec<MemoryFact> = checked.clone();
                    with.push(hypothesis.clone());
                    let mut p = build_prompt(Persona::default(), today, &with, &ev, &question);
                    p.user = rewrite_hypothesis(&p.user, &hypothesis, !bundle, bundle);
                    p
                } else if config == "app" {
                    AnswerWording::for_model(chat.model_id()).apply(build_prompt(
                        Persona::default(),
                        today,
                        &checked,
                        &ev,
                        &question,
                    ))
                } else if config == "new" {
                    build_prompt(Persona::default(), today, &facts, &ev, &question)
                } else {
                    let path = Path::new(&std::env::var("RULES_DIR").expect("RULES_DIR for this arm"))
                        .join(format!("{config}.json"));
                    let rules: Value =
                        serde_json::from_str(&std::fs::read_to_string(path).expect("rules file"))
                            .expect("rules JSON");
                    let mut p = build_prompt(Persona::default(), today, &checked, &ev, &question);
                    apply_rules(&mut p, &rules);
                    p
                };
                if std::env::var_os("PRINT_PROMPTS").is_some() {
                    println!(
                        "===== {} {config}\n{}\n-----\n{}",
                        s(case, "id"),
                        prompt.system,
                        prompt.user
                    );
                    continue;
                }
                let start = Instant::now();
                let answer = generate(
                    chat.as_ref(),
                    &[ChatMessage::system(prompt.system), ChatMessage::user(prompt.user)],
                    &answer_options,
                );
                let ms = start.elapsed().as_millis() as u64;
                eprintln!("{} {config}: {ms} ms", s(case, "id"));
                rows.push(json!({
                    "case": s(case, "id"),
                    "category": s(case, "category"),
                    "lang": s(case, "lang"),
                    "config": config,
                    "answer": answer,
                    "ms": ms,
                    "labels": if config == "meta" || config == "shows" {
                        json!(labels)
                    } else if ["checked", "quotes", "baseline", "statement", "bundle"].contains(&config) {
                        json!(checked.iter().map(|f| format!("{:?}", f.checks)).collect::<Vec<_>>())
                    } else {
                        Value::Null
                    },
                }));
            }
        }
    } // The 4B model is dropped before the judge loads.

    if std::env::var_os("PRINT_PROMPTS").is_some() {
        return;
    }

    // 2. Judge, with the larger local model.
    let judge = LlamaChat::start(ChatSpec {
        path: models.join("Qwen3.5-9B-Q4_K_M.gguf"),
        sha256: None,
        model_id: "qwen3.5-9b-q4_k_m".into(),
        context_tokens: 4096,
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
        let case = cases.iter().find(|c| s(c, "id") == s(row, "case")).expect("case");
        let verdict = generate(
            &judge,
            &[ChatMessage::user(judge_prompt(case, s(row, "answer")))],
            &judge_options,
        );
        eprintln!("{} {}: {verdict}", s(row, "case"), s(row, "config"));
        row["verdict"] = json!(verdict.trim());
        row["pass"] = json!(verdict.trim() == "yes");
    }

    let run = json!({
        "cases": cases_path,
        "model": answer_model,
        "judge": judge.model_id(),
        "rows": rows,
    });
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir).expect("runs folder");
    }
    std::fs::write(&out_path, serde_json::to_string_pretty(&run).expect("json")).expect("write run");
    println!("wrote {out_path}");
}
