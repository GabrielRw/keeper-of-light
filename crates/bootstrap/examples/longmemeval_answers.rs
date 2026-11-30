//! LongMemEval (S), answer accuracy with the local models: our search finds
//! evidence, the app's grounded prompt goes to Qwen3.5-4B (the app's chat
//! model, 8k context), and Qwen3.5-9B judges the answer against the dataset's
//! answer with the paper's per-type criteria (yes/no, grammar-constrained).
//!
//!   cargo run --release -p pai-bootstrap --example longmemeval_answers -- \
//!     evals/longmemeval/data/longmemeval_s_cleaned.json models \
//!     evals/longmemeval/runs/lme-answers.json
//!
//! Differences from the paper, on purpose:
//! - The judge is a local 9B model, not GPT-4o, so scores are indicative. The
//!   answers are kept in the output so a stronger judge can re-grade them.
//! - Journal entries here are whole chat sessions (thousands of tokens), so
//!   six whole entries do not fit the 4B model's context. The prompt gets the
//!   top sessions from the app's search (default tuning) and, from each, its
//!   passages most similar to the question, round-robin, up to a fixed budget.
//!
//! Questions run in a stable pseudo-random order, so a partial run is a fair
//! sample; rerunning with the same output file resumes. `--limit n` stops
//! after n questions in all.
//!
//! `--oracle` indexes only the question's answer sessions and gives all of
//! them to the model (same passage packing and budget), as the paper's oracle
//! setting does. Comparing it with the normal run separates what search loses
//! from what the model and the packing lose.
//!
//! `--ids file` runs only the question ids listed in the file (one per line),
//! for paired before/after comparisons on a fixed subset. `--type t` runs
//! only questions of that type (e.g. `temporal-reasoning`).
//!
//! Dates (ADR 0010): sessions are indexed for the dates they mention, and the
//! sessions written on or mentioning the days a question names are added to
//! the search's top sessions, as the app does. `--no-dates` turns that
//! retrieval off (the prompt still shows resolved dates), for an A/B.
//!
//! `--no-judge` answers without loading the 9B judge (less memory);
//! `--judge-only` then loads only the judge and grades the answers in the
//! output file that have no verdict yet.
//!
//! `--top n` and `--budget chars` change how many sessions and characters
//! the model gets. Each result records `answer_turns` and
//! `answer_turns_in_context`: the answer turns (`has_answer` in
//! `longmemeval_oracle.json`, next to the dataset) and how many of them the
//! packed evidence holds (half of the turn, or 400 bytes of a long one).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::dates::{IndexDateMentions, MAX_DATED_EVIDENCE, dated_entries, question_dates};
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{
    ChatMessage, Clock, EmbeddingModel, GenerationOptions, InferenceModel, JournalRepository, KeywordSearch,
    LibraryKey, StreamControl, VectorIndex,
};
use pai_application::search::{IndexPendingChunks, SearchPersonalLibrary};
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::agent::{EvidenceEntry, Persona, Question, build_prompt};
use pai_domain::evidence::{PackTuning, Passage, rank_passages, render_passages};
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
    answer: serde_json::Value,
    answer_session_ids: Vec<String>,
    haystack_dates: Vec<String>,
    haystack_session_ids: Vec<String>,
    haystack_sessions: Vec<Vec<Turn>>,
}

/// Sessions given to the model (`--top`).
const TOP_SESSIONS: u32 = 5;
/// Evidence budget in characters (about 5k tokens of chat text), so the
/// prompt and a 400-token answer fit the 8k context.
const EVIDENCE_CHARS: usize = 20_000;
const ANSWER_TOKENS: u32 = 400;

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

fn order_key(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The paper's grading criteria, per question type (paraphrased).
fn judge_prompt(q: &Item, answer: &str, response: &str) -> String {
    let abstention = q.question_id.ends_with("_abs");
    let (intro, label) = if abstention {
        (
            "I will give you an unanswerable question, an explanation, and a response from a model. \
Answer yes if the model correctly identifies the question as unanswerable. The model could say that \
the information is incomplete, or that some other information is given but the asked information is not.",
            "Explanation",
        )
    } else if q.question_type == "single-session-preference" {
        (
            "I will give you a question, a rubric for the desired personalized response, and a response \
from a model. Answer yes if the response satisfies the desired response. Otherwise, answer no. The model \
does not need to reflect all the points in the rubric. The response is correct as long as it recalls and \
utilizes the user's personal information correctly.",
            "Rubric",
        )
    } else {
        let extra = match q.question_type.as_str() {
            "temporal-reasoning" => {
                " In addition, do not penalize off-by-one errors for the number of days. If the question \
asks for the number of days/weeks/months, etc., and the model makes off-by-one errors (e.g., predicting 19 \
days when the answer is 18), the model's response is still correct."
            }
            "knowledge-update" => {
                " If the response contains some previous information along with an updated answer, the \
response should be considered as correct as long as the updated answer is the required answer."
            }
            _ => "",
        };
        return format!(
            "I will give you a question, a correct answer, and a response from a model. Please answer yes \
if the response contains the correct answer. Otherwise, answer no. If the response is equivalent to the \
correct answer or contains all the intermediate steps to get the correct answer, you should also answer \
yes. If the response only contains a subset of the information required by the answer, answer no.{extra}\n\n\
Question: {}\n\nCorrect Answer: {answer}\n\nModel Response: {response}\n\n\
Is the model response correct? Answer yes or no only.",
            q.question
        );
    };
    format!(
        "{intro}\n\nQuestion: {}\n\n{label}: {answer}\n\nModel Response: {response}\n\n\
Is the model response correct? Answer yes or no only.",
        q.question
    )
}

fn generate(
    model: &dyn InferenceModel,
    messages: &[ChatMessage],
    options: &GenerationOptions,
) -> Result<String, String> {
    let mut text = String::new();
    model
        .generate(messages, options, &mut |piece| {
            text.push_str(piece);
            StreamControl::Continue
        })
        .map_err(|e| e.to_string())?;
    Ok(text)
}

fn main() {
    let mut a = std::env::args().skip(1);
    let data = a.next().expect("dataset json");
    let models = a.next().unwrap_or_else(|| "models".into());
    let out = a.next().expect("output json");
    let mut limit = usize::MAX;
    let mut oracle = false;
    let mut only: Option<HashSet<String>> = None;
    let mut only_type: Option<String> = None;
    let mut use_dates = true;
    let mut top_sessions = TOP_SESSIONS;
    let mut budget = EVIDENCE_CHARS;
    let mut hybrid = false;
    let mut use_judge = true;
    let mut judge_only = false;
    while let Some(flag) = a.next() {
        match flag.as_str() {
            "--limit" => limit = a.next().unwrap().parse().unwrap(),
            "--oracle" => oracle = true,
            "--no-dates" => use_dates = false,
            "--top" => top_sessions = a.next().unwrap().parse().unwrap(),
            "--budget" => budget = a.next().unwrap().parse().unwrap(),
            "--no-judge" => use_judge = false,
            "--judge-only" => judge_only = true,
            "--packing" => {
                hybrid = match a.next().unwrap().as_str() {
                    "hybrid" => true,
                    "session" => false,
                    other => panic!("unknown packing {other}"),
                }
            }
            "--type" => only_type = Some(a.next().unwrap()),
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
    let models = Path::new(&models);
    let mut items: Vec<Item> = serde_json::from_slice(&std::fs::read(&data).unwrap()).unwrap();
    items.sort_by_key(|q| order_key(&q.question_id));
    if let Some(only) = &only {
        items.retain(|q| only.contains(&q.question_id));
    }
    if let Some(t) = &only_type {
        items.retain(|q| &q.question_type == t);
    }
    // question id → session id → the oracle's turns, for `has_answer`.
    let oracle_path = Path::new(&data).with_file_name("longmemeval_oracle.json");
    let answer_turns_of: HashMap<String, HashMap<String, Vec<String>>> = std::fs::read(&oracle_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<Item>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|q| {
            let by_session = q
                .haystack_session_ids
                .into_iter()
                .zip(q.haystack_sessions)
                .map(|(id, turns)| {
                    let texts = turns
                        .into_iter()
                        .filter(|t| t.has_answer)
                        .map(|t| t.content.trim().to_owned())
                        .collect();
                    (id, texts)
                })
                .collect();
            (q.question_id, by_session)
        })
        .collect();

    let start_judge = || -> Arc<dyn InferenceModel> {
        Arc::new(
            LlamaChat::start(ChatSpec {
                path: models.join("Qwen3.5-9B-Q4_K_M.gguf"),
                sha256: None,
                model_id: "qwen3.5-9b-q4_k_m".into(),
                context_tokens: 4096,
                disable_thinking: true,
            })
            .expect("Qwen3.5-9B"),
        )
    };
    let judge_options = GenerationOptions {
        max_tokens: 4,
        temperature: 0.0,
        grammar: Some("root ::= \"yes\" | \"no\"".into()),
        ..GenerationOptions::default()
    };
    if judge_only {
        let judge = start_judge();
        let mut doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        let by_id: HashMap<&str, &Item> = items.iter().map(|q| (q.question_id.as_str(), q)).collect();
        let n = doc["questions"].as_array().map_or(0, Vec::len);
        for i in 0..n {
            let r = &doc["questions"][i];
            if r["verdict"].as_str().is_some_and(|v| !v.is_empty()) {
                continue;
            }
            let Some(q) = r["question_id"].as_str().and_then(|id| by_id.get(id)) else {
                continue;
            };
            let (answer, response) = (
                r["answer"].as_str().unwrap_or(""),
                r["response"].as_str().unwrap_or(""),
            );
            let verdict = generate(
                judge.as_ref(),
                &[ChatMessage::user(judge_prompt(q, answer, response))],
                &judge_options,
            )
            .unwrap_or_else(|e| format!("error: {e}"));
            let verdict = verdict.trim().to_owned();
            eprintln!("{} {} {verdict}", i + 1, q.question_id);
            doc["questions"][i]["correct"] = json!(verdict == "yes");
            doc["questions"][i]["verdict"] = json!(verdict);
            doc["judge"] = json!(judge.model_id());
            std::fs::write(&out, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        }
        return;
    }
    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(models)).expect("bge-m3"));
    let chat: Arc<dyn InferenceModel> =
        Arc::new(LlamaChat::start(ChatSpec::qwen3_5_4b(models)).expect("Qwen3.5-4B"));
    let judge: Option<Arc<dyn InferenceModel>> = use_judge.then(start_judge);
    let (clock, ids, audit) = (
        FixedClock::new(0, 0),
        SequentialIds::default(),
        RecordingAudit::default(),
    );
    let all = ScopeFilter::all();
    let answer_options = GenerationOptions {
        max_tokens: ANSWER_TOKENS,
        temperature: 0.0,
        ..GenerationOptions::default()
    };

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
    let t0 = Instant::now();

    for q in &items {
        if results.len() >= limit {
            break;
        }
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
        let mut captured: Vec<JournalEntryId> = Vec::new();
        let mut gold_chars = 0usize;
        for (i, session) in q.haystack_sessions.iter().enumerate() {
            if oracle && !q.answer_session_ids.contains(&q.haystack_session_ids[i]) {
                continue;
            }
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
            clock.set(parse_date(&q.haystack_dates[i]), 0);
            let deps = JournalDeps {
                repo: &lib,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            };
            let view = CaptureJournalEntry::new(deps).execute(&text).expect("capture");
            session_of.insert(view.id, i);
            captured.push(view.id);
            gold_chars += text.len();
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
        let index_s = t.elapsed().as_secs_f64();

        // 1. Top sessions, as the app ranks them.
        //    In oracle mode, every answer session, in the dataset's order.
        let mut top: Vec<JournalEntryId> = if oracle {
            captured.clone()
        } else {
            SearchPersonalLibrary::new(&lib, &lib, &lib, Some(embedder.as_ref()))
                .execute(&q.question, &all, top_sessions)
                .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                .unwrap_or_default()
        };
        // 1b. Sessions on or mentioning the days the question names, first.
        let mut dated_sessions = 0usize;
        if use_dates && !oracle {
            clock.set(parse_date(&q.question_date), 0);
            let wanted = question_dates(&q.question, clock.now().local_date());
            let dated = dated_entries(&lib, &wanted, &all, &top, MAX_DATED_EVIDENCE).unwrap_or_default();
            dated_sessions = dated.len();
            let rest: Vec<JournalEntryId> = top.iter().copied().filter(|id| !dated.contains(id)).collect();
            top = dated.into_iter().chain(rest).collect();
        }
        let mut picked: HashMap<JournalEntryId, Vec<String>> = HashMap::new();
        let mut used = 0usize;
        let mut evidence: Vec<EvidenceEntry> = Vec::new();
        let mut shown: Vec<JournalEntryId> = Vec::new();
        if hybrid {
            // 2-3. Every chunk of the top sessions ranked together (meaning,
            // keywords), taken best first within the budget (domain `rank_passages`).
            let qv = embedder.embed_query(&q.question).unwrap();
            let keyword: HashMap<i64, f64> = SearchQuery::parse(&q.question)
                .ok()
                .and_then(|sq| lib.search_keywords(&sq, &all, 4096).ok())
                .unwrap_or_default()
                .into_iter()
                .map(|h| (h.chunk_id.0, h.score))
                .collect();
            let mut chunks_of: HashMap<JournalEntryId, Vec<(Passage, String)>> = HashMap::new();
            let records: Vec<_> = top
                .iter()
                .filter_map(|id| lib.get_entry(*id).ok().flatten())
                .collect();
            for h in lib.nearest(&qv, &all, 4096).unwrap() {
                let Some(r) = records.iter().find(|r| r.entry.id == h.entry_id) else {
                    continue;
                };
                let Some(start) = r.text.find(h.text.as_str()) else {
                    continue;
                };
                chunks_of.entry(h.entry_id).or_default().push((
                    Passage {
                        start,
                        end: start + h.text.len(),
                        similarity: h.similarity,
                        keyword: keyword.get(&h.chunk_id.0).copied(),
                    },
                    h.text,
                ));
            }
            let lists: Vec<Vec<(Passage, String)>> = records
                .iter()
                .map(|r| {
                    let mut l = chunks_of.remove(&r.entry.id).unwrap_or_default();
                    l.sort_by_key(|(p, _)| p.start);
                    l
                })
                .collect();
            let entries: Vec<Vec<Passage>> = lists
                .iter()
                .map(|l| l.iter().map(|(p, _)| p.clone()).collect())
                .collect();
            let chosen = rank_passages(&entries, budget, PackTuning::default());
            for (((r, list), passages), idx) in records.iter().zip(&lists).zip(&entries).zip(&chosen) {
                if idx.is_empty() {
                    continue;
                }
                let text = render_passages(&r.text, passages, idx);
                used += text.len();
                picked.insert(r.entry.id, idx.iter().map(|&i| list[i].1.clone()).collect());
                shown.push(r.entry.id);
                evidence.push(EvidenceEntry {
                    entry_id: r.entry.id,
                    source_id: r.entry.source_id,
                    written_at: r.entry.created_at,
                    text,
                });
            }
        } else {
            // 2. Each session's passages, most similar to the question first.
            let qv = embedder.embed_query(&q.question).unwrap();
            let mut passages: HashMap<JournalEntryId, Vec<String>> = HashMap::new();
            for hit in lib.nearest(&qv, &all, 2000).unwrap() {
                if top.contains(&hit.entry_id) {
                    passages.entry(hit.entry_id).or_default().push(hit.text);
                }
            }
            // 3. Round-robin within the budget: every session gets its best passage first.
            'fill: for round in 0.. {
                let mut any = false;
                for id in &top {
                    if let Some(p) = passages.get(id).and_then(|v| v.get(round)) {
                        any = true;
                        if used + p.len() > budget {
                            break 'fill;
                        }
                        used += p.len();
                        picked.entry(*id).or_default().push(p.clone());
                    }
                }
                if !any {
                    break;
                }
            }
            evidence = top
                .iter()
                .filter_map(|id| {
                    let record = lib.get_entry(*id).ok()??;
                    Some(EvidenceEntry {
                        entry_id: record.entry.id,
                        source_id: record.entry.source_id,
                        written_at: record.entry.created_at,
                        text: picked.get(id)?.join("\n[…]\n"),
                    })
                })
                .collect();
            shown = evidence.iter().map(|e| e.entry_id).collect();
        }
        let gold: HashSet<usize> = q
            .haystack_session_ids
            .iter()
            .enumerate()
            .filter(|(_, id)| q.answer_session_ids.contains(id))
            .map(|(i, _)| i)
            .collect();
        let given: Vec<usize> = shown.iter().filter_map(|e| session_of.get(e).copied()).collect();
        let evidence_all = !gold.is_empty() && gold.iter().all(|s| given.contains(s));
        let evidence_any = given.iter().any(|s| gold.contains(s));
        // Answer turns, and how many the packed passages hold.
        let mut answer_turns = 0usize;
        let mut in_context = 0usize;
        let empty = HashMap::new();
        let turns_of = answer_turns_of.get(&q.question_id).unwrap_or(&empty);
        for &si in &gold {
            let Some(turns) = turns_of.get(&q.haystack_session_ids[si]) else {
                continue;
            };
            let entry = session_of.iter().find(|(_, s)| **s == si).map(|(id, _)| *id);
            let text = entry
                .and_then(|id| lib.get_entry(id).ok().flatten())
                .map(|r| r.text);
            for turn in turns {
                answer_turns += 1;
                let (Some(id), Some(text)) = (entry, &text) else {
                    continue;
                };
                let Some(start) = text.find(turn.as_str()) else {
                    continue;
                };
                let end = start + turn.len();
                let got: usize = picked
                    .get(&id)
                    .into_iter()
                    .flatten()
                    .filter_map(|p| text.find(p.as_str()).map(|s| (s, s + p.len())))
                    .map(|(s, e)| end.min(e).saturating_sub(start.max(s)))
                    .sum();
                if got >= (turn.len() / 2).min(400) {
                    in_context += 1;
                }
            }
        }

        // 4. The app's grounded prompt, dated on the question's day.
        clock.set(parse_date(&q.question_date), 0);
        let question = Question::parse(&q.question).expect("question");
        let prompt = build_prompt(
            Persona::default(),
            clock.now().local_date(),
            &[],
            &evidence,
            &question,
        );
        let messages = [ChatMessage::system(prompt.system), ChatMessage::user(prompt.user)];
        let ta = Instant::now();
        let response =
            generate(chat.as_ref(), &messages, &answer_options).unwrap_or_else(|e| format!("(error: {e})"));
        let answer_s = ta.elapsed().as_secs_f64();

        // 5. Judge.
        let gold_answer = match &q.answer {
            serde_json::Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        let verdict = match &judge {
            Some(judge) => generate(
                judge.as_ref(),
                &[ChatMessage::user(judge_prompt(q, &gold_answer, &response))],
                &judge_options,
            )
            .unwrap_or_else(|e| format!("error: {e}")),
            None => String::new(),
        };
        let correct = verdict.trim() == "yes";

        results.push(json!({
            "question_id": q.question_id,
            "type": q.question_type,
            "abstention": q.question_id.ends_with("_abs"),
            "question": q.question,
            "answer": gold_answer,
            "response": response,
            "verdict": verdict.trim(),
            "correct": correct,
            "evidence_any": evidence_any,
            "evidence_all": evidence_all,
            "evidence_chars": used,
            "answer_turns": answer_turns,
            "answer_turns_in_context": in_context,
            "sessions_given": shown.len(),
            "sessions_candidate": top.len(),
            "dated_sessions": dated_sessions,
            "oracle_chars": if oracle { json!(gold_chars) } else { json!(null) },
            "index_seconds": index_s,
            "answer_seconds": answer_s,
            "seconds": t.elapsed().as_secs_f64(),
        }));
        let n = results.len();
        let acc = results.iter().filter(|r| r["correct"] == true).count() as f64 / n as f64;
        eprintln!(
            "{n} {} {} ({:.0} s) running accuracy {acc:.3}",
            q.question_id,
            if correct { "✓" } else { "✗" },
            t.elapsed().as_secs_f64()
        );
        let doc = json!({
            "embedder": embedder.model_id(),
            "chat": chat.model_id(),
            "judge": judge.as_ref().map(|j| j.model_id()),
            "oracle": oracle,
            "dates": use_dates,
            "packing": if hybrid { "hybrid" } else { "session" },
            "top_sessions": if oracle { json!("answer sessions") } else { json!(top_sessions) },
            "evidence_chars": budget,
            "total_seconds": t0.elapsed().as_secs_f64(),
            "questions": results,
        });
        std::fs::write(&out, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    }
}
