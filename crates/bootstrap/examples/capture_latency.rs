//! Measures how long saving a journal entry takes (dev library in a temp dir).
//! Run: cargo run --release -p pai-bootstrap --example capture_latency
use std::time::Instant;

use pai_bootstrap::{ChatChoice, Container, EmbedderChoice, HostContext, SpeechChoice};

fn main() {
    let tmp = std::env::temp_dir().join(format!("pai-latency-{}", std::process::id()));
    let c = Container::init(HostContext {
        app_name: "latency".into(),
        app_version: "0".into(),
        app_id: "com.personalai.latency".into(),
        host_name: "example".into(),
        host_version: "0".into(),
        default_app_data_dir: tmp.join("data"),
        config_dir: tmp.join("config"),
        dev_mode: true,
        embedder: EmbedderChoice::Disabled,
        chat: ChatChoice::Disabled,
        speech: SpeechChoice::Disabled,
    })
    .unwrap();
    let mut ms: Vec<f64> = (0..50)
        .map(|i| {
            let t = Instant::now();
            c.capture_journal_entry(&format!("Entrée {i}. {}", "Une phrase. ".repeat(40)))
                .unwrap();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "capture latency over 50 saves: median {:.1} ms, p90 {:.1} ms, max {:.1} ms",
        ms[25], ms[45], ms[49]
    );
    drop(c);
    let _ = std::fs::remove_dir_all(tmp);
}
