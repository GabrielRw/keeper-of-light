//! Memory extraction on real entries: how many proposals are grounded.
//!   cargo run --release -p pai-adapters-model --example memory_smoke -- models evals/journal-v1 7
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat, LlamaMemoryExtractor};
use pai_application::ports::{InferenceModel, MemoryExtractor};
use pai_domain::ids::{SegmentId, SourceId};
use pai_domain::memory::validate;
use pai_domain::time::Timestamp;

fn main() {
    let mut a = std::env::args().skip(1);
    let models = a.next().unwrap_or_else(|| "models".into());
    let data = a.next().unwrap_or_else(|| "evals/journal-v1".into());
    let n: usize = a.next().and_then(|s| s.parse().ok()).unwrap_or(7);
    let entries: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(Path::new(&data).join("entries.json")).unwrap()).unwrap();
    let chat: Arc<dyn InferenceModel> =
        Arc::new(LlamaChat::start(ChatSpec::qwen3_5_4b(Path::new(&models))).unwrap());
    let x = LlamaMemoryExtractor::new(chat);
    let (mut kept, mut dropped) = (0, 0);
    let t0 = Instant::now();
    for e in entries.iter().take(n) {
        let text = e["text"].as_str().unwrap();
        let t = Instant::now();
        let raw = match x.extract(text, Timestamp::new(0, 0).unwrap()) {
            Ok(r) => r,
            Err(err) => {
                println!("\n## {} — ERROR {err}", e["id"]);
                continue;
            }
        };
        println!(
            "\n## {} ({} chars, {:.1}s): {}",
            e["id"].as_str().unwrap(),
            text.len(),
            t.elapsed().as_secs_f64(),
            text.chars().take(90).collect::<String>()
        );
        for r in raw {
            match validate(
                &r,
                text,
                SourceId::from_uuid(uuid::Uuid::nil()),
                SegmentId::from_uuid(uuid::Uuid::nil()),
                Timestamp::new(0, 0).unwrap(),
            ) {
                Ok((kind, statement, _)) => {
                    kept += 1;
                    println!("  ✅ {:<14} {statement}   «{}»", kind.code(), r.quote);
                }
                Err(why) => {
                    dropped += 1;
                    println!("  ❌ {:<14} {}   «{}» ({why})", r.kind, r.statement, r.quote);
                }
            }
        }
    }
    println!(
        "\nkept {kept}, dropped {dropped}, {:.1}s total",
        t0.elapsed().as_secs_f64()
    );
}
