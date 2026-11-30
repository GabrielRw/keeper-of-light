//! Dictation rules (ADR 0013): what audio a transcriber accepts, and how its
//! raw output becomes text the owner can edit before saving.
//!
//! Dictated text is the owner's own words. It goes into the editor like typed
//! text, so the normal journal rules (and memory path) apply once it is saved.
//! Audio is never stored; nothing here keeps it.

use crate::error::DomainError;

/// The only sample rate the transcriber takes: the frontend resamples to it.
pub const DICTATION_SAMPLE_RATE: u32 = 16_000;
/// Shorter clips are a mis-click, not speech.
pub const MIN_DICTATION_MS: u32 = 250;
/// One recording is at most five minutes: the encoder's memory grows with the
/// clip, and a journal paragraph rarely takes longer to say.
pub const MAX_DICTATION_SECONDS: u32 = 300;

/// Checks a clip of 16 kHz mono samples before it reaches a model.
pub fn validate_dictation_audio(samples: &[f32]) -> Result<(), DomainError> {
    let min = (DICTATION_SAMPLE_RATE as usize * MIN_DICTATION_MS as usize) / 1000;
    let max = DICTATION_SAMPLE_RATE as usize * MAX_DICTATION_SECONDS as usize;
    if samples.len() < min {
        return Err(DomainError::InvalidDictation("the recording is too short"));
    }
    if samples.len() > max {
        return Err(DomainError::InvalidDictation(
            "a recording is limited to five minutes",
        ));
    }
    if samples.iter().any(|s| !s.is_finite()) {
        return Err(DomainError::InvalidDictation("the recording is not valid audio"));
    }
    Ok(())
}

/// Duration of a 16 kHz clip, in milliseconds.
pub fn dictation_duration_ms(samples: &[f32]) -> u64 {
    samples.len() as u64 * 1000 / u64::from(DICTATION_SAMPLE_RATE)
}

/// Raw model output → editor text: whitespace collapsed to single spaces and
/// trimmed. Line breaks are the owner's to add; the model has none to give.
pub fn clean_transcript(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: f32) -> Vec<f32> {
        vec![0.0; (s * DICTATION_SAMPLE_RATE as f32) as usize]
    }

    #[test]
    fn accepts_a_normal_clip() {
        assert!(validate_dictation_audio(&secs(3.0)).is_ok());
        assert_eq!(dictation_duration_ms(&secs(3.0)), 3000);
    }

    #[test]
    fn rejects_too_short_too_long_and_garbage() {
        assert!(validate_dictation_audio(&secs(0.1)).is_err());
        assert!(validate_dictation_audio(&[]).is_err());
        assert!(validate_dictation_audio(&secs(MAX_DICTATION_SECONDS as f32 + 1.0)).is_err());
        let mut bad = secs(1.0);
        bad[10] = f32::NAN;
        assert!(validate_dictation_audio(&bad).is_err());
    }

    #[test]
    fn cleans_whitespace_only() {
        assert_eq!(
            clean_transcript("  Hello   world.\n Today "),
            "Hello world. Today"
        );
        assert_eq!(clean_transcript("   "), "");
    }
}
