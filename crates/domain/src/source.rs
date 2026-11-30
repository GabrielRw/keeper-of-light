//! Sources and segments: the stored originals everything else points back to
//! (ARCHITECTURE.md §9 "Sources", invariant 11).

use std::str::FromStr;

use sha2::{Digest, Sha256};

use crate::DomainError;
use crate::ids::{SegmentId, SourceId};
use crate::privacy::{Authorship, PrivacyScope};
use crate::time::Timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    JournalEntry,
    /// A text imported into Style Studio (ADR 0006).
    WritingSample,
}

impl SourceKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::JournalEntry => "journal_entry",
            Self::WritingSample => "writing_sample",
        }
    }
}

impl FromStr for SourceKind {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "journal_entry" => Ok(Self::JournalEntry),
            "writing_sample" => Ok(Self::WritingSample),
            other => Err(DomainError::UnknownValue {
                kind: "source kind",
                value: other.to_owned(),
            }),
        }
    }
}

/// Lifecycle of the processing done *after* the original is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingStatus {
    /// The original is stored. Nothing derived yet.
    Captured,
}

impl ProcessingStatus {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Captured => "captured",
        }
    }
}

impl FromStr for ProcessingStatus {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "captured" => Ok(Self::Captured),
            other => Err(DomainError::UnknownValue {
                kind: "processing status",
                value: other.to_owned(),
            }),
        }
    }
}

/// SHA-256 of the original content, hex-encoded. Used to detect duplicates
/// and to prove an original was not altered.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContentHash(String);

impl ContentHash {
    pub fn of_text(text: &str) -> Self {
        let digest = Sha256::digest(text.as_bytes());
        Self(digest.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Wrap a stored hash. Must be 64 lowercase hex characters.
    pub fn from_hex(hex: &str) -> Result<Self, DomainError> {
        if hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Ok(Self(hex.to_owned()))
        } else {
            Err(DomainError::UnknownValue {
                kind: "content hash",
                value: hex.to_owned(),
            })
        }
    }

    pub fn as_hex(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: SourceId,
    pub kind: SourceKind,
    pub content_hash: ContentHash,
    pub imported_at: Timestamp,
    pub author: Authorship,
    pub processing_status: ProcessingStatus,
    /// Who may use this source and everything derived from it. The single
    /// authoritative copy of the scope (2026-11-16 review).
    pub scope: PrivacyScope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSegment {
    pub id: SegmentId,
    pub source_id: SourceId,
    pub index: u32,
    pub text: String,
    pub actual_author: Authorship,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_sha256_hex() {
        assert_eq!(
            ContentHash::of_text("abc").as_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let h = ContentHash::of_text("Noël à la forêt");
        assert_eq!(ContentHash::from_hex(h.as_hex()), Ok(h));
        assert!(ContentHash::from_hex("XYZ").is_err());
    }
}
