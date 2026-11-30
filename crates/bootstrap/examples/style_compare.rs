//! Style Studio with the demo people: the same brief, model and seed,
//! drafted three ways (ADR 0007 arms):
//!
//! - A: the brief only, no samples (the local model on its own);
//! - B: A plus the person's samples as examples;
//! - C: B plus the habits observed in those samples;
//! - D: C with the model's reasoning on (Qwen3.5 thinks first; the app
//!   turns it off for speed). The reasoning is stripped from the draft.
//!
//!   cargo run --release -p pai-bootstrap --example style_compare -- models out.json [--no-think | --only-think]
//!
//! Writes every draft with its examples, rewrites and borrowed share.
//! A throwaway library in a temp folder; nothing touches the owner's data.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::demo_profiles::AddDemoProfiles;
use pai_application::ports::{
    ChatMessage, EmbeddingModel, GenerationOptions, GenerationStats, InferenceModel, LibraryKey, ModelError,
    StreamControl, StyleRepository,
};
use pai_application::search::IndexPendingChunks;
use pai_application::style::StyleDeps;
use pai_application::style_eval::{DraftFormat, DraftInStyle};
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::agent::GrammaticalGender;
use pai_domain::privacy::PrivacyScope;
use pai_domain::search::ScopeFilter;
use pai_domain::style::StyleLabel;
use pai_domain::style_eval::{Arm, DraftBrief};
use serde_json::json;

/// (label, format, topic, key points)
const BRIEFS: &[(StyleLabel, DraftFormat, &str, &[&str])] = &[
    (
        StyleLabel::Social,
        DraftFormat::Any,
        "Working from home versus going back to the office",
        &[
            "the commute eats an hour a day",
            "but ideas come from chance meetings",
        ],
    ),
    (
        StyleLabel::Social,
        DraftFormat::Any,
        "I deleted every social app from my phone for a month",
        &[
            "I read four books",
            "I missed the group chats more than the feeds",
        ],
    ),
    (
        StyleLabel::Social,
        DraftFormat::Any,
        "Saving money while prices keep rising",
        &["small subscriptions add up", "cook at home"],
    ),
    (
        StyleLabel::Social,
        DraftFormat::Any,
        "Using AI tools at work",
        &[
            "they save time on dull tasks",
            "you still have to check everything they write",
        ],
    ),
    (
        StyleLabel::Professional,
        DraftFormat::LinkedInPost,
        "Advice for someone starting their first job",
        &[
            "show up early",
            "ask questions",
            "keep a record of what you learn",
        ],
    ),
    (
        StyleLabel::Professional,
        DraftFormat::LinkedInPost,
        "Using AI tools at work",
        &[
            "they save time on dull tasks",
            "you still have to check everything they write",
        ],
    ),
    (
        StyleLabel::Professional,
        DraftFormat::LinkedInPost,
        "We just closed our first funding round",
        &[
            "two years of building",
            "thanks to the early customers",
            "we are hiring",
        ],
    ),
];

const SEED: u32 = 7;

/// Room for the reasoning block on top of the app's draft budget.
const THINKING_TOKENS: u32 = 3000;

/// The chat model with reasoning on and a bigger token budget.
struct Thinking(Arc<dyn InferenceModel>);

impl InferenceModel for Thinking {
    fn model_id(&self) -> &str {
        self.0.model_id()
    }
    fn generate(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
    ) -> Result<GenerationStats, ModelError> {
        let mut options = options.clone();
        options.max_tokens += THINKING_TOKENS;
        self.0.generate(messages, &options, on_text)
    }
}

/// (person, label, topic, arm, draft) for one model.
#[allow(clippy::too_many_arguments)]
fn run(
    lib: &Library,
    embedder: &dyn EmbeddingModel,
    chat: &dyn InferenceModel,
    arms: &[(Arm, &str)],
    results: &mut Vec<serde_json::Value>,
    out: &str,
    model_id: &str,
) {
    let public = ScopeFilter::only([PrivacyScope::PublicContentApproved]).unwrap();
    let profiles = lib.list_profiles().unwrap();
    for (profile, _) in profiles.iter().filter(|(p, _)| p.demo_key.is_some()) {
        for (label, format, topic, points) in BRIEFS {
            let points: Vec<String> = points.iter().map(|s| (*s).to_owned()).collect();
            let brief = DraftBrief::new(topic, &points, None).unwrap();
            let drafting = DraftInStyle {
                samples: lib,
                embedder: Some(embedder),
                chat,
                gender: GrammaticalGender::Neutral,
                profile: profile.id,
            };
            for (arm, code) in arms {
                let t = Instant::now();
                let d = match drafting.draft_scoped(*arm, *label, &brief, SEED, &public, *format) {
                    Ok(d) => d,
                    Err(e) => {
                        eprintln!(
                            "{} | {:?} | {} | {} | FAILED: {e}",
                            profile.name, label, topic, code
                        );
                        results.push(json!({
                            "person": profile.name, "label": format!("{label:?}"), "topic": topic,
                            "arm": code, "error": e.to_string(), "examples": [], "text": "",
                        }));
                        continue;
                    }
                };
                eprintln!(
                    "{} | {:?} | {} | {} | {:.0} s",
                    profile.name,
                    label,
                    topic,
                    code,
                    t.elapsed().as_secs_f64()
                );
                results.push(json!({
                    "person": profile.name,
                    "label": format!("{label:?}"),
                    "topic": topic,
                    "arm": code,
                    "text": d.text,
                    "examples": d.examples.iter().map(|(_, t)| t).collect::<Vec<_>>(),
                    "rewrites": d.rewrites,
                    "drift_rewrites": d.drift_rewrites,
                    "borrowed": d.borrowed,
                    "seconds": t.elapsed().as_secs_f64(),
                }));
                let doc = json!({ "model": model_id, "seed": SEED, "drafts": results });
                std::fs::write(out, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
            }
        }
    }
}

fn main() {
    let mut a = std::env::args().skip(1);
    let models = a.next().unwrap_or_else(|| "models".into());
    let out = a.next().expect("output json");
    let models = Path::new(&models);

    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(
        &tmp.path().join("style.db"),
        &LibraryKey::from_bytes([7; 32]),
        OpenMode::CreateIfMissing,
    )
    .expect("library");
    let (clock, ids, audit) = (
        FixedClock::new(0, 0),
        SequentialIds::default(),
        RecordingAudit::default(),
    );
    let people: Vec<_> = pai_bootstrap::demo::people()
        .iter()
        .map(|b| b.person.clone())
        .collect();
    let report = AddDemoProfiles::new(StyleDeps {
        repo: &lib,
        clock: &clock,
        ids: &ids,
        audit: &audit,
    })
    .execute(&people)
    .expect("demo people");
    eprintln!(
        "{} profiles, {} samples",
        report.profiles_added, report.samples_added
    );

    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(models)).expect("bge-m3"));
    let index = IndexPendingChunks {
        vectors: &lib,
        embedder: embedder.as_ref(),
    };
    while index.execute(64).unwrap().remaining > 0 {}
    let think = !std::env::args().any(|a| a == "--no-think");
    let mut results = Vec::new();
    let only_think = std::env::args().any(|a| a == "--only-think");
    if !only_think {
        let chat: Arc<dyn InferenceModel> =
            Arc::new(LlamaChat::start(ChatSpec::qwen3_5_4b(models)).expect("Qwen3.5-4B"));
        let arms = [(Arm::A, "a"), (Arm::B, "b"), (Arm::C, "c")];
        run(
            &lib,
            embedder.as_ref(),
            chat.as_ref(),
            &arms,
            &mut results,
            &out,
            chat.model_id(),
        );
    }
    if think {
        // One model loaded at a time: the first is dropped above.
        let spec = ChatSpec {
            disable_thinking: false,
            // Room for the reasoning block next to the prompt.
            context_tokens: 16_384,
            ..ChatSpec::qwen3_5_4b(models)
        };
        let chat = Thinking(Arc::new(LlamaChat::start(spec).expect("Qwen3.5-4B thinking")));
        run(
            &lib,
            embedder.as_ref(),
            &chat,
            &[(Arm::C, "d")],
            &mut results,
            &out,
            chat.model_id(),
        );
    }
}
