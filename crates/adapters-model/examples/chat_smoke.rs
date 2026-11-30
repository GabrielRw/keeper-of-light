//! Smoke test for the chat adapter on the real model.
//!
//!   cargo run --release -p pai-adapters-model --example chat_smoke -- models
//!
//! Prints the streamed answer, timing, and checks that stopping mid-answer works.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "models".into());
    let t = Instant::now();
    let chat = LlamaChat::start(ChatSpec::qwen3_5_4b(Path::new(&dir))).expect("model loads");
    println!("[load] {:.1}s", t.elapsed().as_secs_f64());

    let messages = [
        ChatMessage::system(
            "Tu es l'assistant personnel de l'utilisateur. Réponds en français, tutoie-le, \
             et accorde au masculin quand tu parles de lui. Sois bref.",
        ),
        ChatMessage::user("J'ai mal dormi trois nuits de suite. Un conseil en deux phrases ?"),
    ];
    let mut out = std::io::stdout();
    let stats = chat
        .generate(&messages, &GenerationOptions::default(), &mut |text| {
            print!("{text}");
            out.flush().ok();
            StreamControl::Continue
        })
        .expect("generation works");
    println!(
        "\n[stats] prompt {} tok, generated {} tok, TTFT {} ms, total {} ms, {:.1} tok/s",
        stats.prompt_tokens,
        stats.generated_tokens,
        stats.time_to_first_token_ms,
        stats.total_ms,
        stats.generated_tokens as f64
            / ((stats.total_ms - stats.time_to_first_token_ms).max(1) as f64 / 1000.0)
    );

    // Stop after ~10 pieces: the adapter must end early and report it.
    let mut pieces = 0;
    let stopped = chat
        .generate(
            &[ChatMessage::user("Raconte une longue histoire sur la mer.")],
            &GenerationOptions::default(),
            &mut |_| {
                pieces += 1;
                if pieces >= 10 {
                    StreamControl::Stop
                } else {
                    StreamControl::Continue
                }
            },
        )
        .expect("generation works");
    println!(
        "[stop] stopped={} after {} tokens",
        stopped.stopped, stopped.generated_tokens
    );
    assert!(stopped.stopped && stopped.generated_tokens < 20);
}
