//! Transcribe 16 kHz mono 16-bit WAVs with the real model (manual check).
//! Prints one line per clip: name, clip seconds, transcription ms, text.
//!
//! cargo run -p pai-adapters-speech --release --example transcribe_wav -- \
//!     models/parakeet-tdt-0.6b-v3-int8 clip.wav [more.wav ...]

use std::time::Instant;

use pai_adapters_speech::ParakeetTranscriber;
use pai_application::ports::SpeechTranscriber;

fn read_wav(wav: &str) -> Vec<f32> {
    let bytes = std::fs::read(wav).expect("read wav");
    // Minimal PCM16 reader: find the "data" chunk.
    let pos = bytes.windows(4).position(|w| w == b"data").expect("data chunk") + 8;
    bytes[pos..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("model dir");
    let t = Instant::now();
    let model = ParakeetTranscriber::load(dir.as_ref()).expect("load");
    eprintln!("loaded {} in {:?}", model.model_id(), t.elapsed());
    for wav in args {
        let samples = read_wav(&wav);
        let t = Instant::now();
        let text = model.transcribe(&samples).expect("transcribe");
        let name = std::path::Path::new(&wav).file_stem().unwrap_or_default();
        println!(
            "{}\t{:.1}\t{}\t{text}",
            name.to_string_lossy(),
            samples.len() as f32 / 16000.0,
            t.elapsed().as_millis(),
        );
    }
}
