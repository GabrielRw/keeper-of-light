//! # pai-adapters-speech
//!
//! Local dictation (ADR 0013): NVIDIA Parakeet TDT 0.6B, v2 (English) or v3
//! (25 European languages, French included), int8 ONNX exports, run by `parakeet-rs` on ONNX Runtime's CPU provider.
//!
//! - The model is a folder of three files (encoder, decoder/joint, vocabulary)
//!   under the app's models folder. The composition root verifies them against
//!   pinned hashes before calling [`ParakeetTranscriber::load`].
//! - Audio is borrowed for one call and dropped: nothing is written to disk.
//! - Runs in-process, no network, no server.

#![forbid(unsafe_code)]

use std::path::Path;
use std::sync::Mutex;

use pai_application::domain::speech::DICTATION_SAMPLE_RATE;
use pai_application::ports::{ModelError, SpeechTranscriber};
use parakeet_rs::{ExecutionConfig, ParakeetTDT, Transcriber};

/// Files `ParakeetTranscriber::load` needs inside the model folder.
pub const PARAKEET_FILES: [&str; 3] = [
    "encoder-model.int8.onnx",
    "decoder_joint-model.int8.onnx",
    "vocab.txt",
];

/// Threads for the encoder. Four performance cores leave room for the UI
/// and the chat model's worker.
const INTRA_THREADS: usize = 4;

pub struct ParakeetTranscriber {
    // `transcribe_samples` takes `&mut self`; one clip at a time.
    model: Mutex<ParakeetTDT>,
    /// The model folder's name, for diagnostics.
    id: String,
}

impl ParakeetTranscriber {
    /// Load the model from `dir` (a few hundred ms; ~1 GB resident).
    pub fn load(dir: &Path) -> Result<Self, ModelError> {
        for f in PARAKEET_FILES {
            if !dir.join(f).is_file() {
                return Err(ModelError::Unavailable(format!(
                    "the speech model is not installed ({f} is missing)"
                )));
            }
        }
        let env = parakeet_rs::ort::init()
            .with_name("pai-speech")
            .build()
            .map_err(|e| ModelError::Unavailable(format!("ONNX Runtime did not start: {e}")))?;
        let config = ExecutionConfig::new()
            .with_intra_threads(INTRA_THREADS)
            .with_environment(env);
        let model = ParakeetTDT::from_pretrained(dir, Some(config))
            .map_err(|e| ModelError::Unavailable(format!("the speech model did not load: {e}")))?;
        Ok(Self {
            model: Mutex::new(model),
            id: dir
                .file_name()
                .map_or_else(|| "parakeet".into(), |n| n.to_string_lossy().into_owned()),
        })
    }
}

impl SpeechTranscriber for ParakeetTranscriber {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn transcribe(&self, samples: &[f32]) -> Result<String, ModelError> {
        let mut model = self.model.lock().unwrap_or_else(|p| p.into_inner());
        let result = model
            .transcribe_samples(samples.to_vec(), DICTATION_SAMPLE_RATE, 1, None)
            .map_err(|e| ModelError::Failed(format!("transcription failed: {e}")))?;
        Ok(result.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_model_is_unavailable_not_a_panic() {
        let tmp = std::env::temp_dir().join("pai-speech-missing-model");
        let err = ParakeetTranscriber::load(&tmp).err().expect("no model there");
        assert!(matches!(err, ModelError::Unavailable(m) if m.contains("not installed")));
    }
}
