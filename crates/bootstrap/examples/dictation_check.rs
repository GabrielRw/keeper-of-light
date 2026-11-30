//! Dictation through the whole backend (ADR 0013): the container verifies the
//! installed Parakeet files, loads the model on demand and transcribes a clip.
//!
//! Needs `<app-data>/models/parakeet-tdt-0.6b-v2-int8/` (link the project's
//! `models/` copy). The clip is a 16 kHz mono 16-bit WAV, e.g.
//! `say -v Samantha -o clip.wav --file-format=WAVE --data-format=LEI16@16000 "…"`.
//!
//! cargo run --release -p pai-bootstrap --example dictation_check -- <app-data> clip.wav

use std::time::Instant;

use pai_bootstrap::{ChatChoice, Container, EmbedderChoice, HostContext, SpeechChoice};

fn main() {
    let mut args = std::env::args().skip(1);
    let (app_data, wav) = (args.next().expect("app-data dir"), args.next().expect("wav file"));
    let app_data = std::path::PathBuf::from(app_data);
    let c = Container::init(HostContext {
        app_name: "dictation-check".into(),
        app_version: "0".into(),
        app_id: "com.personalai.dictation-check".into(),
        host_name: "example".into(),
        host_version: "0".into(),
        default_app_data_dir: app_data.clone(),
        config_dir: app_data.join("config"),
        dev_mode: true,
        embedder: EmbedderChoice::Disabled,
        chat: ChatChoice::Disabled,
        speech: SpeechChoice::Default,
    })
    .unwrap();
    println!("status before: {:?}", c.dictation_status());

    let bytes = std::fs::read(&wav).expect("read wav");
    let pos = bytes.windows(4).position(|w| w == b"data").expect("data chunk") + 8;
    let samples: Vec<f32> = bytes[pos..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect();

    let t = Instant::now();
    c.dictation_warm_up().expect("warm up");
    println!("warm-up (verify + load): {:?}", t.elapsed());
    let t = Instant::now();
    let d = c.transcribe_dictation(&samples).expect("transcribe");
    println!("{} ms of audio in {:?}", d.duration_ms, t.elapsed());
    println!("status after: {:?}", c.dictation_status());
    println!("text: {}", d.text);
}
