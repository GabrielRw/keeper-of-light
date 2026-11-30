//! Journal capture (PRODUCT_SPEC.md §3.1, ARCHITECTURE.md §10).
//!
//! Capturing an entry produces four records that are stored together:
//! the [`Source`] (the original), its [`SourceSegment`] (the text), the
//! [`JournalEntry`] and its first [`ConversationTurn`].
//!
//! A guided answer (ADR 0008) adds the question it answers as a second,
//! AI-authored segment and turn. That segment is never chunked, so search
//! and memory extraction only ever see the user's words.

use std::str::FromStr;

use crate::DomainError;
use crate::chunk::{Chunk, chunk_text};
use crate::ids::{JournalEntryId, JournalSessionId, SegmentId, SourceId, TurnId};
use crate::privacy::{Authorship, ChangeOrigin, PrivacyScope, change_scope};
use crate::source::{ContentHash, ProcessingStatus, Source, SourceKind, SourceSegment};
use crate::time::{LocalDate, Timestamp};

/// Upper bound for a single typed entry (~a long essay). Longer material is
/// a file import, not a journal entry.
pub const MAX_ENTRY_CHARS: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Text,
    /// An answer to a guided-journal question (ADR 0008).
    Guided,
}

impl EntryKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Guided => "guided",
        }
    }
}

impl FromStr for EntryKind {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "text" => Ok(Self::Text),
            "guided" => Ok(Self::Guided),
            other => Err(DomainError::UnknownValue {
                kind: "entry kind",
                value: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    User,
    /// The app or its model (a guided-journal question).
    Assistant,
}

impl Speaker {
    pub const fn code(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

impl FromStr for Speaker {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "user" => Ok(Self::User),
            "assistant" => Ok(Self::Assistant),
            other => Err(DomainError::UnknownValue {
                kind: "speaker",
                value: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub id: JournalEntryId,
    pub source_id: SourceId,
    pub created_at: Timestamp,
    pub kind: EntryKind,
    pub scope: PrivacyScope,
    pub processing_status: ProcessingStatus,
    /// The guided-journal sitting this entry belongs to, if any.
    pub session_id: Option<JournalSessionId>,
}

impl JournalEntry {
    /// The calendar day the user wrote this, in their timezone at the time.
    pub fn local_date(&self) -> LocalDate {
        self.created_at.local_date()
    }

    /// Change visibility, enforcing that only the user can widen it.
    pub fn set_scope(&mut self, to: PrivacyScope, origin: ChangeOrigin) -> Result<(), DomainError> {
        self.scope = change_scope(self.scope, to, origin)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationTurn {
    pub id: TurnId,
    pub entry_id: JournalEntryId,
    pub speaker: Speaker,
    pub created_at: Timestamp,
    pub segment_id: SegmentId,
}

/// Fresh ids for one capture, provided by the caller (an id-generator port).
#[derive(Debug, Clone, Copy)]
pub struct CaptureIds {
    pub source: SourceId,
    pub segment: SegmentId,
    pub entry: JournalEntryId,
    pub turn: TurnId,
}

/// Ids for the question part of a guided answer.
#[derive(Debug, Clone, Copy)]
pub struct PromptIds {
    pub segment: SegmentId,
    pub turn: TurnId,
}

/// The question a guided answer responds to: an AI-authored segment (never
/// chunked) and the assistant turn that asked it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedPrompt {
    pub segment: SourceSegment,
    pub turn: ConversationTurn,
}

/// Everything one capture creates. Persist it atomically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedEntry {
    pub source: Source,
    pub segment: SourceSegment,
    /// Retrieval units derived from the segment, saved in the same transaction.
    pub chunks: Vec<Chunk>,
    pub entry: JournalEntry,
    pub turn: ConversationTurn,
    /// The question, for a guided answer that had one.
    pub prompt: Option<CapturedPrompt>,
}

/// Capture a typed journal entry.
///
/// Rules:
/// - The text is kept exactly as written (only checked, never rewritten).
/// - It must contain something other than whitespace and stay under
///   [`MAX_ENTRY_CHARS`].
/// - It is authored by the user and starts **Private Only**.
pub fn capture_text_entry(text: &str, now: Timestamp, ids: CaptureIds) -> Result<CapturedEntry, DomainError> {
    check_text(text)?;
    Ok(build(text, now, ids, EntryKind::Text, None))
}

/// The question shown to the user, and when it was shown.
#[derive(Debug, Clone, Copy)]
pub struct AskedQuestion<'a> {
    pub text: &'a str,
    pub asked_at: Timestamp,
}

/// Longest question stored with an answer (characters).
pub const MAX_QUESTION_CHARS: usize = 600;

/// Capture an answer written in the guided journal (ADR 0008).
///
/// The answer follows the same rules as a typed entry. The question, if
/// any, is stored beside it as `ai_generated`, with no chunks: it is never
/// searched, never extracted from and never counted as the user's writing.
pub fn capture_guided_answer(
    answer: &str,
    question: Option<AskedQuestion<'_>>,
    session: JournalSessionId,
    now: Timestamp,
    ids: CaptureIds,
    prompt_ids: PromptIds,
) -> Result<CapturedEntry, DomainError> {
    check_text(answer)?;
    let mut captured = build(answer, now, ids, EntryKind::Guided, Some(session));
    if let Some(q) = question {
        let text = q.text.trim();
        let chars = text.chars().count();
        if chars > MAX_QUESTION_CHARS {
            return Err(DomainError::EntryTooLong {
                max: MAX_QUESTION_CHARS,
                actual: chars,
            });
        }
        if !text.is_empty() {
            captured.prompt = Some(CapturedPrompt {
                segment: SourceSegment {
                    id: prompt_ids.segment,
                    source_id: ids.source,
                    index: 1,
                    text: text.to_owned(),
                    actual_author: Authorship::AiGenerated,
                },
                turn: ConversationTurn {
                    id: prompt_ids.turn,
                    entry_id: ids.entry,
                    speaker: Speaker::Assistant,
                    created_at: q.asked_at,
                    segment_id: prompt_ids.segment,
                },
            });
        }
    }
    Ok(captured)
}

fn check_text(text: &str) -> Result<(), DomainError> {
    if text.trim().is_empty() {
        return Err(DomainError::EmptyEntry);
    }
    let chars = text.chars().count();
    if chars > MAX_ENTRY_CHARS {
        return Err(DomainError::EntryTooLong {
            max: MAX_ENTRY_CHARS,
            actual: chars,
        });
    }
    Ok(())
}

fn build(
    text: &str,
    now: Timestamp,
    ids: CaptureIds,
    kind: EntryKind,
    session_id: Option<JournalSessionId>,
) -> CapturedEntry {
    let scope = PrivacyScope::PrivateOnly;
    CapturedEntry {
        source: Source {
            id: ids.source,
            kind: SourceKind::JournalEntry,
            content_hash: ContentHash::of_text(text),
            imported_at: now,
            author: Authorship::User,
            processing_status: ProcessingStatus::Captured,
            scope,
        },
        chunks: chunk_text(text),
        segment: SourceSegment {
            id: ids.segment,
            source_id: ids.source,
            index: 0,
            text: text.to_owned(),
            actual_author: Authorship::User,
        },
        entry: JournalEntry {
            id: ids.entry,
            source_id: ids.source,
            created_at: now,
            kind,
            scope,
            processing_status: ProcessingStatus::Captured,
            session_id,
        },
        turn: ConversationTurn {
            id: ids.turn,
            entry_id: ids.entry,
            speaker: Speaker::User,
            created_at: now,
            segment_id: ids.segment,
        },
        prompt: None,
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn ids() -> CaptureIds {
        CaptureIds {
            source: SourceId::from_uuid(Uuid::from_u128(1)),
            segment: SegmentId::from_uuid(Uuid::from_u128(2)),
            entry: JournalEntryId::from_uuid(Uuid::from_u128(3)),
            turn: TurnId::from_uuid(Uuid::from_u128(4)),
        }
    }

    fn now() -> Timestamp {
        Timestamp::new(1_794_823_200_000, 60).unwrap()
    }

    #[test]
    fn new_entry_is_private_and_user_authored() {
        let c = capture_text_entry("Mal dormi, trop de café.", now(), ids()).unwrap();
        assert_eq!(c.entry.scope, PrivacyScope::PrivateOnly);
        assert_eq!(c.source.scope, PrivacyScope::PrivateOnly);
        assert_eq!(c.chunks.len(), 1);
        assert_eq!(c.chunks[0].text, "Mal dormi, trop de café.");
        assert_eq!(c.source.author, Authorship::User);
        assert_eq!(c.segment.actual_author, Authorship::User);
        assert_eq!(c.turn.speaker, Speaker::User);
    }

    #[test]
    fn original_text_is_kept_exactly_and_everything_links_up() {
        let text = "  Première ligne\n\nDeuxième ligne avec espaces   ";
        let c = capture_text_entry(text, now(), ids()).unwrap();
        assert_eq!(c.segment.text, text);
        assert_eq!(c.source.content_hash, ContentHash::of_text(text));
        assert_eq!(c.segment.source_id, c.source.id);
        assert_eq!(c.entry.source_id, c.source.id);
        assert_eq!(c.turn.entry_id, c.entry.id);
        assert_eq!(c.turn.segment_id, c.segment.id);
    }

    #[test]
    fn empty_or_whitespace_entries_are_rejected() {
        for text in ["", "   ", "\n\t "] {
            assert_eq!(
                capture_text_entry(text, now(), ids()),
                Err(DomainError::EmptyEntry)
            );
        }
    }

    #[test]
    fn overlong_entries_are_rejected_by_characters_not_bytes() {
        let ok = "é".repeat(MAX_ENTRY_CHARS);
        assert!(capture_text_entry(&ok, now(), ids()).is_ok());
        let too_long = "é".repeat(MAX_ENTRY_CHARS + 1);
        assert!(matches!(
            capture_text_entry(&too_long, now(), ids()),
            Err(DomainError::EntryTooLong { .. })
        ));
    }

    #[test]
    fn only_the_user_can_widen_an_entry() {
        let mut entry = capture_text_entry("x", now(), ids()).unwrap().entry;
        assert!(
            entry
                .set_scope(PrivacyScope::PersonalAgent, ChangeOrigin::System)
                .is_err()
        );
        assert_eq!(entry.scope, PrivacyScope::PrivateOnly);
        entry
            .set_scope(PrivacyScope::PersonalAgent, ChangeOrigin::User)
            .unwrap();
        assert_eq!(entry.scope, PrivacyScope::PersonalAgent);
    }

    fn prompt_ids() -> PromptIds {
        PromptIds {
            segment: SegmentId::from_uuid(Uuid::from_u128(5)),
            turn: TurnId::from_uuid(Uuid::from_u128(6)),
        }
    }

    #[test]
    fn guided_answer_keeps_the_question_apart_and_ai_authored() {
        let session = JournalSessionId::from_uuid(Uuid::from_u128(9));
        let asked_at = Timestamp::new(1_794_823_100_000, 60).unwrap();
        let q = AskedQuestion {
            text: "  Qu'est-ce qui te préoccupe ?  ",
            asked_at,
        };
        let c = capture_guided_answer("Le dossier Martin.", Some(q), session, now(), ids(), prompt_ids())
            .unwrap();
        assert_eq!(c.entry.kind, EntryKind::Guided);
        assert_eq!(c.entry.session_id, Some(session));
        // The user's words: segment 0, user-authored, the only chunked text.
        assert_eq!(c.segment.text, "Le dossier Martin.");
        assert_eq!(c.segment.actual_author, Authorship::User);
        assert_eq!(c.source.author, Authorship::User);
        assert_eq!(c.source.content_hash, ContentHash::of_text("Le dossier Martin."));
        assert_eq!(
            c.chunks.iter().map(|ch| ch.text.as_str()).collect::<Vec<_>>(),
            ["Le dossier Martin."]
        );
        // The question: segment 1, AI-authored, asked earlier by the assistant.
        let p = c.prompt.expect("question kept");
        assert_eq!(p.segment.text, "Qu'est-ce qui te préoccupe ?");
        assert_eq!(p.segment.index, 1);
        assert_eq!(p.segment.source_id, c.source.id);
        assert_eq!(p.segment.actual_author, Authorship::AiGenerated);
        assert_eq!(p.turn.speaker, Speaker::Assistant);
        assert_eq!(p.turn.created_at, asked_at);
        assert_eq!(p.turn.segment_id, p.segment.id);
        assert_eq!(p.turn.entry_id, c.entry.id);
    }

    #[test]
    fn guided_answer_without_question_and_empty_answers() {
        let session = JournalSessionId::from_uuid(Uuid::from_u128(9));
        let c = capture_guided_answer("Juste écrire.", None, session, now(), ids(), prompt_ids()).unwrap();
        assert_eq!(c.prompt, None);
        let blank = AskedQuestion {
            text: "   ",
            asked_at: now(),
        };
        let c = capture_guided_answer("x", Some(blank), session, now(), ids(), prompt_ids()).unwrap();
        assert_eq!(c.prompt, None, "a blank question is not stored");
        assert_eq!(
            capture_guided_answer("  ", None, session, now(), ids(), prompt_ids()),
            Err(DomainError::EmptyEntry)
        );
        let long = "?".repeat(MAX_QUESTION_CHARS + 1);
        let q = AskedQuestion {
            text: &long,
            asked_at: now(),
        };
        assert!(matches!(
            capture_guided_answer("x", Some(q), session, now(), ids(), prompt_ids()),
            Err(DomainError::EntryTooLong { .. })
        ));
    }

    #[test]
    fn local_date_uses_the_offset_at_capture_time() {
        let c = capture_text_entry("x", now(), ids()).unwrap();
        assert_eq!(c.entry.local_date().to_string(), "2026-11-16");
    }
}
