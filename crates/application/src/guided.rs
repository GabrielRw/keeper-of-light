//! Guided journal use cases (ADR 0008).
//!
//! - [`GuidedQuestion`]: the opening question (or another one for "+"),
//!   chosen without the model.
//! - [`CaptureGuidedAnswer`]: save the answer, with the question it answers
//!   stored apart as AI-authored text. Always before any model call.
//! - [`AskFollowUp`]: one reflecting sentence and one question from the
//!   local model, checked; a neutral built-in question when the model is
//!   missing or its reply breaks the rules. [`AskFollowUp::preview`] does
//!   the same for an answer still being written ("async thinking"), so the
//!   question is ready when the user presses Next; [`warm_up`] loads the
//!   model and caches its instructions when the guided journal opens.
//! - [`RemoveGuidedQuestion`]: erase a question, keep the answer.

use pai_domain::agent::Persona;
use pai_domain::guided::{
    FollowUpProblem, GuidedExchange, NextStep, QuestionVoice, TopicChange, check_follow_up,
    fallback_follow_up, follow_up_finished, follow_up_prompt, next_step, opening_question, sitting_language,
    strip_empty_restatement, topic_change_question,
};
use pai_domain::ids::{JournalEntryId, JournalSessionId, SegmentId, SourceId, TurnId};
use pai_domain::journal::{AskedQuestion, CaptureIds, PromptIds, capture_guided_answer};
use pai_domain::time::Timestamp;

use crate::AppError;
use crate::journal::{JournalDeps, JournalEntryView, record_of};
use crate::ports::{
    AuditEvent, AuditOutcome, ChatMessage, GenerationOptions, InferenceModel, JournalRepository,
    StreamControl,
};

/// Tokens allowed for a follow-up (two short sentences).
pub const FOLLOW_UP_MAX_TOKENS: u32 = 120;

/// Questions already asked in a sitting: stored ones plus those the user
/// was shown but skipped.
fn asked_in(
    repo: &dyn JournalRepository,
    session: Option<JournalSessionId>,
    shown: &[String],
) -> Result<Vec<String>, AppError> {
    let mut asked: Vec<String> = match session {
        Some(s) => repo
            .list_session(s)?
            .into_iter()
            .filter_map(|r| r.question)
            .collect(),
        None => Vec::new(),
    };
    asked.extend(shown.iter().cloned());
    Ok(asked)
}

/// Opening questions are English (the product is English first, ADR 0008).
pub struct GuidedQuestion<'a> {
    pub deps: JournalDeps<'a>,
}

impl GuidedQuestion<'_> {
    /// The question to start with, skipping any already asked or shown in
    /// this sitting ("+" asks for another one this way).
    pub fn execute(&self, session: Option<JournalSessionId>, shown: &[String]) -> Result<String, AppError> {
        let asked = asked_in(self.deps.repo, session, shown)?;
        Ok(opening_question(self.deps.clock.now(), &asked).to_owned())
    }
}

/// The question an answer responds to, as the UI showed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownQuestion {
    pub text: String,
    /// When it was shown (UTC ms); the current offset is used.
    pub shown_at_ms: i64,
}

pub struct CaptureGuidedAnswer<'a> {
    pub deps: JournalDeps<'a>,
}

impl CaptureGuidedAnswer<'_> {
    /// Save an answer. `session: None` starts a new sitting; the returned
    /// entry carries its id.
    pub fn execute(
        &self,
        session: Option<JournalSessionId>,
        question: Option<&ShownQuestion>,
        answer: &str,
    ) -> Result<JournalEntryView, AppError> {
        let d = &self.deps;
        let now = d.clock.now();
        let session = session.unwrap_or_else(|| JournalSessionId::from_uuid(d.ids.new_id()));
        let asked = question.map(|q| AskedQuestion {
            text: &q.text,
            // Never after the answer; a bad clock value falls back to now.
            asked_at: Timestamp::new(q.shown_at_ms.min(now.unix_ms()), now.offset_minutes()).unwrap_or(now),
        });
        let ids = CaptureIds {
            source: SourceId::from_uuid(d.ids.new_id()),
            segment: SegmentId::from_uuid(d.ids.new_id()),
            entry: JournalEntryId::from_uuid(d.ids.new_id()),
            turn: TurnId::from_uuid(d.ids.new_id()),
        };
        let prompt_ids = PromptIds {
            segment: SegmentId::from_uuid(d.ids.new_id()),
            turn: TurnId::from_uuid(d.ids.new_id()),
        };
        let captured = capture_guided_answer(answer, asked, session, now, ids, prompt_ids)?;

        let saved = d.repo.save_capture(&captured);
        let _ = d.audit.record(AuditEvent {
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

/// Where a follow-up came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowUpOrigin {
    Model,
    /// The built-in question: no model, a model error, or a reply that
    /// broke the rules.
    Fallback(FallbackReason),
    /// A built-in question that moves on: the reply was disengaged, or the
    /// subject already had two follow-ups. The model is not called.
    TopicChange(TopicChange),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    NoModel,
    ModelFailed,
    Rejected(FollowUpProblem),
}

impl FollowUpOrigin {
    /// A short code for the audit log and the UI.
    pub fn code(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Fallback(FallbackReason::NoModel) => "fallback:no_model",
            Self::Fallback(FallbackReason::ModelFailed) => "fallback:model_failed",
            Self::Fallback(FallbackReason::Rejected(p)) => match p {
                FollowUpProblem::Empty => "fallback:empty",
                FollowUpProblem::TooLong => "fallback:too_long",
                FollowUpProblem::NotOneQuestion => "fallback:not_one_question",
                FollowUpProblem::BannedPhrase => "fallback:banned_phrase",
                FollowUpProblem::WrongRegister => "fallback:wrong_register",
                FollowUpProblem::Repeated => "fallback:repeated",
                FollowUpProblem::SensoryTrivia => "fallback:sensory_trivia",
            },
            Self::TopicChange(TopicChange::Disengaged) => "topic_change:disengaged",
            Self::TopicChange(TopicChange::ThreadDone) => "topic_change:thread_done",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowUp {
    /// Shown to the user; stored only if they answer it.
    pub question: String,
    pub origin: FollowUpOrigin,
    pub model_id: Option<String>,
}

pub struct AskFollowUp<'a> {
    pub deps: JournalDeps<'a>,
    /// `None` when no chat model is installed or it failed to load.
    pub chat: Option<&'a dyn InferenceModel>,
    pub persona: Persona,
    /// The voice the owner chose for questions (a per-Mac preference).
    pub voice: QuestionVoice,
}

/// What the model produced, before falling back.
enum Generated {
    Done(FollowUp),
    /// A newer request took over; nothing to show.
    Cancelled,
}

impl AskFollowUp<'_> {
    /// The next question for a sitting, about its latest stored answer.
    pub fn execute(&self, session: JournalSessionId) -> Result<FollowUp, AppError> {
        let d = &self.deps;
        let entries = d.repo.list_session(session)?;
        if entries.is_empty() {
            return Err(AppError::NotFound);
        }
        let (exchanges, asked) = exchanges_of(entries);
        let follow_up = match self.generate(&exchanges, &asked, &|| false) {
            Generated::Done(f) => f,
            Generated::Cancelled => unreachable!("never cancelled"),
        };
        let _ = d.audit.record(AuditEvent {
            operation: "journal.follow_up",
            target: format!("{session} {}", follow_up.origin.code()),
            at: d.clock.now(),
            outcome: AuditOutcome::Succeeded,
        });
        Ok(follow_up)
    }

    /// "Async thinking": the follow-up for an answer still being written
    /// (`draft`, not saved), so it is ready when the user presses Next.
    /// Nothing is stored or audited. Returns `None` when `cancelled` turns
    /// true (the user kept typing, or a newer request started).
    pub fn preview(
        &self,
        session: Option<JournalSessionId>,
        question: Option<&str>,
        draft: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<FollowUp>, AppError> {
        if draft.trim().is_empty() {
            return Err(AppError::InvalidInput(pai_domain::DomainError::EmptyEntry));
        }
        let entries = match session {
            Some(s) => self.deps.repo.list_session(s)?,
            None => Vec::new(),
        };
        let (mut exchanges, mut asked) = exchanges_of(entries);
        let question = question
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_owned);
        asked.extend(question.clone());
        exchanges.push(GuidedExchange {
            question,
            answer: draft.to_owned(),
        });
        Ok(match self.generate(&exchanges, &asked, cancelled) {
            Generated::Done(f) => Some(f),
            Generated::Cancelled => None,
        })
    }

    fn generate(
        &self,
        exchanges: &[GuidedExchange],
        asked: &[String],
        cancelled: &dyn Fn() -> bool,
    ) -> Generated {
        let language = sitting_language(exchanges);
        let latest_answer = exchanges.last().map_or("", |e| e.answer.as_str());
        // Disengaged, or enough on this subject: move on without the model.
        if let NextStep::ChangeTopic(reason) = next_step(exchanges) {
            return Generated::Done(FollowUp {
                question: topic_change_question(reason, self.persona.register, language, asked).to_owned(),
                origin: FollowUpOrigin::TopicChange(reason),
                model_id: None,
            });
        }
        let (question, origin, model_id) = match self.chat {
            None => (None, FollowUpOrigin::Fallback(FallbackReason::NoModel), None),
            Some(chat) => {
                let prompt = follow_up_prompt(self.persona, self.voice, exchanges);
                let messages = [ChatMessage::system(prompt.system), ChatMessage::user(prompt.user)];
                let options = GenerationOptions {
                    max_tokens: FOLLOW_UP_MAX_TOKENS,
                    temperature: 0.7,
                    // Varies between sittings, reproducible within a test.
                    seed: (self.deps.clock.now().unix_ms().rem_euclid(1 << 31)) as u32,
                    grammar: None,
                };
                let mut reply = String::new();
                let mut was_cancelled = false;
                let generated = chat.generate(&messages, &options, &mut |piece| {
                    if cancelled() {
                        was_cancelled = true;
                        return StreamControl::Stop;
                    }
                    reply.push_str(piece);
                    if follow_up_finished(&reply) {
                        StreamControl::Stop
                    } else {
                        StreamControl::Continue
                    }
                });
                if was_cancelled || cancelled() {
                    return Generated::Cancelled;
                }
                // Keep the text up to the first question mark.
                if let Some(end) = reply.find('?') {
                    reply.truncate(end + 1);
                }
                let model_id = Some(chat.model_id().to_owned());
                match generated {
                    Err(_) => (
                        None,
                        FollowUpOrigin::Fallback(FallbackReason::ModelFailed),
                        model_id,
                    ),
                    Ok(_) => match check_follow_up(&reply, self.persona, prompt.language, asked) {
                        // An opening that only repeats a plain fact is dropped.
                        Ok(q) => (
                            Some(strip_empty_restatement(&q, latest_answer)),
                            FollowUpOrigin::Model,
                            model_id,
                        ),
                        Err(problem) => (
                            None,
                            FollowUpOrigin::Fallback(FallbackReason::Rejected(problem)),
                            model_id,
                        ),
                    },
                }
            }
        };
        let question =
            question.unwrap_or_else(|| fallback_follow_up(self.persona.register, language, asked).to_owned());
        Generated::Done(FollowUp {
            question,
            origin,
            model_id,
        })
    }
}

fn exchanges_of(entries: Vec<crate::ports::JournalEntryRecord>) -> (Vec<GuidedExchange>, Vec<String>) {
    let asked = entries.iter().filter_map(|r| r.question.clone()).collect();
    let exchanges = entries
        .into_iter()
        .map(|r| GuidedExchange {
            question: r.question,
            answer: r.text,
        })
        .collect();
    (exchanges, asked)
}

/// Load the model and read the follow-up instructions once, so the first
/// real follow-up starts from a cached prompt. Call when the guided journal
/// opens. Generates a single token; the result is discarded.
pub fn warm_up(chat: &dyn InferenceModel, persona: Persona, voice: QuestionVoice) -> Result<(), AppError> {
    let prompt = follow_up_prompt(
        persona,
        voice,
        &[GuidedExchange {
            question: None,
            // English first: the English instructions are the ones cached.
            answer: "Hello.".into(),
        }],
    );
    let options = GenerationOptions {
        max_tokens: 1,
        temperature: 0.0,
        seed: 0,
        grammar: None,
    };
    chat.generate(
        &[ChatMessage::system(prompt.system), ChatMessage::user(prompt.user)],
        &options,
        &mut |_| StreamControl::Stop,
    )
    .map(|_| ())
    .map_err(|e| AppError::ModelUnavailable(e.to_string()))
}

pub struct RemoveGuidedQuestion<'a> {
    pub deps: JournalDeps<'a>,
}

impl RemoveGuidedQuestion<'_> {
    /// Erase the question stored with an answer. The answer is unchanged.
    pub fn execute(&self, entry: JournalEntryId) -> Result<JournalEntryView, AppError> {
        let d = &self.deps;
        let removed = d.repo.remove_question(entry);
        let _ = d.audit.record(AuditEvent {
            operation: "journal.remove_question",
            target: entry.to_string(),
            at: d.clock.now(),
            outcome: if matches!(removed, Ok(true)) {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
        if !removed? {
            return Err(AppError::NotFound);
        }
        Ok(d.repo.get_entry(entry)?.ok_or(AppError::NotFound)?.into())
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::DomainError;
    use pai_domain::journal::EntryKind;
    use pai_domain::privacy::{Authorship, PrivacyScope};

    use super::*;
    use crate::journal::{CaptureJournalEntry, GetJournalEntry};
    use crate::memory::{ConsolidatePending, MemoryDeps};
    use crate::ports::{Clock, MemoryExtractor, MemoryRepository, ModelError};
    use crate::testing::{
        FakeChat, FakeExtractor, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds,
    };

    struct World {
        repo: InMemoryLibrary,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
    }

    impl World {
        fn new() -> Self {
            Self {
                repo: InMemoryLibrary::default(),
                // 2026-11-16 08:00 in Paris (07:00 UTC): morning.
                clock: FixedClock::new(1_794_812_400_000, 60),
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
        fn question(&self, session: Option<JournalSessionId>, shown: &[String]) -> String {
            GuidedQuestion { deps: self.deps() }
                .execute(session, shown)
                .unwrap()
        }
        fn answer(&self, session: Option<JournalSessionId>, q: Option<&str>, a: &str) -> JournalEntryView {
            let shown = q.map(|text| ShownQuestion {
                text: text.into(),
                shown_at_ms: self.clock.now().unix_ms() - 60_000,
            });
            CaptureGuidedAnswer { deps: self.deps() }
                .execute(session, shown.as_ref(), a)
                .unwrap()
        }
        fn follow_up(&self, chat: Option<&dyn InferenceModel>, session: JournalSessionId) -> FollowUp {
            AskFollowUp {
                deps: self.deps(),
                chat,
                persona: Persona::default(),
                voice: QuestionVoice::default(),
            }
            .execute(session)
            .unwrap()
        }
    }

    const GOOD: &str = "Quand tout semble s'accumuler, la journée devient difficile à saisir. \
Qu'est-ce qui prend le plus de place dans ta tête aujourd'hui ?";

    #[test]
    fn opening_question_is_a_morning_question_and_plus_gives_another() {
        let w = World::new();
        let first = w.question(None, &[]);
        assert!(first.ends_with('?'));
        assert_eq!(first, w.question(None, &[]), "stable within the day");
        let other = w.question(None, std::slice::from_ref(&first));
        assert_ne!(other, first);
        // A stored question of the sitting counts as asked too.
        let saved = w.answer(None, Some(&other), "Rien de spécial.");
        let third = w.question(saved.session_id, std::slice::from_ref(&first));
        assert!(third != first && third != other);
    }

    #[test]
    fn the_opening_question_is_english_and_a_short_answer_gets_an_english_follow_up() {
        let w = World::new();
        let q = w.question(None, &[]);
        assert_eq!(
            q,
            "What's on your mind right now that you'd like to set down before your day begins?"
        );
        let v = w.answer(None, Some(&q), "Work.");
        let f = w.follow_up(None, v.session_id.unwrap());
        assert_eq!(f.question, "What made that matter to you?");
    }

    #[test]
    fn answer_is_saved_as_the_users_entry_with_the_question_apart() {
        let w = World::new();
        let q = "Qu'est-ce qui te préoccupe en ce moment ?";
        let v = w.answer(None, Some(q), "Je me sens un peu dépassé.");
        assert_eq!(v.text, "Je me sens un peu dépassé.");
        assert_eq!(v.question.as_deref(), Some(q));
        assert_eq!(v.author, Authorship::User);
        assert_eq!(v.scope, PrivacyScope::PrivateOnly);
        assert!(v.session_id.is_some());
        let stored = w.repo.get_entry(v.id).unwrap().unwrap();
        assert_eq!(stored.entry.kind, EntryKind::Guided);
        assert_eq!(stored.question.as_deref(), Some(q));

        let next = w.answer(v.session_id, None, "Surtout le travail.");
        assert_eq!(next.session_id, v.session_id, "same sitting");

        let audit = w.audit.events();
        assert!(audit.iter().all(|e| e.operation == "journal.capture"));
        assert!(
            audit
                .iter()
                .all(|e| !e.target.contains("dépassé") && !e.target.contains("préoccupe")),
            "the audit log holds ids only"
        );
    }

    #[test]
    fn empty_answer_is_rejected_and_nothing_is_saved() {
        let w = World::new();
        let err = CaptureGuidedAnswer { deps: w.deps() }
            .execute(None, None, "  ")
            .unwrap_err();
        assert_eq!(err, AppError::InvalidInput(DomainError::EmptyEntry));
        assert!(
            w.repo
                .list_by_date(w.clock.now().local_date())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn follow_up_from_the_model_sees_the_dialog_as_data() {
        let w = World::new();
        let v = w.answer(
            None,
            Some("Qu'est-ce qui te préoccupe ?"),
            "Je me sens dépassé par ma journée.",
        );
        let chat = FakeChat::replying(GOOD);
        let f = w.follow_up(Some(&chat), v.session_id.unwrap());
        assert_eq!(f.origin, FollowUpOrigin::Model);
        assert_eq!(f.question, GOOD);
        assert_eq!(f.model_id.as_deref(), Some("fake-chat-v1"));

        let prompt = chat.last_prompt();
        assert_eq!(prompt.len(), 2);
        assert!(prompt[0].content.contains("Tutoie-le"));
        assert!(
            prompt[1]
                .content
                .contains("<question>Qu'est-ce qui te préoccupe ?</question>")
        );
        assert!(
            prompt[1]
                .content
                .contains("<answer>Je me sens dépassé par ma journée.</answer>")
        );

        // Not stored until answered.
        assert_eq!(w.repo.list_session(v.session_id.unwrap()).unwrap().len(), 1);
        let last = w.audit.events().last().unwrap().clone();
        assert_eq!(last.operation, "journal.follow_up");
        assert!(last.target.ends_with(" model"));
        assert!(!last.target.contains("dépassé"));
    }

    #[test]
    fn rule_breaking_or_missing_model_gives_a_built_in_question() {
        let w = World::new();
        let v = w.answer(None, Some("Comment ça va ?"), "Je suis fatigué.");
        let session = v.session_id.unwrap();

        let therapist = FakeChat::replying("Je t'entends, c'est valide. Qu'est-ce qui te fatigue ?");
        let f = w.follow_up(Some(&therapist), session);
        assert_eq!(
            f.origin,
            FollowUpOrigin::Fallback(FallbackReason::Rejected(FollowUpProblem::BannedPhrase))
        );
        assert_eq!(f.question, "Qu'est-ce qui rend ça important pour toi ?");

        let vous = FakeChat::replying("C'est lourd. Qu'est-ce qui vous fatigue ?");
        assert_eq!(
            w.follow_up(Some(&vous), session).origin.code(),
            "fallback:wrong_register"
        );

        let none = w.follow_up(None, session);
        assert_eq!(none.origin, FollowUpOrigin::Fallback(FallbackReason::NoModel));
        assert!(none.question.ends_with('?'));
    }

    struct BrokenChat;
    impl InferenceModel for BrokenChat {
        fn model_id(&self) -> &str {
            "broken"
        }
        fn generate(
            &self,
            _: &[ChatMessage],
            _: &GenerationOptions,
            _: &mut dyn FnMut(&str) -> StreamControl,
        ) -> Result<crate::ports::GenerationStats, ModelError> {
            Err(ModelError::Failed("metal".into()))
        }
    }

    #[test]
    fn model_failure_falls_back_and_fallbacks_do_not_repeat() {
        let w = World::new();
        let first = w.answer(None, Some("Peux-tu en dire un peu plus ?"), "Le travail.");
        let session = first.session_id;
        let f = w.follow_up(Some(&BrokenChat), session.unwrap());
        assert_eq!(f.origin.code(), "fallback:model_failed");
        assert_ne!(
            f.question, "Peux-tu en dire un peu plus ?",
            "already asked in this sitting"
        );
    }

    #[test]
    fn follow_up_answers_in_english_after_an_english_answer() {
        let w = World::new();
        let v = w.answer(
            None,
            Some("Comment ça va ?"),
            "I am tired and the meeting was long",
        );
        let f = w.follow_up(None, v.session_id.unwrap());
        assert_eq!(f.question, "What made that matter to you?");
        let chat = FakeChat::replying("The meeting dragged on. What made it feel so long?");
        let f = w.follow_up(Some(&chat), v.session_id.unwrap());
        assert_eq!(f.origin, FollowUpOrigin::Model);
        assert!(
            chat.last_prompt()[0]
                .content
                .contains("in English about their latest answer")
        );
    }

    #[test]
    fn preview_thinks_ahead_on_the_unsaved_draft_without_storing_anything() {
        let w = World::new();
        // No question above the first answer: the draft is the first follow-up.
        let first = w.answer(None, None, "Je me sens dépassé.");
        let session = first.session_id;
        let chat = FakeChat::replying(GOOD);
        let ask = AskFollowUp {
            deps: w.deps(),
            chat: Some(&chat),
            persona: Persona::default(),
            voice: QuestionVoice::default(),
        };
        let audited = w.audit.events().len();
        let f = ask
            .preview(
                session,
                Some("Qu'est-ce qui pèse le plus ?"),
                "Le dossier Martin.",
                &|| false,
            )
            .unwrap()
            .expect("not cancelled");
        assert_eq!(f.question, GOOD);
        assert_eq!(f.origin, FollowUpOrigin::Model);
        let user = &chat.last_prompt()[1].content;
        assert!(
            user.contains("<answer>Je me sens dépassé.</answer>"),
            "earlier answers are context"
        );
        assert!(user.contains("<question>Qu'est-ce qui pèse le plus ?</question>"));
        assert!(
            user.contains("<answer>Le dossier Martin.</answer>"),
            "the draft is the latest answer"
        );
        assert_eq!(
            w.repo.list_session(session.unwrap()).unwrap().len(),
            1,
            "the draft is not saved"
        );
        assert_eq!(w.audit.events().len(), audited, "previews are not audited");

        // A first answer has no sitting yet.
        assert!(ask.preview(None, None, "Bonjour.", &|| false).unwrap().is_some());
        assert_eq!(
            ask.preview(None, None, "  ", &|| false),
            Err(AppError::InvalidInput(DomainError::EmptyEntry))
        );
    }

    #[test]
    fn a_cancelled_preview_returns_nothing() {
        let w = World::new();
        let chat = FakeChat::replying(GOOD);
        let ask = AskFollowUp {
            deps: w.deps(),
            chat: Some(&chat),
            persona: Persona::default(),
            voice: QuestionVoice::default(),
        };
        assert_eq!(ask.preview(None, None, "Bonjour.", &|| true).unwrap(), None);
    }

    #[test]
    fn generation_stops_at_the_first_question_mark() {
        let w = World::new();
        let v = w.answer(None, None, "Je suis fatigué.");
        let chat = FakeChat::replying("Tu es fatigué. Qu'est-ce qui te fatigue ? Et puis aussi ? Encore ?");
        let f = w.follow_up(Some(&chat), v.session_id.unwrap());
        assert_eq!(f.origin, FollowUpOrigin::Model);
        // The opening only repeated the answer, so it is dropped too.
        assert_eq!(f.question, "Qu'est-ce qui te fatigue ?");
    }

    #[test]
    fn a_disengaged_reply_changes_topic_without_the_model() {
        let w = World::new();
        let chat = FakeChat::replying(GOOD);
        let a = w.answer(
            None,
            Some("What happened today that you'd like to remember?"),
            "I worked at my grandparents' house",
        );
        let b = w.answer(
            a.session_id,
            Some("Working on the house, or from there?"),
            "What the heck would I care about that?",
        );
        let f = w.follow_up(Some(&chat), b.session_id.unwrap());
        assert_eq!(f.origin.code(), "topic_change:disengaged");
        assert_eq!(
            f.question,
            "Fair enough. Anything else from today worth keeping, or shall we stop here?"
        );
        assert!(chat.last_prompt().is_empty(), "the model is not called");
        // "bof" after French answers: the sitting stays French.
        let c = w.answer(None, None, "J'ai revu ma sœur après six mois.");
        let d = w.answer(c.session_id, Some("Qu'est-ce qui vous a réunis ?"), "bof");
        let f = w.follow_up(Some(&chat), d.session_id.unwrap());
        assert_eq!(
            f.question,
            "D'accord. Autre chose d'aujourd'hui à garder, ou on s'arrête là ?"
        );
    }

    #[test]
    fn at_most_two_follow_ups_per_subject() {
        let w = World::new();
        let chat = FakeChat::replying_in_turn(&[
            "What made it hard to start?",
            "Why does the scope keep moving?",
            "Who else is waiting on the report?",
            "What made today the day for that lunch?",
        ]);
        let open = "What's on your mind right now that you'd like to set down before your day begins?";
        let a = w.answer(
            None,
            Some(open),
            "The client report is due Friday and I haven't started.",
        );
        let s = a.session_id;
        assert_eq!(w.follow_up(Some(&chat), s.unwrap()).origin, FollowUpOrigin::Model);
        w.answer(
            s,
            Some("What made it hard to start?"),
            "My manager keeps changing the scope every day.",
        );
        assert_eq!(w.follow_up(Some(&chat), s.unwrap()).origin, FollowUpOrigin::Model);
        w.answer(
            s,
            Some("Why does the scope keep moving?"),
            "I will talk to her tomorrow and push back.",
        );
        let f = w.follow_up(Some(&chat), s.unwrap());
        assert_eq!(f.origin.code(), "topic_change:thread_done");
        assert_eq!(
            f.question,
            "Thanks. Is there anything else from today you'd like to write about?"
        );
        // A new subject starts after the topic change.
        w.answer(
            s,
            Some(&f.question),
            "Yes, lunch with Sam about his new job in Berlin.",
        );
        assert_eq!(w.follow_up(Some(&chat), s.unwrap()).origin, FollowUpOrigin::Model);
    }

    #[test]
    fn sensory_questions_are_rejected() {
        let w = World::new();
        let v = w.answer(None, None, "I worked at my grandparents' house today.");
        let chat = FakeChat::replying("What was the first thing you saw when you walked through the door?");
        let f = w.follow_up(Some(&chat), v.session_id.unwrap());
        assert_eq!(f.origin.code(), "fallback:sensory_trivia");
        assert_eq!(f.question, "What made that matter to you?");
    }

    #[test]
    fn warm_up_reads_the_follow_up_instructions_once() {
        let chat = FakeChat::replying("x");
        warm_up(&chat, Persona::default(), QuestionVoice::default()).unwrap();
        let prompt = chat.last_prompt();
        assert!(
            prompt[0].content.contains("in English about their latest answer"),
            "the same (English) system prompt as follow-ups"
        );
        assert_eq!(
            warm_up(&BrokenChat, Persona::default(), QuestionVoice::default()),
            Err(AppError::ModelUnavailable("metal".into()))
        );
    }

    #[test]
    fn the_chosen_voice_reaches_the_follow_up_and_the_warm_up() {
        let w = World::new();
        let v = w.answer(None, Some("How was today?"), "Still torn about moving to Lyon");
        let chat = FakeChat::replying("What pulls you most towards Lyon?");
        let f = AskFollowUp {
            deps: w.deps(),
            chat: Some(&chat),
            persona: Persona::default(),
            voice: QuestionVoice::Decisions,
        }
        .execute(v.session_id.unwrap())
        .unwrap();
        assert_eq!(f.origin, FollowUpOrigin::Model);
        assert!(chat.last_prompt()[0].content.contains("Voice: decisions."));
        assert!(
            chat.last_prompt()[0].content.contains("No advice"),
            "a voice never lifts the rules"
        );

        let warm = FakeChat::replying("x");
        warm_up(&warm, Persona::default(), QuestionVoice::Gentle).unwrap();
        assert!(warm.last_prompt()[0].content.contains("Voice: gentle"));
    }

    #[test]
    fn unknown_or_empty_session_is_not_found() {
        let w = World::new();
        let err = AskFollowUp {
            deps: w.deps(),
            chat: None,
            persona: Persona::default(),
            voice: QuestionVoice::default(),
        }
        .execute(JournalSessionId::from_uuid(uuid::Uuid::from_u128(77)))
        .unwrap_err();
        assert_eq!(err, AppError::NotFound);
    }

    #[test]
    fn removing_a_question_keeps_the_answer_and_audits_ids_only() {
        let w = World::new();
        let v = w.answer(None, Some("Qu'est-ce qui te préoccupe ?"), "Le dossier Martin.");
        let after = RemoveGuidedQuestion { deps: w.deps() }.execute(v.id).unwrap();
        assert_eq!(after.question, None);
        assert_eq!(after.text, "Le dossier Martin.");
        assert_eq!(
            GetJournalEntry::new(&w.repo).execute(v.id).unwrap().question,
            None
        );
        let last = w.audit.events().last().unwrap().clone();
        assert_eq!(last.operation, "journal.remove_question");
        assert_eq!(last.target, v.id.to_string());
        assert_eq!(
            RemoveGuidedQuestion { deps: w.deps() }.execute(v.id),
            Err(AppError::NotFound)
        );
        let plain = CaptureJournalEntry::new(w.deps()).execute("libre").unwrap();
        assert_eq!(
            RemoveGuidedQuestion { deps: w.deps() }.execute(plain.id),
            Err(AppError::NotFound)
        );
    }

    /// Records every text the extractor is given.
    struct SpyExtractor {
        inner: FakeExtractor,
        seen: std::sync::Mutex<Vec<String>>,
    }
    impl MemoryExtractor for SpyExtractor {
        fn extractor_id(&self) -> &str {
            self.inner.extractor_id()
        }
        fn extract(
            &self,
            text: &str,
            written_at: Timestamp,
        ) -> Result<Vec<pai_domain::memory::RawCandidate>, ModelError> {
            self.seen.lock().unwrap().push(text.to_owned());
            self.inner.extract(text, written_at)
        }
    }

    #[test]
    fn memory_extraction_never_sees_the_question_and_cannot_quote_it() {
        let w = World::new();
        let q = "Qu'est-ce qui te préoccupe, toi qui détestes ton travail ?";
        let v = w.answer(None, Some(q), "Je pars à Lyon en mars.");
        // An extractor that "quotes" the question: the quote check must drop it.
        let spy = SpyExtractor {
            inner: FakeExtractor::new("spy-v1")
                .propose(
                    "Lyon",
                    "fact",
                    "Tu détestes ton travail.",
                    "toi qui détestes ton travail",
                )
                .propose(
                    "Lyon",
                    "decision",
                    "Tu pars à Lyon en mars.",
                    "Je pars à Lyon en mars.",
                ),
            seen: std::sync::Mutex::new(Vec::new()),
        };
        let progress = ConsolidatePending {
            deps: MemoryDeps {
                memories: &w.repo,
                embedder: None,
                clock: &w.clock,
                ids: &w.ids,
                audit: &w.audit,
            },
            extractor: &spy,
        }
        .execute(10)
        .unwrap();
        assert_eq!(*spy.seen.lock().unwrap(), ["Je pars à Lyon en mars."]);
        assert_eq!(progress.candidates_proposed, 1);
        assert_eq!(
            progress.proposals_dropped, 1,
            "a quote from the question is not grounded"
        );
        let kept = w
            .repo
            .candidates_for_source(w.repo.get_entry(v.id).unwrap().unwrap().entry.source_id);
        assert!(kept.unwrap().iter().all(|c| !c.statement.contains("détestes")));
    }
}
