//! Premise checks (`pai_domain::premise`): after an answer, what its question
//! took for granted about the owner and which of the answer's entries show it
//! or go against it. Kept for the Patterns page, never given to the answer
//! model. Measured by `evals/premise-check-v1`.

use pai_domain::agent::{EvidenceEntry, Question};
use pai_domain::ids::{AgentMessageId, ConversationId, JournalEntryId};
use pai_domain::premise::{PREMISE_CHECK_TOKENS, Verdict, parse_premise_check, premise_check_prompt};
use pai_domain::time::LocalDate;

use crate::AppError;
use crate::ports::{
    AgentRole, ChatMessage, CheckedEntry, Clock, ConversationRepository, GenerationOptions, InferenceModel,
    JournalRepository, ModelError, PremiseCheckRecord, PremiseCheckRepository, StoredPremiseCheck,
    StreamControl,
};

/// Checks one answer's question against the entries the answer was given.
pub struct CheckPremise<'a> {
    pub chat: &'a dyn InferenceModel,
    pub conversations: &'a dyn ConversationRepository,
    pub journal: &'a dyn JournalRepository,
    pub checks: &'a dyn PremiseCheckRepository,
    pub clock: &'a dyn Clock,
    /// `true` when the model is wanted for something the owner is waiting
    /// for: the check stops and keeps nothing.
    pub give_way: &'a (dyn Fn() -> bool + Sync),
}

impl CheckPremise<'_> {
    /// The kept check; `None` when the question takes nothing for granted,
    /// the answer had no entries, or the check gave way or could not be read.
    pub fn execute(
        &self,
        conversation: ConversationId,
        answer_id: AgentMessageId,
    ) -> Result<Option<StoredPremiseCheck>, AppError> {
        let messages = self
            .conversations
            .get_messages(conversation)?
            .ok_or(AppError::NotFound)?;
        let at = messages
            .iter()
            .position(|m| m.id == answer_id)
            .ok_or(AppError::NotFound)?;
        let answer = &messages[at];
        let Some(question) = at
            .checked_sub(1)
            .map(|i| &messages[i])
            .filter(|m| m.role == AgentRole::User)
        else {
            return Ok(None);
        };
        // A stopped answer may not have been read by the owner: leave it.
        if answer.generation.as_ref().is_some_and(|(_, s)| s.stopped) {
            return Ok(None);
        }
        let mut entries = Vec::new();
        for e in &answer.evidence {
            if let Some(record) = self.journal.get_entry(e.entry_id)? {
                entries.push(EvidenceEntry {
                    entry_id: e.entry_id,
                    source_id: e.source_id,
                    written_at: record.entry.created_at,
                    text: record.text,
                });
            }
        }
        if entries.is_empty() {
            return Ok(None);
        }
        // Oldest first, so the dates read in order.
        entries.sort_by_key(|e| e.written_at.unix_ms());
        let today: LocalDate = self.clock.now().local_date();
        let q = Question::parse(&question.content)?;
        let p = premise_check_prompt(&q, today, &entries);
        let options = GenerationOptions {
            max_tokens: PREMISE_CHECK_TOKENS,
            temperature: 0.0,
            grammar: Some(p.grammar),
            ..GenerationOptions::default()
        };
        let mut reply = String::new();
        // Asked while the check waits its turn and reads its prompt too, so
        // the owner's next question never waits behind it.
        let gave_way = std::cell::Cell::new(false);
        let give_way = || {
            let yes = (self.give_way)();
            if yes {
                gave_way.set(true);
            }
            yes
        };
        let result = self.chat.generate_yielding(
            &[
                ChatMessage::system(p.prompt.system),
                ChatMessage::user(p.prompt.user),
            ],
            &options,
            &mut |piece| {
                reply.push_str(piece);
                StreamControl::Continue
            },
            &give_way,
        );
        let gave_way = gave_way.get();
        match result {
            Ok(_) if !gave_way => {}
            Ok(_) | Err(ModelError::TooLong(_)) => return Ok(None),
            Err(e) => return Err(AppError::ModelUnavailable(e.to_string())),
        }
        let Some(check) = parse_premise_check(&reply, entries.len()) else {
            return Ok(None);
        };
        if check.verdict == Verdict::NoClaim {
            return Ok(None);
        }
        let named = |numbers: &[usize]| -> Vec<CheckedEntry> {
            numbers
                .iter()
                .map(|n| CheckedEntry {
                    entry_id: entries[n - 1].entry_id,
                    source_id: entries[n - 1].source_id,
                })
                .collect()
        };
        let stored = StoredPremiseCheck {
            answer_id,
            claim: check.claim,
            verdict: check.verdict,
            supporting: named(&check.supporting),
            opposing: named(&check.opposing),
            model_id: self.chat.model_id().to_owned(),
            checked_at: self.clock.now(),
        };
        self.checks.save_premise_check(&stored)?;
        Ok(Some(stored))
    }
}

/// Characters of an entry shown under a check.
pub const CHECKED_EXCERPT_CHARS: usize = 240;

/// An entry a check named, as the Patterns page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedEntryView {
    pub entry_id: JournalEntryId,
    pub local_date: LocalDate,
    /// The start of the entry, cut at [`CHECKED_EXCERPT_CHARS`].
    pub excerpt: String,
}

/// A kept check with its entries' dates and opening words. Entries deleted
/// since are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssumptionView {
    pub record: PremiseCheckRecord,
    pub supporting: Vec<CheckedEntryView>,
    pub opposing: Vec<CheckedEntryView>,
}

/// The kept checks, newest question first.
pub fn list_assumptions(
    checks: &dyn PremiseCheckRepository,
    journal: &dyn JournalRepository,
    limit: u32,
) -> Result<Vec<AssumptionView>, AppError> {
    let view = |entries: &[CheckedEntry]| -> Result<Vec<CheckedEntryView>, AppError> {
        let mut out = Vec::new();
        for e in entries {
            if let Some(r) = journal.get_entry(e.entry_id)? {
                let text = r.text.trim();
                let excerpt = match text.char_indices().nth(CHECKED_EXCERPT_CHARS) {
                    Some((cut, _)) => format!("{}…", text[..cut].trim_end()),
                    None => text.to_owned(),
                };
                out.push(CheckedEntryView {
                    entry_id: e.entry_id,
                    local_date: r.entry.created_at.local_date(),
                    excerpt,
                });
            }
        }
        Ok(out)
    };
    checks
        .list_premise_checks(limit)?
        .into_iter()
        .map(|record| {
            Ok(AssumptionView {
                supporting: view(&record.check.supporting)?,
                opposing: view(&record.check.opposing)?,
                record,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{AgentDeps, QueryPersonalAgent};
    use crate::journal::{CaptureJournalEntry, JournalDeps};
    use crate::ports::ConversationRepository;
    use crate::search::IndexPendingChunks;
    use crate::testing::{
        FakeChat, FakeEmbedder, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds,
    };
    use pai_domain::agent::Persona;

    #[test]
    fn an_answer_s_premise_is_checked_against_its_entries_and_kept() {
        let lib = InMemoryLibrary::default();
        let clock = FixedClock::new(1_794_823_200_000, 60);
        let ids = SequentialIds::default();
        let audit = RecordingAudit::default();
        let embedder = FakeEmbedder::with_synonyms(&[&["run", "running"]]);
        let capture = |text: &str| {
            CaptureJournalEntry::new(JournalDeps {
                repo: &lib,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            })
            .execute(text)
            .unwrap()
        };
        let first = capture("Went for a run, legs heavy, hated every minute.");
        clock.set(1_794_823_200_000 + 86_400_000, 60);
        capture("Skipped the run again, felt relieved.");
        IndexPendingChunks {
            vectors: &lib,
            embedder: &embedder,
        }
        .execute(100)
        .unwrap();
        let chat = FakeChat::replying("You wrote about it [1].");
        let answer = QueryPersonalAgent {
            deps: AgentDeps {
                journal: &lib,
                keywords: &lib,
                vectors: &lib,
                embedder: Some(&embedder),
                chat: &chat,
                conversations: &lib,
                memories: None,
                dates: None,
                notes: None,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            },
            persona: Persona::default(),
            voice: None,
            options: GenerationOptions::default(),
        }
        .execute(None, "I've always loved running, right?", &mut |_| {
            StreamControl::Continue
        })
        .unwrap();
        assert!(!answer.evidence.is_empty());

        let checker = FakeChat::replying(
            "assumes: They have always loved running.\nseen: They hated it.\nfor: none\nagainst: [1]\nverdict: against",
        );
        let never = || false;
        fn check<'a>(
            chat: &'a FakeChat,
            lib: &'a InMemoryLibrary,
            clock: &'a FixedClock,
            give_way: &'a (dyn Fn() -> bool + Sync),
        ) -> CheckPremise<'a> {
            CheckPremise {
                chat,
                conversations: lib,
                journal: lib,
                checks: lib,
                clock,
                give_way,
            }
        }
        let kept = check(&checker, &lib, &clock, &never)
            .execute(answer.conversation_id, answer.answer_id)
            .unwrap()
            .unwrap();
        assert_eq!(kept.verdict, Verdict::Against);
        assert_eq!(kept.claim, "They have always loved running.");
        // [1] is the oldest of the answer's entries.
        assert_eq!(kept.opposing[0].entry_id, first.id);
        let sent = checker.last_prompt();
        assert!(sent[1].content.contains("I've always loved running, right?"));

        let listed = list_assumptions(&lib, &lib, 10).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].record.question, "I've always loved running, right?");
        assert_eq!(listed[0].opposing[0].entry_id, first.id);
        assert!(listed[0].opposing[0].excerpt.starts_with("Went for a run"));

        // A question that takes nothing for granted keeps nothing.
        let none =
            FakeChat::replying("assumes: nothing\nseen: none\nfor: none\nagainst: none\nverdict: no_claim");
        let kept = check(&none, &lib, &clock, &never)
            .execute(answer.conversation_id, answer.answer_id)
            .unwrap();
        assert!(kept.is_none());
        // Deleting the conversation deletes its checks.
        lib.delete_conversation(answer.conversation_id).unwrap();
        assert!(list_assumptions(&lib, &lib, 10).unwrap().is_empty());
    }

    #[test]
    fn the_check_gives_way_and_keeps_nothing() {
        let lib = InMemoryLibrary::default();
        let clock = FixedClock::new(1_794_823_200_000, 60);
        let ids = SequentialIds::default();
        let audit = RecordingAudit::default();
        let embedder = FakeEmbedder::with_synonyms(&[]);
        CaptureJournalEntry::new(JournalDeps {
            repo: &lib,
            clock: &clock,
            ids: &ids,
            audit: &audit,
        })
        .execute("Ran 5k by the river.")
        .unwrap();
        IndexPendingChunks {
            vectors: &lib,
            embedder: &embedder,
        }
        .execute(100)
        .unwrap();
        let chat = FakeChat::replying("You ran [1].");
        let answer = QueryPersonalAgent {
            deps: AgentDeps {
                journal: &lib,
                keywords: &lib,
                vectors: &lib,
                embedder: Some(&embedder),
                chat: &chat,
                conversations: &lib,
                memories: None,
                dates: None,
                notes: None,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            },
            persona: Persona::default(),
            voice: None,
            options: GenerationOptions::default(),
        }
        .execute(None, "I always run by the river, don't I?", &mut |_| {
            StreamControl::Continue
        })
        .unwrap();
        let checker = FakeChat::replying(
            "assumes: They run by the river.\nseen: Once.\nfor: [1]\nagainst: none\nverdict: shown",
        );
        let busy = || true;
        let kept = CheckPremise {
            chat: &checker,
            conversations: &lib,
            journal: &lib,
            checks: &lib,
            clock: &clock,
            give_way: &busy,
        }
        .execute(answer.conversation_id, answer.answer_id)
        .unwrap();
        assert!(kept.is_none());
        assert!(list_assumptions(&lib, &lib, 10).unwrap().is_empty());
    }
}
