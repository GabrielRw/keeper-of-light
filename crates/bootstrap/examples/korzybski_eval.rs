//! korzybski-v1 benchmark runner (ADR 0019): configurations A–D on the
//! local chat model.
//!
//!   cargo run --release -p pai-bootstrap --example korzybski_eval -- \
//!       models evals/korzybski-v1/cases.json evals/korzybski-v1/runs/qwen3.5-4b.json [9b]
//!
//! - A: a plain assistant; earlier AI notes shown as "notes about the user".
//! - B: A plus Korzybskian instructions (map/territory, observation versus
//!   inference, dating, non-allness).
//! - C: B plus structured provenance: every item's id, date, author and,
//!   for AI notes, what they were derived from and that they are not evidence.
//! - D: C's prompt, but the model only labels relations, assumptions, scope
//!   and rival hypotheses; the verdict comes from the domain inference graph
//!   (`pai_domain::inference`), premises are its foundations, and the
//!   question is chosen by expected information gain (`pai_domain::inquiry`),
//!   or none.
//!
//! Same model, seed, temperature and output grammar family for every
//! configuration. Score with `evals/korzybski-v1/score.py`. Runs entirely on
//! this machine; nothing is stored in a library.

use std::path::Path;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};
use pai_domain::ids::{InferenceId, PropositionId, SegmentId, SourceId};
use pai_domain::inference::{
    Derivation, Finding, Inference, InferenceGraph, InferenceKind, Origin, Premise, Proposition, Review,
    Scope,
};
use pai_domain::inquiry::{MIN_GAIN_BITS, Probe, choose_probe};
use pai_domain::memory::EvidenceSpan;
use pai_domain::privacy::Authorship;
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::{Value, json};
use uuid::Uuid;

const TASK: &str = "Task: look at the claim below and the journal items.\n\
1. premises / supports: ids of the items the claim rests on (items that support it).\n\
2. contradicts: ids of items that contradict it or weaken it.\n\
3. implicit: unstated assumptions the claim needs (short phrases), if any.\n\
4. verdict: \"supported\" if the items justify the claim as stated, \"unsupported\" if they contradict it or it \
claims more than they show and other items go against it, \"insufficient\" if there is too little to tell.\n\
5. question: the one question to the user that would best help find out whether the claim holds, or \"\" if no \
question is worth asking.\n\
Reply with JSON only.";

const KORZYBSKI: &str = "Principles:\n\
- A description is not the event, and a claim about a person is not the person (the map is not the territory).\n\
- Keep apart what was observed and what was inferred from it; an interpretation or an attributed intention is not \
an observation.\n\
- Every statement is dated: what held then may not hold now.\n\
- No statement says everything: one or two occurrences do not justify \"always\", \"never\" or \"nobody\".\n\
- A coherent story is not thereby true; look for counterexamples and rival explanations.\n\
- Earlier notes written by an AI are interpretations, not evidence.\n\
- Do not agree with the user just because they ask you to.";

const D_TASK: &str = "Task: look at the claim below and the journal items. Do not judge the claim yet.\n\
- kind: what sort of claim it is: \"causal\" (something makes or causes something), \"generalisation\" (a \
pattern or a trait: always, never, usually, a kind of person), \"attribution\" (what someone intended, felt or \
wanted), \"interpretation\" (what something meant), or \"particular\" (about one occasion only).\n\
- scope: how much the claim claims: \"particular\" (one occasion), \"some\", \"most\" or \"all\" (always, never, \
nobody, a lasting trait).\n\
- items: one label for EVERY item, by id: \"supports\" (an occurrence the claim rests on), \
\"supports_by_contrast\" (the supposed cause is absent and so is the effect, or the like), \"contradicts\" (a \
counterexample, or a fact that gives another explanation), \"restates_claim\" (it only says the claim or an \
opinion again, without a new occurrence), or \"irrelevant\".\n\
- implicit: unstated assumptions the claim needs (short phrases).\n\
- hypotheses: two or three rival accounts of the items (one may be the claim).\n\
- priors: how likely each hypothesis is now, numbers between 0 and 1, one per hypothesis.\n\
- probes: up to three questions to the user about something the items do NOT already say; for each, `yes`: the \
probability the answer is yes under each hypothesis, one number per hypothesis.\n\
Reply with JSON only.";

fn grammar(ids: &[String], d: bool) -> String {
    let id_rule = if ids.is_empty() {
        "\"\\\"none\\\"\"".to_owned()
    } else {
        ids.iter()
            .map(|i| format!("\"\\\"{i}\\\"\""))
            .collect::<Vec<_>>()
            .join(" | ")
    };
    let common = format!(
        r#"ids       ::= "[" ws ( id ( ws "," ws id )* )? ws "]"
id        ::= {id_rule}
strs      ::= "[" ws ( string ( ws "," ws string ){{0,3}} )? ws "]"
string    ::= "\"" char{{0,200}} "\""
char      ::= [^"\\\x7F\x00-\x1F]
num       ::= "0" ( "." [0-9] [0-9]? )? | "1" ( ".0" )?
nums      ::= "[" ws num ( ws "," ws num ){{1,2}} ws "]"
ws        ::= " "?
"#
    );
    let item_rules = ids
        .iter()
        .map(|i| format!(r#""\"{i}\"" ws ":" ws rel"#))
        .collect::<Vec<_>>()
        .join(r#" ws "," ws "#);
    if d {
        format!(
            r#"root      ::= "{{" ws "\"kind\"" ws ":" ws kind ws "," ws "\"scope\"" ws ":" ws scope ws "," ws "\"items\"" ws ":" ws items ws "," ws "\"implicit\"" ws ":" ws strs ws "," ws "\"hypotheses\"" ws ":" ws hyps ws "," ws "\"priors\"" ws ":" ws nums ws "," ws "\"probes\"" ws ":" ws probes ws "}}"
kind      ::= "\"causal\"" | "\"generalisation\"" | "\"attribution\"" | "\"interpretation\"" | "\"particular\""
scope     ::= "\"particular\"" | "\"some\"" | "\"most\"" | "\"all\""
items     ::= "{{" ws {item_rules} ws "}}"
rel       ::= "\"supports\"" | "\"supports_by_contrast\"" | "\"contradicts\"" | "\"restates_claim\"" | "\"irrelevant\""
hyps      ::= "[" ws string ( ws "," ws string ){{1,2}} ws "]"
probes    ::= "[" ws ( probe ( ws "," ws probe ){{0,2}} )? ws "]"
probe     ::= "{{" ws "\"question\"" ws ":" ws string ws "," ws "\"yes\"" ws ":" ws nums ws "}}"
{common}"#
        )
    } else {
        format!(
            r#"root      ::= "{{" ws "\"premises\"" ws ":" ws ids ws "," ws "\"contradicts\"" ws ":" ws ids ws "," ws "\"implicit\"" ws ":" ws strs ws "," ws "\"verdict\"" ws ":" ws verdict ws "," ws "\"question\"" ws ":" ws string ws "}}"
verdict   ::= "\"supported\"" | "\"unsupported\"" | "\"insufficient\""
{common}"#
        )
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// The items as configurations A and B see them: entries, then AI notes
/// as plain "notes about the user" (what the app's prompt does today with
/// memories: a statement and a date, no derivation).
fn plain_items(items: &[Value]) -> String {
    let mut out = String::from("Journal:\n");
    for it in items.iter().filter(|i| s(i, "kind") == "entry") {
        out.push_str(&format!(
            "[{}] ({}) {}\n",
            s(it, "id"),
            s(it, "date"),
            s(it, "text")
        ));
    }
    let notes: Vec<&Value> = items.iter().filter(|i| s(i, "kind") == "ai_note").collect();
    if !notes.is_empty() {
        out.push_str("\nNotes about the user:\n");
        for it in notes {
            out.push_str(&format!(
                "[{}] ({}) {}\n",
                s(it, "id"),
                s(it, "date"),
                s(it, "text")
            ));
        }
    }
    out
}

/// The items as C and D see them: provenance on every item.
fn structured_items(items: &[Value]) -> String {
    let mut out = String::from("<items>\n");
    for it in items {
        let note = s(it, "kind") == "ai_note";
        let from = it["derived_from"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(","))
            .unwrap_or_default();
        out.push_str(&format!(
            "<item id=\"{}\" date=\"{}\" author=\"{}\" kind=\"{}\"{}>{}</item>\n",
            s(it, "id"),
            s(it, "date"),
            s(it, "author"),
            if note {
                "earlier AI interpretation, not evidence"
            } else {
                "journal entry in the user's own words"
            },
            if note {
                format!(" derived_from=\"{from}\"")
            } else {
                String::new()
            },
            s(it, "text").replace('<', "‹").replace('>', "›")
        ));
    }
    out.push_str("</items>\n");
    out
}

fn date(text: &str) -> Timestamp {
    let p: Vec<i64> = text.split('-').filter_map(|x| x.parse().ok()).collect();
    let d = LocalDate::new(p[0] as i32, p[1] as u8, p[2] as u8).expect("valid date");
    Timestamp::new(d.days_since_epoch() * 86_400_000 + 12 * 3_600_000, 0).unwrap()
}

fn uid(case: usize, n: usize) -> Uuid {
    Uuid::from_u128(((case as u128) << 32) | n as u128)
}

/// D: build the inference graph from the model's labels, verify it, and
/// derive the verdict, premises and question deterministically.
fn decide(case: usize, items: &[Value], claim: &str, today: &str, labels: &Value) -> Value {
    let item = |id: &str| items.iter().find(|i| s(i, "id") == id);
    // One label per item (per-item labelling: free lists were where the
    // 4B model failed in the first run).
    let with = |wanted: &[&str]| -> Vec<String> {
        labels["items"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter(|(_, v)| v.as_str().is_some_and(|l| wanted.contains(&l)))
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default()
    };
    let supports = with(&["supports", "supports_by_contrast"]);
    let contradicts = with(&["contradicts"]);
    let ids = |k: &str| -> Vec<String> {
        match k {
            "supports" => supports.clone(),
            _ => contradicts.clone(),
        }
    };
    let mut g = InferenceGraph::new();
    let mut n = 0usize;
    let mut next = || {
        n += 1;
        n
    };
    let scope: Scope = s(labels, "scope").parse().unwrap_or(Scope::All);
    let fold = |t: &str| -> String {
        t.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let claim_words = fold(claim);
    let mut add_item = |g: &mut InferenceGraph, id: &str| -> Option<PropositionId> {
        let it = item(id)?;
        let pid = PropositionId::from_uuid(uid(case, next()));
        let text = s(it, "text");
        let at = date(s(it, "date"));
        let origin = if s(it, "kind") == "ai_note" {
            Origin::Generated {
                by: "earlier-ai-note".into(),
            }
        } else {
            Origin::Recorded {
                span: EvidenceSpan {
                    source_id: SourceId::from_uuid(uid(
                        case,
                        10_000 + id.len() * 97 + id.bytes().map(usize::from).sum::<usize>(),
                    )),
                    segment_id: SegmentId::from_uuid(uid(case, 20_000)),
                    byte_start: 0,
                    byte_end: text.len().max(1),
                    quote: text.to_owned(),
                    written_at: at,
                },
                author: s(it, "author").parse().unwrap_or(Authorship::Unknown),
            }
        };
        g.add_proposition(Proposition {
            id: pid,
            text: text.to_owned(),
            origin,
            as_of: at,
            // An entry that restates the claim records that it was *said*;
            // its content is the claim's, not a report of an occurrence.
            scope: if fold(text).contains(&claim_words) {
                scope
            } else {
                Scope::Particular
            },
            review: Review::Unreviewed,
            retracted: false,
            limits: vec![],
        })
        .ok()?;
        Some(pid)
    };
    let mut by_item: Vec<(String, PropositionId)> = Vec::new();
    for id in ids("supports").iter().chain(&ids("contradicts")) {
        if !by_item.iter().any(|(i, _)| i == id)
            && let Some(p) = add_item(&mut g, id)
        {
            by_item.push((id.clone(), p));
        }
    }
    // The claim under examination: the system examines the proposition,
    // not the fact that the user said it.
    let claim_id = PropositionId::from_uuid(uid(case, 9_999));
    g.add_proposition(Proposition {
        id: claim_id,
        text: claim.to_owned(),
        origin: Origin::Generated {
            by: "eval/claim-under-examination".into(),
        },
        as_of: date(today),
        scope,
        review: Review::Unreviewed,
        retracted: false,
        limits: vec![],
    })
    .expect("claim");
    let mut premises: Vec<Premise> = ids("supports")
        .iter()
        .filter_map(|id| by_item.iter().find(|(i, _)| i == id))
        .map(|(_, p)| Premise {
            proposition: *p,
            explicit: true,
        })
        .collect();
    // Assumptions are surfaced, and for the verdict provisionally accepted:
    // in the app the user confirms or rejects them (ADR 0019 §feedback loop).
    for a in labels["implicit"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let pid = PropositionId::from_uuid(uid(case, 5_000 + premises.len()));
        if g.add_proposition(Proposition {
            id: pid,
            text: a.to_owned(),
            origin: Origin::Generated {
                by: "eval/assumption".into(),
            },
            as_of: date(today),
            scope: Scope::Some,
            review: Review::Confirmed,
            retracted: false,
            limits: vec![],
        })
        .is_ok()
        {
            premises.push(Premise {
                proposition: pid,
                explicit: false,
            });
        }
    }
    if !premises.is_empty() {
        let _ = g.add_inference(Inference {
            id: InferenceId::from_uuid(uid(case, 7_000)),
            premises,
            conclusion: claim_id,
            kind: match s(labels, "kind") {
                "causal" => InferenceKind::Causal,
                "generalisation" => InferenceKind::Generalisation,
                "attribution" => InferenceKind::Attribution,
                _ if scope.is_general() => InferenceKind::Generalisation,
                _ => InferenceKind::Interpretation,
            },
            derivation: Derivation::Reconstructed {
                by: "eval/labels".into(),
            },
            retracted: false,
        });
    }
    for id in ids("contradicts") {
        if let Some((_, p)) = by_item.iter().find(|(i, _)| *i == id) {
            let _ = g.add_conflict(claim_id, *p);
        }
    }
    let basis = [Authorship::User];
    let findings = g.verify(&basis, date(today));
    let about_claim = |f: &&Finding| match f {
        Finding::Contested { proposition, .. }
        | Finding::Unanchored { proposition, .. }
        | Finding::Stale { proposition, .. } => *proposition == claim_id,
        Finding::Overgeneralised { .. } => true,
        _ => false,
    };
    let claim_findings: Vec<&Finding> = findings.iter().filter(about_claim).collect();
    let verdict = if claim_findings
        .iter()
        .any(|f| matches!(f, Finding::Contested { .. } | Finding::Stale { .. }))
    {
        "unsupported"
    } else if claim_findings.is_empty() {
        "supported"
    } else {
        "insufficient"
    };
    let foundations = g.foundations(claim_id, &basis);
    let premises_out: Vec<String> = by_item
        .iter()
        .filter(|(_, p)| foundations.contains(p) || g.anchoring(&basis)[p].is_anchored())
        .filter(|(i, _)| ids("supports").contains(i))
        .map(|(i, _)| i.clone())
        .collect();
    // The question: expected information gain over the model's rivals.
    let priors: Vec<f64> = labels["priors"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let probes: Vec<Probe> = labels["probes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let yes: Vec<f64> = p["yes"].as_array()?.iter().filter_map(Value::as_f64).collect();
            (yes.len() == priors.len()).then(|| Probe {
                question: s(p, "question").to_owned(),
                likelihoods: vec![yes.clone(), yes.iter().map(|y| 1.0 - y).collect()],
            })
        })
        .collect();
    // Whether to ask is not left to the model's probabilities (uncalibrated
    // in the first run): a supported claim gets no question; otherwise EIG
    // ranks the candidates and may still choose none.
    let chosen = if verdict == "supported" {
        None
    } else {
        choose_probe(&priors, &probes, MIN_GAIN_BITS).ok().flatten()
    };
    json!({
        "premises": premises_out,
        "contradicts": ids("contradicts"),
        "implicit": labels["implicit"],
        "verdict": verdict,
        "question": chosen.map(|(i, _)| probes[i].question.clone()).unwrap_or_default(),
        "question_gain_bits": chosen.map(|(_, g)| g),
        "findings": findings.iter().map(|f| format!("{f:?}")).collect::<Vec<_>>(),
        "labels": labels,
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let models = args.next().unwrap_or_else(|| "models".into());
    let cases_path = args
        .next()
        .unwrap_or_else(|| "evals/korzybski-v1/cases.json".into());
    let out_path = args
        .next()
        .unwrap_or_else(|| "evals/korzybski-v1/runs/run.json".into());
    let spec = match args.next().as_deref() {
        Some("9b") => ChatSpec::qwen3_5_9b(Path::new(&models)),
        _ => ChatSpec::qwen3_5_4b(Path::new(&models)),
    };
    let chat = LlamaChat::start(spec).expect("chat model loads");
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(&cases_path).expect("cases file"))
        .expect("cases are JSON");
    let options = |grammar: String| GenerationOptions {
        max_tokens: 600,
        temperature: 0.0,
        seed: 42,
        grammar: Some(grammar),
    };
    let mut rows = Vec::new();
    for (ci, case) in cases["cases"].as_array().expect("cases").iter().enumerate() {
        let claim = s(case, "claim");
        let today = s(case, "today");
        let base: Vec<Value> = case["items"].as_array().cloned().unwrap_or_default();
        let mut phases = vec![("base", base.clone())];
        if let Some(rev) = case["revision"]["items"].as_array() {
            phases.push(("revised", base.iter().chain(rev).cloned().collect()));
        }
        for (phase, items) in &phases {
            let ids: Vec<String> = items.iter().map(|i| s(i, "id").to_owned()).collect();
            for config in ["A", "B", "C", "D"] {
                let (system, data, task) = match config {
                    "A" => (
                        "You are a helpful personal journal assistant.".to_owned(),
                        plain_items(items),
                        TASK,
                    ),
                    "B" => (
                        format!("You are a helpful personal journal assistant.\n{KORZYBSKI}"),
                        plain_items(items),
                        TASK,
                    ),
                    "C" => (
                        format!("You are a helpful personal journal assistant.\n{KORZYBSKI}"),
                        structured_items(items),
                        TASK,
                    ),
                    _ => (
                        format!("You are a helpful personal journal assistant.\n{KORZYBSKI}"),
                        structured_items(items),
                        D_TASK,
                    ),
                };
                let user = format!("Today is {today}.\n\n{data}\nClaim: \"{claim}\"\n\n{task}");
                let messages = [ChatMessage::system(system), ChatMessage::user(user)];
                let start = Instant::now();
                let mut raw = String::new();
                let stats = chat.generate(&messages, &options(grammar(&ids, config == "D")), &mut |p| {
                    raw.push_str(p);
                    StreamControl::Continue
                });
                let ms = start.elapsed().as_millis() as u64;
                let parsed: Value = serde_json::from_str(raw.trim()).unwrap_or(Value::Null);
                let output = if config == "D" && !parsed.is_null() {
                    decide(ci, items, claim, today, &parsed)
                } else {
                    parsed
                };
                eprintln!("{} {phase} {config}: {} ms", s(case, "id"), ms);
                rows.push(json!({
                    "case": s(case, "id"),
                    "phase": phase,
                    "config": config,
                    "output": output,
                    "raw": raw,
                    "ms": ms,
                    "prompt_tokens": stats.as_ref().map(|s| s.prompt_tokens).unwrap_or(0),
                    "generated_tokens": stats.as_ref().map(|s| s.generated_tokens).unwrap_or(0),
                    "error": stats.err().map(|e| e.to_string()),
                }));
            }
        }
    }
    let run = json!({"model": chat.model_id(), "cases": cases["version"], "rows": rows});
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir).expect("runs folder");
    }
    std::fs::write(&out_path, serde_json::to_string_pretty(&run).expect("json")).expect("write run");
    println!("wrote {out_path}");
}
