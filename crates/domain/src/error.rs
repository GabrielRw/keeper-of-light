use thiserror::Error;

use crate::privacy::PrivacyScope;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("a journal entry cannot be empty")]
    EmptyEntry,
    #[error("a journal entry is limited to {max} characters (got {actual})")]
    EntryTooLong { max: usize, actual: usize },
    /// Only an explicit user action may widen who can see personal content
    /// (PRIVACY_AND_SECURITY.md §4, ARCHITECTURE.md invariant 2).
    #[error("only an explicit user action can widen visibility from {from} to {to}")]
    ScopeWideningNotAllowed { from: PrivacyScope, to: PrivacyScope },
    #[error("unknown {kind} value `{value}`")]
    UnknownValue { kind: &'static str, value: String },
    #[error("type at least one word to search")]
    EmptyQuery,
    #[error("a search must allow at least one privacy scope")]
    EmptyScopeFilter,
    #[error("this memory was not kept: {0}")]
    InvalidMemory(&'static str),
    #[error("this recovery code is not valid: {0}")]
    InvalidRecoveryCode(&'static str),
    #[error("this writing sample was not imported: {0}")]
    InvalidSample(crate::style::SampleProblem),
    #[error("a profile name must be 1 to {max} characters, on one line")]
    InvalidProfileName { max: usize },
    #[error("a profile with this name already exists")]
    ProfileNameTaken,
    #[error("demo profiles are read-only: add your own profile to change samples")]
    DemoReadOnly,
    #[error("this correction was not saved: {0}")]
    InvalidCorrection(&'static str),
    #[error("this brief was not saved: {0}")]
    InvalidBrief(&'static str),
    #[error("this judgment was not saved: {0}")]
    InvalidJudgment(&'static str),
    #[error("describe what the examples should be about")]
    EmptyTopic,
    #[error("this calendar range is not valid: {0}")]
    InvalidCalendarRange(&'static str),
    #[error("at most {max} notes can be kept")]
    TooManyNotes { max: usize },
    #[error("invalid timestamp: {0}")]
    InvalidTimestamp(&'static str),
    #[error("{0}")]
    InvalidDictation(&'static str),
    #[error("this plugin cannot be installed: {0}")]
    InvalidPlugin(crate::plugin::PluginProblem),
    #[error("the questionnaire was not saved: {0}")]
    InvalidAnswers(&'static str),
    #[error("this passage was not added: {0}")]
    InvalidExample(&'static str),
    #[error("this inference graph change was not made: {0}")]
    InvalidInference(&'static str),
}
