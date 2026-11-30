//! Dictation into the journal editor (ADR 0013).
//!
//! The transcript is returned to the editor, not saved: the owner reads and
//! edits it, then saves it like typed text (`CaptureJournalEntry`), so it is
//! ordinary owner-authored journal text. Audio is never stored.

use pai_domain::speech::{clean_transcript, dictation_duration_ms, validate_dictation_audio};

use crate::AppError;
use crate::ports::{ModelError, SpeechTranscriber};

/// What the editor receives. `text` may be empty when nothing was heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dictation {
    pub text: String,
    pub duration_ms: u64,
}

pub struct TranscribeDictation<'a> {
    transcriber: &'a dyn SpeechTranscriber,
}

impl<'a> TranscribeDictation<'a> {
    pub fn new(transcriber: &'a dyn SpeechTranscriber) -> Self {
        Self { transcriber }
    }

    /// `samples`: 16 kHz mono, `[-1, 1]`.
    pub fn execute(&self, samples: &[f32]) -> Result<Dictation, AppError> {
        validate_dictation_audio(samples)?;
        let raw = self.transcriber.transcribe(samples).map_err(|e| match e {
            ModelError::Unavailable(m) | ModelError::Failed(m) | ModelError::TooLong(m) => {
                AppError::ModelUnavailable(m)
            }
        })?;
        Ok(Dictation {
            text: clean_transcript(&raw),
            duration_ms: dictation_duration_ms(samples),
        })
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::DomainError;
    use pai_domain::speech::DICTATION_SAMPLE_RATE;

    use super::*;
    use crate::testing::FakeTranscriber;

    fn clip(seconds: usize) -> Vec<f32> {
        vec![0.1; seconds * DICTATION_SAMPLE_RATE as usize]
    }

    #[test]
    fn returns_cleaned_text_and_duration() {
        let fake = FakeTranscriber::saying("  I walked to the   market.\n");
        let out = TranscribeDictation::new(&fake).execute(&clip(2)).unwrap();
        assert_eq!(out.text, "I walked to the market.");
        assert_eq!(out.duration_ms, 2000);
        assert_eq!(fake.calls(), vec![2 * DICTATION_SAMPLE_RATE as usize]);
    }

    #[test]
    fn invalid_audio_never_reaches_the_model() {
        let fake = FakeTranscriber::saying("x");
        let err = TranscribeDictation::new(&fake).execute(&[0.0; 10]).unwrap_err();
        assert!(matches!(
            err,
            AppError::InvalidInput(DomainError::InvalidDictation(_))
        ));
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn model_failure_is_reported_as_unavailable() {
        let fake = FakeTranscriber::failing("speech model is not installed");
        let err = TranscribeDictation::new(&fake).execute(&clip(1)).unwrap_err();
        assert_eq!(
            err,
            AppError::ModelUnavailable("speech model is not installed".into())
        );
    }

    #[test]
    fn silence_gives_empty_text_not_an_error() {
        let fake = FakeTranscriber::saying("");
        let out = TranscribeDictation::new(&fake).execute(&clip(1)).unwrap();
        assert_eq!(out.text, "");
    }
}
