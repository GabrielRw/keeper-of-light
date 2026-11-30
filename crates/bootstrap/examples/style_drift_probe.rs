//! Calibrate the meaning-level drift check on a blind-trial transcript
//! (`style_judge … show` output) with the real bge-m3 model.
//!
//!   CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true \
//!   cargo run --release -p pai-bootstrap --example style_drift_probe -- \
//!       <root> <transcript> <models-folder> [label]
//!
//! For every draft it re-creates the examples the draft was shown (same
//! retrieval, same excerpts) and prints, per sentence, its best cosine to the
//! brief and to an example sentence, and whether the rule marks it borrowed.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use pai_adapters_model::{EmbedderSpec, LlamaEmbedder};
use pai_application::style_eval::sentence_meaning;
use pai_bootstrap::{ChatChoice, Container, EmbedderChoice, HostContext, SemanticStatus, SpeechChoice};
use pai_domain::style::StyleLabel;
use pai_domain::style_eval::{
    DraftBrief, EXAMPLE_EXCERPT_WORDS, EXAMPLES_PER_DRAFT, example_excerpt, off_brief_sentences,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || !cfg!(debug_assertions) {
        eprintln!("usage: style_drift_probe <root> <transcript> <models-folder> [label] (dev mode build)");
        std::process::exit(2);
    }
    let root = PathBuf::from(&args[1]);
    let transcript = std::fs::read_to_string(&args[2]).expect("transcript");
    let models = PathBuf::from(&args[3]);
    let label: StyleLabel = args
        .get(4)
        .map_or(StyleLabel::Essays, |l| l.parse().expect("label"));

    let c = Container::init(HostContext {
        app_name: "Keeper of Light AI".into(),
        app_version: "probe".into(),
        app_id: "com.personalai.style-demo".into(),
        host_name: "style_drift_probe".into(),
        host_version: "0".into(),
        default_app_data_dir: root.join("app-data"),
        config_dir: root.join("config"),
        dev_mode: true,
        embedder: EmbedderChoice::Default,
        chat: ChatChoice::Disabled,
        speech: SpeechChoice::Disabled,
    })
    .expect("container");
    let deadline = Instant::now() + Duration::from_secs(180);
    while !matches!(c.search_status().semantic, SemanticStatus::Ready { .. }) {
        assert!(Instant::now() < deadline, "meaning search did not become ready");
        std::thread::sleep(Duration::from_millis(200));
    }
    let embedder = LlamaEmbedder::start(EmbedderSpec::bge_m3(&models)).expect("bge-m3");

    for block in transcript.split("==================== TRIAL").skip(1) {
        let id = block.lines().next().unwrap_or_default().trim();
        let brief_text = block
            .split("---- BRIEF")
            .nth(1)
            .and_then(|b| b.split("---- ORIGINAL").next())
            .unwrap_or_default();
        let mut lines = brief_text.lines().map(str::trim).filter(|l| !l.is_empty());
        let topic = lines.next().unwrap_or_default().to_owned();
        let points: Vec<String> = lines.map(str::to_owned).collect();
        let brief = DraftBrief::new(&topic, &points, None).expect("brief");

        let query: String = brief.full_text().chars().take(300).collect();
        let found = c
            .find_style_examples(
                pai_domain::ids::WritingProfileId::DEFAULT,
                &query,
                label,
                EXAMPLES_PER_DRAFT,
            )
            .expect("examples");
        let excerpts: Vec<String> = found
            .examples
            .iter()
            .map(|e| {
                let full = c.get_writing_sample(e.sample.id).expect("sample").text;
                example_excerpt(&full, EXAMPLE_EXCERPT_WORDS)
            })
            .collect();
        let shown: Vec<&str> = excerpts.iter().map(String::as_str).collect();

        println!("\n==== TRIAL {id}");
        let drafts = block.split("---- ORIGINAL").nth(1).unwrap_or_default();
        for (n, draft) in drafts.split("---- DRAFT ").skip(1).enumerate() {
            let text: String = draft.lines().skip(1).collect::<Vec<_>>().join("\n");
            let scores = sentence_meaning(&embedder, &text, &brief, &shown).expect("scores");
            let lexical = off_brief_sentences(&text, &brief).0;
            let borrowed = scores.iter().filter(|s| s.borrowed()).count();
            println!("-- draft {} : {borrowed}/{} borrowed", n + 1, scores.len());
            for s in &scores {
                let start: String = s.sentence.chars().take(70).collect();
                println!(
                    "   brief {:.2}  example {:.2}  {}{} | {start}",
                    s.to_brief,
                    s.to_example,
                    if s.borrowed() { "B" } else { " " },
                    if lexical.contains(&s.sentence) { "L" } else { " " },
                );
            }
        }
    }
}
