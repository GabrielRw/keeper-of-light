//! Reference notes (ADR 0022): copies of notes the owner keeps elsewhere,
//! such as an Obsidian vault, brought in by a plugin.
//!
//! A note is not a journal entry. It shows what the owner saved, and it may
//! be someone else's text. Notes therefore have their own store and index:
//! they never reach journal search, memories, the calendar or writing styles.

use crate::ids::NoteId;
use crate::privacy::Authorship;

pub const MAX_NOTE_CHARS: usize = 100_000;
pub const MAX_NOTE_PATH_CHARS: usize = 1_000;
pub const MAX_NOTE_TITLE_CHARS: usize = 300;
/// Most notes in one `notes.save` call.
pub const MAX_NOTES_PER_CALL: usize = 100;
/// Most paths in one call.
pub const MAX_PATHS_PER_CALL: usize = 50_000;
/// Most notes one plugin may keep.
pub const MAX_NOTES: usize = 20_000;

/// A note as a plugin hands it over. `path` names it within the plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteInput {
    pub path: String,
    pub title: String,
    pub text: String,
    /// Who wrote it, as far as the owner said: `User` only when they did.
    pub author: Authorship,
    /// Last edit, Unix ms (UTC).
    pub modified_ms: Option<i64>,
}

impl NoteInput {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !valid_note_path(&self.path) {
            return Err("a note needs a path of at most 1000 characters");
        }
        if self.title.trim().is_empty() || self.title.chars().count() > MAX_NOTE_TITLE_CHARS {
            return Err("a note needs a title of at most 300 characters");
        }
        if self.text.trim().is_empty() || self.text.chars().count() > MAX_NOTE_CHARS {
            return Err("a note is empty or too long");
        }
        Ok(())
    }
}

pub fn valid_note_path(path: &str) -> bool {
    !path.is_empty() && path.chars().count() <= MAX_NOTE_PATH_CHARS && !path.contains('\0')
}

/// A stored note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceNote {
    pub id: NoteId,
    pub path: String,
    pub title: String,
    pub text: String,
    pub author: Authorship,
    pub modified_ms: Option<i64>,
}

/// What a save did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoteChanges {
    pub added: u32,
    pub updated: u32,
    /// Same text under a new path: renamed or moved, nothing re-indexed.
    pub moved: u32,
    pub unchanged: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_needs_a_path_a_title_and_text() {
        let good = NoteInput {
            path: "Ideas/On anger.md".into(),
            title: "On anger".into(),
            text: "A short madness.".into(),
            author: Authorship::Unknown,
            modified_ms: None,
        };
        assert!(good.validate().is_ok());
        for bad in [
            NoteInput {
                path: String::new(),
                ..good.clone()
            },
            NoteInput {
                path: "x".repeat(MAX_NOTE_PATH_CHARS + 1),
                ..good.clone()
            },
            NoteInput {
                title: "  ".into(),
                ..good.clone()
            },
            NoteInput {
                text: "\n".into(),
                ..good.clone()
            },
            NoteInput {
                text: "é".repeat(MAX_NOTE_CHARS + 1),
                ..good.clone()
            },
        ] {
            assert!(bad.validate().is_err());
        }
    }
}
