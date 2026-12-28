//! IPC commands. Each one: parse input → one use case on the container → DTO.
//!
//! DTOs are separate from application types so the IPC contract (generated
//! into TypeScript by tauri-specta) stays explicit and stable. Commands that
//! touch storage are `async` and run on a blocking thread, so the UI thread
//! never waits on disk I/O.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use pai_application::AppError;
use pai_application::agent::AgentEvent;
use pai_application::calendar::CalendarRange;
use pai_application::domain::guided::QuestionVoice;
use pai_application::domain::ids::TrialId;
use pai_application::domain::ids::{CandidateId, ClaimId, ConversationId};
use pai_application::domain::ids::{JournalEntryId, JournalSessionId};
use pai_application::domain::ids::{WritingProfileId, WritingSampleId};
use pai_application::domain::memory::{Candidate, Claim, EvidenceSpan, MemoryKind, Relation};
use pai_application::domain::privacy::{Authorship, PrivacyScope};
use pai_application::domain::style::{SampleOrigin, StyleLabel};
use pai_application::domain::style_eval::{
    ArmResult, BriefSource, ContextResults, DraftBrief, DraftLanguage,
};
use pai_application::domain::style_profile::{ObservationKey, ObservationOverride, Observed};
use pai_application::domain::time::LocalDate;
use pai_application::domain::time::Timestamp;
use pai_application::journal::{JournalDay, JournalEntryView};
use pai_application::ports::DaySummary;
use pai_application::ports::{AgentMessage, AgentRole, ConversationSummary, StreamControl};
use pai_application::ports::{CalendarItem, CalendarSource};
use pai_application::ports::{LabelFilter, SampleCounts, SampleFilter};
use pai_application::search::SearchResults;
use pai_application::style::{
    ImportReport, SampleUpload, SkipReason, WritingSampleDetail, WritingSampleView,
};
use pai_application::style_eval::{BlindTrialView, JudgmentInput, TestCaseView};
use pai_application::style_profile::{StyleExamples, StyleProfileView};
use pai_bootstrap::{
    ChatStatus, ConsolidationStatus, Container, DictationStatus, InstallState, LibraryStatus, Location,
    ModelRole, MoveAction, PlannedFolder, SemanticStatus, ShownQuestion,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;
use tauri::ipc::Channel;

type AppState<'a> = State<'a, Arc<Container>>;

// ---------- errors ----------

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IpcErrorKind {
    /// The input broke a rule (e.g. empty entry). Show the message inline.
    InvalidInput,
    NotFound,
    /// The library is not open (missing drive, missing key, ...).
    Unavailable,
    /// Stored data could not be read.
    Corrupt,
    /// A bug or unexpected failure in the app itself.
    Internal,
}

/// Error shape sent to the UI. Never contains journal content.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub kind: IpcErrorKind,
    pub message: String,
}

impl IpcError {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            kind: IpcErrorKind::InvalidInput,
            message: message.into(),
        }
    }
}

impl From<AppError> for IpcError {
    fn from(e: AppError) -> Self {
        let kind = match &e {
            AppError::InvalidInput(_) => IpcErrorKind::InvalidInput,
            AppError::NotFound => IpcErrorKind::NotFound,
            AppError::StorageUnavailable(_)
            | AppError::EnvironmentUnavailable(_)
            | AppError::ModelUnavailable(_)
            | AppError::ServiceUnavailable(_) => IpcErrorKind::Unavailable,
            AppError::StorageCorrupt(_) => IpcErrorKind::Corrupt,
        };
        Self {
            kind,
            message: e.to_string(),
        }
    }
}

/// Run a storage-touching call off the async runtime's worker threads.
async fn blocking<T: Send + 'static>(
    container: &AppState<'_>,
    f: impl FnOnce(&Container) -> Result<T, AppError> + Send + 'static,
) -> Result<T, IpcError> {
    let container = Arc::clone(container);
    tauri::async_runtime::spawn_blocking(move || f(&container))
        .await
        .map_err(|e| IpcError {
            kind: IpcErrorKind::Internal,
            message: format!("background task failed: {e}"),
        })?
        .map_err(Into::into)
}

// ---------- app info ----------

/// Basic information about the running app, shown in Settings → About.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoDto {
    pub name: String,
    pub version: String,
    pub host: String,
    pub host_version: String,
    pub os: String,
    pub arch: String,
    pub domain_model_version: String,
    /// Encrypted personal library folder.
    pub data_dir: String,
    /// Model weights folder (kept separate from user data).
    pub models_dir: String,
    /// Whether the library is open; if not, why (safe to display).
    pub library: LibraryStatusDto,
    /// Development build: dev library and a key file instead of the Keychain.
    pub dev_mode: bool,
    /// The models folder exists (a chosen one may be on an unplugged drive).
    pub models_reachable: bool,
    /// The library folder the owner chose; `None` for the app data folder.
    pub chosen_data_dir: Option<String>,
    /// The models folder the owner chose; `None` for the app data folder.
    pub chosen_models_dir: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LibraryStatusDto {
    Ready,
    Unavailable {
        message: String,
    },
    /// Intact but its key is missing or wrong: the recovery code unlocks it.
    Locked {
        message: String,
    },
}

impl From<LibraryStatus> for LibraryStatusDto {
    fn from(s: LibraryStatus) -> Self {
        match s {
            LibraryStatus::Ready => Self::Ready,
            LibraryStatus::Unavailable(message) => Self::Unavailable { message },
            LibraryStatus::Locked(message) => Self::Locked { message },
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn app_info(container: AppState<'_>) -> Result<AppInfoDto, IpcError> {
    let info = container.get_app_info()?;
    let (chosen_data, chosen_models) = container.chosen_storage();
    Ok(AppInfoDto {
        name: info.runtime.app_name,
        version: info.runtime.app_version,
        host: info.runtime.host_name,
        host_version: info.runtime.host_version,
        os: info.runtime.os,
        arch: info.runtime.arch,
        domain_model_version: info.domain_model_version.to_string(),
        data_dir: info.storage.data_dir.display().to_string(),
        models_dir: info.storage.models_dir.display().to_string(),
        library: container.library_status().into(),
        dev_mode: container.dev_mode(),
        models_reachable: container.models_folder_reachable(),
        chosen_data_dir: chosen_data.map(|p| p.display().to_string()),
        chosen_models_dir: chosen_models.map(|p| p.display().to_string()),
    })
}

// ---------- journal ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyScopeDto {
    PrivateOnly,
    PersonalAgent,
    Professional,
    PublicContentApproved,
}

impl From<PrivacyScopeDto> for PrivacyScope {
    fn from(s: PrivacyScopeDto) -> Self {
        match s {
            PrivacyScopeDto::PrivateOnly => Self::PrivateOnly,
            PrivacyScopeDto::PersonalAgent => Self::PersonalAgent,
            PrivacyScopeDto::Professional => Self::Professional,
            PrivacyScopeDto::PublicContentApproved => Self::PublicContentApproved,
        }
    }
}

impl From<PrivacyScope> for PrivacyScopeDto {
    fn from(s: PrivacyScope) -> Self {
        match s {
            PrivacyScope::PrivateOnly => Self::PrivateOnly,
            PrivacyScope::PersonalAgent => Self::PersonalAgent,
            PrivacyScope::Professional => Self::Professional,
            PrivacyScope::PublicContentApproved => Self::PublicContentApproved,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AuthorshipDto {
    User,
    ThirdParty,
    AiGenerated,
    Unknown,
}

impl From<AuthorshipDto> for Authorship {
    fn from(a: AuthorshipDto) -> Self {
        match a {
            AuthorshipDto::User => Self::User,
            AuthorshipDto::ThirdParty => Self::ThirdParty,
            AuthorshipDto::AiGenerated => Self::AiGenerated,
            AuthorshipDto::Unknown => Self::Unknown,
        }
    }
}

impl From<Authorship> for AuthorshipDto {
    fn from(a: Authorship) -> Self {
        match a {
            Authorship::User => Self::User,
            Authorship::ThirdParty => Self::ThirdParty,
            Authorship::AiGenerated => Self::AiGenerated,
            Authorship::Unknown => Self::Unknown,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntryDto {
    pub id: String,
    /// Exactly what the user wrote.
    pub text: String,
    /// Milliseconds since the Unix epoch (UTC). A float on the wire (exact up to
    /// 2^53 ms, ~year 287396); never NaN, so exported as a plain `number`.
    #[specta(type = u32)]
    pub created_at_ms: f64,
    /// The user's UTC offset when writing, in minutes (e.g. 60 for Paris in winter).
    pub utc_offset_minutes: i16,
    /// `YYYY-MM-DD`, the day as the user experienced it.
    pub local_date: String,
    pub scope: PrivacyScopeDto,
    pub author: AuthorshipDto,
    /// The guided-journal sitting this entry belongs to (ADR 0008).
    pub session_id: Option<String>,
    /// The AI-authored question this entry answers. Never part of `text`.
    pub question: Option<String>,
}

impl From<JournalEntryView> for JournalEntryDto {
    fn from(v: JournalEntryView) -> Self {
        Self {
            id: v.id.to_string(),
            text: v.text,
            created_at_ms: v.created_at.unix_ms() as f64,
            utc_offset_minutes: v.created_at.offset_minutes(),
            local_date: v.local_date.to_string(),
            scope: v.scope.into(),
            author: v.author.into(),
            session_id: v.session_id.map(|s| s.to_string()),
            question: v.question,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JournalDayDto {
    pub date: String,
    pub is_today: bool,
    pub entries: Vec<JournalEntryDto>,
}

impl From<JournalDay> for JournalDayDto {
    fn from(d: JournalDay) -> Self {
        Self {
            date: d.date.to_string(),
            is_today: d.is_today,
            entries: d.entries.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DaySummaryDto {
    pub date: String,
    pub entry_count: u32,
}

impl From<DaySummary> for DaySummaryDto {
    fn from(d: DaySummary) -> Self {
        Self {
            date: d.date.to_string(),
            entry_count: d.entry_count,
        }
    }
}

// ---------- calendar (read-only) ----------

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CalendarSourceDto {
    Journal,
    Chat,
    Memory,
    Review,
    Sample,
    Mentioned,
    Upcoming,
}

impl From<CalendarSource> for CalendarSourceDto {
    fn from(s: CalendarSource) -> Self {
        match s {
            CalendarSource::Journal => Self::Journal,
            CalendarSource::Chat => Self::Chat,
            CalendarSource::Memory => Self::Memory,
            CalendarSource::Review => Self::Review,
            CalendarSource::Sample => Self::Sample,
            CalendarSource::Mentioned => Self::Mentioned,
            CalendarSource::Upcoming => Self::Upcoming,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CalendarItemDto {
    pub source: CalendarSourceDto,
    /// `YYYY-MM-DD`, with the item's own UTC offset.
    pub date: String,
    /// `HH:MM` local time when it happened (first message, for chats).
    pub time: String,
    #[specta(type = u32)]
    pub at_ms: f64,
    /// Entry, conversation, memory, candidate or writing-sample id.
    pub id: String,
    /// A one-line preview, at most 120 characters.
    pub label: String,
    pub scope: Option<PrivacyScopeDto>,
    pub memory_kind: Option<MemoryKindDto>,
    pub session_id: Option<String>,
    /// Messages that day for chats; 1 otherwise.
    pub count: u32,
    pub superseded: bool,
    /// For mentioned and upcoming days: the day the entry was written.
    pub written_on: Option<String>,
}

impl From<CalendarItem> for CalendarItemDto {
    fn from(i: CalendarItem) -> Self {
        Self {
            source: i.source.into(),
            date: i.date.to_string(),
            time: i.at.local_time_hhmm(),
            at_ms: i.at.unix_ms() as f64,
            id: i.id.to_string(),
            label: i.text,
            scope: i.scope.map(Into::into),
            memory_kind: i.memory_kind.map(Into::into),
            session_id: i.session.map(|s| s.to_string()),
            count: i.count,
            superseded: i.superseded,
            written_on: i.written_on.map(|d| d.to_string()),
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CalendarRangeDto {
    pub from: String,
    pub to: String,
    /// Today in the user's current timezone.
    pub today: String,
    pub items: Vec<CalendarItemDto>,
}

impl From<CalendarRange> for CalendarRangeDto {
    fn from(r: CalendarRange) -> Self {
        Self {
            from: r.from.to_string(),
            to: r.to.to_string(),
            today: r.today.to_string(),
            items: r.items.into_iter().map(Into::into).collect(),
        }
    }
}

/// Everything dated from `from` to `to` (`YYYY-MM-DD`, inclusive, at most 100
/// days): entries, chats, memories, reviews, writing samples, and the days
/// entries mention (ADR 0010). Read-only.
#[tauri::command]
#[specta::specta]
pub async fn list_calendar_range(
    container: AppState<'_>,
    from: String,
    to: String,
) -> Result<CalendarRangeDto, IpcError> {
    let parse = |d: &str| {
        d.parse::<LocalDate>()
            .map_err(|e| IpcError::invalid(e.to_string()))
    };
    let (from, to) = (parse(&from)?, parse(&to)?);
    blocking(&container, move |c| c.list_calendar_range(from, to))
        .await
        .map(Into::into)
}

/// Save a typed journal entry. It is stored, encrypted, before this returns.
#[tauri::command]
#[specta::specta]
pub async fn capture_journal_entry(
    container: AppState<'_>,
    text: String,
) -> Result<JournalEntryDto, IpcError> {
    blocking(&container, move |c| c.capture_journal_entry(&text))
        .await
        .map(Into::into)
}

/// Entries of one day (`YYYY-MM-DD`), or of today when `date` is null.
#[tauri::command]
#[specta::specta]
pub async fn list_journal_day(
    container: AppState<'_>,
    date: Option<String>,
) -> Result<JournalDayDto, IpcError> {
    let date = date
        .map(|d| d.parse::<LocalDate>())
        .transpose()
        .map_err(|e| IpcError::invalid(e.to_string()))?;
    blocking(&container, move |c| c.list_journal_day(date))
        .await
        .map(Into::into)
}

/// Days that have entries, newest first.
#[tauri::command]
#[specta::specta]
pub async fn list_journal_days(container: AppState<'_>, limit: u32) -> Result<Vec<DaySummaryDto>, IpcError> {
    blocking(&container, move |c| c.list_journal_days(limit))
        .await
        .map(|days| days.into_iter().map(Into::into).collect())
}

#[tauri::command]
#[specta::specta]
pub async fn get_journal_entry(container: AppState<'_>, id: String) -> Result<JournalEntryDto, IpcError> {
    let id = parse_entry_id(&id)?;
    blocking(&container, move |c| c.get_journal_entry(id))
        .await
        .map(Into::into)
}

fn parse_entry_id(id: &str) -> Result<JournalEntryId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

/// The user changes who may use an entry (and everything derived from it).
#[tauri::command]
#[specta::specta]
pub async fn change_entry_scope(
    container: AppState<'_>,
    id: String,
    scope: PrivacyScopeDto,
) -> Result<JournalEntryDto, IpcError> {
    let id = parse_entry_id(&id)?;
    blocking(&container, move |c| c.change_entry_scope(id, scope.into()))
        .await
        .map(Into::into)
}

/// The user corrects an entry's text. Returns the replacement entry, which
/// has a new id (the old one and everything derived from it are erased).
#[tauri::command]
#[specta::specta]
pub async fn edit_journal_entry(
    container: AppState<'_>,
    id: String,
    text: String,
) -> Result<JournalEntryDto, IpcError> {
    let id = parse_entry_id(&id)?;
    blocking(&container, move |c| c.edit_journal_entry(id, &text))
        .await
        .map(Into::into)
}

/// Permanently erase an entry: text, search index, vectors. Cannot be undone.
#[tauri::command]
#[specta::specta]
pub async fn forget_journal_entry(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    let id = parse_entry_id(&id)?;
    blocking(&container, move |c| c.forget_journal_entry(id)).await
}

// ---------- guided journal (ADR 0008) ----------

/// The voice the app asks in (a per-Mac preference, sent with each request).
#[derive(Debug, Clone, Copy, Default, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum QuestionVoiceDto {
    #[default]
    Reflective,
    Gentle,
    Curious,
    Decisions,
    People,
    Energy,
}

impl From<QuestionVoiceDto> for QuestionVoice {
    fn from(v: QuestionVoiceDto) -> Self {
        match v {
            QuestionVoiceDto::Reflective => Self::Reflective,
            QuestionVoiceDto::Gentle => Self::Gentle,
            QuestionVoiceDto::Curious => Self::Curious,
            QuestionVoiceDto::Decisions => Self::Decisions,
            QuestionVoiceDto::People => Self::People,
            QuestionVoiceDto::Energy => Self::Energy,
        }
    }
}

fn parse_session_id(id: &str) -> Result<JournalSessionId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

/// The opening question of a guided sitting, or another one: questions in
/// `shown` (and those stored in the sitting) are skipped. No model involved.
#[tauri::command]
#[specta::specta]
pub async fn guided_question(
    container: AppState<'_>,
    session_id: Option<String>,
    shown: Vec<String>,
) -> Result<String, IpcError> {
    let session = session_id.as_deref().map(parse_session_id).transpose()?;
    blocking(&container, move |c| c.guided_question(session, &shown)).await
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShownQuestionDto {
    pub text: String,
    /// When the question appeared, ms since the Unix epoch (UTC).
    #[specta(type = u32)]
    pub shown_at_ms: f64,
}

/// Save a guided answer, with the question it answers stored apart as
/// AI-generated text. `sessionId: null` starts a new sitting.
#[tauri::command]
#[specta::specta]
pub async fn capture_guided_answer(
    container: AppState<'_>,
    session_id: Option<String>,
    question: Option<ShownQuestionDto>,
    answer: String,
) -> Result<JournalEntryDto, IpcError> {
    let session = session_id.as_deref().map(parse_session_id).transpose()?;
    let question = question.map(|q| ShownQuestion {
        text: q.text,
        shown_at_ms: q.shown_at_ms as i64,
    });
    blocking(&container, move |c| {
        c.capture_guided_answer(session, question.as_ref(), &answer)
    })
    .await
    .map(Into::into)
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpDto {
    /// Shown to the user; stored only once they answer it.
    pub question: String,
    /// `model`, or `fallback:<reason>` when a built-in question was used.
    pub origin: String,
    pub model_id: Option<String>,
}

impl From<pai_bootstrap::FollowUp> for FollowUpDto {
    fn from(f: pai_bootstrap::FollowUp) -> Self {
        Self {
            question: f.question,
            origin: f.origin.code().to_owned(),
            model_id: f.model_id,
        }
    }
}

/// Numbers guided-journal generations: only the latest may run, so a
/// preview for text the user has since changed stops at its next token.
#[derive(Default)]
pub struct GuidedGeneration(Arc<AtomicU64>);

impl GuidedGeneration {
    /// Start a generation: every earlier one is now cancelled.
    fn start(&self) -> impl Fn() -> bool + Send + 'static {
        let counter = Arc::clone(&self.0);
        let mine = counter.fetch_add(1, Ordering::SeqCst) + 1;
        move || counter.load(Ordering::SeqCst) != mine
    }
}

/// The next question of a sitting, about its latest answer. Loads the chat
/// model on first use; falls back to a built-in question without it.
/// Cancels any preview still running.
#[tauri::command]
#[specta::specta]
pub async fn guided_follow_up(
    container: AppState<'_>,
    generation: State<'_, GuidedGeneration>,
    session_id: String,
    voice: Option<QuestionVoiceDto>,
) -> Result<FollowUpDto, IpcError> {
    let session = parse_session_id(&session_id)?;
    let voice = voice.unwrap_or_default().into();
    let _ = generation.start();
    blocking(&container, move |c| c.guided_follow_up(session, voice))
        .await
        .map(Into::into)
}

/// The guided journal opened: load the chat model, cache its instructions
/// and pause memory extraction during the sitting. `false`: no chat model.
#[tauri::command]
#[specta::specta]
pub async fn guided_warm_up(
    container: AppState<'_>,
    voice: Option<QuestionVoiceDto>,
) -> Result<bool, IpcError> {
    let voice = voice.unwrap_or_default().into();
    blocking(&container, move |c| c.guided_warm_up(voice)).await
}

/// "Async thinking": the follow-up for an answer still being written, so it
/// is ready on Next. Nothing is stored. `null` when a newer request (or
/// `cancel_guided_preview`) superseded it.
#[tauri::command]
#[specta::specta]
pub async fn guided_preview_follow_up(
    container: AppState<'_>,
    generation: State<'_, GuidedGeneration>,
    session_id: Option<String>,
    question: Option<String>,
    draft: String,
    voice: Option<QuestionVoiceDto>,
) -> Result<Option<FollowUpDto>, IpcError> {
    let session = session_id.as_deref().map(parse_session_id).transpose()?;
    let voice = voice.unwrap_or_default().into();
    let cancelled = generation.start();
    blocking(&container, move |c| {
        c.guided_preview(session, question.as_deref(), &draft, voice, &cancelled)
    })
    .await
    .map(|f| f.map(Into::into))
}

/// The user left the guided journal: memory extraction may resume at once.
#[tauri::command]
#[specta::specta]
pub async fn guided_end(container: AppState<'_>) -> Result<(), IpcError> {
    blocking(&container, |c| {
        c.guided_end();
        Ok(())
    })
    .await
}

/// Stop any guided preview in progress (the user kept typing).
#[tauri::command]
#[specta::specta]
pub fn cancel_guided_preview(generation: State<'_, GuidedGeneration>) {
    let _ = generation.start();
}

/// Erase the question stored with a guided answer. The answer stays.
#[tauri::command]
#[specta::specta]
pub async fn remove_guided_question(
    container: AppState<'_>,
    id: String,
) -> Result<JournalEntryDto, IpcError> {
    let id = parse_entry_id(&id)?;
    blocking(&container, move |c| c.remove_guided_question(id))
        .await
        .map(Into::into)
}

// ---------- search ----------

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SnippetPartDto {
    pub text: String,
    pub highlight: bool,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchHitDto {
    pub entry: JournalEntryDto,
    pub snippet: Vec<SnippetPartDto>,
    pub matched_by_keyword: bool,
    pub matched_by_meaning: bool,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultsDto {
    pub hits: Vec<SearchHitDto>,
    /// `false`: keyword-only results (no embedding model available).
    pub used_meaning: bool,
}

impl From<SearchResults> for SearchResultsDto {
    fn from(r: SearchResults) -> Self {
        Self {
            used_meaning: r.used_meaning,
            hits: r
                .hits
                .into_iter()
                .map(|h| SearchHitDto {
                    matched_by_keyword: h.matched_by.keyword,
                    matched_by_meaning: h.matched_by.meaning,
                    snippet: h
                        .snippet
                        .into_iter()
                        .map(|p| SnippetPartDto {
                            text: p.text,
                            highlight: p.highlight,
                        })
                        .collect(),
                    entry: h.entry.into(),
                })
                .collect(),
        }
    }
}

/// Search the whole library (all scopes: the user browsing their own data).
#[tauri::command]
#[specta::specta]
pub async fn search_library(
    container: AppState<'_>,
    query: String,
    limit: u32,
) -> Result<SearchResultsDto, IpcError> {
    blocking(&container, move |c| c.search(&query, None, limit))
        .await
        .map(Into::into)
}

#[derive(Debug, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SemanticStatusDto {
    Loading,
    Ready {
        #[serde(rename = "modelId")]
        model_id: String,
    },
    Unavailable {
        message: String,
    },
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchStatusDto {
    pub semantic: SemanticStatusDto,
    /// Chunks with a vector / still waiting. `null` if the library is closed.
    pub indexed: Option<u32>,
    pub pending: Option<u32>,
}

#[tauri::command]
#[specta::specta]
pub fn search_status(container: AppState<'_>) -> SearchStatusDto {
    let s = container.search_status();
    SearchStatusDto {
        semantic: match s.semantic {
            SemanticStatus::Loading => SemanticStatusDto::Loading,
            SemanticStatus::Ready { model_id } => SemanticStatusDto::Ready { model_id },
            SemanticStatus::Unavailable(message) => SemanticStatusDto::Unavailable { message },
        },
        indexed: s
            .index
            .as_ref()
            .map(|i| i.indexed.min(u64::from(u32::MAX)) as u32),
        pending: s
            .index
            .as_ref()
            .map(|i| i.pending.min(u64::from(u32::MAX)) as u32),
    }
}

// ---------- agent (M3) ----------

/// Set by `cancel_agent`; checked while an answer streams.
#[derive(Default)]
pub struct AgentCancel(Arc<AtomicBool>);

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceDto {
    /// The `[n]` number the answer uses.
    pub number: u32,
    pub entry: JournalEntryDto,
    pub cited: bool,
}

/// Streamed to the UI while an answer is produced.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentStreamEvent {
    Started {
        #[serde(rename = "conversationId")]
        conversation_id: String,
        #[serde(rename = "questionId")]
        question_id: String,
        /// Entries given to the model, numbered as in the answer.
        evidence: Vec<StartedEvidenceDto>,
        /// Confirmed memories given to the model, cited as `[Mn]`.
        memories: Vec<MemoryRefDto>,
        /// Reference notes given to the model, cited as `[Nn]`.
        notes: Vec<NoteRefDto>,
    },
    Text {
        text: String,
    },
}

/// Characters of a note shown under an answer.
const NOTE_EXCERPT: usize = 600;

/// A note from another app found for a question.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NoteRefDto {
    pub number: u32,
    /// Whether the model was given it. Otherwise it is only listed.
    pub given: bool,
    pub cited: bool,
    pub title: String,
    pub path: String,
    /// How the note starts.
    pub excerpt: String,
}

impl NoteRefDto {
    fn new(
        number: u32,
        given: bool,
        cited: bool,
        note: pai_application::domain::note::ReferenceNote,
    ) -> Self {
        Self {
            number,
            given,
            cited,
            title: note.title,
            path: note.path,
            excerpt: note.text.chars().take(NOTE_EXCERPT).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartedEvidenceDto {
    pub number: u32,
    pub entry_id: String,
    pub local_date: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GenerationDto {
    pub model_id: String,
    pub prompt_tokens: u32,
    pub generated_tokens: u32,
    pub time_to_first_token_ms: u32,
    pub total_ms: u32,
    pub stopped: bool,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AgentRoleDto {
    User,
    Assistant,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessageDto {
    pub id: String,
    pub role: AgentRoleDto,
    pub content: String,
    #[specta(type = u32)]
    pub created_at_ms: f64,
    pub utc_offset_minutes: i16,
    /// Sources still in the journal (forgotten ones are gone, and so are
    /// answers built on them).
    pub evidence: Vec<EvidenceDto>,
    /// Memories still kept (forgotten ones are gone, with answers that used them).
    pub memories: Vec<MemoryRefDto>,
    /// Reference notes still kept (ADR 0022).
    pub notes: Vec<NoteRefDto>,
    pub generation: Option<GenerationDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConversationDto {
    pub id: String,
    pub title: String,
    pub message_count: u32,
    #[specta(type = u32)]
    pub last_message_at_ms: f64,
}

impl From<ConversationSummary> for ConversationDto {
    fn from(s: ConversationSummary) -> Self {
        Self {
            id: s.conversation.id.to_string(),
            title: s.conversation.title,
            message_count: s.message_count,
            last_message_at_ms: s.last_message_at.unix_ms() as f64,
        }
    }
}

fn message_dto(container: &Container, m: AgentMessage) -> AgentMessageDto {
    AgentMessageDto {
        id: m.id.to_string(),
        role: match m.role {
            AgentRole::User => AgentRoleDto::User,
            AgentRole::Assistant => AgentRoleDto::Assistant,
        },
        content: m.content,
        created_at_ms: m.created_at.unix_ms() as f64,
        utc_offset_minutes: m.created_at.offset_minutes(),
        evidence: m
            .evidence
            .iter()
            .filter_map(|e| {
                container
                    .get_journal_entry(e.entry_id)
                    .ok()
                    .map(|entry| EvidenceDto {
                        number: e.number,
                        entry: entry.into(),
                        cited: e.cited,
                    })
            })
            .collect(),
        memories: m
            .memories
            .iter()
            .filter_map(|r| {
                container.get_memory(r.claim_id).ok().map(|claim| MemoryRefDto {
                    number: r.number,
                    cited: r.cited,
                    memory: claim.into(),
                })
            })
            .collect(),
        notes: m
            .notes
            .iter()
            .filter_map(|r| {
                let note = container.get_note(r.note_id).ok()?;
                Some(NoteRefDto::new(r.number, r.given, r.cited, note))
            })
            .collect(),
        generation: m.generation.map(|(model_id, s)| GenerationDto {
            model_id,
            prompt_tokens: s.prompt_tokens,
            generated_tokens: s.generated_tokens,
            time_to_first_token_ms: s.time_to_first_token_ms,
            total_ms: s.total_ms,
            stopped: s.stopped,
        }),
    }
}

fn parse_conversation_id(id: &str) -> Result<ConversationId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

/// Answer in a writing profile's style for one context.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentVoiceDto {
    pub profile_id: String,
    pub label: StyleLabelDto,
}

/// Ask the agent about the journal. Text streams through `on_event`; the
/// stored answer (with its sources) is returned at the end. With `voice`,
/// the answer imitates that profile's style (from a few of its samples).
#[tauri::command]
#[specta::specta]
pub async fn ask_agent(
    container: AppState<'_>,
    cancel: State<'_, AgentCancel>,
    conversation_id: Option<String>,
    question: String,
    voice: Option<AgentVoiceDto>,
    on_event: Channel<AgentStreamEvent>,
) -> Result<AgentMessageDto, IpcError> {
    let conversation = conversation_id
        .as_deref()
        .map(parse_conversation_id)
        .transpose()?;
    let voice = voice
        .map(|v| parse_profile_id(&v.profile_id).map(|p| (p, v.label.into())))
        .transpose()?;
    let cancel = Arc::clone(&cancel.0);
    cancel.store(false, Ordering::SeqCst);
    let c = Arc::clone(&container);
    tauri::async_runtime::spawn_blocking(move || {
        let answer = c.ask_agent(conversation, &question, voice, &mut |event| {
            let dto = match event {
                AgentEvent::Started {
                    conversation_id,
                    question_id,
                    evidence,
                    memories,
                    notes,
                } => AgentStreamEvent::Started {
                    notes: notes
                        .iter()
                        .map(|n| NoteRefDto::new(n.number, true, false, n.note.clone()))
                        .collect(),
                    memories: memories
                        .iter()
                        .map(|m| MemoryRefDto {
                            number: m.number,
                            cited: false,
                            memory: m.claim.clone().into(),
                        })
                        .collect(),
                    conversation_id: conversation_id.to_string(),
                    question_id: question_id.to_string(),
                    evidence: evidence
                        .iter()
                        .map(|e| StartedEvidenceDto {
                            number: e.number,
                            entry_id: e.entry.id.to_string(),
                            local_date: e.entry.local_date.to_string(),
                        })
                        .collect(),
                },
                AgentEvent::Text(text) => AgentStreamEvent::Text {
                    text: text.to_owned(),
                },
            };
            // A closed window or a cancel request stops generation.
            if on_event.send(dto).is_err() || cancel.load(Ordering::SeqCst) {
                StreamControl::Stop
            } else {
                StreamControl::Continue
            }
        })?;
        let stored = c
            .get_conversation(answer.conversation_id)?
            .into_iter()
            .find(|m| m.id == answer.answer_id)
            .ok_or(AppError::NotFound)?;
        // Afterwards, in the background: what the question took for granted,
        // for the Patterns page. It gives way to the next question.
        if !answer.stats.stopped && !answer.evidence.is_empty() {
            let checker = Arc::clone(&c);
            let (conversation, answer_id) = (answer.conversation_id, answer.answer_id);
            // A check that fails or gives way keeps nothing; the answer stands.
            tauri::async_runtime::spawn_blocking(move || {
                let _ = checker.check_premise(conversation, answer_id);
            });
        }
        Ok(message_dto(&c, stored))
    })
    .await
    .map_err(|e| IpcError {
        kind: IpcErrorKind::Internal,
        message: format!("background task failed: {e}"),
    })?
    .map_err(|e: AppError| e.into())
}

/// Stop the answer being generated (it is kept, marked as stopped).
#[tauri::command]
#[specta::specta]
pub fn cancel_agent(cancel: State<'_, AgentCancel>) {
    cancel.0.store(true, Ordering::SeqCst);
}

#[derive(Debug, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ChatStatusDto {
    NotLoaded,
    Ready {
        #[serde(rename = "modelId")]
        model_id: String,
    },
    Unavailable {
        message: String,
    },
}

#[tauri::command]
#[specta::specta]
pub fn chat_status(container: AppState<'_>) -> ChatStatusDto {
    match container.chat_status() {
        ChatStatus::NotLoaded => ChatStatusDto::NotLoaded,
        ChatStatus::Ready { model_id } => ChatStatusDto::Ready { model_id },
        ChatStatus::Unavailable(message) => ChatStatusDto::Unavailable { message },
    }
}

#[tauri::command]
#[specta::specta]
pub async fn list_conversations(
    container: AppState<'_>,
    limit: u32,
) -> Result<Vec<ConversationDto>, IpcError> {
    blocking(&container, move |c| c.list_conversations(limit))
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

#[tauri::command]
#[specta::specta]
pub async fn get_conversation(container: AppState<'_>, id: String) -> Result<Vec<AgentMessageDto>, IpcError> {
    let id = parse_conversation_id(&id)?;
    let c = Arc::clone(&container);
    blocking(&container, move |inner| inner.get_conversation(id))
        .await
        .map(|msgs| msgs.into_iter().map(|m| message_dto(&c, m)).collect())
}

/// Permanently erase a conversation.
#[tauri::command]
#[specta::specta]
pub async fn delete_conversation(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    let id = parse_conversation_id(&id)?;
    blocking(&container, move |c| c.delete_conversation(id)).await
}

// ---------- models (M3) ----------

/// Set by `cancel_model_install`; checked while a model downloads.
#[derive(Default)]
pub struct InstallCancel(Arc<AtomicBool>);

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ModelStateDto {
    Missing,
    /// Present, checked against its pinned hash on first use.
    Unverified,
    Verified,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ModelRoleDto {
    Embedding,
    Chat,
    Speech,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelDto {
    pub id: String,
    pub name: String,
    pub role: ModelRoleDto,
    pub purpose: String,
    /// What a speech model understands ("English"); `None` for other roles.
    pub languages: Option<String>,
    pub licence: String,
    #[specta(type = u32)]
    pub size_bytes: f64,
    pub memory_gb: f32,
    pub state: ModelStateDto,
    /// The model in use for its role.
    pub active: bool,
    /// Bytes of a paused or interrupted download; Download resumes from here.
    #[specta(type = Option<u32>)]
    pub partial_bytes: Option<f64>,
    /// This chat model and bge-m3 together need more than half of this Mac's memory.
    pub memory_warning: bool,
}

#[tauri::command]
#[specta::specta]
pub fn list_models(container: AppState<'_>) -> Vec<ModelDto> {
    container
        .list_models()
        .into_iter()
        .map(|m| ModelDto {
            id: m.model.id.into(),
            name: m.model.name.into(),
            role: match m.model.role {
                ModelRole::Embedding => ModelRoleDto::Embedding,
                ModelRole::Chat => ModelRoleDto::Chat,
                ModelRole::Speech => ModelRoleDto::Speech,
            },
            purpose: m.model.purpose.into(),
            languages: m.model.languages().map(Into::into),
            licence: m.model.licence.into(),
            size_bytes: m.model.total_bytes() as f64,
            memory_gb: m.model.memory_gb,
            state: match m.state {
                InstallState::Missing => ModelStateDto::Missing,
                InstallState::Unverified => ModelStateDto::Unverified,
                InstallState::Verified => ModelStateDto::Verified,
            },
            active: m.active,
            partial_bytes: m.partial_bytes.map(|b| b as f64),
            memory_warning: m.memory_warning,
        })
        .collect()
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MachineMemoryDto {
    /// Total memory of this Mac in bytes, `None` if unknown.
    #[specta(type = Option<u32>)]
    pub total_bytes: Option<f64>,
}

/// How much memory this Mac has (Models card).
#[tauri::command]
#[specta::specta]
pub fn machine_memory(container: AppState<'_>) -> MachineMemoryDto {
    MachineMemoryDto {
        total_bytes: container.machine_memory_bytes().map(|b| b as f64),
    }
}

/// Delete a paused or interrupted download.
#[tauri::command]
#[specta::specta]
pub async fn discard_model_download(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    blocking(&container, move |c| c.discard_model_download(&id)).await
}

/// Answer with another downloaded chat model, from the next request on.
#[tauri::command]
#[specta::specta]
pub async fn set_active_chat_model(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    blocking(&container, move |c| c.set_active_chat_model(&id)).await
}

/// Dictate with another downloaded speech model, from the next recording on.
#[tauri::command]
#[specta::specta]
pub async fn set_active_speech_model(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    blocking(&container, move |c| c.set_active_speech_model(&id)).await
}

/// Delete a downloaded model that is not in use.
#[tauri::command]
#[specta::specta]
pub async fn delete_model(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    blocking(&container, move |c| c.delete_model(&id)).await
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressDto {
    #[specta(type = u32)]
    pub done_bytes: f64,
    #[specta(type = u32)]
    pub total_bytes: f64,
}

/// Download a model (explicit user action): HTTPS, verified against its
/// pinned hash before use. Progress streams through `on_progress`. An earlier
/// paused or interrupted download resumes where it stopped.
#[tauri::command]
#[specta::specta]
pub async fn install_model(
    container: AppState<'_>,
    cancel: State<'_, InstallCancel>,
    id: String,
    on_progress: Channel<DownloadProgressDto>,
) -> Result<(), IpcError> {
    let cancel = Arc::clone(&cancel.0);
    cancel.store(false, Ordering::SeqCst);
    let mut last_sent = 0u64;
    blocking(&container, move |c| {
        c.install_model(&id, &mut |done, total| {
            // ~1 MB granularity is plenty for a progress bar.
            // `done` can go back to 0 when a server ignores a resume request.
            if done == total || done.abs_diff(last_sent) >= 1 << 20 {
                last_sent = done;
                let _ = on_progress.send(DownloadProgressDto {
                    done_bytes: done as f64,
                    total_bytes: total as f64,
                });
            }
            !cancel.load(Ordering::SeqCst)
        })
    })
    .await
}

/// Pause the running download; its partial file is kept for resuming.
#[tauri::command]
#[specta::specta]
pub fn cancel_model_install(cancel: State<'_, InstallCancel>) {
    cancel.0.store(true, Ordering::SeqCst);
}

// ---------- storage location (ADR 0020) ----------

/// Where one kind of files should live.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LocationDto {
    /// The app data folder on this Mac.
    Default,
    /// A folder picked by the owner. The app makes its own sub-folder in it.
    Folder { path: String },
}

impl From<LocationDto> for Location {
    fn from(l: LocationDto) -> Self {
        match l {
            LocationDto::Default => Self::Default,
            LocationDto::Folder { path } => Self::Folder(path.into()),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum MoveActionDto {
    Stay,
    Copy,
    /// The folder already holds a library: switch to it, copy nothing.
    UseExisting,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFolderDto {
    pub current: String,
    pub target: String,
    pub action: MoveActionDto,
    #[specta(type = u32)]
    pub bytes: f64,
    /// On an external drive.
    pub external: bool,
}

impl From<PlannedFolder> for PlannedFolderDto {
    fn from(p: PlannedFolder) -> Self {
        Self {
            current: p.current.display().to_string(),
            target: p.target.display().to_string(),
            action: match p.action {
                MoveAction::Stay => MoveActionDto::Stay,
                MoveAction::Copy => MoveActionDto::Copy,
                MoveAction::UseExisting => MoveActionDto::UseExisting,
            },
            bytes: p.bytes as f64,
            external: p.external,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StoragePlanDto {
    pub data: PlannedFolderDto,
    pub models: PlannedFolderDto,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MoveProgressDto {
    #[specta(type = u32)]
    pub done_bytes: f64,
    #[specta(type = u32)]
    pub total_bytes: f64,
    /// File name being copied (never content).
    pub file: String,
}

/// Ask macOS for a folder. `None` when the owner cancels.
#[tauri::command]
#[specta::specta]
pub async fn pick_folder(app: tauri::AppHandle, title: String) -> Result<Option<String>, IpcError> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(title)
            .set_can_create_directories(true)
            .blocking_pick_folder()
    })
    .await
    .map_err(|e| IpcError {
        kind: IpcErrorKind::Internal,
        message: format!("the folder picker failed: {e}"),
    })?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string()))
}

/// What choosing these locations would do. Changes nothing.
#[tauri::command]
#[specta::specta]
pub async fn plan_storage(
    container: AppState<'_>,
    data: LocationDto,
    models: LocationDto,
) -> Result<StoragePlanDto, IpcError> {
    blocking(&container, move |c| {
        let plan = c.plan_storage(&data.into(), &models.into())?;
        Ok(StoragePlanDto {
            data: plan.data.into(),
            models: plan.models.into(),
        })
    })
    .await
}

/// Copy, verify and switch. The UI restarts the app afterwards
/// ([`restart_app`]); until then the library reports itself unavailable.
#[tauri::command]
#[specta::specta]
pub async fn move_storage(
    container: AppState<'_>,
    data: LocationDto,
    models: LocationDto,
    keep_old: bool,
    on_progress: Channel<MoveProgressDto>,
) -> Result<(), IpcError> {
    blocking(&container, move |c| {
        c.move_storage(&data.into(), &models.into(), keep_old, &mut |p| {
            let _ = on_progress.send(MoveProgressDto {
                done_bytes: p.done as f64,
                total_bytes: p.total as f64,
                file: p.file,
            });
        })
        .map(|_| ())
    })
    .await
}

/// Restart the app (after a storage move). The exit hook shuts the container down.
#[tauri::command]
#[specta::specta]
pub fn restart_app(app: tauri::AppHandle) {
    app.restart();
}

// ---------- recovery and export ----------

/// The library key as a recovery code (shown once, written down by the user).
#[tauri::command]
#[specta::specta]
pub async fn reveal_recovery_code(container: AppState<'_>) -> Result<String, IpcError> {
    blocking(&container, |c| c.recovery_code()).await
}

/// Unlock a locked library with its recovery code, then restart the app so it
/// opens normally.
#[tauri::command]
#[specta::specta]
pub async fn restore_recovery_code(
    app: tauri::AppHandle,
    container: AppState<'_>,
    code: String,
) -> Result<(), IpcError> {
    blocking(&container, move |c| c.restore_with_recovery_code(&code)).await?;
    // `restart` runs the exit hook (shutdown) before relaunching.
    app.restart()
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummaryDto {
    pub folder: String,
    pub entries: u32,
    pub conversations: u32,
}

/// Export the journal and conversations to the Downloads folder (plaintext).
#[tauri::command]
#[specta::specta]
pub async fn export_library(
    app: tauri::AppHandle,
    container: AppState<'_>,
) -> Result<ExportSummaryDto, IpcError> {
    use tauri::Manager;
    let downloads = app.path().download_dir().map_err(|e| IpcError {
        kind: IpcErrorKind::Unavailable,
        message: format!("no Downloads folder: {e}"),
    })?;
    blocking(&container, move |c| c.export_library(&downloads))
        .await
        .map(|s| ExportSummaryDto {
            folder: s.folder.display().to_string(),
            entries: s.entries as u32,
            conversations: s.conversations as u32,
        })
}

// ---------- memories (M4) ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKindDto {
    Fact,
    Experience,
    Event,
    Preference,
    Opinion,
    Value,
    Decision,
    Reasoning,
    Idea,
    Story,
    /// A reading between the lines: always shown as a hypothesis.
    Interpretation,
}

impl From<MemoryKind> for MemoryKindDto {
    fn from(k: MemoryKind) -> Self {
        match k {
            MemoryKind::Fact => Self::Fact,
            MemoryKind::Experience => Self::Experience,
            MemoryKind::Event => Self::Event,
            MemoryKind::Preference => Self::Preference,
            MemoryKind::Opinion => Self::Opinion,
            MemoryKind::Value => Self::Value,
            MemoryKind::Decision => Self::Decision,
            MemoryKind::Reasoning => Self::Reasoning,
            MemoryKind::Idea => Self::Idea,
            MemoryKind::Story => Self::Story,
            MemoryKind::Interpretation => Self::Interpretation,
        }
    }
}

/// The verbatim passage a memory comes from.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEvidenceDto {
    pub quote: String,
    /// Day the entry was written (`YYYY-MM-DD`), to open it in the journal.
    pub local_date: String,
    #[specta(type = u32)]
    pub written_at_ms: f64,
}

impl From<EvidenceSpan> for MemoryEvidenceDto {
    fn from(e: EvidenceSpan) -> Self {
        Self {
            local_date: e.written_at.local_date().to_string(),
            written_at_ms: e.written_at.unix_ms() as f64,
            quote: e.quote,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDto {
    pub id: String,
    pub kind: MemoryKindDto,
    pub statement: String,
    /// When the evidence was written (`YYYY-MM-DD`).
    pub as_of: String,
    #[specta(type = u32)]
    pub approved_at_ms: f64,
    pub evidence: Vec<MemoryEvidenceDto>,
    /// Set when a newer memory replaced this one.
    pub superseded_by: Option<String>,
    /// An entry it rested on was edited or deleted; kept out of answers until checked.
    pub needs_review: bool,
    /// How often the owner said it is true; null if approved before this was asked.
    pub scope: Option<ScopeDto>,
}

impl From<Claim> for MemoryDto {
    fn from(c: Claim) -> Self {
        Self {
            id: c.id.to_string(),
            kind: c.kind.into(),
            statement: c.statement,
            as_of: c.as_of.local_date().to_string(),
            approved_at_ms: c.approved_at.unix_ms() as f64,
            evidence: c.evidence.into_iter().map(Into::into).collect(),
            superseded_by: c.superseded_by.map(|id| id.to_string()),
            needs_review: c.needs_review,
            scope: c.scope.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRefDto {
    /// The `[Mn]` number the answer uses.
    pub number: u32,
    pub cited: bool,
    pub memory: MemoryDto,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CandidateDto {
    pub id: String,
    pub kind: MemoryKindDto,
    pub statement: String,
    pub evidence: MemoryEvidenceDto,
    /// An existing memory this looks like: the user says if it is the same,
    /// an update, or unrelated.
    pub similar_to: Option<MemoryDto>,
    /// The extractor's own check doubts it (listed last, shown with a warning).
    pub doubted: bool,
}

fn candidate_dto(container: &Container, c: Candidate) -> CandidateDto {
    CandidateDto {
        id: c.id.to_string(),
        kind: c.kind.into(),
        statement: c.statement,
        evidence: c.evidence.into(),
        doubted: c.doubted,
        similar_to: c
            .similar_to
            .and_then(|id| container.get_memory(id).ok())
            .map(Into::into),
    }
}

/// How often the owner says a memory is true, chosen when approving it
/// (ADR 0019 phase 2).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScopeDto {
    /// One occasion.
    Particular,
    Some,
    Most,
    /// Always, or who the owner is.
    All,
}

impl From<ScopeDto> for pai_application::domain::inference::Scope {
    fn from(s: ScopeDto) -> Self {
        match s {
            ScopeDto::Particular => Self::Particular,
            ScopeDto::Some => Self::Some,
            ScopeDto::Most => Self::Most,
            ScopeDto::All => Self::All,
        }
    }
}

impl From<pai_application::domain::inference::Scope> for ScopeDto {
    fn from(s: pai_application::domain::inference::Scope) -> Self {
        use pai_application::domain::inference::Scope;
        match s {
            Scope::Particular => Self::Particular,
            Scope::Some => Self::Some,
            Scope::Most => Self::Most,
            Scope::All => Self::All,
        }
    }
}

/// How an approved proposal relates to the similar memory.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RelationDto {
    New,
    SameAs {
        #[serde(rename = "memoryId")]
        memory_id: String,
    },
    Updates {
        #[serde(rename = "memoryId")]
        memory_id: String,
    },
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConsolidationProgressDto {
    pub entries_processed: u32,
    pub candidates_proposed: u32,
    pub proposals_dropped: u32,
    pub entries_failed: u32,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConsolidationStatusDto {
    /// A chat model is configured.
    pub available: bool,
    pub running: bool,
    /// Waiting while the guided journal uses the model; resumes when it closes.
    pub paused_for_guided: bool,
    pub pending_entries: u32,
    pub failed_entries: u32,
    pub candidates_waiting: u32,
    #[specta(type = Option<u32>)]
    pub last_run_at_ms: Option<f64>,
    pub last_run: Option<ConsolidationProgressDto>,
    /// Why the last run stopped early (no personal content).
    pub last_error: Option<String>,
}

fn clamp(n: u64) -> u32 {
    n.min(u64::from(u32::MAX)) as u32
}

impl From<ConsolidationStatus> for ConsolidationStatusDto {
    fn from(s: ConsolidationStatus) -> Self {
        let (last_run, last_error) = match s.last_run {
            Some(Ok(p)) => (
                Some(ConsolidationProgressDto {
                    entries_processed: p.entries_processed,
                    candidates_proposed: p.candidates_proposed,
                    proposals_dropped: p.proposals_dropped,
                    entries_failed: p.entries_failed,
                }),
                None,
            ),
            Some(Err(e)) => (None, Some(e)),
            None => (None, None),
        };
        Self {
            available: s.available,
            running: s.running,
            paused_for_guided: s.paused_for_guided,
            pending_entries: clamp(s.pending_entries),
            failed_entries: clamp(s.failed_entries),
            candidates_waiting: clamp(s.candidates_waiting),
            last_run_at_ms: s.last_run_at.map(|t| t.unix_ms() as f64),
            last_run,
            last_error,
        }
    }
}

fn parse_candidate_id(id: &str) -> Result<CandidateId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

fn parse_memory_id(id: &str) -> Result<ClaimId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn consolidation_status(container: AppState<'_>) -> Result<ConsolidationStatusDto, IpcError> {
    blocking(&container, |c| c.consolidation_status())
        .await
        .map(Into::into)
}

/// Read pending entries for memories now (in the background).
#[tauri::command]
#[specta::specta]
pub async fn consolidate_now(container: AppState<'_>) -> Result<(), IpcError> {
    blocking(&container, |c| c.consolidate_now()).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_memory_candidates(
    container: AppState<'_>,
    limit: u32,
) -> Result<Vec<CandidateDto>, IpcError> {
    let c = Arc::clone(&container);
    blocking(&container, move |inner| inner.list_memory_candidates(limit))
        .await
        .map(|v| v.into_iter().map(|cand| candidate_dto(&c, cand)).collect())
}

/// Approve a proposal, optionally reworded, with how often the owner says it
/// is true. Returns the memory's id.
#[tauri::command]
#[specta::specta]
pub async fn approve_memory_candidate(
    container: AppState<'_>,
    id: String,
    edited_statement: Option<String>,
    relation: RelationDto,
    scope: Option<ScopeDto>,
) -> Result<String, IpcError> {
    let id = parse_candidate_id(&id)?;
    let relation = match relation {
        RelationDto::New => Relation::New,
        RelationDto::SameAs { memory_id } => Relation::SameAs(parse_memory_id(&memory_id)?),
        RelationDto::Updates { memory_id } => Relation::Updates(parse_memory_id(&memory_id)?),
    };
    blocking(&container, move |c| {
        c.approve_memory_candidate(id, edited_statement.as_deref(), relation, scope.map(Into::into))
    })
    .await
    .map(|claim| claim.to_string())
}

/// Reject a proposal: it is not proposed again.
#[tauri::command]
#[specta::specta]
pub async fn reject_memory_candidate(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    let id = parse_candidate_id(&id)?;
    blocking(&container, move |c| c.reject_memory_candidate(id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_memories(
    container: AppState<'_>,
    include_superseded: bool,
    limit: u32,
) -> Result<Vec<MemoryDto>, IpcError> {
    blocking(&container, move |c| c.list_memories(include_superseded, limit))
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

/// One entry where the owner did something and wrote how it felt.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PatternMomentDto {
    /// Day the entry was written (`YYYY-MM-DD`).
    pub local_date: String,
    pub activity_quote: String,
    pub report_quote: String,
}

/// The same activity, with how it felt, across entries.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LivedPatternDto {
    /// The approved wording of the activity.
    pub activity: String,
    pub days: u32,
    pub first: String,
    pub last: String,
    pub moments: Vec<PatternMomentDto>,
}

/// Something the owner said matters to them, in their words.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredDto {
    pub id: String,
    pub kind: MemoryKindDto,
    pub statement: String,
    pub evidence: Vec<DeclaredQuoteDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredQuoteDto {
    pub local_date: String,
    pub quote: String,
}

/// The Patterns view: built by rules from approved memories, read-only.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryPatternsDto {
    pub lived: Vec<LivedPatternDto>,
    pub declared: Vec<DeclaredDto>,
}

impl From<pai_application::domain::patterns::Patterns> for MemoryPatternsDto {
    fn from(p: pai_application::domain::patterns::Patterns) -> Self {
        Self {
            lived: p
                .lived
                .into_iter()
                .map(|l| LivedPatternDto {
                    activity: l.activity,
                    days: l.days as u32,
                    first: l.first.to_string(),
                    last: l.last.to_string(),
                    moments: l
                        .moments
                        .into_iter()
                        .map(|m| PatternMomentDto {
                            local_date: m.date.to_string(),
                            activity_quote: m.activity_quote,
                            report_quote: m.report_quote,
                        })
                        .collect(),
                })
                .collect(),
            declared: p
                .declared
                .into_iter()
                .map(|d| DeclaredDto {
                    id: d.claim.to_string(),
                    kind: d.kind.into(),
                    statement: d.statement,
                    evidence: d
                        .quotes
                        .into_iter()
                        .map(|(date, quote)| DeclaredQuoteDto {
                            local_date: date.to_string(),
                            quote,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// What the owner did next to how it felt, and what they said matters.
#[tauri::command]
#[specta::specta]
pub async fn memory_patterns(container: AppState<'_>) -> Result<MemoryPatternsDto, IpcError> {
    blocking(&container, move |c| c.memory_patterns())
        .await
        .map(Into::into)
}

/// An entry a premise check named, with its opening words.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CheckedEntryDto {
    pub entry_id: String,
    pub local_date: String,
    pub excerpt: String,
}

/// What a question took for granted about the owner, and which entries given
/// with its answer show it or go against it. Read by the assistant, which can
/// be wrong; never used in answers. The check's verdict is stored but not
/// sent: with only the entries search found it confirms too often
/// (evals/premise-check-v1/RESULTS.md).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AssumptionDto {
    pub answer_id: String,
    pub conversation_id: String,
    pub question: String,
    /// Day the question was asked (`YYYY-MM-DD`).
    pub asked_on: String,
    pub claim: String,
    pub supporting: Vec<CheckedEntryDto>,
    pub opposing: Vec<CheckedEntryDto>,
}

impl From<pai_application::premise::AssumptionView> for AssumptionDto {
    fn from(a: pai_application::premise::AssumptionView) -> Self {
        let entries = |v: Vec<pai_application::premise::CheckedEntryView>| {
            v.into_iter()
                .map(|e| CheckedEntryDto {
                    entry_id: e.entry_id.to_string(),
                    local_date: e.local_date.to_string(),
                    excerpt: e.excerpt,
                })
                .collect()
        };
        Self {
            answer_id: a.record.check.answer_id.to_string(),
            conversation_id: a.record.conversation_id.to_string(),
            question: a.record.question,
            asked_on: a.record.asked_at.local_date().to_string(),
            claim: a.record.check.claim,
            supporting: entries(a.supporting),
            opposing: entries(a.opposing),
        }
    }
}

/// What questions took for granted about the owner, newest first.
#[tauri::command]
#[specta::specta]
pub async fn premise_assumptions(container: AppState<'_>) -> Result<Vec<AssumptionDto>, IpcError> {
    blocking(&container, move |c| c.assumptions())
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

// ---------- The Map (ADR 0021) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FactorDto {
    Extraversion,
    Agreeableness,
    Conscientiousness,
    Stability,
    Intellect,
}

impl From<pai_application::domain::questionnaire::Factor> for FactorDto {
    fn from(f: pai_application::domain::questionnaire::Factor) -> Self {
        use pai_application::domain::questionnaire::Factor as F;
        match f {
            F::Extraversion => Self::Extraversion,
            F::Agreeableness => Self::Agreeableness,
            F::Conscientiousness => Self::Conscientiousness,
            F::Stability => Self::Stability,
            F::Intellect => Self::Intellect,
        }
    }
}

impl From<FactorDto> for pai_application::domain::questionnaire::Factor {
    fn from(f: FactorDto) -> Self {
        match f {
            FactorDto::Extraversion => Self::Extraversion,
            FactorDto::Agreeableness => Self::Agreeableness,
            FactorDto::Conscientiousness => Self::Conscientiousness,
            FactorDto::Stability => Self::Stability,
            FactorDto::Intellect => Self::Intellect,
        }
    }
}

/// One statement of the questionnaire. Agreeing with a `reversed` one points
/// to the low end of its trait.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct QuestionnaireItemDto {
    pub text: String,
    pub factor: FactorDto,
    pub reversed: bool,
}

/// A passage the owner chose to show beside one end of a trait.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TraitExampleDto {
    pub entry_id: String,
    pub factor: FactorDto,
    pub high: bool,
    pub quote: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShownExampleDto {
    pub example: TraitExampleDto,
    /// Day the entry was written (`YYYY-MM-DD`).
    pub local_date: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TraitScoreDto {
    pub factor: FactorDto,
    /// Percent of the maximum, not a comparison with other people.
    pub percent: u8,
}

/// What the owner answered. Built from the questionnaire only.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AnswerSheetDto {
    /// 50 answers from 1 to 5, in the items' order.
    pub answers: Vec<u8>,
    /// Day it was answered (`YYYY-MM-DD`).
    pub answered_on: String,
    pub scores: Vec<TraitScoreDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PersonalityMapDto {
    pub sheet: Option<AnswerSheetDto>,
    pub examples: Vec<ShownExampleDto>,
}

fn trait_example(e: TraitExampleDto) -> Result<pai_application::ports::TraitExample, IpcError> {
    Ok(pai_application::ports::TraitExample {
        entry_id: parse_entry_id(&e.entry_id)?,
        factor: e.factor.into(),
        high: e.high,
        quote: e.quote,
    })
}

/// The 50 statements of the questionnaire, in order.
#[tauri::command]
#[specta::specta]
pub fn questionnaire_items() -> Vec<QuestionnaireItemDto> {
    pai_application::domain::questionnaire::ITEMS
        .iter()
        .map(|i| QuestionnaireItemDto {
            text: i.text.to_owned(),
            factor: i.factor.into(),
            reversed: i.reversed,
        })
        .collect()
}

/// The owner's questionnaire answers and the passages they chose.
#[tauri::command]
#[specta::specta]
pub async fn personality_map(container: AppState<'_>) -> Result<PersonalityMapDto, IpcError> {
    use pai_application::domain::questionnaire::Factor;
    let view = blocking(&container, |c| c.map()?.view()).await?;
    Ok(PersonalityMapDto {
        sheet: view.sheet.map(|s| AnswerSheetDto {
            answers: s.answers.as_slice().to_vec(),
            answered_on: s.answered_at.local_date().to_string(),
            scores: Factor::ALL
                .into_iter()
                .map(|f| TraitScoreDto {
                    factor: f.into(),
                    percent: s.answers.percent(f),
                })
                .collect(),
        }),
        examples: view
            .examples
            .into_iter()
            .map(|e| ShownExampleDto {
                local_date: e.local_date.to_string(),
                example: TraitExampleDto {
                    entry_id: e.example.entry_id.to_string(),
                    factor: e.example.factor.into(),
                    high: e.example.high,
                    quote: e.example.quote,
                },
            })
            .collect(),
    })
}

/// Keep the owner's 50 answers, replacing any before.
#[tauri::command]
#[specta::specta]
pub async fn save_questionnaire(container: AppState<'_>, answers: Vec<u8>) -> Result<(), IpcError> {
    blocking(&container, move |c| c.map()?.save_answers(&answers)).await
}

/// Permanently erase the owner's answers and the passages they chose.
#[tauri::command]
#[specta::specta]
pub async fn delete_questionnaire(container: AppState<'_>) -> Result<(), IpcError> {
    blocking(&container, |c| c.map()?.delete_answers()).await
}

/// Show a passage beside a trait. It must be exact text of the entry.
#[tauri::command]
#[specta::specta]
pub async fn add_trait_example(container: AppState<'_>, example: TraitExampleDto) -> Result<(), IpcError> {
    let example = trait_example(example)?;
    blocking(&container, move |c| c.map()?.add_example(&example)).await
}

/// Take a passage off the Map. The entry stays.
#[tauri::command]
#[specta::specta]
pub async fn remove_trait_example(container: AppState<'_>, example: TraitExampleDto) -> Result<(), IpcError> {
    let example = trait_example(example)?;
    blocking(&container, move |c| c.map()?.remove_example(&example)).await
}

/// Permanently erase a memory (and answers that used it).
#[tauri::command]
#[specta::specta]
pub async fn forget_memory(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    let id = parse_memory_id(&id)?;
    blocking(&container, move |c| c.forget_memory(id)).await
}

/// Keep a memory marked for review, with its wording as is or rewritten.
#[tauri::command]
#[specta::specta]
pub async fn confirm_memory(
    container: AppState<'_>,
    id: String,
    statement: Option<String>,
) -> Result<MemoryDto, IpcError> {
    let id = parse_memory_id(&id)?;
    blocking(&container, move |c| c.confirm_memory(id, statement.as_deref()))
        .await
        .map(Into::into)
}

// ---------- Style Studio (ADR 0006) ----------

/// Where a writing sample comes from (PRODUCT_SPEC.md §2.2).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum StyleLabelDto {
    TextMessages,
    Conversations,
    Essays,
    Professional,
    Social,
    Other,
}

impl From<StyleLabelDto> for StyleLabel {
    fn from(l: StyleLabelDto) -> Self {
        match l {
            StyleLabelDto::TextMessages => Self::TextMessages,
            StyleLabelDto::Conversations => Self::Conversations,
            StyleLabelDto::Essays => Self::Essays,
            StyleLabelDto::Professional => Self::Professional,
            StyleLabelDto::Social => Self::Social,
            StyleLabelDto::Other => Self::Other,
        }
    }
}

impl From<StyleLabel> for StyleLabelDto {
    fn from(l: StyleLabel) -> Self {
        match l {
            StyleLabel::TextMessages => Self::TextMessages,
            StyleLabel::Conversations => Self::Conversations,
            StyleLabel::Essays => Self::Essays,
            StyleLabel::Professional => Self::Professional,
            StyleLabel::Social => Self::Social,
            StyleLabel::Other => Self::Other,
        }
    }
}

/// One piece of text to import, read by the UI from a file or pasted.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SampleUploadDto {
    /// Path of the picked file, relative to the picked folder. `None` for pasted text.
    pub path: Option<String>,
    pub title: Option<String>,
    pub text: String,
    /// The file's modification time, ms since the Unix epoch.
    #[specta(type = Option<u32>)]
    pub written_at_ms: Option<f64>,
    /// The UTC offset at that time, in minutes.
    pub written_at_offset_minutes: Option<i16>,
}

impl SampleUploadDto {
    fn into_upload(self) -> Result<SampleUpload, IpcError> {
        let written_at = match (self.written_at_ms, self.written_at_offset_minutes) {
            (Some(ms), Some(offset)) if ms.is_finite() => {
                Some(Timestamp::new(ms as i64, offset).map_err(|e| IpcError::invalid(e.to_string()))?)
            }
            _ => None,
        };
        Ok(SampleUpload {
            origin: match self.path {
                Some(path) => SampleOrigin::File { path },
                None => SampleOrigin::Pasted,
            },
            title: self.title,
            text: self.text,
            written_at,
        })
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WritingSampleDto {
    pub id: String,
    pub title: String,
    /// The file it came from; `None` if it was pasted.
    pub path: Option<String>,
    #[specta(type = Option<u32>)]
    pub written_at_ms: Option<f64>,
    pub written_at_offset_minutes: Option<i16>,
    #[specta(type = u32)]
    pub imported_at_ms: f64,
    pub imported_at_offset_minutes: i16,
    pub authorship: AuthorshipDto,
    pub label: Option<StyleLabelDto>,
    pub scope: PrivacyScopeDto,
    /// The owner wrote it, so it may be used as their style.
    pub style_eligible: bool,
    /// One line, at most 280 characters.
    pub preview: String,
    pub char_count: u32,
}

impl From<WritingSampleView> for WritingSampleDto {
    fn from(v: WritingSampleView) -> Self {
        Self {
            id: v.id.to_string(),
            title: v.title,
            path: v.origin.path().map(str::to_owned),
            written_at_ms: v.written_at.map(|t| t.unix_ms() as f64),
            written_at_offset_minutes: v.written_at.map(|t| t.offset_minutes()),
            imported_at_ms: v.imported_at.unix_ms() as f64,
            imported_at_offset_minutes: v.imported_at.offset_minutes(),
            authorship: v.authorship.into(),
            label: v.label.map(Into::into),
            scope: v.scope.into(),
            style_eligible: v.style_eligible,
            preview: v.preview,
            char_count: v.char_count,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WritingSampleDetailDto {
    pub sample: WritingSampleDto,
    /// Exactly as imported.
    pub text: String,
}

impl From<WritingSampleDetail> for WritingSampleDetailDto {
    fn from(d: WritingSampleDetail) -> Self {
        Self {
            sample: d.sample.into(),
            text: d.text,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SkippedSampleDto {
    /// File path or title.
    pub name: String,
    /// Why it was not imported, ready to display.
    pub reason: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportReportDto {
    pub imported: Vec<WritingSampleDto>,
    pub skipped: Vec<SkippedSampleDto>,
}

impl From<ImportReport> for ImportReportDto {
    fn from(r: ImportReport) -> Self {
        Self {
            imported: r.imported.into_iter().map(Into::into).collect(),
            skipped: r
                .skipped
                .into_iter()
                .map(|s| SkippedSampleDto {
                    name: s.name,
                    reason: match s.reason {
                        SkipReason::Invalid(problem) => problem.to_string(),
                        SkipReason::Duplicate => "it is already in Style Studio".into(),
                    },
                })
                .collect(),
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SampleCountsDto {
    pub total: u32,
    /// The owner has not said who wrote them.
    pub needs_review: u32,
    /// Written by the owner: usable as their style.
    pub style_eligible: u32,
}

impl From<SampleCounts> for SampleCountsDto {
    fn from(c: SampleCounts) -> Self {
        Self {
            total: c.total,
            needs_review: c.needs_review,
            style_eligible: c.style_eligible,
        }
    }
}

/// Which samples to list by label.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LabelFilterDto {
    Any,
    Unlabelled,
    Is { label: StyleLabelDto },
}

fn parse_profile_id(id: &str) -> Result<WritingProfileId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

/// A writing profile ("Me", "Work") and how many samples it holds.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WritingProfileDto {
    pub id: String,
    pub name: String,
    pub sample_count: u32,
    /// Set for a bundled, read-only demo profile (ADR 0012): the person's key.
    pub demo_key: Option<String>,
}

impl From<pai_application::style::WritingProfileView> for WritingProfileDto {
    fn from(p: pai_application::style::WritingProfileView) -> Self {
        Self {
            id: p.id.to_string(),
            name: p.name,
            sample_count: p.sample_count,
            demo_key: p.demo_key,
        }
    }
}

/// A public work a demo person's samples come from.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DemoSourceDto {
    pub title: String,
    pub url: String,
}

/// A bundled demo person (ADR 0012).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DemoPersonDto {
    pub key: String,
    pub name: String,
    pub about: String,
    pub credit: String,
    pub licence: String,
    pub sources: Vec<DemoSourceDto>,
    pub labels: Vec<StyleLabelDto>,
    pub sample_count: u32,
    /// Its profile, once added.
    pub profile_id: Option<String>,
}

impl From<pai_bootstrap::DemoPersonView> for DemoPersonDto {
    fn from(p: pai_bootstrap::DemoPersonView) -> Self {
        Self {
            key: p.key,
            name: p.name,
            about: p.about,
            credit: p.credit,
            licence: p.licence,
            sources: p
                .sources
                .into_iter()
                .map(|(title, url)| DemoSourceDto { title, url })
                .collect(),
            labels: p.labels.into_iter().map(Into::into).collect(),
            sample_count: p.sample_count,
            profile_id: p.profile.map(|id| id.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DemoReportDto {
    pub profiles_added: u32,
    pub samples_added: u32,
    /// People not added: the owner already uses their name.
    pub skipped_people: Vec<String>,
}

/// The bundled demo people and whether each is added.
#[tauri::command]
#[specta::specta]
pub async fn demo_people(container: AppState<'_>) -> Result<Vec<DemoPersonDto>, IpcError> {
    blocking(&container, |c| c.demo_people())
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

/// Add every bundled demo person as a read-only profile. Safe to repeat.
#[tauri::command]
#[specta::specta]
pub async fn add_demo_profiles(container: AppState<'_>) -> Result<DemoReportDto, IpcError> {
    blocking(&container, |c| c.add_demo_profiles())
        .await
        .map(|r| DemoReportDto {
            profiles_added: r.profiles_added,
            samples_added: r.samples_added,
            skipped_people: r.skipped_people,
        })
}

/// Permanently remove every demo profile and its samples. Returns how many.
#[tauri::command]
#[specta::specta]
pub async fn remove_demo_profiles(container: AppState<'_>) -> Result<u32, IpcError> {
    blocking(&container, |c| c.remove_demo_profiles()).await
}

/// The owner's writing profiles, oldest first ("Me" always exists).
#[tauri::command]
#[specta::specta]
pub async fn writing_profiles(container: AppState<'_>) -> Result<Vec<WritingProfileDto>, IpcError> {
    blocking(&container, |c| c.writing_profiles())
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

/// Create a writing profile. A name already used is refused.
#[tauri::command]
#[specta::specta]
pub async fn create_writing_profile(
    container: AppState<'_>,
    name: String,
) -> Result<WritingProfileDto, IpcError> {
    blocking(&container, move |c| c.create_writing_profile(&name))
        .await
        .map(Into::into)
}

fn parse_sample_id(id: &str) -> Result<WritingSampleId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

/// The text of one `.txt`, `.md` or `.pdf` file the owner dropped or picked,
/// for the preview before import (ADR 0009). The UI reads the file and sends
/// its bytes as base64; nothing is stored, logged or audited here. A refusal
/// (empty, too large, a scan with no text, ...) comes back as `InvalidInput`
/// with a short reason ("it is empty").
#[tauri::command]
#[specta::specta]
pub async fn read_sample_file(
    container: AppState<'_>,
    name: String,
    content_base64: String,
) -> Result<String, IpcError> {
    use base64::Engine as _;
    use pai_application::domain::DomainError;
    use pai_application::domain::style::{MAX_FILE_BYTES, SampleProblem};

    // Base64 is 4/3 of the bytes: refuse before decoding a huge string.
    if content_base64.len() / 4 * 3 > MAX_FILE_BYTES + 3 {
        return Err(IpcError::invalid(SampleProblem::TooLarge.to_string()));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(content_base64.as_bytes())
        .map_err(|_| IpcError::invalid("the file could not be passed to the app"))?;
    blocking(&container, move |c| Ok(c.read_sample_file(&name, &bytes)))
        .await?
        .map_err(|e| match e {
            AppError::InvalidInput(DomainError::InvalidSample(problem)) => {
                IpcError::invalid(problem.to_string())
            }
            other => other.into(),
        })
}

/// Import pasted text or plain-text/Markdown files (at most 100 per call),
/// with the authorship and label the owner chose for the batch.
#[tauri::command]
#[specta::specta]
pub async fn import_writing_samples(
    container: AppState<'_>,
    profile_id: String,
    uploads: Vec<SampleUploadDto>,
    authorship: AuthorshipDto,
    label: Option<StyleLabelDto>,
) -> Result<ImportReportDto, IpcError> {
    let profile = parse_profile_id(&profile_id)?;
    let uploads = uploads
        .into_iter()
        .map(SampleUploadDto::into_upload)
        .collect::<Result<Vec<_>, _>>()?;
    blocking(&container, move |c| {
        c.import_writing_samples(profile, &uploads, authorship.into(), label.map(Into::into))
    })
    .await
    .map(Into::into)
}

/// Samples, most recently imported first. `authorship: None` lists all.
#[tauri::command]
#[specta::specta]
pub async fn list_writing_samples(
    container: AppState<'_>,
    profile_id: Option<String>,
    authorship: Option<AuthorshipDto>,
    label: LabelFilterDto,
    limit: u32,
) -> Result<Vec<WritingSampleDto>, IpcError> {
    let filter = SampleFilter {
        profile: profile_id.as_deref().map(parse_profile_id).transpose()?,
        authorship: authorship.map(Into::into),
        label: match label {
            LabelFilterDto::Any => LabelFilter::Any,
            LabelFilterDto::Unlabelled => LabelFilter::Unlabelled,
            LabelFilterDto::Is { label } => LabelFilter::Is(label.into()),
        },
    };
    blocking(&container, move |c| c.list_writing_samples(&filter, limit))
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

#[tauri::command]
#[specta::specta]
pub async fn writing_sample_counts(
    container: AppState<'_>,
    profile_id: Option<String>,
) -> Result<SampleCountsDto, IpcError> {
    let profile = profile_id.as_deref().map(parse_profile_id).transpose()?;
    blocking(&container, move |c| c.writing_sample_counts(profile))
        .await
        .map(Into::into)
}

/// One sample with its exact text.
#[tauri::command]
#[specta::specta]
pub async fn get_writing_sample(
    container: AppState<'_>,
    id: String,
) -> Result<WritingSampleDetailDto, IpcError> {
    let id = parse_sample_id(&id)?;
    blocking(&container, move |c| c.get_writing_sample(id))
        .await
        .map(Into::into)
}

/// The owner says who wrote a sample. Only "user" makes it usable as their style.
#[tauri::command]
#[specta::specta]
pub async fn set_sample_authorship(
    container: AppState<'_>,
    id: String,
    authorship: AuthorshipDto,
) -> Result<WritingSampleDto, IpcError> {
    let id = parse_sample_id(&id)?;
    blocking(&container, move |c| {
        c.set_sample_authorship(id, authorship.into())
    })
    .await
    .map(Into::into)
}

#[tauri::command]
#[specta::specta]
pub async fn set_sample_label(
    container: AppState<'_>,
    id: String,
    label: Option<StyleLabelDto>,
) -> Result<WritingSampleDto, IpcError> {
    let id = parse_sample_id(&id)?;
    blocking(&container, move |c| c.set_sample_label(id, label.map(Into::into)))
        .await
        .map(Into::into)
}

/// Permanently erase a sample. Cannot be undone.
#[tauri::command]
#[specta::specta]
pub async fn delete_writing_sample(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    let id = parse_sample_id(&id)?;
    blocking(&container, move |c| c.delete_writing_sample(id)).await
}

// ---------- Style Studio slice 2: profiles and examples (ADR 0006 §6–§7) ----------

/// One measured or textual observation. The UI words it; numbers are raw.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObservedDto {
    SentenceLength {
        #[serde(rename = "meanWords")]
        mean_words: f32,
    },
    ParagraphLength {
        #[serde(rename = "meanSentences")]
        mean_sentences: f32,
    },
    Emoji {
        #[serde(rename = "per100Words")]
        per_100_words: f32,
    },
    Exclamations {
        share: f32,
    },
    Questions {
        share: f32,
    },
    Register {
        tu: u32,
        vous: u32,
    },
    Opening {
        text: String,
        samples: u32,
    },
    Closing {
        text: String,
        samples: u32,
    },
    Phrase {
        text: String,
        samples: u32,
    },
}

impl From<Observed> for ObservedDto {
    fn from(o: Observed) -> Self {
        match o {
            Observed::SentenceLength { mean_words } => Self::SentenceLength { mean_words },
            Observed::ParagraphLength { mean_sentences } => Self::ParagraphLength { mean_sentences },
            Observed::Emoji { per_100_words } => Self::Emoji { per_100_words },
            Observed::Exclamations { share } => Self::Exclamations { share },
            Observed::Questions { share } => Self::Questions { share },
            Observed::Register { tu, vous } => Self::Register { tu, vous },
            Observed::Opening { text, samples } => Self::Opening { text, samples },
            Observed::Closing { text, samples } => Self::Closing { text, samples },
            Observed::Phrase { text, samples } => Self::Phrase { text, samples },
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ObservationDto {
    /// Stable key for overrides; never contains sample text.
    pub key: String,
    pub observed: ObservedDto,
    pub hidden: bool,
    /// The owner's own wording, shown instead of the computed one.
    pub corrected_text: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StyleProfileDto {
    pub label: StyleLabelDto,
    pub samples: u32,
    pub words: u32,
    pub sentences: u32,
    /// Few samples: observations are weak evidence.
    pub thin: bool,
    pub observations: Vec<ObservationDto>,
}

impl From<StyleProfileView> for StyleProfileDto {
    fn from(p: StyleProfileView) -> Self {
        Self {
            label: p.label.into(),
            samples: p.stats.samples,
            words: p.stats.words,
            sentences: p.stats.sentences,
            thin: p.thin,
            observations: p
                .observations
                .into_iter()
                .map(|o| ObservationDto {
                    key: o.key.to_string(),
                    hidden: o.owner_override == Some(ObservationOverride::Hidden),
                    corrected_text: match o.owner_override {
                        Some(ObservationOverride::Corrected(t)) => Some(t),
                        _ => None,
                    },
                    observed: o.observed.into(),
                })
                .collect(),
        }
    }
}

/// The owner's override; `null` resets the observation.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObservationOverrideDto {
    Hidden,
    Corrected { text: String },
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StyleExampleDto {
    pub sample: WritingSampleDto,
    /// Similarity to the topic (meaning, or shared words without a model).
    pub topic: f32,
    /// Closeness of its sentence length to the profile's, 0–1.
    pub style_fit: f32,
    pub score: f32,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StyleExamplesDto {
    pub examples: Vec<StyleExampleDto>,
    /// `false`: no embedding model, ranked by shared words.
    pub used_meaning: bool,
}

impl From<StyleExamples> for StyleExamplesDto {
    fn from(r: StyleExamples) -> Self {
        Self {
            used_meaning: r.used_meaning,
            examples: r
                .examples
                .into_iter()
                .map(|e| StyleExampleDto {
                    sample: e.sample.into(),
                    topic: e.topic,
                    style_fit: e.style_fit,
                    score: e.score,
                })
                .collect(),
        }
    }
}

/// One writing profile's style per context that has samples the owner wrote.
#[tauri::command]
#[specta::specta]
pub async fn style_profiles(
    container: AppState<'_>,
    profile_id: String,
) -> Result<Vec<StyleProfileDto>, IpcError> {
    let profile = parse_profile_id(&profile_id)?;
    blocking(&container, move |c| c.style_profiles(profile))
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

/// Hide or reword an observation; `value: null` resets it.
#[tauri::command]
#[specta::specta]
pub async fn set_observation_override(
    container: AppState<'_>,
    label: StyleLabelDto,
    key: String,
    value: Option<ObservationOverrideDto>,
) -> Result<StyleProfileDto, IpcError> {
    let key: ObservationKey = key
        .parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))?;
    let value = match value {
        None => None,
        Some(ObservationOverrideDto::Hidden) => Some(ObservationOverride::Hidden),
        Some(ObservationOverrideDto::Corrected { text }) => {
            Some(ObservationOverride::corrected(&text).map_err(|e| IpcError::invalid(e.to_string()))?)
        }
    };
    blocking(&container, move |c| {
        c.set_observation_override(label.into(), &key, value)
    })
    .await
    .map(Into::into)
}

/// The owner's samples of a context that best fit a topic (no generation).
#[tauri::command]
#[specta::specta]
pub async fn find_style_examples(
    container: AppState<'_>,
    profile_id: String,
    topic: String,
    label: StyleLabelDto,
    k: u32,
) -> Result<StyleExamplesDto, IpcError> {
    let profile = parse_profile_id(&profile_id)?;
    blocking(&container, move |c| {
        c.find_style_examples(profile, &topic, label.into(), k)
    })
    .await
    .map(Into::into)
}

// ---------- style drafting and the blind test (ADR 0007) ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
pub enum DraftLanguageDto {
    #[serde(rename = "fr")]
    French,
    #[serde(rename = "en")]
    English,
}

impl From<DraftLanguageDto> for DraftLanguage {
    fn from(l: DraftLanguageDto) -> Self {
        match l {
            DraftLanguageDto::French => Self::French,
            DraftLanguageDto::English => Self::English,
        }
    }
}

impl From<DraftLanguage> for DraftLanguageDto {
    fn from(l: DraftLanguage) -> Self {
        match l {
            DraftLanguage::French => Self::French,
            DraftLanguage::English => Self::English,
        }
    }
}

/// What a draft should say. The drafting prompt only ever sees this.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BriefDto {
    pub topic: String,
    pub key_points: Vec<String>,
    pub language: Option<DraftLanguageDto>,
}

impl From<DraftBrief> for BriefDto {
    fn from(b: DraftBrief) -> Self {
        Self {
            topic: b.topic().to_owned(),
            key_points: b.key_points().to_vec(),
            language: b.language().map(Into::into),
        }
    }
}

impl BriefDto {
    fn into_brief(self) -> Result<DraftBrief, IpcError> {
        DraftBrief::new(&self.topic, &self.key_points, self.language.map(Into::into))
            .map_err(|e| IpcError::invalid(e.to_string()))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BriefSourceDto {
    Owner,
    ModelEdited,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TestCaseDto {
    pub sample: WritingSampleDto,
    pub brief: BriefDto,
    pub source: BriefSourceDto,
    pub trials: u32,
    /// A trial written but not judged yet.
    pub pending_trial: Option<String>,
}

impl From<TestCaseView> for TestCaseDto {
    fn from(v: TestCaseView) -> Self {
        Self {
            sample: v.sample.into(),
            source: match v.case.source {
                BriefSource::Owner => BriefSourceDto::Owner,
                BriefSource::ModelEdited => BriefSourceDto::ModelEdited,
            },
            brief: v.case.brief.into(),
            trials: v.trials,
            pending_trial: v.pending_trial.map(|t| t.to_string()),
        }
    }
}

/// The blind screen: the original and drafts 1–3. No arm is ever included.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BlindTrialDto {
    pub id: String,
    pub sample: WritingSampleDto,
    pub original: String,
    pub brief: Option<BriefDto>,
    /// By position; empty once judged (draft texts are erased).
    pub drafts: Vec<String>,
    pub judged: bool,
}

impl From<BlindTrialView> for BlindTrialDto {
    fn from(v: BlindTrialView) -> Self {
        Self {
            id: v.id.to_string(),
            sample: v.sample.into(),
            original: v.original,
            brief: v.brief.map(Into::into),
            drafts: v.drafts,
            judged: v.judged,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DraftEditDto {
    pub position: u32,
    /// Used only to measure the edit; never stored.
    pub text: String,
    pub seconds: u32,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentDto {
    /// 0–2, the draft "most like me".
    pub best_position: u32,
    /// "Sounds like me", 1–5, by position.
    pub ratings: Vec<u8>,
    pub edit: Option<DraftEditDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArmResultDto {
    /// "a" brief only, "b" + examples, "c" + examples and profile.
    pub arm: String,
    pub wins: u32,
    pub win_rate: f32,
    pub mean_rating: f32,
    pub edits: u32,
    pub mean_edit_ratio: Option<f32>,
    pub mean_edit_seconds: Option<f32>,
    pub mean_profile_distance: Option<f32>,
    pub mean_copy_share: f32,
    pub mean_longest_copy: f32,
    pub mean_unsupported: f32,
    /// Of `mean_unsupported`, those found in an example the draft was shown.
    pub mean_lifted: f32,
    /// Copy-guard rewrites per draft.
    pub mean_rewrites: f32,
    /// Share of off-brief sentences per draft (heuristic).
    pub mean_off_brief: f32,
    /// Drift-guard rewrites per draft.
    pub mean_drift_rewrites: f32,
    /// Share of sentences closer to an example than to the brief, in meaning.
    pub mean_borrowed: Option<f32>,
}

impl From<ArmResult> for ArmResultDto {
    fn from(a: ArmResult) -> Self {
        Self {
            arm: a.arm.code().to_owned(),
            wins: a.wins,
            win_rate: a.win_rate,
            mean_rating: a.mean_rating,
            edits: a.edits,
            mean_edit_ratio: a.mean_edit_ratio,
            mean_edit_seconds: a.mean_edit_seconds,
            mean_profile_distance: a.mean_profile_distance,
            mean_copy_share: a.mean_copy_share,
            mean_longest_copy: a.mean_longest_copy,
            mean_unsupported: a.mean_unsupported,
            mean_lifted: a.mean_lifted,
            mean_rewrites: a.mean_rewrites,
            mean_off_brief: a.mean_off_brief,
            mean_drift_rewrites: a.mean_drift_rewrites,
            mean_borrowed: a.mean_borrowed,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContextResultsDto {
    pub label: StyleLabelDto,
    /// Judged trials.
    pub n: u32,
    /// Fewer than 10 judged trials: do not conclude anything yet.
    pub too_few: bool,
    pub arms: Vec<ArmResultDto>,
}

impl From<ContextResults> for ContextResultsDto {
    fn from(r: ContextResults) -> Self {
        Self {
            label: r.label.into(),
            n: r.n,
            too_few: r.too_few,
            arms: r.arms.into_iter().map(Into::into).collect(),
        }
    }
}

fn parse_trial_id(id: &str) -> Result<TrialId, IpcError> {
    id.parse()
        .map_err(|e: pai_application::domain::DomainError| IpcError::invalid(e.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn list_style_test_cases(
    container: AppState<'_>,
    label: StyleLabelDto,
) -> Result<Vec<TestCaseDto>, IpcError> {
    blocking(&container, move |c| c.list_style_test_cases(label.into()))
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

/// Hold a sample out as a test sample with its brief (or replace the brief).
#[tauri::command]
#[specta::specta]
pub async fn set_style_test_case(
    container: AppState<'_>,
    sample_id: String,
    brief: BriefDto,
    source: BriefSourceDto,
) -> Result<(), IpcError> {
    let id = parse_sample_id(&sample_id)?;
    let brief = brief.into_brief()?;
    let source = match source {
        BriefSourceDto::Owner => BriefSource::Owner,
        BriefSourceDto::ModelEdited => BriefSource::ModelEdited,
    };
    blocking(&container, move |c| {
        c.set_style_test_case(id, brief, source).map(|_| ())
    })
    .await
}

/// Return a test sample to retrieval and profiles. Its results are kept.
#[tauri::command]
#[specta::specta]
pub async fn remove_style_test_case(container: AppState<'_>, sample_id: String) -> Result<(), IpcError> {
    let id = parse_sample_id(&sample_id)?;
    blocking(&container, move |c| c.remove_style_test_case(id)).await
}

/// The local model proposes a brief from the sample, for the owner to edit.
#[tauri::command]
#[specta::specta]
pub async fn propose_style_brief(
    container: AppState<'_>,
    sample_id: String,
    language: Option<DraftLanguageDto>,
) -> Result<BriefDto, IpcError> {
    let id = parse_sample_id(&sample_id)?;
    blocking(&container, move |c| {
        c.propose_style_brief(id, language.map(Into::into))
    })
    .await
    .map(Into::into)
}

/// Write drafts A, B and C for a test sample (three local generations).
#[tauri::command]
#[specta::specta]
pub async fn create_style_trial(container: AppState<'_>, sample_id: String) -> Result<String, IpcError> {
    let id = parse_sample_id(&sample_id)?;
    blocking(&container, move |c| c.create_style_trial(id))
        .await
        .map(|t| t.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn get_blind_trial(container: AppState<'_>, id: String) -> Result<BlindTrialDto, IpcError> {
    let id = parse_trial_id(&id)?;
    blocking(&container, move |c| c.get_blind_trial(id))
        .await
        .map(Into::into)
}

/// Record the blind judgment. Draft texts are erased afterwards.
#[tauri::command]
#[specta::specta]
pub async fn judge_style_trial(
    container: AppState<'_>,
    id: String,
    judgment: JudgmentDto,
) -> Result<(), IpcError> {
    let id = parse_trial_id(&id)?;
    let ratings: [u8; 3] = judgment
        .ratings
        .try_into()
        .map_err(|_| IpcError::invalid("rate each of the three drafts"))?;
    let input = JudgmentInput {
        best_position: judgment.best_position as usize,
        ratings,
        edit: judgment.edit.map(|e| (e.position as usize, e.text, e.seconds)),
    };
    blocking(&container, move |c| c.judge_style_trial(id, &input)).await
}

#[tauri::command]
#[specta::specta]
pub async fn style_test_results(container: AppState<'_>) -> Result<Vec<ContextResultsDto>, IpcError> {
    blocking(&container, |c| c.style_test_results())
        .await
        .map(|v| v.into_iter().map(Into::into).collect())
}

// ---------- dictation (ADR 0013) ----------

#[derive(Debug, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DictationStatusDto {
    /// Installed; the first dictation loads it.
    NotLoaded,
    Ready,
    /// Download it in Settings → Models.
    NotInstalled,
    Unavailable {
        message: String,
    },
}

/// Whether the journal's mic button can work.
#[tauri::command]
#[specta::specta]
pub fn dictation_status(container: AppState<'_>) -> DictationStatusDto {
    match container.dictation_status() {
        DictationStatus::NotLoaded => DictationStatusDto::NotLoaded,
        DictationStatus::Ready => DictationStatusDto::Ready,
        DictationStatus::NotInstalled => DictationStatusDto::NotInstalled,
        DictationStatus::Unavailable(message) => DictationStatusDto::Unavailable { message },
    }
}

/// Load the speech model while the person is still speaking.
#[tauri::command]
#[specta::specta]
pub async fn dictation_warm_up(container: AppState<'_>) -> Result<(), IpcError> {
    blocking(&container, |c| c.dictation_warm_up()).await
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DictationDto {
    /// What was heard; empty when nothing was. Goes into the editor, unsaved.
    pub text: String,
    pub duration_ms: u32,
}

/// Transcribe one recording: 16 kHz mono signed 16-bit little-endian PCM, as
/// base64. The audio is decoded in memory, transcribed and dropped; nothing
/// is stored, logged or audited.
#[tauri::command]
#[specta::specta]
pub async fn transcribe_dictation(
    container: AppState<'_>,
    pcm16_base64: String,
) -> Result<DictationDto, IpcError> {
    use base64::Engine as _;
    // 5 minutes at 16 kHz × 2 bytes, as base64, plus slack.
    const MAX_BASE64: usize = 16_000 * 2 * 300 * 4 / 3 + 1024;
    if pcm16_base64.len() > MAX_BASE64 {
        return Err(IpcError::invalid("a recording is limited to five minutes"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(pcm16_base64.as_bytes())
        .map_err(|_| IpcError::invalid("the recording is not valid audio"))?;
    if bytes.len() % 2 != 0 {
        return Err(IpcError::invalid("the recording is not valid audio"));
    }
    let samples = pcm16_to_f32(&bytes);
    drop(bytes);
    blocking(&container, move |c| c.transcribe_dictation(&samples))
        .await
        .map(|d| DictationDto {
            text: d.text,
            duration_ms: u32::try_from(d.duration_ms).unwrap_or(u32::MAX),
        })
}

fn pcm16_to_f32(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect()
}

#[cfg(test)]
mod dictation_tests {
    #[test]
    fn pcm16_decodes_to_unit_range() {
        let bytes = [0x00, 0x00, 0xff, 0x7f, 0x00, 0x80];
        let s = super::pcm16_to_f32(&bytes);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0], 0.0);
        assert!((s[1] - 1.0).abs() < 1e-4);
        assert_eq!(s[2], -1.0);
    }
}

// ---------- updates (ADR 0014) ----------

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDto {
    pub version: String,
    pub notes: String,
    pub date: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckDto {
    /// The folder releases are read from (no network).
    pub folder: String,
    pub update: Option<UpdateDto>,
}

/// Look in the updates folder for a newer version. Reads files only.
#[tauri::command]
#[specta::specta]
pub async fn check_update(container: AppState<'_>) -> Result<UpdateCheckDto, IpcError> {
    blocking(&container, |c| {
        let folder = c.updates_dir().display().to_string();
        let update = c.check_update()?.map(|u| UpdateDto {
            version: u.version,
            notes: u.notes,
            date: u.date,
        });
        Ok(UpdateCheckDto { folder, update })
    })
    .await
}

/// Verify the waiting update's signature, install it in place of this app,
/// then restart into it.
#[tauri::command]
#[specta::specta]
pub async fn install_update(app: tauri::AppHandle, container: AppState<'_>) -> Result<(), IpcError> {
    blocking(&container, |c| c.install_update()).await?;
    // `restart` runs the exit hook (shutdown) before relaunching.
    app.restart()
}

// ---------- third-party plugins (ADR 0018) ----------

/// Largest package accepted over IPC (base64 is 4/3 of this).
const MAX_PLUGIN_PACKAGE_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PluginPermissionDto {
    /// As in the manifest, e.g. `journal.write`, `network:api.example.com`.
    pub code: String,
    /// One line for the install prompt.
    pub description: String,
    /// Reads data the owner wrote (shown with a warning).
    pub sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifestDto {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub permissions: Vec<PluginPermissionDto>,
    /// Path of its page inside the package, if it has one.
    pub page: Option<String>,
    pub has_logic: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PluginPreviewDto {
    pub manifest: PluginManifestDto,
    pub installed_version: Option<String>,
    /// Codes of the permissions the installed version did not have.
    pub new_permissions: Vec<String>,
    /// Pass back to `install_plugin`, so only the reviewed file installs.
    pub sha256: String,
}

fn permission_dto(p: &pai_application::domain::plugin::Permission) -> PluginPermissionDto {
    PluginPermissionDto {
        code: p.to_string(),
        description: p.describe(),
        sensitive: p.reads_private_data(),
    }
}

fn manifest_dto(m: &pai_application::domain::plugin::PluginManifest) -> PluginManifestDto {
    PluginManifestDto {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        author: m.author.clone(),
        description: m.description.clone(),
        permissions: m.permissions.iter().map(permission_dto).collect(),
        page: m.ui.clone(),
        has_logic: m.logic.is_some(),
    }
}

fn decode_plugin_package(content_base64: &str) -> Result<Vec<u8>, IpcError> {
    use base64::Engine as _;
    if content_base64.len() / 4 * 3 > MAX_PLUGIN_PACKAGE_BYTES + 3 {
        return Err(IpcError::invalid("the package is larger than 50 MB"));
    }
    base64::engine::general_purpose::STANDARD
        .decode(content_base64)
        .map_err(|_| IpcError::invalid("the file could not be read"))
}

/// Read and verify a `.kolplugin` file the owner picked. Installs nothing.
#[tauri::command]
#[specta::specta]
pub async fn preview_plugin(
    container: AppState<'_>,
    content_base64: String,
) -> Result<PluginPreviewDto, IpcError> {
    let bytes = decode_plugin_package(&content_base64)?;
    blocking(&container, move |c| c.preview_plugin(&bytes))
        .await
        .map(|p| PluginPreviewDto {
            manifest: manifest_dto(&p.manifest),
            installed_version: p.installed_version,
            new_permissions: p.new_permissions.iter().map(ToString::to_string).collect(),
            sha256: p.sha256,
        })
}

/// Install the reviewed package, granting the permissions it showed.
#[tauri::command]
#[specta::specta]
pub async fn install_plugin(
    container: AppState<'_>,
    content_base64: String,
    sha256: String,
) -> Result<PluginManifestDto, IpcError> {
    let bytes = decode_plugin_package(&content_base64)?;
    blocking(&container, move |c| c.install_plugin(&bytes, &sha256))
        .await
        .map(|p| manifest_dto(&p.manifest))
}

#[tauri::command]
#[specta::specta]
pub async fn remove_plugin(container: AppState<'_>, id: String) -> Result<(), IpcError> {
    blocking(&container, move |c| c.remove_plugin(&id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn installed_plugins(container: AppState<'_>) -> Result<Vec<PluginManifestDto>, IpcError> {
    blocking(&container, |c| c.installed_plugins())
        .await
        .map(|ps| ps.iter().map(|p| manifest_dto(&p.manifest)).collect())
}

/// A host API call from plugin `id`'s page, relayed by the page bridge. The
/// plugin id comes from the frame the app opened, never from the message.
/// `call` and the answer are JSON (`{"ok": …}` or `{"error": …, "code": …}`).
#[tauri::command]
#[specta::specta]
pub async fn plugin_call(container: AppState<'_>, id: String, call: String) -> Result<String, IpcError> {
    const MAX_CALL_BYTES: usize = 1024 * 1024;
    if call.len() > MAX_CALL_BYTES {
        return Err(IpcError::invalid("the call is too large"));
    }
    blocking(&container, move |c| {
        let value = serde_json::from_str(&call).unwrap_or(serde_json::Value::Null);
        Ok(c.plugin_call(&id, value).to_string())
    })
    .await
}

/// The bridge every plugin page loads as `__keeper.js`: `window.keeper`,
/// talking to the app through `postMessage`.
const KEEPER_JS: &str = include_str!("plugin_bridge.js");

fn plugin_content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Answer a `kolplugin://<plugin id>/<path>` request with that plugin's file.
/// Each page may load only its own plugin's files and reach nothing else:
/// no network, no frames, no forms.
pub fn plugin_response(container: &Container, uri: &tauri::http::Uri) -> tauri::http::Response<Vec<u8>> {
    let id = uri.host().unwrap_or("");
    let path = uri.path().trim_start_matches('/');
    let own = format!("kolplugin://{id}");
    let csp = format!(
        "default-src 'none'; script-src {own}; style-src {own} 'unsafe-inline'; img-src {own} data: blob:; \
         font-src {own}; media-src {own} blob:; connect-src 'none'; frame-src 'none'; object-src 'none'; \
         form-action 'none'; base-uri 'none'"
    );
    let body = if path == "__keeper.js" {
        // Served only for installed plugins.
        container
            .installed_plugins()
            .ok()
            .filter(|ps| ps.iter().any(|p| p.manifest.id == id))
            .map(|_| KEEPER_JS.as_bytes().to_vec())
    } else if path.contains('%') {
        None
    } else {
        container.plugin_file(id, path).ok()
    };
    let builder = tauri::http::Response::builder()
        .header("Content-Security-Policy", csp)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-store");
    match body {
        Some(bytes) => builder
            .status(200)
            .header("Content-Type", plugin_content_type(path))
            .body(bytes),
        None => builder.status(404).body(Vec::new()),
    }
    .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}
