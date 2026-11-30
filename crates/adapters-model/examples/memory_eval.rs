//! Runs the memory extractor on the gold entries of an eval set and saves every
//! proposal (kept or dropped) as JSON, for `score_memories.py` to score.
//!
//!   cargo run --release -p pai-adapters-model --example memory_eval -- \
//!     models evals/journal-v1 evals/journal-v1/runs/memories-v5.json \
//!     [--model Qwen3.5-9B-Q4_K_M.gguf] [--gender feminine|masculine|neutral] [--seed 7]
//!
//! `--model` picks another chat model file in `models` (default: the app's
//! Qwen3.5-4B). `--gender` is the diarist's (journal-v1: feminine). Each
//! proposal records `who` and `status` (prompt v6) and whether the check doubts it.
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat, LlamaMemoryExtractor};
use pai_application::ports::{InferenceModel, MemoryExtractor};
use pai_domain::agent::GrammaticalGender;
use pai_domain::ids::{SegmentId, SourceId};
use pai_domain::memory::validate;
use pai_domain::time::Timestamp;
use serde_json::{Value, json};

/// Records every model call (for per-call timing in the run file).
struct Recording {
    inner: Arc<dyn InferenceModel>,
    calls: std::sync::Mutex<Vec<Value>>,
}

impl InferenceModel for Recording {
    fn model_id(&self) -> &str {
        self.inner.model_id()
    }

    fn generate(
        &self,
        messages: &[pai_application::ports::ChatMessage],
        options: &pai_application::ports::GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> pai_application::ports::StreamControl,
    ) -> Result<pai_application::ports::GenerationStats, pai_application::ports::ModelError> {
        let stats = self.inner.generate(messages, options, on_text)?;
        self.calls.lock().unwrap().push(json!({
            "prompt_tokens": stats.prompt_tokens,
            "reused": stats.reused_prompt_tokens,
            "generated": stats.generated_tokens,
            "ms": stats.total_ms,
        }));
        Ok(stats)
    }
}

fn main() {
    let mut a = std::env::args().skip(1);
    let models = a.next().unwrap_or_else(|| "models".into());
    let data = a.next().unwrap_or_else(|| "evals/journal-v1".into());
    let out = a.next().expect(
        "usage: memory_eval <models> <eval dir> <out.json> [--model file.gguf] [--gender g] [--seed n]",
    );
    let mut spec = ChatSpec::qwen3_5_4b(Path::new(&models));
    let mut gender = GrammaticalGender::Neutral;
    let mut seed = 7;
    while let Some(flag) = a.next() {
        let value = a.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--model" => {
                spec.path = Path::new(&models).join(&value);
                spec.sha256 = None;
                spec.model_id = value.trim_end_matches(".gguf").to_lowercase();
            }
            "--gender" => {
                gender = match value.as_str() {
                    "feminine" => GrammaticalGender::Feminine,
                    "masculine" => GrammaticalGender::Masculine,
                    "neutral" => GrammaticalGender::Neutral,
                    other => panic!("unknown gender {other}"),
                }
            }
            "--seed" => seed = value.parse().expect("--seed takes a number"),
            other => panic!("unknown option {other}"),
        }
    }
    let read = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(Path::new(&data).join(name)).unwrap()).unwrap()
    };
    let entries = read("entries.json");
    let gold = read("memories.json");
    let ids: Vec<&str> = gold["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["entry"].as_str().unwrap())
        .collect();

    let recorder = Arc::new(Recording {
        inner: Arc::new(LlamaChat::start(spec).unwrap()),
        calls: std::sync::Mutex::new(Vec::new()),
    });
    let chat: Arc<dyn InferenceModel> = recorder.clone();
    let x = LlamaMemoryExtractor::new(chat)
        .with_gender(gender)
        .with_seed(seed);
    let nil = (
        SourceId::from_uuid(uuid::Uuid::nil()),
        SegmentId::from_uuid(uuid::Uuid::nil()),
    );
    let t0 = Instant::now();
    let mut results = Vec::new();
    for id in &ids {
        let e = entries
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == *id)
            .unwrap_or_else(|| panic!("{id} is not in entries.json"));
        let text = e["text"].as_str().unwrap();
        let t = Instant::now();
        let raw = x.propose_and_check(text, Timestamp::new(0, 0).unwrap());
        let seconds = t.elapsed().as_secs_f64();
        let mut proposals = Vec::new();
        let error = match raw {
            Err(err) => Some(err.to_string()),
            Ok(raw) => {
                for proposal in raw {
                    let Some(r) = proposal.candidate else {
                        // About someone else: no statement, not a memory.
                        proposals.push(json!({"who": proposal.who, "quote": proposal.quote, "kept": false, "other": true}));
                        continue;
                    };
                    let mut p = json!({
                        "kind": r.kind,
                        "statement": r.statement,
                        "quote": r.quote,
                        "who": proposal.who,
                        "status": proposal.status,
                        "doubted": r.doubted,
                    });
                    match validate(&r, text, nil.0, nil.1, Timestamp::new(0, 0).unwrap()) {
                        Ok((_, _, span)) => {
                            p["kept"] = json!(true);
                            // Character offsets, so the scorer can compare spans.
                            p["start"] = json!(text[..span.byte_start].chars().count());
                            p["end"] = json!(text[..span.byte_end].chars().count());
                        }
                        Err(why) => {
                            p["kept"] = json!(false);
                            p["dropped_because"] = json!(why.to_string());
                        }
                    }
                    proposals.push(p);
                }
                None
            }
        };
        eprintln!("{id}: {} proposals, {seconds:.1}s", proposals.len());
        let calls: Vec<Value> = std::mem::take(&mut *recorder.calls.lock().unwrap());
        results.push(
            json!({"entry": id, "seconds": seconds, "error": error, "proposals": proposals, "calls": calls}),
        );
    }
    let run = json!({
        "extractor": x.extractor_id(),
        "seed": seed,
        "total_seconds": t0.elapsed().as_secs_f64(),
        "entries": results,
    });
    if let Some(dir) = Path::new(&out).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(&out, serde_json::to_string_pretty(&run).unwrap() + "\n").unwrap();
    eprintln!("wrote {out}");
}
