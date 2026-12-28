//! Personality map eval, step 1: a local model turns each simulated day's
//! plan into a diary entry (evals/personality-map-v1). The model sees the
//! events and a voice sheet, never a trait word. Fictional people only.
//!
//! cargo run --release -p pai-bootstrap --example persona_write -- \
//!   <models dir> <plans.json> <out.json> [entries per persona] [writer]
//! writer: qwen4b (default) | gemma | alternate (one persona each)

use std::path::Path;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};
use serde_json::{Value, json};

/// v2 (after the first dev run): no added acts and no mood summaries, which
/// had made plan-based truth too narrow.
const SYSTEM: &str = "You write one private diary entry for a fictional person, in the first person, past tense, \
as they would write it that evening. Tell each of the events given, in any order, in your own words. Do not add any \
other action, meeting, task, plan, chore or person of your own (the list of friends is only so names stay \
consistent: mention a person only if an event names them), and do not end with a sentence about how the day or the \
evening felt; a few words of setting are fine. Never describe the person's character or personality, never use words \
like introvert, extravert, outgoing, shy, anxious person, organised person, curious person, lazy or kind person. \
Write 50 to 150 words. Write only the entry: no date, no title, no comment.";
const PROMPT: &str = "writer-v2";

fn gemma(models: &Path) -> ChatSpec {
    ChatSpec {
        path: models.join("gemma-4-E4B-it-Q4_K_M.gguf"),
        sha256: None,
        model_id: "gemma-4-e4b-it-q4_k_m".into(),
        context_tokens: 4096,
        disable_thinking: true,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let models = Path::new(&a[0]);
    let plans: Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).expect("plans")).expect("json");
    let per: usize = a.get(3).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
    let which = a.get(4).map(String::as_str).unwrap_or("qwen4b");
    let qwen = (which != "gemma").then(|| LlamaChat::start(ChatSpec::qwen3_5_4b(models)).expect("qwen"));
    let gem = (which != "qwen4b").then(|| LlamaChat::start(gemma(models)).expect("gemma"));

    let mut out = Vec::new();
    for (pi, p) in plans["personas"].as_array().unwrap().iter().enumerate() {
        let use_gemma = which == "gemma" || (which == "alternate" && pi % 2 == 1);
        let (chat, writer) = if use_gemma {
            (gem.as_ref().unwrap(), "gemma-4-e4b")
        } else {
            (qwen.as_ref().unwrap(), "qwen3.5-4b")
        };
        let v = &p["voice"];
        for (ei, e) in p["entries"].as_array().unwrap().iter().take(per).enumerate() {
            let events: Vec<String> = e["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| format!("- {}", x.as_str().unwrap()))
                .collect();
            let user = format!(
                "The writer is a {}. Their writing is {}. Friends and colleagues: {}.\n\nWhat happened today:\n{}",
                v["job"].as_str().unwrap(),
                v["style"].as_str().unwrap(),
                v["friends"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| f.as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join(", "),
                events.join("\n")
            );
            let options = GenerationOptions {
                max_tokens: 300,
                temperature: 0.8,
                seed: (pi * 1000 + ei) as u32,
                grammar: None,
            };
            let t = Instant::now();
            let mut text = String::new();
            let r = chat.generate(
                &[ChatMessage::system(SYSTEM), ChatMessage::user(user)],
                &options,
                &mut |s| {
                    text.push_str(s);
                    StreamControl::Continue
                },
            );
            if let Err(err) = r {
                eprintln!("{} {}: {err}", p["id"], e["date"]);
                continue;
            }
            let text = text.trim().to_owned();
            eprintln!(
                "{} {} {} {} ms",
                p["id"].as_str().unwrap(),
                e["date"].as_str().unwrap(),
                writer,
                t.elapsed().as_millis()
            );
            out.push(json!({
                "persona": p["id"], "date": e["date"], "contexts": e["contexts"], "truth": e["truth"],
                "writer": writer, "prompt": PROMPT, "text": text,
            }));
        }
        std::fs::write(
            &a[2],
            serde_json::to_string_pretty(&json!({"entries": out})).unwrap(),
        )
        .unwrap();
    }
    println!("wrote {} entries to {}", out.len(), a[2]);
}
