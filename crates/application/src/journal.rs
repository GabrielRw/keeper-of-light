//! Journal use cases (ARCHITECTURE.md §5 "Journal").
//!
//! - [`CaptureJournalEntry`]: save what the user wrote, before anything else.
//! - [`ListJournalDay`]: entries of one day (defaults to today).
//! - [`ListJournalDays`]: days that have entries, for the day picker.
//! - [`GetJournalEntry`]: one entry by id.
//! - [`EditJournalEntry`]: correct what the user wrote.
//! - [`CaptureDatedNote`]: a note written elsewhere, on the day it was written.

use pai_domain::DomainError;
use pai_domain::ids::{JournalEntryId, JournalSessionId, SegmentId, SourceId, TurnId};
use pai_domain::journal::{AskedQuestion, CaptureIds, PromptIds, capture_guided_answer, capture_text_entry};
use pai_domain::privacy::{Authorship, ChangeOrigin, PrivacyScope};
use pai_domain::time::{LocalDate, Timestamp};

use crate::AppError;
use crate::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, Clock, DaySummary, IdGenerator, JournalEntryRecord,
    JournalRepository,
};

/// What the UI gets for one entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntryView {
    pub id: JournalEntryId,
    pub text: String,
    pub created_at: Timestamp,
    pub local_date: LocalDate,
    pub scope: PrivacyScope,
    pub author: Authorship,
    /// The guided-journal sitting, if the entry answers a guided question.
    pub session_id: Option<JournalSessionId>,
    /// The AI-authored question this entry answers (ADR 0008).
    pub question: Option<String>,
}

impl From<JournalEntryRecord> for JournalEntryView {
    fn from(r: JournalEntryRecord) -> Self {
        Self {
            id: r.entry.id,
            local_date: r.entry.local_date(),
            created_at: r.entry.created_at,
            scope: r.entry.scope,
            author: r.author,
            session_id: r.entry.session_id,
            text: r.text,
            question: r.question,
        }
    }
}

/// The ports the journal use cases need, borrowed from the container.
#[derive(Clone, Copy)]
pub struct JournalDeps<'a> {
    pub repo: &'a dyn JournalRepository,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdGenerator,
    pub audit: &'a dyn AuditEventSink,
}

pub struct CaptureJournalEntry<'a> {
    deps: JournalDeps<'a>,
}

impl<'a> CaptureJournalEntry<'a> {
    pub fn new(deps: JournalDeps<'a>) -> Self {
        Self { deps }
    }

    /// Save a typed entry. The original is persisted first and atomically;
    /// an audit-log failure afterwards never undoes it (invariant 11).
    pub fn execute(&self, text: &str) -> Result<JournalEntryView, AppError> {
        let now = self.deps.clock.now();
        let ids = CaptureIds {
            source: SourceId::from_uuid(self.deps.ids.new_id()),
            segment: SegmentId::from_uuid(self.deps.ids.new_id()),
            entry: JournalEntryId::from_uuid(self.deps.ids.new_id()),
            turn: TurnId::from_uuid(self.deps.ids.new_id()),
        };
        let captured = capture_text_entry(text, now, ids)?;

        let saved = self.deps.repo.save_capture(&captured);
        let _ = self.deps.audit.record(AuditEvent {
            operation: "journal.capture",
            target: captured.entry.id.to_string(),
            at: now,
            outcome: if saved.is_ok() {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
        saved?;

        Ok(record_of(captured).into())
    }
}

/// One note written elsewhere (a Google Keep note, ...), with when it was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatedNote {
    pub text: String,
    /// When the note was written, Unix milliseconds (UTC).
    pub written_at_ms: i64,
}

/// What became of a dated note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatedNoteOutcome {
    Saved(JournalEntryId),
    /// The same text is already in the journal on that day: nothing saved.
    AlreadyThere(JournalEntryId),
}

impl DatedNoteOutcome {
    pub fn entry_id(self) -> JournalEntryId {
        match self {
            Self::Saved(id) | Self::AlreadyThere(id) => id,
        }
    }
}

/// Save a note written elsewhere on the day it was written. Like any capture
/// it starts Private Only and is then indexed and extracted. Saving the same
/// note again adds nothing, so an import can be run twice.
pub struct CaptureDatedNote<'a> {
    deps: JournalDeps<'a>,
}

impl<'a> CaptureDatedNote<'a> {
    pub fn new(deps: JournalDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, note: &DatedNote) -> Result<DatedNoteOutcome, AppError> {
        let now = self.deps.clock.now();
        // Before 1970 is no real note, and far-off values would overflow the
        // day arithmetic.
        if note.written_at_ms < 0 {
            return Err(AppError::InvalidInput(DomainError::InvalidTimestamp(
                "a note cannot be dated before 1970",
            )));
        }
        // Today's offset: Keep keeps only UTC times.
        let at = Timestamp::new(note.written_at_ms, now.offset_minutes())?;
        if at.unix_ms() > now.unix_ms() {
            return Err(AppError::InvalidInput(DomainError::InvalidTimestamp(
                "a note cannot be dated in the future",
            )));
        }
        let ids = CaptureIds {
            source: SourceId::from_uuid(self.deps.ids.new_id()),
            segment: SegmentId::from_uuid(self.deps.ids.new_id()),
            entry: JournalEntryId::from_uuid(self.deps.ids.new_id()),
            turn: TurnId::from_uuid(self.deps.ids.new_id()),
        };
        let mut captured = capture_text_entry(&note.text, at, ids)?;
        if let Some(same) = self
            .deps
            .repo
            .list_by_date(at.local_date())?
            .into_iter()
            .find(|r| r.text == captured.segment.text)
        {
            return Ok(DatedNoteOutcome::AlreadyThere(same.entry.id));
        }
        captured.source.imported_at = now;

        let saved = self.deps.repo.save_capture(&captured);
        let _ = self.deps.audit.record(AuditEvent {
            operation: "journal.import",
            target: captured.entry.id.to_string(),
            at: now,
            outcome: if saved.is_ok() {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
        saved?;
        Ok(DatedNoteOutcome::Saved(captured.entry.id))
    }
}

/// What a just-saved capture reads back as.
pub(crate) fn record_of(captured: pai_domain::journal::CapturedEntry) -> JournalEntryRecord {
    JournalEntryRecord {
        author: captured.segment.actual_author,
        text: captured.segment.text,
        question: captured.prompt.map(|p| p.segment.text),
        entry: captured.entry,
    }
}

/// Entries of one day, plus which day it was (useful when defaulting to today).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalDay {
    pub date: LocalDate,
    pub is_today: bool,
    pub entries: Vec<JournalEntryView>,
}

pub struct ListJournalDay<'a> {
    repo: &'a dyn JournalRepository,
    clock: &'a dyn Clock,
}

impl<'a> ListJournalDay<'a> {
    pub fn new(repo: &'a dyn JournalRepository, clock: &'a dyn Clock) -> Self {
        Self { repo, clock }
    }

    pub fn execute(&self, date: Option<LocalDate>) -> Result<JournalDay, AppError> {
        let today = self.clock.now().local_date();
        let date = date.unwrap_or(today);
        let entries = self
            .repo
            .list_by_date(date)?
            .into_iter()
            .map(Into::into)
            .collect();
        Ok(JournalDay {
            date,
            is_today: date == today,
            entries,
        })
    }
}

pub struct ListJournalDays<'a> {
    repo: &'a dyn JournalRepository,
}

impl<'a> ListJournalDays<'a> {
    /// Hard cap so a huge history never floods the UI in one call.
    pub const MAX_LIMIT: u32 = 366;

    pub fn new(repo: &'a dyn JournalRepository) -> Self {
        Self { repo }
    }

    pub fn execute(&self, limit: u32) -> Result<Vec<DaySummary>, AppError> {
        Ok(self.repo.list_days(limit.clamp(1, Self::MAX_LIMIT))?)
    }
}

pub struct GetJournalEntry<'a> {
    repo: &'a dyn JournalRepository,
}

impl<'a> GetJournalEntry<'a> {
    pub fn new(repo: &'a dyn JournalRepository) -> Self {
        Self { repo }
    }

    pub fn execute(&self, id: JournalEntryId) -> Result<JournalEntryView, AppError> {
        self.repo.get_entry(id)?.map(Into::into).ok_or(AppError::NotFound)
    }
}

/// The user changes who may use an entry (widening allowed: it is a user action).
pub struct ChangeEntryScope<'a> {
    deps: JournalDeps<'a>,
}

impl<'a> ChangeEntryScope<'a> {
    pub fn new(deps: JournalDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, id: JournalEntryId, scope: PrivacyScope) -> Result<JournalEntryView, AppError> {
        let mut record = self.deps.repo.get_entry(id)?.ok_or(AppError::NotFound)?;
        record.entry.set_scope(scope, ChangeOrigin::User)?;
        if !self.deps.repo.set_source_scope(record.entry.source_id, scope)? {
            return Err(AppError::NotFound);
        }
        let _ = self.deps.audit.record(AuditEvent {
            operation: "journal.change_scope",
            target: format!("{id} -> {}", scope.code()),
            at: self.deps.clock.now(),
            outcome: AuditOutcome::Succeeded,
        });
        Ok(record.into())
    }
}

/// The user corrects an entry's text.
///
/// Segments are immutable provenance (ARCHITECTURE.md §M2): memories cite
/// exact spans of them. So an edit is a new capture with the new text, at
/// the same time, with the same question, sitting and scope, that replaces
/// the old one in one transaction. The old text and everything derived from
/// it (chunks, vectors, memories, agent answers) are erased, as with
/// Forget; the new text is indexed and extracted like any capture. The
/// entry gets a new id.
pub struct EditJournalEntry<'a> {
    deps: JournalDeps<'a>,
}

impl<'a> EditJournalEntry<'a> {
    pub fn new(deps: JournalDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, id: JournalEntryId, text: &str) -> Result<JournalEntryView, AppError> {
        let old = self.deps.repo.get_entry(id)?.ok_or(AppError::NotFound)?;
        if old.text == text {
            return Ok(old.into());
        }
        let at = old.entry.created_at;
        let ids = CaptureIds {
            source: SourceId::from_uuid(self.deps.ids.new_id()),
            segment: SegmentId::from_uuid(self.deps.ids.new_id()),
            entry: JournalEntryId::from_uuid(self.deps.ids.new_id()),
            turn: TurnId::from_uuid(self.deps.ids.new_id()),
        };
        let mut captured = match old.entry.session_id {
            Some(session) => capture_guided_answer(
                text,
                // When the question was shown is not kept apart from the
                // answer; the answer's time is close enough for ordering.
                old.question.as_deref().map(|q| AskedQuestion {
                    text: q,
                    asked_at: at,
                }),
                session,
                at,
                ids,
                PromptIds {
                    segment: SegmentId::from_uuid(self.deps.ids.new_id()),
                    turn: TurnId::from_uuid(self.deps.ids.new_id()),
                },
            )?,
            None => capture_text_entry(text, at, ids)?,
        };
        // Keep who may use it: editing is not a reason to change visibility.
        captured.entry.scope = old.entry.scope;
        captured.source.scope = old.entry.scope;

        let replaced = self.deps.repo.replace_capture(old.entry.source_id, &captured);
        let _ = self.deps.audit.record(AuditEvent {
            operation: "journal.edit",
            target: format!("{id} -> {}", captured.entry.id),
            at: self.deps.clock.now(),
            outcome: if matches!(replaced, Ok(true)) {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
        if !replaced? {
            return Err(AppError::NotFound);
        }
        Ok(record_of(captured).into())
    }
}

/// Permanently erase an entry and everything derived from it (owner decision
/// 2026-11-16: no trash). The audit log keeps only ids and the time.
pub struct ForgetJournalEntry<'a> {
    deps: JournalDeps<'a>,
}

impl<'a> ForgetJournalEntry<'a> {
    pub fn new(deps: JournalDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, id: JournalEntryId) -> Result<(), AppError> {
        let record = self.deps.repo.get_entry(id)?.ok_or(AppError::NotFound)?;
        let erased = self.deps.repo.forget_source(record.entry.source_id);
        let _ = self.deps.audit.record(AuditEvent {
            operation: "source.forget",
            target: record.entry.source_id.to_string(),
            at: self.deps.clock.now(),
            outcome: if matches!(erased, Ok(true)) {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
        if erased? { Ok(()) } else { Err(AppError::NotFound) }
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::DomainError;

    use super::*;
    use crate::ports::RepoError;
    use crate::testing::{
        FailingJournalRepository, FixedClock, InMemoryJournalRepository, RecordingAudit, SequentialIds,
    };

    struct World {
        repo: InMemoryJournalRepository,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
    }

    impl World {
        fn new() -> Self {
            Self {
                repo: InMemoryJournalRepository::default(),
                // 2026-11-16 10:00 UTC, Paris (UTC+1)
                clock: FixedClock::new(1_794_823_200_000, 60),
                ids: SequentialIds::default(),
                audit: RecordingAudit::default(),
            }
        }
        fn deps(&self) -> JournalDeps<'_> {
            JournalDeps {
                repo: &self.repo,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            }
        }
    }

    #[test]
    fn capture_saves_private_entry_and_audits_without_content() {
        let w = World::new();
        let view = CaptureJournalEntry::new(w.deps())
            .execute("Réunion design à 14h.")
            .unwrap();

        assert_eq!(view.scope, PrivacyScope::PrivateOnly);
        assert_eq!(view.local_date.to_string(), "2026-11-16");
        assert_eq!(
            GetJournalEntry::new(&w.repo).execute(view.id).unwrap().text,
            "Réunion design à 14h."
        );

        let events = w.audit.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].operation, "journal.capture");
        assert_eq!(events[0].outcome, AuditOutcome::Succeeded);
        assert!(
            !events[0].target.contains("Réunion"),
            "audit must not contain content"
        );
    }

    #[test]
    fn invalid_input_is_rejected_and_nothing_is_saved() {
        let w = World::new();
        let err = CaptureJournalEntry::new(w.deps()).execute("   ").unwrap_err();
        assert_eq!(err, AppError::InvalidInput(DomainError::EmptyEntry));
        assert!(ListJournalDays::new(&w.repo).execute(10).unwrap().is_empty());
        assert!(w.audit.events().is_empty());
    }

    #[test]
    fn storage_failure_is_reported_and_audited_as_failed() {
        let w = World::new();
        let failing = FailingJournalRepository(RepoError::Unavailable("volume missing".into()));
        let deps = JournalDeps {
            repo: &failing,
            ..w.deps()
        };
        let err = CaptureJournalEntry::new(deps).execute("hello").unwrap_err();
        assert_eq!(err, AppError::StorageUnavailable("volume missing".into()));
        assert_eq!(w.audit.events()[0].outcome, AuditOutcome::Failed);
    }

    #[test]
    fn list_day_defaults_to_today_and_flags_it() {
        let w = World::new();
        CaptureJournalEntry::new(w.deps()).execute("one").unwrap();
        CaptureJournalEntry::new(w.deps()).execute("two").unwrap();

        let day = ListJournalDay::new(&w.repo, &w.clock).execute(None).unwrap();
        assert!(day.is_today);
        assert_eq!(day.date.to_string(), "2026-11-16");
        assert_eq!(
            day.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(),
            ["one", "two"]
        );

        let other = ListJournalDay::new(&w.repo, &w.clock)
            .execute(Some("2026-11-15".parse().unwrap()))
            .unwrap();
        assert!(!other.is_today);
        assert!(other.entries.is_empty());
    }

    #[test]
    fn unknown_entry_is_not_found() {
        let w = World::new();
        let id = JournalEntryId::from_uuid(uuid::Uuid::from_u128(99));
        assert_eq!(GetJournalEntry::new(&w.repo).execute(id), Err(AppError::NotFound));
    }

    #[test]
    fn change_scope_updates_and_audits() {
        let w = World::new();
        let v = CaptureJournalEntry::new(w.deps()).execute("travail").unwrap();
        let changed = ChangeEntryScope::new(w.deps())
            .execute(v.id, PrivacyScope::Professional)
            .unwrap();
        assert_eq!(changed.scope, PrivacyScope::Professional);
        assert_eq!(
            GetJournalEntry::new(&w.repo).execute(v.id).unwrap().scope,
            PrivacyScope::Professional
        );
        assert_eq!(w.audit.events().last().unwrap().operation, "journal.change_scope");
    }

    #[test]
    fn forget_erases_and_audits_only_ids() {
        let w = World::new();
        let v = CaptureJournalEntry::new(w.deps())
            .execute("secret très intime")
            .unwrap();
        ForgetJournalEntry::new(w.deps()).execute(v.id).unwrap();
        assert_eq!(
            GetJournalEntry::new(&w.repo).execute(v.id),
            Err(AppError::NotFound)
        );
        let last = w.audit.events().last().unwrap().clone();
        assert_eq!(last.operation, "source.forget");
        assert!(!last.target.contains("secret"));
        assert_eq!(
            ForgetJournalEntry::new(w.deps()).execute(v.id),
            Err(AppError::NotFound)
        );
    }

    #[test]
    fn edit_replaces_text_keeps_time_scope_and_question_and_audits_ids_only() {
        use pai_domain::journal::{AskedQuestion, PromptIds, capture_guided_answer};
        let w = World::new();
        let first = CaptureJournalEntry::new(w.deps()).execute("avant").unwrap();
        // A guided answer, made visible to the personal agent.
        let session = JournalSessionId::from_uuid(uuid::Uuid::from_u128(7));
        let at = w.clock.now();
        let id = |n: u128| uuid::Uuid::from_u128(1000 + n);
        let g = capture_guided_answer(
            "Le dossier Martn.",
            Some(AskedQuestion {
                text: "Qu'est-ce qui pèse ?",
                asked_at: at,
            }),
            session,
            at,
            CaptureIds {
                source: SourceId::from_uuid(id(1)),
                segment: SegmentId::from_uuid(id(2)),
                entry: JournalEntryId::from_uuid(id(3)),
                turn: TurnId::from_uuid(id(4)),
            },
            PromptIds {
                segment: SegmentId::from_uuid(id(5)),
                turn: TurnId::from_uuid(id(6)),
            },
        )
        .unwrap();
        w.repo.save_capture(&g).unwrap();
        ChangeEntryScope::new(w.deps())
            .execute(g.entry.id, PrivacyScope::PersonalAgent)
            .unwrap();

        let edited = EditJournalEntry::new(w.deps())
            .execute(g.entry.id, "Le dossier Martin.")
            .unwrap();
        assert_ne!(edited.id, g.entry.id, "an edit is a new capture");
        assert_eq!(edited.text, "Le dossier Martin.");
        assert_eq!(edited.created_at, g.entry.created_at);
        assert_eq!(edited.scope, PrivacyScope::PersonalAgent);
        assert_eq!(edited.session_id, Some(session));
        assert_eq!(edited.question.as_deref(), Some("Qu'est-ce qui pèse ?"));
        assert_eq!(
            GetJournalEntry::new(&w.repo).execute(g.entry.id),
            Err(AppError::NotFound)
        );
        let day = ListJournalDay::new(&w.repo, &w.clock).execute(None).unwrap();
        assert_eq!(
            day.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(),
            ["avant", "Le dossier Martin."]
        );
        let last = w.audit.events().last().unwrap().clone();
        assert_eq!(last.operation, "journal.edit");
        assert!(!last.target.contains("Martin"), "audit holds ids only");

        // Same text: nothing to do. Empty text: rejected, the entry stays.
        let same = EditJournalEntry::new(w.deps())
            .execute(first.id, "avant")
            .unwrap();
        assert_eq!(same.id, first.id);
        assert!(matches!(
            EditJournalEntry::new(w.deps()).execute(first.id, "  "),
            Err(AppError::InvalidInput(DomainError::EmptyEntry))
        ));
        assert_eq!(
            GetJournalEntry::new(&w.repo).execute(first.id).unwrap().text,
            "avant"
        );
    }

    #[test]
    fn a_dated_note_lands_on_its_day_once() {
        let w = World::new();
        let day_ms: i64 = 86_400_000;
        let now = w.clock.now().unix_ms();
        let note = DatedNote {
            text: "Écrit il y a dix jours.".into(),
            written_at_ms: now - 10 * day_ms,
        };
        let first = CaptureDatedNote::new(w.deps()).execute(&note).unwrap();
        let DatedNoteOutcome::Saved(id) = first else {
            panic!("expected a new entry, got {first:?}");
        };

        let day = ListJournalDay::new(&w.repo, &w.clock)
            .execute(Some("2026-11-06".parse().unwrap()))
            .unwrap();
        assert_eq!(day.entries.len(), 1);
        assert_eq!(day.entries[0].id, id);
        assert_eq!(day.entries[0].scope, PrivacyScope::PrivateOnly);
        assert_eq!(day.entries[0].created_at.unix_ms(), now - 10 * day_ms);

        assert_eq!(
            CaptureDatedNote::new(w.deps()).execute(&note).unwrap(),
            DatedNoteOutcome::AlreadyThere(id)
        );
        let events = w.audit.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].operation, "journal.import");
        assert!(!events[0].target.contains("jours"), "audit holds ids only");
    }

    #[test]
    fn a_dated_note_must_have_text_and_a_past_date() {
        let w = World::new();
        let now = w.clock.now().unix_ms();
        let save = |text: &str, written_at_ms| {
            CaptureDatedNote::new(w.deps()).execute(&DatedNote {
                text: text.into(),
                written_at_ms,
            })
        };
        assert_eq!(
            save("  ", now - 1),
            Err(AppError::InvalidInput(DomainError::EmptyEntry))
        );
        assert!(matches!(
            save("Demain ?", now + 86_400_000),
            Err(AppError::InvalidInput(DomainError::InvalidTimestamp(_)))
        ));
        for long_ago in [-1, i64::MIN] {
            assert_eq!(
                save("Hier ?", long_ago),
                Err(AppError::InvalidInput(DomainError::InvalidTimestamp(
                    "a note cannot be dated before 1970"
                ))),
                "{long_ago}"
            );
        }
        assert!(ListJournalDays::new(&w.repo).execute(10).unwrap().is_empty());
    }

    #[test]
    fn edit_of_an_unknown_entry_is_not_found() {
        let w = World::new();
        let id = JournalEntryId::from_uuid(uuid::Uuid::from_u128(99));
        assert_eq!(
            EditJournalEntry::new(w.deps()).execute(id, "x"),
            Err(AppError::NotFound)
        );
    }

    #[test]
    fn the_in_memory_fake_honours_the_repository_contract() {
        crate::testing::contract::journal_repository(InMemoryJournalRepository::default);
        crate::testing::contract::keyword_search(crate::testing::InMemoryLibrary::default);
        crate::testing::contract::vector_index(crate::testing::InMemoryLibrary::default);
    }
}
