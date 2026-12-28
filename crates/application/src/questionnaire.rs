//! The Map (ADR 0021): the owner's answers to the IPIP-50 questionnaire, and
//! the passages of their journal they chose as examples. No model takes
//! part: reading traits out of entries did not pass its tests
//! (`evals/personality-map-v1`).

use pai_domain::DomainError;
use pai_domain::questionnaire::Answers;
use pai_domain::time::LocalDate;

use crate::AppError;
use crate::journal::JournalDeps;
use crate::ports::{AnswerSheet, AuditEvent, AuditOutcome, QuestionnaireRepository, RepoError, TraitExample};

/// Longest passage kept as an example, in characters.
pub const MAX_QUOTE_CHARS: usize = 400;

#[derive(Clone, Copy)]
pub struct MapDeps<'a> {
    pub journal: JournalDeps<'a>,
    pub store: &'a dyn QuestionnaireRepository,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleView {
    pub example: TraitExample,
    pub local_date: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapView {
    /// `None` until the questionnaire is answered.
    pub sheet: Option<AnswerSheet>,
    pub examples: Vec<ExampleView>,
}

impl MapDeps<'_> {
    pub fn view(&self) -> Result<MapView, AppError> {
        let mut examples = Vec::new();
        for example in self.store.examples()? {
            if let Some(entry) = self.journal.repo.get_entry(example.entry_id)? {
                examples.push(ExampleView {
                    example,
                    local_date: entry.entry.local_date(),
                });
            }
        }
        Ok(MapView {
            sheet: self.store.sheet()?,
            examples,
        })
    }

    pub fn save_answers(&self, answers: &[u8]) -> Result<(), AppError> {
        let sheet = AnswerSheet {
            answers: Answers::new(answers)?,
            answered_at: self.journal.clock.now(),
        };
        self.audited("questionnaire.save", self.store.save_sheet(&sheet))
    }

    /// Erase the answers and every example.
    pub fn delete_answers(&self) -> Result<(), AppError> {
        self.audited("questionnaire.delete", self.store.delete_sheet())
    }

    pub fn add_example(&self, example: &TraitExample) -> Result<(), AppError> {
        let entry = self
            .journal
            .repo
            .get_entry(example.entry_id)?
            .ok_or(AppError::NotFound)?;
        if example.quote.trim().is_empty() || !entry.text.contains(&example.quote) {
            return Err(DomainError::InvalidExample("it is not in that entry").into());
        }
        if example.quote.chars().count() > MAX_QUOTE_CHARS {
            return Err(DomainError::InvalidExample("choose a shorter passage").into());
        }
        Ok(self.store.add_example(example)?)
    }

    pub fn remove_example(&self, example: &TraitExample) -> Result<(), AppError> {
        if self.store.remove_example(example)? {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    fn audited(&self, operation: &'static str, done: Result<(), RepoError>) -> Result<(), AppError> {
        let _ = self.journal.audit.record(AuditEvent {
            operation,
            target: "questionnaire".into(),
            at: self.journal.clock.now(),
            outcome: if done.is_ok() {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
        Ok(done?)
    }
}
