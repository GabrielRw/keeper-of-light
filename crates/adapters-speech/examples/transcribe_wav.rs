//! Transcribe a 16 kHz mono 16-bit WAV with the real model (manual check).
//!
//! cargo run -p pai-adapters-speech --release --example transcribe_wav -- \
//!     models/parakeet-tdt-0.6b-v2-int8 clip.wav

use std::time::Instant;

use pai_adapters_speech::ParakeetTranscriber;
use pai_application::ports::SpeechTranscriber;

fn main() {
    let mut args = std::env::args().skip(1);
    let (dir, wav) = (args.next().expect("model dir"), args.next().expect("wav file"));
    let bytes = std::fs::read(&wav).expect("read wav");
    // Minimal PCM16 reader: find the "data" chunk.
    let pos = bytes.windows(4).position(|w| w == b"data").expect("data chunk") + 8;
    let samples: Vec<f32> = bytes[pos..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect();
    let t = Instant::now();
    let model = ParakeetTranscriber::load(dir.as_ref()).expect("load");
    eprintln!("loaded in {:?}", t.elapsed());
    let t = Instant::now();
    let text = model.transcribe(&samples).expect("transcribe");
    eprintln!(
        "{:.1} s of audio in {:?}",
        samples.len() as f32 / 16000.0,
        t.elapsed()
    );
    println!("{text}");
}
