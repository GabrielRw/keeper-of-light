//! Does a background call give way while the real model reads its prompt?
//! A long prompt is sent with `generate_yielding`; the give-way check turns
//! true after 300 ms (an owner's question arriving), and the call must stop
//! well before the prompt would have been read. Fictional text only.
//!
//! cargo run --release -p pai-bootstrap --example give_way_check -- <models dir>

use std::path::Path;
use std::time::{Duration, Instant};

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::ports::{ChatMessage, GenerationOptions, InferenceModel, StreamControl};

fn main() {
    let models = std::env::args().nth(1).expect("models dir");
    let chat = LlamaChat::start(ChatSpec::qwen3_5_4b(Path::new(&models))).expect("model");
    let long = "Le jardin était calme ce matin, la pluie avait cessé. ".repeat(220);
    let messages = [ChatMessage::system("Résume."), ChatMessage::user(long)];
    let options = GenerationOptions {
        max_tokens: 32,
        ..GenerationOptions::default()
    };

    let t = Instant::now();
    let full = chat
        .generate(&messages, &options, &mut |_| StreamControl::Continue)
        .unwrap();
    println!(
        "uninterrupted: {} prompt tokens, first text after {} ms",
        full.prompt_tokens, full.time_to_first_token_ms
    );
    let _ = t;

    // A different prompt, so no prefix is reused.
    let messages = [
        ChatMessage::system("Résume en une phrase."),
        ChatMessage::user(
            "Autre jour. ".to_owned() + &"Le jardin était calme ce matin, la pluie avait cessé. ".repeat(220),
        ),
    ];
    let start = Instant::now();
    let give_way = || start.elapsed() > Duration::from_millis(300);
    let mut text = String::new();
    let stats = chat
        .generate_yielding(
            &messages,
            &options,
            &mut |p| {
                text.push_str(p);
                StreamControl::Continue
            },
            &give_way,
        )
        .unwrap();
    println!(
        "yielding: stopped={} after {} ms, {} tokens generated, text {:?}",
        stats.stopped,
        start.elapsed().as_millis(),
        stats.generated_tokens,
        text
    );

    // Then a normal call still works.
    let after = chat
        .generate(&[ChatMessage::user("Dis bonjour.")], &options, &mut |_| {
            StreamControl::Continue
        })
        .unwrap();
    println!("next call: {} tokens", after.generated_tokens);
}
