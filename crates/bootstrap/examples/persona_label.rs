//! Personality map eval, step 2: the app's model answers each frozen item
//! for ONE entry at a time, yes with a verbatim quote or no, under a
//! grammar (evals/personality-map-v1/items*.json). Quotes are checked with
//! the app's own `locate_quote`. Fictional entries only.
//!
//! cargo run --release -p pai-bootstrap --example persona_label -- \
//!   <models dir> <items.json> <entries.json> <out.json> [per-trait]
//! per-trait: one call per trait (4 items) instead of one call for all 20.
//! An existing <out.json> of the same setup is resumed, not restarted.

use std::path::Path;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};
use pai_domain::memory::locate_quote;
use serde_json::{Value, json};

/// Entries read per trait before the next trait, and per save.
const BLOCK: usize = 20;

/// The prompt and grammar for one call over `items`.
fn call(items: &[&Value]) -> (String, GenerationOptions) {
    let list: String = items
        .iter()
        .map(|i| {
            let not = i["not"]
                .as_str()
                .map(|n| format!(" (not enough: {n})"))
                .unwrap_or_default();
            format!(
                "{}: the writer {}{not}",
                i["id"].as_str().unwrap(),
                i["text"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let system = format!(
        "You read one diary entry and say which of these things the entry shows the writer doing or feeling on that day. \
Answer \"no\" unless the entry says it plainly; most items are no for any one entry. Say yes only for an act or a \
feeling the entry states about the writer that day. Mood, weather, atmosphere, or how calm, quiet or normal the day \
felt is never enough on its own. For a yes, copy the exact words from the entry that show the act itself. Do not \
judge the writer's character.\n\n{list}\n\nAnswer every item, one per line, in this order."
    );
    let lines: Vec<String> = items
        .iter()
        .map(|i| format!("\"{}: \" ans \"\\n\"", i["id"].as_str().unwrap()))
        .collect();
    let grammar = format!(
        "root ::= {}\nans ::= \"no\" | \"yes \\\"\" q \"\\\"\"\nq ::= [^\"\\n]{{1,160}}\n",
        lines.join(" ")
    );
    let options = GenerationOptions {
        max_tokens: 900,
        temperature: 0.0,
        seed: 1,
        grammar: Some(grammar),
    };
    (system, options)
}

fn save(path: &str, version: &str, calls: &str, out: &[Value]) {
    let run = json!({"items": version, "labeler": "qwen3.5-4b", "calls": calls, "entries": out});
    // Written beside, then renamed: a stop mid-write never loses the run.
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&run).unwrap()).unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let items: Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let version = items["version"].as_str().unwrap_or("items-v1").to_owned();
    let entries: Value = serde_json::from_str(&std::fs::read_to_string(&a[2]).unwrap()).unwrap();
    let mode = match a.get(4).map(String::as_str) {
        None => "all-items",
        Some("per-trait") => "per-trait",
        Some(other) => panic!("unknown mode {other}"),
    };

    let mut groups: Vec<Vec<&Value>> = Vec::new();
    for i in items["items"].as_array().unwrap() {
        match groups.last_mut() {
            Some(g) if mode == "all-items" || g[0]["trait"] == i["trait"] => g.push(i),
            _ => groups.push(vec![i]),
        }
    }
    let calls: Vec<_> = groups.iter().map(|g| call(g)).collect();

    let mut out: Vec<Value> = match std::fs::read_to_string(&a[3]) {
        Ok(old) => {
            let old: Value = serde_json::from_str(&old).unwrap();
            assert!(
                old["items"] == version.as_str() && old["calls"] == mode,
                "{} is another setup's run",
                a[3]
            );
            old["entries"].as_array().unwrap().clone()
        }
        Err(_) => Vec::new(),
    };
    let entries = entries["entries"].as_array().unwrap();
    for (done, e) in out.iter().zip(entries) {
        assert!(done["text"] == e["text"], "{} labels other entries", a[3]);
    }

    let chat = LlamaChat::start(ChatSpec::qwen3_5_4b(Path::new(&a[0]))).expect("model");
    // Blocks of entries, one trait at a time within a block: the adapter keeps
    // one prompt prefix, so changing trait on every call would reread it.
    for block in entries[out.len()..].chunks(BLOCK) {
        let t = Instant::now();
        let mut answers = vec![serde_json::Map::new(); block.len()];
        for (system, options) in &calls {
            for (e, answers) in block.iter().zip(&mut answers) {
                let text = e["text"].as_str().unwrap();
                // Brackets of the prompt cannot be closed from inside the entry.
                let fenced = text.replace('<', "‹").replace('>', "›");
                let user = format!("<entry>\n{fenced}\n</entry>");
                let mut reply = String::new();
                chat.generate(
                    &[ChatMessage::system(system), ChatMessage::user(user)],
                    options,
                    &mut |s| {
                        reply.push_str(s);
                        StreamControl::Continue
                    },
                )
                .expect("generate");
                for line in reply.lines() {
                    let Some((id, ans)) = line.split_once(": ") else {
                        continue;
                    };
                    let v = match ans.strip_prefix("yes \"").and_then(|q| q.strip_suffix('"')) {
                        Some(q) => {
                            json!({"yes": true, "quote": q, "found": locate_quote(text, q).is_some()})
                        }
                        None => json!({"yes": false}),
                    };
                    answers.insert(id.to_owned(), v);
                }
            }
        }
        for (e, answers) in block.iter().zip(answers) {
            let mut row = e.clone();
            row["answers"] = Value::Object(answers);
            out.push(row);
        }
        save(&a[3], &version, mode, &out);
        eprintln!(
            "{}/{} {} ms per entry",
            out.len(),
            entries.len(),
            t.elapsed().as_millis() / block.len() as u128
        );
    }
    println!("labelled {} entries", out.len());
}
