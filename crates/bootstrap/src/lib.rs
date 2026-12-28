//! # pai-bootstrap
//!
//! Composition root. Resolves where data lives, unlocks the library, builds
//! the adapters and hands the host (Tauri) a [`Container`] whose methods call
//! application use cases.
//!
//! The host only provides facts it alone knows (its name/version, the OS
//! default folders, and whether this is a development build). Everything else
//! is decided here, outside the UI.

#![forbid(unsafe_code)]

mod chat_host;
mod consolidator;
mod dates;
pub mod demo;
mod export;
mod indexer;
mod library;
mod plugins;
mod settings;
mod speech;
mod storage_move;
mod system;
mod updates;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pai_adapters_documents::LopdfTextReader;
use pai_adapters_model::install::{
    self, CATALOG, CatalogModel, catalog_model, ensure_verified, install_state,
};
use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_speech::ParakeetTranscriber;
use pai_adapters_storage::Library;
use pai_application::AppError;
use pai_application::agent::{
    AgentAnswer, AgentDeps, AgentEvent, DeleteConversation, GetConversation, ListConversations,
    QueryPersonalAgent,
};
use pai_application::app_info::{AppEnvironment, AppInfo, GetAppInfo, RuntimeFacts, StorageLocations};
use pai_application::export::{ExportLibrary, conversation_markdown, day_markdown};
use pai_application::guided::{AskFollowUp, CaptureGuidedAnswer, GuidedQuestion, RemoveGuidedQuestion};
pub use pai_application::guided::{FollowUp, FollowUpOrigin, ShownQuestion};
use pai_application::journal::{
    CaptureDatedNote, CaptureJournalEntry, ChangeEntryScope, DatedNote, DatedNoteOutcome, EditJournalEntry,
    ForgetJournalEntry, GetJournalEntry, JournalDay, JournalDeps, JournalEntryView, ListJournalDay,
    ListJournalDays,
};
use pai_application::memory::{
    ApproveCandidate, ConfirmMemory, ConsolidationProgress, ForgetMemory, MemoryDeps, RejectCandidate,
    consolidation_status,
};
use pai_application::ports::{
    AgentMessage, ConversationSummary, DaySummary, EmbeddingModel, GenerationOptions, IndexStats,
    InferenceModel, KeyStore, SampleCounts, SampleFilter, SpeechTranscriber, StreamControl, VectorIndex,
};
use pai_application::sample_files::ReadSampleFile;
use pai_application::search::{SearchPersonalLibrary, SearchResults};
use pai_application::style::{
    CreateWritingProfile, DeleteWritingSample, GetWritingSample, ImportReport, ImportWritingSamples,
    ListWritingProfiles, ListWritingSamples, SampleUpload, SetSampleAuthorship, SetSampleLabel, StyleDeps,
    WritingProfileView, WritingSampleDetail, WritingSampleView,
};
use pai_application::style_eval::{
    BlindTrialView, CreateTrial, DraftInStyle, GetBlindTrial, JudgeTrial, JudgmentInput, ListTestCases,
    ProposeBrief, RemoveTestCase, SetTestCase, StyleEvalDeps, StyleTestResults, TestCaseView,
};
use pai_application::style_profile::{
    FindStyleExamples, GetStyleProfiles, SetObservationOverride, StyleExamples, StyleProfileView,
};
use pai_domain::guided::QuestionVoice;
use pai_domain::ids::TrialId;
use pai_domain::ids::{
    CandidateId, ClaimId, ConversationId, JournalEntryId, JournalSessionId, WritingProfileId, WritingSampleId,
};
use pai_domain::memory::{Candidate, Claim, Relation, ReviewStatus};
use pai_domain::privacy::{Authorship, PrivacyScope};
use pai_domain::search::ScopeFilter;
use pai_domain::style::StyleLabel;
use pai_domain::style_eval::{BriefSource, ContextResults, DraftBrief, DraftLanguage, TestCase};
use pai_domain::style_profile::{ObservationKey, ObservationOverride};
use pai_domain::time::LocalDate;
use thiserror::Error;

pub use chat_host::ChatStatus;
pub use pai_application::demo_profiles::DemoReport;
use pai_application::demo_profiles::{AddDemoProfiles, RemoveDemoProfiles};

/// A bundled demo person (ADR 0012), for the Style Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoPersonView {
    pub key: String,
    pub name: String,
    pub about: String,
    pub credit: String,
    pub licence: String,
    /// The public works the samples come from: (title, url).
    pub sources: Vec<(String, String)>,
    /// The contexts it has samples for, in seed order.
    pub labels: Vec<StyleLabel>,
    pub sample_count: u32,
    /// Its profile, once added.
    pub profile: Option<WritingProfileId>,
}
pub use indexer::SemanticStatus;
pub use pai_adapters_model::install::{InstallState, ModelRole};
pub use pai_application::dictation::Dictation;
pub use settings::{ModelSettings, Settings};
pub use speech::DictationStatus;
pub use storage_move::{APP_FOLDER, Location, MoveAction, MoveProgress, PlannedFolder, StoragePlan};
pub use updates::{UPDATES_FOLDER, UpdateView};

use crate::chat_host::{ChatHost, ChatLoader, IDLE_UNLOAD};

/// Memory extraction stays off the chat model this long after the last
/// guided-journal request, so follow-ups never wait behind it (ADR 0008).
const GUIDED_FOREGROUND: std::time::Duration = std::time::Duration::from_secs(5 * 60);
use crate::consolidator::{Consolidator, ConsolidatorState};
use crate::indexer::{Indexer, ModelLoader, Semantic};
use crate::speech::{SPEECH_IDLE_UNLOAD, SpeechHost, SpeechLoader, Touching};
use crate::system::{SystemClock, UuidV7Ids};

/// Catalog ids of the models the app loads by default (ADR-0003).
const EMBEDDING_MODEL_ID: &str = "bge-m3-q8_0";
const DEFAULT_CHAT_MODEL_ID: &str = "qwen3.5-4b-q4_k_m";
const DEFAULT_SPEECH_MODEL_ID: &str = "parakeet-tdt-0.6b-v2-int8";
/// Premise checks listed on the Patterns page, newest first.
const MAX_ASSUMPTIONS: u32 = 100;

/// The catalog chat model the user chose, or the default if the setting is
/// unset or names something that is not a catalog chat model.
fn active_chat_model(settings: &Settings) -> &'static CatalogModel {
    settings
        .models
        .active_chat
        .as_deref()
        .and_then(catalog_model)
        .filter(|m| m.role == ModelRole::Chat)
        .or_else(|| catalog_model(DEFAULT_CHAT_MODEL_ID))
        .expect("the default chat model is in the catalog")
}

/// The catalog speech model the user chose, or the default (same rules).
fn active_speech_model(settings: &Settings) -> &'static CatalogModel {
    settings
        .models
        .active_speech
        .as_deref()
        .and_then(catalog_model)
        .filter(|m| m.role == ModelRole::Speech)
        .or_else(|| catalog_model(DEFAULT_SPEECH_MODEL_ID))
        .expect("the default speech model is in the catalog")
}

/// A catalog model, whether it is on this Mac, and whether it is the one in use.
#[derive(Debug, Clone, Copy)]
pub struct ModelInfo {
    pub model: &'static CatalogModel,
    pub state: InstallState,
    /// The model the app uses for its role (the chosen chat model, the
    /// embedder, the speech model).
    pub active: bool,
    /// Bytes of an unfinished (paused or interrupted) download to resume.
    pub partial_bytes: Option<u64>,
    /// Answering with this chat model (plus the embedder) would use more than
    /// half of this Mac's memory. Always `false` for the embedder, and when
    /// the Mac's memory is unknown.
    pub memory_warning: bool,
}

/// More than half of the Mac's memory: the rest is for macOS and the user's
/// other apps (owner decision 2026-11-24). A warning only, never a block.
fn exceeds_memory_share(models_gb: f32, total_bytes: u64) -> bool {
    f64::from(models_gb) * 1e9 > total_bytes as f64 / 2.0
}

/// Which chat model answers questions.
#[derive(Clone)]
pub enum ChatChoice {
    /// Qwen3.5-4B from the models folder (ADR-0003), verified by its pinned hash.
    Default,
    /// A model built by the caller (tests).
    Provided(Arc<dyn InferenceModel>),
    Disabled,
}

impl std::fmt::Debug for ChatChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("Default"),
            Self::Provided(m) => write!(f, "Provided({})", m.model_id()),
            Self::Disabled => f.write_str("Disabled"),
        }
    }
}

/// Which embedding model powers meaning-based search.
#[derive(Clone)]
pub enum EmbedderChoice {
    /// bge-m3 from the models folder (ADR-0003), verified by its pinned hash.
    Default,
    /// A model built by the caller (tests, or a host-managed model later).
    Provided(Arc<dyn EmbeddingModel>),
    /// Keyword search only.
    Disabled,
}

impl std::fmt::Debug for EmbedderChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("Default"),
            Self::Provided(m) => write!(f, "Provided({})", m.model_id()),
            Self::Disabled => f.write_str("Disabled"),
        }
    }
}

/// Which speech model turns dictation into text (ADR 0013).
#[derive(Clone)]
pub enum SpeechChoice {
    /// The Parakeet model chosen in Settings, from the models folder, verified by its pinned hashes.
    Default,
    /// A transcriber built by the caller (tests).
    Provided(Arc<dyn SpeechTranscriber>),
    Disabled,
}

impl std::fmt::Debug for SpeechChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("Default"),
            Self::Provided(m) => write!(f, "Provided({})", m.model_id()),
            Self::Disabled => f.write_str("Disabled"),
        }
    }
}

/// What the host app knows about itself and the OS default folders.
#[derive(Debug, Clone)]
pub struct HostContext {
    pub app_name: String,
    pub app_version: String,
    /// Bundle identifier, e.g. `com.personalai.desktop`. Keychain service name.
    pub app_id: String,
    pub host_name: String,
    pub host_version: String,
    /// OS default for app data, e.g. `~/Library/Application Support/<id>`.
    pub default_app_data_dir: PathBuf,
    /// OS default for app config (holds `settings.json`).
    pub config_dir: PathBuf,
    /// Development build: separate `library-dev` folder, `settings-dev.json`
    /// and a file-based key instead of the Keychain. Ignored by release builds
    /// (the dev key store is compiled out).
    pub dev_mode: bool,
    pub embedder: EmbedderChoice,
    pub chat: ChatChoice,
    pub speech: SpeechChoice,
}

/// Errors that stop the app from starting at all. A library that cannot be
/// opened is *not* one of them: the app starts and reports it (see
/// [`LibraryStatus`]).
#[derive(Debug, Error)]
pub enum BootstrapError {
    #[error("could not read or write settings at {path}: {source}")]
    Settings {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("settings file {path} is not valid: {source}")]
    SettingsFormat {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("could not create folder {path}: {source}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Whether the personal library is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryStatus {
    Ready,
    /// Not open. The message is safe to show and contains no personal content.
    Unavailable(String),
    /// The library file is intact but its key is missing or wrong (e.g. the
    /// Keychain was reset). The recovery code unlocks it.
    Locked(String),
}

/// What an export wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSummary {
    pub folder: PathBuf,
    pub entries: usize,
    pub conversations: usize,
}

/// The wired application. Share it behind `Arc`; call [`Container::shutdown`]
/// before the process exits.
pub struct Container {
    env: HostEnvironment,
    dev_mode: bool,
    library: Result<Arc<Library>, String>,
    /// The library failed to open only because of its key.
    locked: bool,
    keys: Box<dyn KeyStore>,
    clock: SystemClock,
    ids: UuidV7Ids,
    semantic: Arc<Semantic>,
    indexer: Mutex<Option<Indexer>>,
    /// Resolves dates in entries written before the index existed (ADR 0010).
    date_backfill: Mutex<Option<dates::DateBackfill>>,
    chat: Arc<ChatHost>,
    /// Dictation (ADR 0013): loaded on demand, unloaded when idle.
    speech: Arc<SpeechHost>,
    speech_choice: SpeechChoice,
    consolidator: Mutex<Option<Consolidator>>,
    consolidation: Arc<ConsolidatorState>,
    /// Model + prompt version of memory extraction; `None` without a chat model.
    extractor_id: Option<String>,
    embedder_choice: EmbedderChoice,
    models_dir: PathBuf,
    config_dir: PathBuf,
    /// Settings as last saved (Settings → Models writes `models`).
    settings: Arc<Mutex<Settings>>,
    /// Total memory of this Mac, read once at start (memory warning).
    machine_memory: Option<u64>,
    /// One model download at a time.
    installing: Mutex<()>,
    /// Where debug builds keep secrets as files instead of the Keychain.
    dev_keys_dir: PathBuf,
    /// OS app data folder: the default home of the library and the models.
    default_app_data_dir: PathBuf,
    /// `library`, or `library-dev` for development builds.
    library_folder: &'static str,
    /// The library is being moved (or was, and the app is about to restart):
    /// commands get "unavailable" so nothing is written to the old copy.
    moving: AtomicBool,
}

/// How memory consolidation is doing (Library page).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidationStatus {
    /// A chat model is configured (consolidation can run).
    pub available: bool,
    pub running: bool,
    /// Waiting while the guided journal is in use (ADR 0008 §5b).
    pub paused_for_guided: bool,
    pub pending_entries: u64,
    pub failed_entries: u64,
    pub candidates_waiting: u64,
    pub last_run_at: Option<pai_domain::time::Timestamp>,
    /// Outcome of the last run in this session.
    pub last_run: Option<Result<ConsolidationProgress, String>>,
}

/// Wait this long after launch before consolidating pending entries, so
/// starting the app stays quick.
const CONSOLIDATE_AFTER_LAUNCH: std::time::Duration = std::time::Duration::from_secs(90);

/// Search health for Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchStatus {
    pub semantic: SemanticStatus,
    pub index: Option<IndexStats>,
}

impl std::fmt::Debug for Container {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Container")
            .field("storage", &self.env.storage)
            .field("library_status", &self.library_status())
            .finish_non_exhaustive()
    }
}

impl Container {
    /// Load settings, resolve and prepare folders, unlock the library and wire
    /// the use cases.
    pub fn init(host: HostContext) -> Result<Self, BootstrapError> {
        let dev_mode = cfg!(debug_assertions) && host.dev_mode;
        let loaded = Settings::load_or_default(&host.config_dir, settings::file_name(dev_mode))?;
        let library_default = if dev_mode { "library-dev" } else { "library" };
        let (storage, data_dir_ok) = resolve_storage(&host.default_app_data_dir, library_default, &loaded)?;
        let active_chat = active_chat_model(&loaded);
        // Only the default folder may get a brand-new library; a chosen one
        // (an external drive) without its library is reported (ADR 0004).
        let may_create = loaded.data_dir.is_none();
        let settings = Arc::new(Mutex::new(loaded));

        let keys = library::key_store(&host, dev_mode);
        let mut locked = false;
        let library = match data_dir_ok {
            Ok(()) => library::open(&storage.data_dir, keys.as_ref(), may_create)
                .map(Arc::new)
                .map_err(|e| {
                    locked = e.is_locked();
                    e.to_string()
                }),
            Err(message) => Err(message),
        };

        if library.is_ok() {
            finish_move(
                &settings,
                &host.config_dir,
                settings::file_name(dev_mode),
                &storage,
            );
        }

        let chat = ChatHost::new(
            chat_loader(&host.chat, &storage.models_dir, Arc::clone(&settings)),
            IDLE_UNLOAD,
        );
        let speech = SpeechHost::new(
            speech_loader(&host.speech, &storage.models_dir, Arc::clone(&settings)),
            SPEECH_IDLE_UNLOAD,
        );
        let semantic = Arc::new(Semantic::new());
        let indexer = match (&library, model_loader(&host.embedder, &storage.models_dir)) {
            (Ok(lib), Some(load)) => Indexer::start(
                Arc::clone(lib),
                Arc::clone(&semantic),
                load,
                Arc::clone(&chat.generating),
            ),
            (Err(_), _) => {
                semantic.unload("the library is not available");
                None
            }
            (_, None) => {
                semantic.unload("semantic search is turned off");
                None
            }
        };

        let date_backfill = library
            .as_ref()
            .ok()
            .and_then(|lib| dates::DateBackfill::start(Arc::clone(lib)));

        let extractor_id = match &host.chat {
            ChatChoice::Disabled => None,
            ChatChoice::Provided(model) => Some(model.model_id().to_owned()),
            // Always the default model's id, whichever catalog model is
            // chosen: switching models never re-reads the journal (D12).
            ChatChoice::Default => Some(DEFAULT_CHAT_MODEL_ID.to_owned()),
        }
        .map(|model| format!("{model}/{}", pai_adapters_model::PROMPT_VERSION));
        let consolidation = Arc::new(ConsolidatorState::default());
        // Automatic run only with the real, installed chat model; otherwise on demand.
        let auto_start = matches!(host.chat, ChatChoice::Default)
            && install_state(&storage.models_dir, active_chat) != InstallState::Missing;
        let consolidator = match (&library, &extractor_id) {
            (Ok(lib), Some(id)) => Consolidator::start(
                Arc::clone(lib),
                id.clone(),
                Arc::clone(&chat),
                Arc::clone(&semantic),
                Arc::clone(&consolidation),
                auto_start.then_some(CONSOLIDATE_AFTER_LAUNCH),
            ),
            _ => None,
        };

        Ok(Self {
            consolidator: Mutex::new(consolidator),
            consolidation,
            extractor_id,
            locked,
            keys,
            chat,
            speech,
            speech_choice: host.speech.clone(),
            embedder_choice: host.embedder.clone(),
            models_dir: storage.models_dir.clone(),
            installing: Mutex::new(()),
            config_dir: host.config_dir.clone(),
            settings,
            dev_keys_dir: host.default_app_data_dir.join("dev-keys"),
            default_app_data_dir: host.default_app_data_dir.clone(),
            library_folder: library_default,
            moving: AtomicBool::new(false),
            machine_memory: system::total_memory_bytes(),
            dev_mode,
            semantic,
            indexer: Mutex::new(indexer),
            date_backfill: Mutex::new(date_backfill),
            env: HostEnvironment {
                facts: RuntimeFacts {
                    app_name: host.app_name,
                    app_version: host.app_version,
                    host_name: host.host_name,
                    host_version: host.host_version,
                    os: std::env::consts::OS.to_string(),
                    arch: std::env::consts::ARCH.to_string(),
                },
                storage,
            },
            library,
            clock: SystemClock::default(),
            ids: UuidV7Ids,
        })
    }

    /// `true` for a development build using the dev library and file key.
    pub fn dev_mode(&self) -> bool {
        self.dev_mode
    }

    pub fn library_status(&self) -> LibraryStatus {
        match &self.library {
            Ok(_) => LibraryStatus::Ready,
            Err(message) if self.locked => LibraryStatus::Locked(message.clone()),
            Err(message) => LibraryStatus::Unavailable(message.clone()),
        }
    }

    // ---------- recovery and export ----------

    /// The library key as a recovery code, for the user to write down.
    /// Only while the library is open (it proves the key is the right one).
    pub fn recovery_code(&self) -> Result<String, AppError> {
        let library = self.library()?;
        let key = self
            .keys
            .load(library::KEY_ID)
            .map_err(|e| AppError::StorageUnavailable(e.to_string()))?
            .ok_or_else(|| AppError::StorageUnavailable("the library key is not available".into()))?;
        self.audit(library, "library.recovery_code_shown", "library-main", true);
        Ok(pai_domain::recovery::encode(key.as_bytes()))
    }

    /// Unlock a locked library with its recovery code. The key is saved only
    /// if the code really opens the library. Restart the app afterwards.
    pub fn restore_with_recovery_code(&self, code: &str) -> Result<(), AppError> {
        if self.library.is_ok() {
            return Err(AppError::InvalidInput(
                pai_domain::DomainError::InvalidRecoveryCode("the library is already unlocked"),
            ));
        }
        if !self.locked {
            return Err(AppError::StorageUnavailable(
                "the library is unavailable for another reason (is its drive connected?)".into(),
            ));
        }
        library::restore(&self.env.storage.data_dir, self.keys.as_ref(), code)
            .map_err(AppError::StorageCorrupt)
    }

    /// Write the journal and agent conversations as Markdown and JSON into a
    /// new folder inside `parent`. **Not encrypted**: the caller warns first.
    /// Files are owner-only (0600 in a 0700 folder).
    pub fn export_library(&self, parent: &Path) -> Result<ExportSummary, AppError> {
        let library = self.library()?;
        let export = ExportLibrary {
            journal: library,
            conversations: library,
        }
        .execute()?;
        let now = pai_application::ports::Clock::now(&self.clock);
        let folder = parent.join(format!(
            "Keeper of Light AI export {} {}",
            now.local_date(),
            now.local_time_hhmm().replace(':', "h")
        ));
        let written = export::write(&folder, &export, day_markdown, conversation_markdown)
            .map_err(|e| AppError::StorageUnavailable(format!("could not write the export: {e}")));
        self.audit(
            library,
            "library.export",
            &format!("entries={}", export.entry_count()),
            written.is_ok(),
        );
        written?;
        Ok(ExportSummary {
            folder,
            entries: export.entry_count(),
            conversations: export.conversations.len(),
        })
    }

    fn audit(&self, library: &Library, operation: &'static str, target: &str, ok: bool) {
        use pai_application::ports::{AuditEvent, AuditEventSink, AuditOutcome, Clock};
        let _ = library.record(AuditEvent {
            operation,
            target: target.to_owned(),
            at: self.clock.now(),
            outcome: if ok {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
    }

    pub fn get_app_info(&self) -> Result<AppInfo, AppError> {
        GetAppInfo::new(&self.env).execute()
    }

    pub fn capture_journal_entry(&self, text: &str) -> Result<JournalEntryView, AppError> {
        let view = CaptureJournalEntry::new(self.journal_deps()?).execute(text)?;
        self.nudge_indexer();
        self.index_dates();
        Ok(view)
    }

    /// A note written elsewhere, on the day it was written (a plugin import).
    pub fn capture_dated_note(&self, note: &DatedNote) -> Result<DatedNoteOutcome, AppError> {
        let outcome = CaptureDatedNote::new(self.journal_deps()?).execute(note)?;
        if matches!(outcome, DatedNoteOutcome::Saved(_)) {
            self.nudge_indexer();
            self.index_dates();
        }
        Ok(outcome)
    }

    /// The user changes who may use an entry.
    pub fn change_entry_scope(
        &self,
        id: JournalEntryId,
        scope: PrivacyScope,
    ) -> Result<JournalEntryView, AppError> {
        ChangeEntryScope::new(self.journal_deps()?).execute(id, scope)
    }

    /// The user corrects an entry: replaced by a new capture with the new
    /// text (same time, question and scope); the old one is erased with
    /// everything derived from it. Re-indexed like any capture.
    pub fn edit_journal_entry(&self, id: JournalEntryId, text: &str) -> Result<JournalEntryView, AppError> {
        let view = EditJournalEntry::new(self.journal_deps()?).execute(id, text)?;
        self.nudge_indexer();
        Ok(view)
    }

    /// Permanently erase an entry and everything derived from it.
    pub fn forget_journal_entry(&self, id: JournalEntryId) -> Result<(), AppError> {
        ForgetJournalEntry::new(self.journal_deps()?).execute(id)
    }

    // ---------- The Map (ADR 0021) ----------

    /// The questionnaire and the owner's examples: call its methods directly.
    pub fn map(&self) -> Result<pai_application::questionnaire::MapDeps<'_>, AppError> {
        Ok(pai_application::questionnaire::MapDeps {
            journal: self.journal_deps()?,
            store: self.library()?,
        })
    }

    // ---------- guided journal (ADR 0008) ----------

    /// Always "tu" with neutral agreement (no setting; owner decision 2026-11-22).
    fn persona_now(&self) -> pai_domain::agent::Persona {
        pai_domain::agent::Persona::default()
    }

    /// The opening question of a sitting (or another one, skipping `shown`).
    /// Never uses the model.
    pub fn guided_question(
        &self,
        session: Option<JournalSessionId>,
        shown: &[String],
    ) -> Result<String, AppError> {
        GuidedQuestion {
            deps: self.journal_deps()?,
        }
        .execute(session, shown)
    }

    /// Save a guided answer (and the question it answers). Saved before any
    /// model call.
    pub fn capture_guided_answer(
        &self,
        session: Option<JournalSessionId>,
        question: Option<&ShownQuestion>,
        answer: &str,
    ) -> Result<JournalEntryView, AppError> {
        let view = CaptureGuidedAnswer {
            deps: self.journal_deps()?,
        }
        .execute(session, question, answer)?;
        self.nudge_indexer();
        self.index_dates();
        Ok(view)
    }

    /// The guided journal opened: load the chat model and cache the
    /// follow-up instructions, and keep memory extraction off the model while
    /// the sitting lasts. `Ok(false)` when no chat model is available.
    pub fn guided_warm_up(&self, voice: QuestionVoice) -> Result<bool, AppError> {
        self.chat.hold_foreground(GUIDED_FOREGROUND);
        let Ok((chat, _generating)) = self.chat.acquire() else {
            return Ok(false);
        };
        let warmed = pai_application::guided::warm_up(chat.as_ref(), self.persona_now(), voice);
        self.chat.touch();
        warmed.map(|()| true)
    }

    /// The user left the guided journal: memory extraction may use the model
    /// again right away.
    pub fn guided_end(&self) {
        self.chat.release_foreground();
    }

    /// "Async thinking": the follow-up for an answer still being written.
    /// Nothing is stored. `None` when `cancelled` turned true.
    pub fn guided_preview(
        &self,
        session: Option<JournalSessionId>,
        question: Option<&str>,
        draft: &str,
        voice: QuestionVoice,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<FollowUp>, AppError> {
        self.chat.hold_foreground(GUIDED_FOREGROUND);
        let deps = self.journal_deps()?;
        let acquired = self.chat.acquire().ok();
        let preview = AskFollowUp {
            deps,
            chat: acquired.as_ref().map(|(chat, _)| chat.as_ref()),
            persona: self.persona_now(),
            voice,
        }
        .preview(session, question, draft, cancelled);
        drop(acquired);
        self.chat.touch();
        preview
    }

    /// The next question of a sitting, from the chat model (loaded on first
    /// use), or a built-in one if it is unavailable.
    pub fn guided_follow_up(
        &self,
        session: JournalSessionId,
        voice: QuestionVoice,
    ) -> Result<FollowUp, AppError> {
        self.chat.hold_foreground(GUIDED_FOREGROUND);
        let deps = self.journal_deps()?;
        let acquired = self.chat.acquire().ok();
        let follow_up = AskFollowUp {
            deps,
            chat: acquired.as_ref().map(|(chat, _)| chat.as_ref()),
            persona: self.persona_now(),
            voice,
        }
        .execute(session);
        drop(acquired);
        self.chat.touch();
        follow_up
    }

    /// Erase the question stored with an answer; the answer stays.
    pub fn remove_guided_question(&self, entry: JournalEntryId) -> Result<JournalEntryView, AppError> {
        RemoveGuidedQuestion {
            deps: self.journal_deps()?,
        }
        .execute(entry)
    }

    /// Keyword + meaning search. `scopes: None` means all scopes (the user
    /// browsing their own library).
    pub fn search(
        &self,
        query: &str,
        scopes: Option<ScopeFilter>,
        limit: u32,
    ) -> Result<SearchResults, AppError> {
        let library = self.library()?;
        let model = self.semantic.model();
        SearchPersonalLibrary::new(library, library, library, model.as_deref()).execute(
            query,
            &scopes.unwrap_or_else(ScopeFilter::all),
            limit,
        )
    }

    pub fn search_status(&self) -> SearchStatus {
        SearchStatus {
            semantic: self.semantic.status(),
            index: self.library().ok().and_then(|l| l.stats().ok()),
        }
    }

    /// Stop background work, free the models and flush the library. Call it
    /// before the process exits: llama.cpp's Metal backend asserts if its
    /// buffers are still alive at exit. Safe to call more than once.
    pub fn shutdown(&self) {
        let consolidator = self.consolidator.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(consolidator) = consolidator {
            consolidator.stop();
        }
        let indexer = self.indexer.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(indexer) = indexer {
            indexer.stop();
        }
        let backfill = self
            .date_backfill
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        if let Some(backfill) = backfill {
            backfill.stop();
        }
        self.semantic.unload("the app is shutting down");
        self.chat.shutdown();
        self.speech.shutdown();
        if let Ok(library) = &self.library {
            let _ = library.checkpoint();
        }
    }

    // ---------- agent ----------

    /// Ask the agent about the journal. Streams events to `on_event` and
    /// returns the stored answer. Loads the chat model on first use.
    ///
    /// With `voice`, the answer imitates one writing profile's style in one
    /// context, from a few of its samples (no voice without samples).
    pub fn ask_agent(
        &self,
        conversation: Option<ConversationId>,
        question: &str,
        voice: Option<(WritingProfileId, StyleLabel)>,
        on_event: &mut dyn FnMut(AgentEvent<'_>) -> StreamControl,
    ) -> Result<AgentAnswer, AppError> {
        let library = self.library()?;
        let (chat, _generating) = self.chat.acquire().map_err(AppError::ModelUnavailable)?;
        let embedder = self.semantic.model();
        let persona = self.persona_now();
        let answer = QueryPersonalAgent {
            deps: AgentDeps {
                journal: library,
                keywords: library,
                vectors: library,
                embedder: embedder.as_deref(),
                chat: chat.as_ref(),
                conversations: library,
                memories: Some(library),
                dates: Some(library),
                notes: Some(library),
                clock: &self.clock,
                ids: &self.ids,
                audit: library,
            },
            persona,
            options: GenerationOptions::default(),
            voice: voice.map(|(profile, label)| pai_application::agent::Voice {
                samples: library,
                profile,
                label,
            }),
        }
        .execute(conversation, question, on_event);
        self.chat.touch();
        answer
    }

    /// A reference note an answer was given (ADR 0022).
    pub fn get_note(
        &self,
        id: pai_application::domain::ids::NoteId,
    ) -> Result<pai_application::domain::note::ReferenceNote, AppError> {
        pai_application::ports::NoteRepository::get_note(self.library()?, id)?.ok_or(AppError::NotFound)
    }

    // ---------- memories ----------

    pub fn consolidation_status(&self) -> Result<ConsolidationStatus, AppError> {
        let library = self.library()?;
        let stats = match &self.extractor_id {
            Some(id) => Some(consolidation_status(library, id)?),
            None => None,
        };
        Ok(ConsolidationStatus {
            available: self.extractor_id.is_some(),
            running: self
                .consolidation
                .running
                .load(std::sync::atomic::Ordering::SeqCst),
            paused_for_guided: self.chat.foreground_held(),
            pending_entries: stats.as_ref().map_or(0, |s| s.pending_sources),
            failed_entries: stats.as_ref().map_or(0, |s| s.failed_sources),
            candidates_waiting: stats.as_ref().map_or(0, |s| s.candidates_waiting),
            last_run_at: stats.and_then(|s| s.last_run_at),
            last_run: self
                .consolidation
                .last
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone(),
        })
    }

    /// Start reading pending entries for memories now (background).
    pub fn consolidate_now(&self) -> Result<(), AppError> {
        self.library()?;
        // An explicit request beats the guided journal's hold.
        self.chat.release_foreground();
        match self
            .consolidator
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            Some(c) => {
                c.run_now();
                Ok(())
            }
            None => Err(AppError::ModelUnavailable("no chat model is configured".into())),
        }
    }

    /// Proposed memories waiting for review, oldest first.
    pub fn list_memory_candidates(&self, limit: u32) -> Result<Vec<Candidate>, AppError> {
        Ok(pai_application::ports::MemoryRepository::list_candidates(
            self.library()?,
            ReviewStatus::Pending,
            limit,
        )?)
    }

    /// Approve a proposal (optionally reworded) as a new memory, the same as
    /// an existing one, or an update of one, with how often the owner says it
    /// is true (ADR 0019 phase 2).
    pub fn approve_memory_candidate(
        &self,
        id: CandidateId,
        edited: Option<&str>,
        relation: Relation,
        scope: Option<pai_domain::inference::Scope>,
    ) -> Result<ClaimId, AppError> {
        let embedder = self.semantic.model();
        ApproveCandidate {
            deps: self.memory_deps(embedder.as_deref())?,
        }
        .execute(id, edited, relation, scope)
    }

    pub fn reject_memory_candidate(&self, id: CandidateId) -> Result<(), AppError> {
        RejectCandidate {
            deps: self.memory_deps(None)?,
        }
        .execute(id)
    }

    /// Approved memories, newest first.
    pub fn list_memories(&self, include_superseded: bool, limit: u32) -> Result<Vec<Claim>, AppError> {
        Ok(pai_application::ports::MemoryRepository::list_claims(
            self.library()?,
            include_superseded,
            limit,
        )?)
    }

    /// The Patterns view: what the owner did next to how it felt, and what
    /// they said matters. Read-only; nothing reaches answers.
    pub fn memory_patterns(&self) -> Result<pai_domain::patterns::Patterns, AppError> {
        let embedder = self.semantic.model();
        pai_application::memory::memory_patterns(self.library()?, embedder.as_deref())
    }

    /// After an answer: what its question took for granted about the owner,
    /// checked against the entries the answer was given, and kept for the
    /// Patterns page (`evals/premise-check-v1`). Gives way to any other use
    /// of the model, and then keeps nothing. Never reaches answers.
    pub fn check_premise(
        &self,
        conversation: ConversationId,
        answer: pai_domain::ids::AgentMessageId,
    ) -> Result<(), AppError> {
        let library = self.library()?;
        let (chat, _generating) = self.chat.acquire().map_err(AppError::ModelUnavailable)?;
        let generating = Arc::clone(&self.chat.generating);
        // This check holds one count; any other means a question or a guided
        // journal is waiting for the model.
        let give_way = move || generating.load(std::sync::atomic::Ordering::SeqCst) > 1;
        let result = pai_application::premise::CheckPremise {
            chat: chat.as_ref(),
            conversations: library,
            journal: library,
            checks: library,
            clock: &self.clock,
            give_way: &give_way,
        }
        .execute(conversation, answer);
        self.chat.touch();
        result.map(|_| ())
    }

    /// What questions took for granted about the owner, newest first.
    pub fn assumptions(&self) -> Result<Vec<pai_application::premise::AssumptionView>, AppError> {
        let library = self.library()?;
        pai_application::premise::list_assumptions(library, library, MAX_ASSUMPTIONS)
    }

    pub fn get_memory(&self, id: ClaimId) -> Result<Claim, AppError> {
        pai_application::ports::MemoryRepository::get_claim(self.library()?, id)?.ok_or(AppError::NotFound)
    }

    /// Permanently erase a memory (its proposals stay rejected).
    pub fn forget_memory(&self, id: ClaimId) -> Result<(), AppError> {
        ForgetMemory {
            deps: self.memory_deps(None)?,
        }
        .execute(id)
    }

    /// Keep a memory marked for review, as is or rewritten.
    pub fn confirm_memory(&self, id: ClaimId, edited: Option<&str>) -> Result<Claim, AppError> {
        ConfirmMemory {
            deps: self.memory_deps(None)?,
        }
        .execute(id, edited)
    }

    fn memory_deps<'a>(
        &'a self,
        embedder: Option<&'a dyn EmbeddingModel>,
    ) -> Result<MemoryDeps<'a>, AppError> {
        let library = self.library()?;
        Ok(MemoryDeps {
            memories: library,
            embedder,
            clock: &self.clock,
            ids: &self.ids,
            audit: library,
        })
    }

    pub fn chat_status(&self) -> ChatStatus {
        self.chat.status()
    }

    pub fn list_conversations(&self, limit: u32) -> Result<Vec<ConversationSummary>, AppError> {
        ListConversations {
            conversations: self.library()?,
        }
        .execute(limit)
    }

    pub fn get_conversation(&self, id: ConversationId) -> Result<Vec<AgentMessage>, AppError> {
        GetConversation {
            conversations: self.library()?,
        }
        .execute(id)
    }

    pub fn delete_conversation(&self, id: ConversationId) -> Result<(), AppError> {
        DeleteConversation {
            conversations: self.library()?,
        }
        .execute(id)
    }

    // ---------- models ----------

    pub fn list_models(&self) -> Vec<ModelInfo> {
        let chat = self.active_chat();
        let speech = self.active_speech();
        let embedder_gb = catalog_model(EMBEDDING_MODEL_ID).map_or(0.0, |m| m.memory_gb);
        CATALOG
            .iter()
            .map(|model| ModelInfo {
                model,
                state: install_state(&self.models_dir, model),
                active: match model.role {
                    ModelRole::Chat => model.id == chat.id,
                    ModelRole::Embedding => model.id == EMBEDDING_MODEL_ID,
                    ModelRole::Speech => model.id == speech.id,
                },
                partial_bytes: install::partial_bytes(&self.models_dir, model),
                memory_warning: model.role == ModelRole::Chat
                    && self
                        .machine_memory
                        .is_some_and(|total| exceeds_memory_share(model.memory_gb + embedder_gb, total)),
            })
            .collect()
    }

    /// Total memory of this Mac, for the Models card (`None` if unknown).
    pub fn machine_memory_bytes(&self) -> Option<u64> {
        self.machine_memory
    }

    /// Delete a paused or interrupted download (Settings → Models, "Discard").
    pub fn discard_model_download(&self, id: &str) -> Result<(), AppError> {
        let model = catalog_model(id).ok_or(AppError::NotFound)?;
        if !self.models_folder_reachable() {
            return Err(AppError::ModelUnavailable(format!(
                "the models folder {} is not reachable (is its drive connected?)",
                self.models_dir.display()
            )));
        }
        let _one_at_a_time = self
            .installing
            .try_lock()
            .map_err(|_| AppError::ModelUnavailable("a download is in progress".into()))?;
        install::discard_partial(&self.models_dir, model)
            .map_err(|e| AppError::ModelUnavailable(e.to_string()))
    }

    fn active_chat(&self) -> &'static CatalogModel {
        active_chat_model(&self.settings.lock().unwrap_or_else(|p| p.into_inner()))
    }

    fn active_speech(&self) -> &'static CatalogModel {
        active_speech_model(&self.settings.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// Answer with another catalog chat model (it must be downloaded). The
    /// current one is unloaded now; the new one loads on the next request.
    /// Memory suggestions keep their progress: only new entries are read by
    /// the new model (D12). Audited with the model id only.
    pub fn set_active_chat_model(&self, id: &str) -> Result<(), AppError> {
        self.choose_model(id, ModelRole::Chat)?;
        self.chat.unload();
        Ok(())
    }

    /// Dictate with another catalog speech model (it must be downloaded), from
    /// the next recording on. Audited with the model id only.
    pub fn set_active_speech_model(&self, id: &str) -> Result<(), AppError> {
        self.choose_model(id, ModelRole::Speech)?;
        self.speech.unload();
        Ok(())
    }

    /// Record the choice of a downloaded catalog model for its role.
    fn choose_model(&self, id: &str, role: ModelRole) -> Result<(), AppError> {
        let model = catalog_model(id)
            .filter(|m| m.role == role)
            .ok_or(AppError::NotFound)?;
        if install_state(&self.models_dir, model) == InstallState::Missing {
            return Err(AppError::ModelUnavailable(format!(
                "{} is not downloaded yet",
                model.name
            )));
        }
        {
            let mut settings = self.settings.lock().unwrap_or_else(|p| p.into_inner());
            let mut updated = settings.clone();
            let chosen = Some(model.id.to_owned());
            match role {
                ModelRole::Chat => updated.models.active_chat = chosen,
                ModelRole::Speech => updated.models.active_speech = chosen,
                ModelRole::Embedding => return Err(AppError::NotFound),
            }
            updated
                .save(&self.config_dir, settings::file_name(self.dev_mode))
                .map_err(|e| AppError::StorageUnavailable(e.to_string()))?;
            *settings = updated;
        }
        if let Ok(library) = self.library() {
            self.audit(library, "model.select", model.id, true);
        }
        Ok(())
    }

    /// Delete a downloaded model that is not in use, to free disk space.
    /// Audited with the model id only.
    pub fn delete_model(&self, id: &str) -> Result<(), AppError> {
        let model = catalog_model(id).ok_or(AppError::NotFound)?;
        let in_use = match model.role {
            ModelRole::Chat => model.id == self.active_chat().id,
            ModelRole::Embedding => model.id == EMBEDDING_MODEL_ID,
            ModelRole::Speech => model.id == self.active_speech().id,
        };
        if in_use {
            return Err(AppError::ModelUnavailable(format!(
                "{} is in use; choose another model first",
                model.name
            )));
        }
        let _one_at_a_time = self
            .installing
            .try_lock()
            .map_err(|_| AppError::ModelUnavailable("a download is in progress".into()))?;
        let result = install::remove(&self.models_dir, model);
        if let Ok(library) = self.library() {
            self.audit(library, "model.delete", model.id, result.is_ok());
        }
        result.map_err(|e| AppError::ModelUnavailable(e.to_string()))
    }

    /// Download a catalog model (explicit user action), verify it against its
    /// pinned hash and start using it. `progress(done, total)` returns `false`
    /// to cancel. Audited with the model id and outcome only.
    pub fn install_model(
        &self,
        id: &str,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<(), AppError> {
        let model = catalog_model(id).ok_or(AppError::NotFound)?;
        let _one_at_a_time = self
            .installing
            .try_lock()
            .map_err(|_| AppError::ModelUnavailable("another download is in progress".into()))?;
        let result = install::download(&self.models_dir, model, progress);
        if let Ok(library) = self.library() {
            let _ = pai_application::ports::AuditEventSink::record(
                library,
                pai_application::ports::AuditEvent {
                    operation: "model.download",
                    target: model.id.to_owned(),
                    at: pai_application::ports::Clock::now(&self.clock),
                    outcome: if result.is_ok() {
                        pai_application::ports::AuditOutcome::Succeeded
                    } else {
                        pai_application::ports::AuditOutcome::Failed
                    },
                },
            );
        }
        result.map_err(|e| AppError::ModelUnavailable(e.to_string()))?;
        if model.id == EMBEDDING_MODEL_ID {
            self.restart_semantic();
        }
        if model.role == ModelRole::Speech {
            self.adopt_speech_model(model)?;
        }
        Ok(())
    }

    /// After a speech model arrives: use it if the chosen one is not on this
    /// Mac (someone who downloads only the French one means to dictate with it).
    fn adopt_speech_model(&self, model: &CatalogModel) -> Result<(), AppError> {
        self.speech.reset_error();
        let active = self.active_speech();
        if model.id != active.id && install_state(&self.models_dir, active) == InstallState::Missing {
            self.set_active_speech_model(model.id)?;
        }
        Ok(())
    }

    // ---------- dictation (ADR 0013) ----------

    /// Whether the mic button can work, and why not.
    pub fn dictation_status(&self) -> DictationStatus {
        let status = self.speech.status();
        let missing = matches!(self.speech_choice, SpeechChoice::Default)
            && install_state(&self.models_dir, self.active_speech()) == InstallState::Missing;
        match status {
            DictationStatus::NotLoaded | DictationStatus::Unavailable(_)
                if missing && self.speech.is_enabled() =>
            {
                DictationStatus::NotInstalled
            }
            other => other,
        }
    }

    /// Load the speech model now (called when recording starts, so it loads
    /// while the person speaks). Blocks until loaded.
    pub fn dictation_warm_up(&self) -> Result<(), AppError> {
        self.speech
            .acquire()
            .map(|_| ())
            .map_err(AppError::ModelUnavailable)
    }

    /// Transcribe one clip (16 kHz mono, `[-1, 1]`). Nothing is stored: the
    /// text goes back to the editor, and the samples are dropped here.
    pub fn transcribe_dictation(&self, samples: &[f32]) -> Result<Dictation, AppError> {
        use pai_application::dictation::TranscribeDictation;
        pai_domain::speech::validate_dictation_audio(samples)?;
        let model = self.speech.acquire().map_err(AppError::ModelUnavailable)?;
        let touching = Touching {
            host: &self.speech,
            model,
        };
        TranscribeDictation::new(&touching).execute(samples)
    }

    /// Restart background indexing with a freshly loaded embedding model.
    fn restart_semantic(&self) {
        let Ok(library) = &self.library else { return };
        let Some(load) = model_loader(&self.embedder_choice, &self.models_dir) else {
            return;
        };
        let mut slot = self.indexer.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(old) = slot.take() {
            old.stop();
        }
        self.semantic.reset();
        *slot = Indexer::start(
            Arc::clone(library),
            Arc::clone(&self.semantic),
            load,
            Arc::clone(&self.chat.generating),
        );
    }

    /// Resolve the dates in what was just saved (and a little backlog). The
    /// rules are cheap; a failure only delays it to the next launch.
    fn index_dates(&self) {
        use pai_application::dates::IndexDateMentions;
        if let Ok(library) = self.library() {
            let _ = IndexDateMentions {
                repo: library,
                clock: &self.clock,
                audit: library,
            }
            .execute(dates::BATCH);
        }
    }

    fn nudge_indexer(&self) {
        if let Some(indexer) = self.indexer.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            indexer.nudge();
        }
    }

    /// `None` means today in the user's current timezone.
    pub fn list_journal_day(&self, date: Option<LocalDate>) -> Result<JournalDay, AppError> {
        ListJournalDay::new(self.library()?, &self.clock).execute(date)
    }

    pub fn list_journal_days(&self, limit: u32) -> Result<Vec<DaySummary>, AppError> {
        ListJournalDays::new(self.library()?).execute(limit)
    }

    pub fn get_journal_entry(&self, id: JournalEntryId) -> Result<JournalEntryView, AppError> {
        GetJournalEntry::new(self.library()?).execute(id)
    }

    /// Everything dated in `from..=to`, for the read-only calendar.
    pub fn list_calendar_range(
        &self,
        from: LocalDate,
        to: LocalDate,
    ) -> Result<pai_application::calendar::CalendarRange, AppError> {
        pai_application::calendar::ListCalendarRange::new(self.library()?, &self.clock).execute(from, to)
    }

    // ---------- Style Studio (ADR 0006) ----------

    /// The text of a dropped or picked `.txt`, `.md` or `.pdf` file, for the
    /// owner to preview before import (ADR 0009). Saves nothing and works
    /// without an open library.
    pub fn read_sample_file(&self, name: &str, bytes: &[u8]) -> Result<String, AppError> {
        ReadSampleFile::new(&LopdfTextReader).execute(name, bytes)
    }

    /// Import pasted text or files into a writing profile, with the
    /// authorship and label the owner chose.
    pub fn import_writing_samples(
        &self,
        profile: WritingProfileId,
        uploads: &[SampleUpload],
        authorship: Authorship,
        label: Option<StyleLabel>,
    ) -> Result<ImportReport, AppError> {
        ImportWritingSamples::new(self.style_deps()?).execute(profile, uploads, authorship, label)
    }

    /// The owner's writing profiles ("Me" always first).
    pub fn writing_profiles(&self) -> Result<Vec<WritingProfileView>, AppError> {
        ListWritingProfiles::new(self.library()?).execute()
    }

    /// Create a writing profile ("Work").
    pub fn create_writing_profile(&self, name: &str) -> Result<WritingProfileView, AppError> {
        CreateWritingProfile::new(self.style_deps()?).execute(name)
    }

    /// The bundled demo people (ADR 0012), each with its profile if added.
    pub fn demo_people(&self) -> Result<Vec<DemoPersonView>, AppError> {
        let profiles = ListWritingProfiles::new(self.library()?).execute()?;
        Ok(demo::people()
            .iter()
            .map(|b| {
                let mut labels: Vec<StyleLabel> = Vec::new();
                for s in &b.person.samples {
                    if !labels.contains(&s.label) {
                        labels.push(s.label);
                    }
                }
                DemoPersonView {
                    key: b.person.key.clone(),
                    name: b.person.name.clone(),
                    about: b.person.about.clone(),
                    credit: b.person.credit.clone(),
                    licence: b.person.licence.clone(),
                    sources: b
                        .sources
                        .iter()
                        .map(|s| (s.title.clone(), s.url.clone()))
                        .collect(),
                    labels,
                    sample_count: u32::try_from(b.person.samples.len()).unwrap_or(u32::MAX),
                    profile: profiles
                        .iter()
                        .find(|p| p.demo_key.as_deref() == Some(b.person.key.as_str()))
                        .map(|p| p.id),
                }
            })
            .collect())
    }

    /// Add every bundled demo person as a read-only profile (ADR 0012).
    pub fn add_demo_profiles(&self) -> Result<DemoReport, AppError> {
        let people: Vec<_> = demo::people().iter().map(|b| b.person.clone()).collect();
        AddDemoProfiles::new(self.style_deps()?).execute(&people)
    }

    /// Erase every demo profile and its samples. Returns how many profiles.
    pub fn remove_demo_profiles(&self) -> Result<u32, AppError> {
        RemoveDemoProfiles::new(self.style_deps()?).execute()
    }

    pub fn list_writing_samples(
        &self,
        filter: &SampleFilter,
        limit: u32,
    ) -> Result<Vec<WritingSampleView>, AppError> {
        ListWritingSamples::new(self.library()?).execute(filter, limit)
    }

    pub fn writing_sample_counts(&self, profile: Option<WritingProfileId>) -> Result<SampleCounts, AppError> {
        ListWritingSamples::new(self.library()?).counts(profile)
    }

    pub fn get_writing_sample(&self, id: WritingSampleId) -> Result<WritingSampleDetail, AppError> {
        GetWritingSample::new(self.library()?).execute(id)
    }

    pub fn set_sample_authorship(
        &self,
        id: WritingSampleId,
        authorship: Authorship,
    ) -> Result<WritingSampleView, AppError> {
        SetSampleAuthorship::new(self.style_deps()?).execute(id, authorship)
    }

    pub fn set_sample_label(
        &self,
        id: WritingSampleId,
        label: Option<StyleLabel>,
    ) -> Result<WritingSampleView, AppError> {
        SetSampleLabel::new(self.style_deps()?).execute(id, label)
    }

    /// Permanently erase a sample.
    pub fn delete_writing_sample(&self, id: WritingSampleId) -> Result<(), AppError> {
        DeleteWritingSample::new(self.style_deps()?).execute(id)
    }

    /// One writing profile's style per context with owner-authored samples
    /// (ADR 0006 §6).
    pub fn style_profiles(&self, profile: WritingProfileId) -> Result<Vec<StyleProfileView>, AppError> {
        GetStyleProfiles::new(self.library()?, profile).execute()
    }

    /// Hide, correct or (with `None`) reset an observation.
    pub fn set_observation_override(
        &self,
        label: StyleLabel,
        key: &ObservationKey,
        value: Option<ObservationOverride>,
    ) -> Result<StyleProfileView, AppError> {
        let library = self.library()?;
        SetObservationOverride {
            repo: library,
            clock: &self.clock,
            audit: library,
        }
        .execute(label, key, value)
    }

    /// The owner's samples of a context that best fit a topic (ADR 0006 §7).
    /// The owner is looking at their own library, so every scope is allowed;
    /// drafting will pass the scopes its destination allows.
    pub fn find_style_examples(
        &self,
        profile: WritingProfileId,
        topic: &str,
        label: StyleLabel,
        k: u32,
    ) -> Result<StyleExamples, AppError> {
        let model = self.semantic.model();
        FindStyleExamples {
            repo: self.library()?,
            embedder: model.as_deref(),
            profile,
        }
        .execute(topic, label, k, &ScopeFilter::all())
    }

    // ---------- style drafting and the blind test (ADR 0007) ----------

    /// Hold a sample out as a test sample, with its brief.
    pub fn set_style_test_case(
        &self,
        sample: WritingSampleId,
        brief: DraftBrief,
        source: BriefSource,
    ) -> Result<TestCase, AppError> {
        SetTestCase {
            deps: self.style_eval_deps()?,
        }
        .execute(sample, brief, source)
    }

    pub fn remove_style_test_case(&self, sample: WritingSampleId) -> Result<(), AppError> {
        RemoveTestCase {
            deps: self.style_eval_deps()?,
        }
        .execute(sample)
    }

    pub fn list_style_test_cases(&self, label: StyleLabel) -> Result<Vec<TestCaseView>, AppError> {
        let library = self.library()?;
        ListTestCases {
            samples: library,
            eval: library,
        }
        .execute(label)
    }

    /// The local model proposes a brief from the sample (not saved).
    pub fn propose_style_brief(
        &self,
        sample: WritingSampleId,
        language: Option<DraftLanguage>,
    ) -> Result<DraftBrief, AppError> {
        let library = self.library()?;
        let (chat, _generating) = self.chat.acquire().map_err(AppError::ModelUnavailable)?;
        let brief = ProposeBrief {
            samples: library,
            chat: chat.as_ref(),
        }
        .execute(sample, language);
        self.chat.touch();
        brief
    }

    /// Write the three drafts (arms A, B, C) for a test sample. Slow: three
    /// generations with the local model.
    pub fn create_style_trial(&self, sample: WritingSampleId) -> Result<TrialId, AppError> {
        let library = self.library()?;
        let (chat, _generating) = self.chat.acquire().map_err(AppError::ModelUnavailable)?;
        let embedder = self.semantic.model();
        let persona = self.persona_now();
        let id = CreateTrial {
            deps: self.style_eval_deps()?,
            drafting: DraftInStyle {
                samples: library,
                embedder: embedder.as_deref(),
                chat: chat.as_ref(),
                gender: persona.gender,
                // Replaced by the test sample's own profile.
                profile: WritingProfileId::DEFAULT,
            },
        }
        .execute(sample);
        self.chat.touch();
        id
    }

    pub fn get_blind_trial(&self, id: TrialId) -> Result<BlindTrialView, AppError> {
        let library = self.library()?;
        GetBlindTrial {
            samples: library,
            eval: library,
        }
        .execute(id)
    }

    pub fn judge_style_trial(&self, id: TrialId, input: &JudgmentInput) -> Result<(), AppError> {
        JudgeTrial {
            deps: self.style_eval_deps()?,
        }
        .execute(id, input)
    }

    pub fn style_test_results(&self) -> Result<Vec<ContextResults>, AppError> {
        StyleTestResults {
            eval: self.library()?,
        }
        .execute()
    }

    fn style_eval_deps(&self) -> Result<StyleEvalDeps<'_>, AppError> {
        let library = self.library()?;
        Ok(StyleEvalDeps {
            samples: library,
            eval: library,
            clock: &self.clock,
            ids: &self.ids,
            audit: library,
        })
    }

    fn style_deps(&self) -> Result<StyleDeps<'_>, AppError> {
        let library = self.library()?;
        Ok(StyleDeps {
            repo: library,
            clock: &self.clock,
            ids: &self.ids,
            audit: library,
        })
    }

    fn library(&self) -> Result<&Library, AppError> {
        if self.moving.load(Ordering::SeqCst) {
            return Err(AppError::StorageUnavailable(
                "the library is being moved; the app restarts when it is done".into(),
            ));
        }
        self.library
            .as_deref()
            .map_err(|message| AppError::StorageUnavailable(message.clone()))
    }

    fn journal_deps(&self) -> Result<JournalDeps<'_>, AppError> {
        let library = self.library()?;
        Ok(JournalDeps {
            repo: library,
            clock: &self.clock,
            ids: &self.ids,
            audit: library,
        })
    }
}

// ---------- storage location (ADR 0020) ----------

impl Container {
    /// What choosing these locations would do. Changes nothing.
    pub fn plan_storage(&self, data: &Location, models: &Location) -> Result<StoragePlan, AppError> {
        use storage_move::{LIBRARY_FILES, is_external, library_jobs, model_jobs, same_dir};
        let default_data = self.default_app_data_dir.join(self.library_folder);
        let default_models = self.default_app_data_dir.join("models");
        let data_target = storage_move::resolve_data(data, &default_data, self.library_folder)
            .map_err(AppError::StorageUnavailable)?;
        let models_target =
            storage_move::resolve_models(models, &default_models).map_err(AppError::StorageUnavailable)?;
        let current_data = &self.env.storage.data_dir;
        // The folder in use, picked again, stays as it is.
        let keep = |choice: &Location, target: PathBuf, current: &Path| match choice {
            Location::Folder(p) if storage_move::same_dir(p, current) => current.to_path_buf(),
            _ => target,
        };
        let data_target = keep(data, data_target, current_data);
        let models_target = keep(models, models_target, &self.models_dir);

        let data_action = if same_dir(&data_target, current_data) {
            MoveAction::Stay
        } else if data_target.join(LIBRARY_FILES[0]).is_file() {
            MoveAction::UseExisting
        } else if self.library.is_err() {
            return Err(AppError::StorageUnavailable(
                "there is no library to move: the current one isn't open. Reconnect its drive, or choose \
                 the folder that holds your library"
                    .into(),
            ));
        } else {
            MoveAction::Copy
        };
        let models_action = if same_dir(&models_target, &self.models_dir) {
            MoveAction::Stay
        } else {
            MoveAction::Copy
        };
        let bytes = |jobs: Vec<storage_move::CopyJob>| jobs.iter().map(|j| j.size).sum();
        Ok(StoragePlan {
            data: PlannedFolder {
                bytes: match data_action {
                    MoveAction::Copy => bytes(library_jobs(current_data, &data_target)),
                    _ => 0,
                },
                external: is_external(&data_target),
                current: current_data.clone(),
                target: data_target,
                action: data_action,
            },
            models: PlannedFolder {
                bytes: match models_action {
                    MoveAction::Copy => bytes(model_jobs(&self.models_dir, &models_target)),
                    _ => 0,
                },
                external: is_external(&models_target),
                current: self.models_dir.clone(),
                target: models_target,
                action: models_action,
            },
        })
    }

    /// Copy the library and the models to their new folders, verify the
    /// copies, and switch the settings. The app must restart afterwards: until
    /// then the library reports itself unavailable. With `keep_old` false the
    /// old copies are deleted at the next start, once the library has opened
    /// from its new folder; the move itself never deletes anything.
    pub fn move_storage(
        &self,
        data: &Location,
        models: &Location,
        keep_old: bool,
        progress: &mut dyn FnMut(MoveProgress),
    ) -> Result<StoragePlan, AppError> {
        let plan = self.plan_storage(data, models)?;
        if !plan.changes_anything() {
            return Ok(plan);
        }
        let _no_download = self.installing.try_lock().map_err(|_| {
            AppError::ModelUnavailable("a model download is in progress: pause it first".into())
        })?;
        if self.moving.swap(true, Ordering::SeqCst) {
            return Err(AppError::StorageUnavailable(
                "a move is already in progress".into(),
            ));
        }
        let result = self.copy_and_switch(&plan, data, models, keep_old, progress);
        if result.is_err() {
            self.moving.store(false, Ordering::SeqCst);
        }
        result.map(|()| plan)
    }

    fn copy_and_switch(
        &self,
        plan: &StoragePlan,
        data: &Location,
        models: &Location,
        keep_old: bool,
        progress: &mut dyn FnMut(MoveProgress),
    ) -> Result<(), AppError> {
        let unavailable = AppError::StorageUnavailable;
        // Everything in the main file, and no writes, while it is copied.
        let frozen = match (&self.library, plan.data.action) {
            (Ok(library), MoveAction::Copy) => {
                Some(library.freeze().map_err(|e| unavailable(e.to_string()))?)
            }
            _ => None,
        };
        // Models first, the library last: a move cut short (a crash, a
        // force quit) must not leave a complete `library.db` in the new
        // folder, which a later move would take for one to use as it is.
        let mut jobs = Vec::new();
        if plan.models.action == MoveAction::Copy {
            jobs.extend(storage_move::model_jobs(
                &plan.models.current,
                &plan.models.target,
            ));
        }
        if plan.data.action == MoveAction::Copy {
            jobs.extend(storage_move::library_jobs(&plan.data.current, &plan.data.target));
        }
        for folder in [&plan.data, &plan.models] {
            if folder.action == MoveAction::Copy {
                std::fs::create_dir_all(&folder.target)
                    .map_err(|e| unavailable(format!("could not create {}: {e}", folder.target.display())))?;
            }
        }
        storage_move::copy_all(&jobs, progress).map_err(unavailable)?;
        let undo = || {
            for job in &jobs {
                let _ = std::fs::remove_file(&job.to);
            }
        };
        if plan.data.action == MoveAction::Copy
            && let Err(e) = library::verify_copy(&plan.data.target, self.keys.as_ref())
        {
            undo();
            return Err(unavailable(format!(
                "the copied library did not open ({e}). Nothing was changed"
            )));
        }
        // A library already in the chosen folder must open with this key, or
        // the app would restart into a library it cannot read.
        if plan.data.action == MoveAction::UseExisting
            && let Err(e) = library::verify_copy(&plan.data.target, self.keys.as_ref())
        {
            undo();
            return Err(unavailable(format!(
                "the library in that folder does not open with this app's key ({e}). Nothing was changed"
            )));
        }

        let mut settings = self.settings.lock().unwrap_or_else(|p| p.into_inner());
        let mut next = settings.clone();
        let chosen = |choice: &Location, target: &Path| match choice {
            Location::Default => None,
            Location::Folder(_) => Some(target.to_path_buf()),
        };
        if plan.data.action != MoveAction::Stay {
            next.data_dir = chosen(data, &plan.data.target);
        }
        if plan.models.action != MoveAction::Stay {
            next.models_dir = chosen(models, &plan.models.target);
        }
        if !keep_old {
            next.pending_cleanup.extend(storage_move::moved_files(&jobs));
        }
        if let Err(e) = next.save(&self.config_dir, settings::file_name(self.dev_mode)) {
            undo();
            return Err(unavailable(format!(
                "could not save the new location: {e}. Nothing was changed"
            )));
        }
        *settings = next;
        // The copy is now the library. The old one stays readable until the
        // restart, but writes to it fail (see `FrozenLibrary::seal`).
        if let Some(frozen) = frozen {
            let _ = frozen.seal();
        }
        Ok(())
    }

    /// The folders the owner chose (`None`: the app data folder).
    pub fn chosen_storage(&self) -> (Option<PathBuf>, Option<PathBuf>) {
        let s = self.settings.lock().unwrap_or_else(|p| p.into_inner());
        (s.data_dir.clone(), s.models_dir.clone())
    }

    /// The models folder exists (a chosen one may be on an unplugged drive).
    pub fn models_folder_reachable(&self) -> bool {
        self.models_dir.is_dir()
    }
}

/// After a move: delete the old copies, now that the library opened from its
/// new folder. What cannot be deleted yet is kept for the next start.
fn finish_move(settings: &Mutex<Settings>, config_dir: &Path, file: &str, storage: &StorageLocations) {
    let mut s = settings.lock().unwrap_or_else(|p| p.into_inner());
    if s.pending_cleanup.is_empty() {
        return;
    }
    let kept = storage_move::clean_up(&s.pending_cleanup, &[&storage.data_dir, &storage.models_dir]);
    if kept != s.pending_cleanup {
        s.pending_cleanup = kept;
        let _ = s.save(config_dir, file);
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// How the chat host obtains the chat model. The default choice reads the
/// chosen catalog model from the settings at each load.
fn chat_loader(choice: &ChatChoice, models_dir: &Path, settings: Arc<Mutex<Settings>>) -> Option<ChatLoader> {
    match choice {
        ChatChoice::Disabled => None,
        ChatChoice::Provided(model) => {
            let model = Arc::clone(model);
            Some(Box::new(move || Ok(Arc::clone(&model))))
        }
        ChatChoice::Default => {
            let dir = models_dir.to_path_buf();
            Some(Box::new(move || {
                let entry = active_chat_model(&settings.lock().unwrap_or_else(|p| p.into_inner()));
                // Hashed once, then trusted via the manifest (no re-hash per start).
                ensure_verified(&dir, entry).map_err(|e| e.to_string())?;
                let mut spec = ChatSpec::for_catalog(&dir, entry.id)
                    .ok_or_else(|| format!("{} cannot be used for answers", entry.name))?;
                spec.sha256 = None;
                LlamaChat::start(spec)
                    .map(|m| Arc::new(m) as Arc<dyn InferenceModel>)
                    .map_err(|e| e.to_string())
            }))
        }
    }
}

/// How the speech host obtains the transcriber. The default choice reads the
/// chosen catalog model from the settings at each load.
fn speech_loader(
    choice: &SpeechChoice,
    models_dir: &Path,
    settings: Arc<Mutex<Settings>>,
) -> Option<SpeechLoader> {
    match choice {
        SpeechChoice::Disabled => None,
        SpeechChoice::Provided(model) => {
            let model = Arc::clone(model);
            Some(Box::new(move || Ok(Arc::clone(&model))))
        }
        SpeechChoice::Default => {
            let dir = models_dir.to_path_buf();
            Some(Box::new(move || {
                let entry = active_speech_model(&settings.lock().unwrap_or_else(|p| p.into_inner()));
                let main = ensure_verified(&dir, entry).map_err(|e| e.to_string())?;
                let folder = main.parent().unwrap_or(&dir);
                ParakeetTranscriber::load(folder)
                    .map(|m| Arc::new(m) as Arc<dyn SpeechTranscriber>)
                    .map_err(|e| e.to_string())
            }))
        }
    }
}

/// How the indexer thread obtains the embedding model.
fn model_loader(choice: &EmbedderChoice, models_dir: &Path) -> Option<ModelLoader> {
    match choice {
        EmbedderChoice::Disabled => None,
        EmbedderChoice::Provided(model) => {
            let model = Arc::clone(model);
            Some(Box::new(move || Ok(model)))
        }
        EmbedderChoice::Default => {
            let dir = models_dir.to_path_buf();
            Some(Box::new(move || {
                let entry = catalog_model(EMBEDDING_MODEL_ID).expect("embedding model is in the catalog");
                ensure_verified(&dir, entry).map_err(|e| format!("meaning-based search is off: {e}"))?;
                let mut spec = EmbedderSpec::bge_m3(&dir);
                spec.sha256 = None;
                LlamaEmbedder::start(spec)
                    .map(|m| Arc::new(m) as Arc<dyn EmbeddingModel>)
                    .map_err(|e| e.to_string())
            }))
        }
    }
}

/// Default folders live under the OS app-data folder, kept apart:
/// `<app-data>/library` (or `library-dev`) for user data and
/// `<app-data>/models` for weights.
///
/// Returns the locations plus whether the library folder is usable. A chosen
/// folder that is missing (e.g. an unplugged SSD) is reported, never recreated.
fn resolve_storage(
    default_root: &Path,
    library_default: &str,
    settings: &Settings,
) -> Result<(StorageLocations, Result<(), String>), BootstrapError> {
    let (data_dir, data_ok) = match settings.data_dir.as_deref() {
        Some(chosen) if chosen.is_dir() => (chosen.to_path_buf(), Ok(())),
        Some(chosen) => (
            chosen.to_path_buf(),
            Err(format!(
                "the library folder {} is not reachable (is its drive connected?)",
                chosen.display()
            )),
        ),
        None => (create_default(default_root.join(library_default))?, Ok(())),
    };
    let models_dir = match settings.models_dir.as_deref() {
        Some(chosen) => chosen.to_path_buf(),
        None => create_default(default_root.join("models"))?,
    };
    Ok((StorageLocations { data_dir, models_dir }, data_ok))
}

fn create_default(path: PathBuf) -> Result<PathBuf, BootstrapError> {
    std::fs::create_dir_all(&path).map_err(|source| BootstrapError::CreateDir {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

#[derive(Debug)]
struct HostEnvironment {
    facts: RuntimeFacts,
    storage: StorageLocations,
}

impl AppEnvironment for HostEnvironment {
    fn runtime_facts(&self) -> Result<RuntimeFacts, AppError> {
        Ok(self.facts.clone())
    }
    fn storage_locations(&self) -> Result<StorageLocations, AppError> {
        Ok(self.storage.clone())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use pai_domain::time::Timestamp;

    use super::*;

    /// Tests always use dev mode: a file key in the temp dir, never the Keychain.
    pub(crate) fn host(root: &Path) -> HostContext {
        HostContext {
            app_name: "Keeper of Light AI".into(),
            app_version: "0.1.0".into(),
            app_id: "com.personalai.test".into(),
            host_name: "test".into(),
            host_version: "0".into(),
            default_app_data_dir: root.join("app-data"),
            config_dir: root.join("config"),
            dev_mode: true,
            embedder: EmbedderChoice::Disabled,
            chat: ChatChoice::Disabled,
            speech: SpeechChoice::Disabled,
        }
    }

    fn host_full(root: &Path, embedder: EmbedderChoice, chat: ChatChoice) -> HostContext {
        HostContext {
            embedder,
            chat,
            ..host(root)
        }
    }

    /// Qwen3.5-4B in the project's `models/` folder, if it was downloaded.
    fn real_chat() -> Option<Arc<dyn InferenceModel>> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
        let spec = ChatSpec::qwen3_5_4b(&dir);
        if !spec.path.is_file() {
            eprintln!("skipping: {} not found", spec.path.display());
            return None;
        }
        Some(Arc::new(LlamaChat::start(spec).expect("Qwen3.5-4B loads")))
    }

    fn host_with(root: &Path, embedder: EmbedderChoice) -> HostContext {
        HostContext {
            embedder,
            ..host(root)
        }
    }

    const DEV_SETTINGS: &str = "settings-dev.json";

    /// Wait until the background indexer has embedded everything.
    fn wait_indexed(c: &Container) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        loop {
            let status = c.search_status();
            let ready = matches!(status.semantic, SemanticStatus::Ready { .. });
            if ready && status.index.as_ref().is_some_and(|i| i.pending == 0) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "indexing did not finish: {status:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// bge-m3 in the project's `models/` folder, if it was downloaded (spike S1).
    fn real_embedder() -> Option<Arc<dyn EmbeddingModel>> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
        let spec = EmbedderSpec::bge_m3(&dir);
        if !spec.path.is_file() {
            eprintln!("skipping: {} not found", spec.path.display());
            return None;
        }
        Some(Arc::new(LlamaEmbedder::start(spec).expect("bge-m3 loads")))
    }

    #[test]
    fn dictation_returns_text_and_stores_nothing() {
        use pai_application::testing::FakeTranscriber;
        let tmp = tempfile::tempdir().unwrap();
        let fake = Arc::new(FakeTranscriber::saying(" I went  to the market. "));
        let c = Container::init(HostContext {
            speech: SpeechChoice::Provided(fake.clone()),
            ..host(tmp.path())
        })
        .unwrap();
        assert_eq!(c.dictation_status(), DictationStatus::NotLoaded);
        let clip = vec![0.05f32; 16_000 * 2];
        let out = c.transcribe_dictation(&clip).unwrap();
        assert_eq!(out.text, "I went to the market.");
        assert_eq!(out.duration_ms, 2000);
        assert_eq!(c.dictation_status(), DictationStatus::Ready);
        // Dictation is not a capture: the journal is still empty.
        assert!(c.list_journal_day(None).unwrap().entries.is_empty());
        // Invalid audio is refused before the model sees it.
        assert!(matches!(
            c.transcribe_dictation(&[0.0; 8]),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(fake.calls().len(), 1);
    }

    #[test]
    fn dictation_without_the_model_says_not_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(HostContext {
            speech: SpeechChoice::Default,
            ..host(tmp.path())
        })
        .unwrap();
        assert_eq!(c.dictation_status(), DictationStatus::NotInstalled);
        let err = c.transcribe_dictation(&vec![0.0f32; 16_000]).unwrap_err();
        assert!(matches!(err, AppError::ModelUnavailable(m) if m.contains("not installed")));
        assert_eq!(c.dictation_status(), DictationStatus::NotInstalled);
    }

    #[test]
    fn first_launch_creates_separate_folders_and_an_encrypted_library() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let info = c.get_app_info().unwrap();

        assert_eq!(info.storage.data_dir, tmp.path().join("app-data/library-dev"));
        assert_eq!(info.storage.models_dir, tmp.path().join("app-data/models"));
        assert_eq!(c.library_status(), LibraryStatus::Ready);
        assert!(info.storage.data_dir.join("library.db").is_file());
    }

    fn active_chat_id(c: &Container) -> &'static str {
        c.list_models()
            .into_iter()
            .find(|m| m.model.role == ModelRole::Chat && m.active)
            .expect("one chat model is active")
            .model
            .id
    }

    #[test]
    fn the_chat_model_can_be_switched_once_downloaded_and_the_choice_persists() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(active_chat_id(&c), DEFAULT_CHAT_MODEL_ID);

        let nine_b = "qwen3.5-9b-q4_k_m";
        assert!(matches!(
            c.set_active_chat_model(nine_b),
            Err(AppError::ModelUnavailable(_))
        ));
        assert!(matches!(
            c.set_active_chat_model(EMBEDDING_MODEL_ID),
            Err(AppError::NotFound)
        ));

        // A file is present: usable (it is verified against its hash on first load).
        let models = c.get_app_info().unwrap().storage.models_dir;
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("Qwen3.5-9B-Q4_K_M.gguf"), b"stand-in").unwrap();
        c.set_active_chat_model(nine_b).unwrap();
        assert_eq!(active_chat_id(&c), nine_b);
        drop(c);

        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(active_chat_id(&c), nine_b, "kept across restarts");
    }

    #[test]
    fn a_model_in_use_cannot_be_deleted_and_others_can() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let models = c.get_app_info().unwrap().storage.models_dir;
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("Qwen3.5-9B-Q4_K_M.gguf"), b"stand-in").unwrap();

        assert!(
            c.delete_model(DEFAULT_CHAT_MODEL_ID).is_err(),
            "the active chat model"
        );
        assert!(c.delete_model(EMBEDDING_MODEL_ID).is_err(), "the embedder");
        c.delete_model("qwen3.5-9b-q4_k_m").unwrap();
        assert!(!models.join("Qwen3.5-9B-Q4_K_M.gguf").exists());
        assert!(matches!(c.delete_model("nope"), Err(AppError::NotFound)));
    }

    #[test]
    fn the_memory_warning_starts_above_half_of_this_macs_memory() {
        const GB: u64 = 1_000_000_000;
        const MINISTRAL: &str = "ministral-3-8b-instruct-2512-q4_k_m";
        // bge-m3 (1.1) + 4B (3.9) = 5.0; + 9B (6.2) = 7.3.
        assert!(exceeds_memory_share(5.0, 8 * GB));
        assert!(exceeds_memory_share(7.3, 8 * GB));
        assert!(!exceeds_memory_share(7.3, 16 * GB));
        assert!(!exceeds_memory_share(5.0, 10 * GB), "exactly half is fine");

        let tmp = tempfile::tempdir().unwrap();
        let mut c = Container::init(host(tmp.path())).unwrap();
        let warned = |c: &Container| -> Vec<&'static str> {
            c.list_models()
                .into_iter()
                .filter(|m| m.memory_warning)
                .map(|m| m.model.id)
                .collect()
        };
        c.machine_memory = Some(8 * GB);
        assert_eq!(
            warned(&c),
            [DEFAULT_CHAT_MODEL_ID, "qwen3.5-9b-q4_k_m", MINISTRAL]
        );
        c.machine_memory = Some(12 * GB);
        assert_eq!(warned(&c), ["qwen3.5-9b-q4_k_m", MINISTRAL]);
        c.machine_memory = Some(24 * GB);
        assert!(warned(&c).is_empty());
        c.machine_memory = None;
        assert!(warned(&c).is_empty(), "unknown memory: no warning");
    }

    #[test]
    fn a_paused_download_is_listed_and_can_be_discarded() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let models = c.get_app_info().unwrap().storage.models_dir;
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("Qwen3.5-9B-Q4_K_M.gguf.part"), b"first bytes").unwrap();
        let partial = |c: &Container| {
            c.list_models()
                .into_iter()
                .find(|m| m.model.id == "qwen3.5-9b-q4_k_m")
                .unwrap()
                .partial_bytes
        };
        assert_eq!(partial(&c), Some(11));
        c.discard_model_download("qwen3.5-9b-q4_k_m").unwrap();
        assert_eq!(partial(&c), None);
        assert!(matches!(
            c.discard_model_download("nope"),
            Err(AppError::NotFound)
        ));
    }

    #[test]
    fn an_unknown_chosen_chat_model_falls_back_to_the_default() {
        let settings = Settings {
            models: ModelSettings {
                active_chat: Some(EMBEDDING_MODEL_ID.into()),
                active_speech: Some(DEFAULT_CHAT_MODEL_ID.into()),
            },
            ..Settings::default()
        };
        assert_eq!(active_chat_model(&settings).id, DEFAULT_CHAT_MODEL_ID);
        assert_eq!(active_speech_model(&settings).id, DEFAULT_SPEECH_MODEL_ID);
    }

    /// Stand-in files for a speech model: present, never loaded.
    fn put_speech_files(c: &Container, id: &str) {
        let models = c.get_app_info().unwrap().storage.models_dir;
        for f in catalog_model(id).unwrap().files() {
            let path = models.join(f.file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"stand-in").unwrap();
        }
    }

    #[test]
    fn the_speech_model_can_be_switched_and_the_choice_persists() {
        let tmp = tempfile::tempdir().unwrap();
        let start = || {
            Container::init(HostContext {
                speech: SpeechChoice::Default,
                ..host(tmp.path())
            })
            .unwrap()
        };
        let v3 = "parakeet-tdt-0.6b-v3-int8";
        let c = start();
        assert_eq!(c.active_speech().id, DEFAULT_SPEECH_MODEL_ID);
        assert!(matches!(
            c.set_active_speech_model(v3),
            Err(AppError::ModelUnavailable(_))
        ));
        assert!(matches!(
            c.set_active_speech_model(DEFAULT_CHAT_MODEL_ID),
            Err(AppError::NotFound)
        ));

        put_speech_files(&c, DEFAULT_SPEECH_MODEL_ID);
        put_speech_files(&c, v3);
        // The chosen model is here: another download does not replace it.
        c.adopt_speech_model(catalog_model(v3).unwrap()).unwrap();
        assert_eq!(c.active_speech().id, DEFAULT_SPEECH_MODEL_ID);

        c.set_active_speech_model(v3).unwrap();
        assert_eq!(c.dictation_status(), DictationStatus::NotLoaded);
        assert!(c.delete_model(v3).is_err(), "in use");
        c.delete_model(DEFAULT_SPEECH_MODEL_ID).unwrap();
        assert_eq!(c.dictation_status(), DictationStatus::NotLoaded);
        assert_eq!(active_chat_id(&c), DEFAULT_CHAT_MODEL_ID, "answers are untouched");
        drop(c);
        assert_eq!(start().active_speech().id, v3, "kept across restarts");
    }

    #[test]
    fn downloading_only_the_french_model_is_enough_to_dictate() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(HostContext {
            speech: SpeechChoice::Default,
            ..host(tmp.path())
        })
        .unwrap();
        assert_eq!(c.dictation_status(), DictationStatus::NotInstalled);
        let v3 = catalog_model("parakeet-tdt-0.6b-v3-int8").unwrap();
        put_speech_files(&c, v3.id);
        c.adopt_speech_model(v3).unwrap();
        assert_eq!(c.active_speech().id, v3.id);
        assert_eq!(c.dictation_status(), DictationStatus::NotLoaded);
    }

    #[test]
    fn journal_entries_survive_an_app_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let saved = {
            let c = Container::init(host(tmp.path())).unwrap();
            c.capture_journal_entry("Première entrée, sauvegardée et chiffrée.")
                .unwrap()
        };

        let c = Container::init(host(tmp.path())).unwrap();
        let today = c.list_journal_day(None).unwrap();
        assert!(today.is_today);
        assert_eq!(today.entries, vec![saved.clone()]);
        assert_eq!(c.get_journal_entry(saved.id).unwrap().text, saved.text);
        assert_eq!(c.list_journal_days(30).unwrap()[0].entry_count, 1);
    }

    #[test]
    fn the_map_keeps_answers_and_examples_until_the_owner_removes_them() {
        use pai_application::ports::TraitExample;
        use pai_domain::DomainError;
        use pai_domain::questionnaire::Factor;

        let tmp = tempfile::tempdir().unwrap();
        let example = |entry: &JournalEntryView, quote: &str| TraitExample {
            entry_id: entry.id,
            factor: Factor::Extraversion,
            high: false,
            quote: quote.into(),
        };
        let mut answers = [3u8; 50];
        answers[0] = 5; // "Am the life of the party."
        let (kept, edited, forgotten) = {
            let c = Container::init(host(tmp.path())).unwrap();
            let map = c.map().unwrap();
            assert_eq!(map.view().unwrap().sheet, None);
            assert!(matches!(
                map.save_answers(&answers[..49]),
                Err(AppError::InvalidInput(DomainError::InvalidAnswers(_)))
            ));
            map.save_answers(&[3; 50]).unwrap();
            map.save_answers(&answers).unwrap();
            let kept = c.capture_journal_entry("Stayed home. Read all evening.").unwrap();
            let edited = c.capture_journal_entry("Left the party early.").unwrap();
            let forgotten = c.capture_journal_entry("Said no to dinner.").unwrap();
            for (e, q) in [
                (&kept, "Stayed home."),
                (&kept, "Read all evening."),
                (&edited, "Left the party early."),
                (&forgotten, "Said no to dinner."),
            ] {
                map.add_example(&example(e, q)).unwrap();
            }
            assert!(matches!(
                map.add_example(&example(&kept, "I hate parties.")),
                Err(AppError::InvalidInput(DomainError::InvalidExample(_)))
            ));
            (kept, edited, forgotten)
        };

        let c = Container::init(host(tmp.path())).unwrap();
        let map = c.map().unwrap();
        let view = map.view().unwrap();
        let sheet = view.sheet.unwrap();
        assert_eq!(
            sheet.answers.as_slice(),
            answers,
            "the last sheet replaced the first"
        );
        assert_eq!(sheet.answers.percent(Factor::Extraversion), 55);
        assert_eq!(view.examples.len(), 4);
        assert_eq!(view.examples[0].local_date, kept.local_date);

        c.edit_journal_entry(edited.id, "Left the party at midnight.")
            .unwrap();
        c.forget_journal_entry(forgotten.id).unwrap();
        map.remove_example(&example(&kept, "Read all evening.")).unwrap();
        let left = map.view().unwrap().examples;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].example, example(&kept, "Stayed home."));

        map.delete_answers().unwrap();
        let view = map.view().unwrap();
        assert!(view.sheet.is_none() && view.examples.is_empty());
    }

    #[test]
    fn chosen_folder_that_exists_is_used() {
        let tmp = tempfile::tempdir().unwrap();
        let chosen = tmp.path().join("external-library");
        std::fs::create_dir_all(&chosen).unwrap();
        let h = host(tmp.path());
        Settings {
            data_dir: Some(chosen.clone()),
            models_dir: None,
            ..Settings::default()
        }
        .save(&h.config_dir, DEV_SETTINGS)
        .unwrap();

        let c = Container::init(h).unwrap();
        assert_eq!(c.get_app_info().unwrap().storage.data_dir, chosen);
        assert!(chosen.join("library.db").is_file());
    }

    // ---------- storage move (ADR 0020) ----------

    /// A fake installed model (bytes don't matter: only copied, never loaded).
    fn fake_model(models: &Path) -> PathBuf {
        let file = models.join(catalog_model(EMBEDDING_MODEL_ID).unwrap().file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, vec![7u8; 300_000]).unwrap();
        std::fs::write(models.join(install::MANIFEST), b"{\"files\":{}}").unwrap();
        file
    }

    fn saved_settings(root: &Path) -> Settings {
        Settings::load_or_default(&root.join("config"), DEV_SETTINGS).unwrap()
    }

    #[test]
    fn moving_to_a_drive_copies_verifies_and_deletes_the_old_copy_after_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("Drive");
        std::fs::create_dir(&drive).unwrap();
        let old_db = tmp.path().join("app-data/library-dev/library.db");
        let old_model = fake_model(&tmp.path().join("app-data/models"));

        let c = Container::init(host(tmp.path())).unwrap();
        let saved = c.capture_journal_entry("written before the move").unwrap();
        let plan = c
            .plan_storage(&Location::Folder(drive.clone()), &Location::Folder(drive.clone()))
            .unwrap();
        let new_data = drive.join(APP_FOLDER).join("library-dev");
        let new_models = drive.join(APP_FOLDER).join("models");
        assert_eq!(plan.data.target, new_data);
        assert_eq!(plan.data.action, MoveAction::Copy);
        assert_eq!(plan.models.target, new_models);
        assert!(plan.models.bytes >= 300_000);
        assert!(!new_data.exists(), "planning changes nothing");

        let mut reports = Vec::new();
        c.move_storage(
            &Location::Folder(drive.clone()),
            &Location::Folder(drive.clone()),
            false,
            &mut |p| reports.push(p),
        )
        .unwrap();
        let last = reports.last().unwrap();
        assert_eq!(last.done, last.total);
        assert!(new_data.join("library.db").is_file());
        assert!(
            old_db.is_file() && old_model.is_file(),
            "sources kept until the restart"
        );
        assert!(matches!(
            c.capture_journal_entry("written during the move"),
            Err(AppError::StorageUnavailable(m)) if m.contains("being moved")
        ));
        let settings = saved_settings(tmp.path());
        assert_eq!(settings.data_dir.as_deref(), Some(new_data.as_path()));
        assert_eq!(settings.models_dir.as_deref(), Some(new_models.as_path()));
        assert!(!settings.pending_cleanup.is_empty());
        drop(c);

        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(c.library_status(), LibraryStatus::Ready);
        assert_eq!(c.get_app_info().unwrap().storage.data_dir, new_data);
        assert_eq!(c.get_journal_entry(saved.id).unwrap().text, saved.text);
        assert!(!old_db.exists(), "old library deleted once the new one opened");
        assert!(!old_model.exists());
        assert!(
            new_models
                .join(catalog_model(EMBEDDING_MODEL_ID).unwrap().file)
                .is_file()
        );
        assert!(saved_settings(tmp.path()).pending_cleanup.is_empty());
    }

    #[test]
    fn keeping_the_old_copy_leaves_it_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("Drive");
        std::fs::create_dir(&drive).unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        c.move_storage(
            &Location::Folder(drive.clone()),
            &Location::Default,
            true,
            &mut |_| {},
        )
        .unwrap();
        drop(c);
        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(c.library_status(), LibraryStatus::Ready);
        assert!(tmp.path().join("app-data/library-dev/library.db").is_file());
        assert_eq!(
            saved_settings(tmp.path()).models_dir,
            None,
            "models stayed in the default folder"
        );
    }

    #[test]
    fn a_folder_that_already_holds_a_library_is_switched_to_without_copying() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let drive = tmp.path().join("Drive");
        std::fs::create_dir(&drive).unwrap();
        c.move_storage(
            &Location::Folder(drive.clone()),
            &Location::Default,
            true,
            &mut |_| {},
        )
        .unwrap();
        drop(c);
        // Back to the default folder, which still holds the kept library.
        let c = Container::init(host(tmp.path())).unwrap();
        let plan = c.plan_storage(&Location::Default, &Location::Default).unwrap();
        assert_eq!(plan.data.action, MoveAction::UseExisting);
        assert_eq!(plan.data.bytes, 0);
    }

    #[test]
    fn a_folder_holding_a_library_with_another_key_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("Drive");
        std::fs::create_dir(&drive).unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let target = c
            .plan_storage(&Location::Folder(drive.clone()), &Location::Default)
            .unwrap()
            .data
            .target;
        std::fs::create_dir_all(&target).unwrap();
        drop(
            Library::open(
                &target.join("library.db"),
                &pai_application::ports::LibraryKey::from_bytes([99; 32]),
                pai_adapters_storage::OpenMode::CreateIfMissing,
            )
            .unwrap(),
        );
        let before = saved_settings(tmp.path());
        let err = c
            .move_storage(&Location::Folder(drive), &Location::Default, false, &mut |_| {})
            .unwrap_err();
        assert!(matches!(err, AppError::StorageUnavailable(m) if m.contains("does not open")));
        assert_eq!(saved_settings(tmp.path()), before);
        c.capture_journal_entry("still writable").unwrap();
    }

    #[test]
    fn moving_to_an_unplugged_drive_is_refused_and_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let unplugged = tmp.path().join("Volumes/Unplugged");
        let c = Container::init(host(tmp.path())).unwrap();
        let before = saved_settings(tmp.path());
        let err = c
            .move_storage(
                &Location::Folder(unplugged.clone()),
                &Location::Default,
                false,
                &mut |_| {},
            )
            .unwrap_err();
        assert!(matches!(err, AppError::StorageUnavailable(m) if m.contains("not reachable")));
        assert!(!unplugged.exists(), "a missing drive is never created");
        assert_eq!(saved_settings(tmp.path()), before);
        c.capture_journal_entry("still writable").unwrap();
    }

    #[test]
    fn a_drive_unplugged_after_a_move_shows_unavailable_and_keeps_the_old_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("Drive");
        std::fs::create_dir(&drive).unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        c.move_storage(
            &Location::Folder(drive.clone()),
            &Location::Default,
            false,
            &mut |_| {},
        )
        .unwrap();
        drop(c);
        // Unplug before the first start from the new folder.
        let away = tmp.path().join("Drive-unplugged");
        std::fs::rename(&drive, &away).unwrap();

        let c = Container::init(host(tmp.path())).unwrap();
        assert!(matches!(c.library_status(), LibraryStatus::Unavailable(m) if m.contains("not reachable")));
        assert!(!drive.exists(), "no new empty library on a missing drive");
        assert!(
            tmp.path().join("app-data/library-dev/library.db").is_file(),
            "the old copy is not deleted while the new one can't open"
        );
        assert!(!saved_settings(tmp.path()).pending_cleanup.is_empty());
    }

    #[test]
    fn an_empty_chosen_folder_never_gets_a_new_library_once_one_exists() {
        let tmp = tempfile::tempdir().unwrap();
        drop(Container::init(host(tmp.path())).unwrap()); // creates the key
        // A drive mounted at the same path, but without the library on it.
        let mount = tmp.path().join("Drive/Keeper of Light AI/library-dev");
        std::fs::create_dir_all(&mount).unwrap();
        Settings {
            data_dir: Some(mount.clone()),
            ..Settings::default()
        }
        .save(&tmp.path().join("config"), DEV_SETTINGS)
        .unwrap();

        let c = Container::init(host(tmp.path())).unwrap();
        assert!(matches!(c.library_status(), LibraryStatus::Unavailable(m) if m.contains("no library")));
        assert!(!mount.join("library.db").exists());
    }

    #[test]
    fn missing_chosen_folder_starts_the_app_but_reports_the_library_unavailable() {
        let tmp = tempfile::tempdir().unwrap();
        let unplugged = tmp.path().join("Volumes/Unplugged/library");
        let h = host(tmp.path());
        Settings {
            data_dir: Some(unplugged.clone()),
            models_dir: None,
            ..Settings::default()
        }
        .save(&h.config_dir, DEV_SETTINGS)
        .unwrap();

        let c = Container::init(h).unwrap();
        assert!(matches!(c.library_status(), LibraryStatus::Unavailable(m) if m.contains("not reachable")));
        assert!(matches!(
            c.capture_journal_entry("hello"),
            Err(AppError::StorageUnavailable(_))
        ));
        assert!(
            !unplugged.exists(),
            "must not silently recreate a missing volume path"
        );
    }

    #[test]
    fn library_without_its_key_is_reported_not_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        drop(Container::init(host(tmp.path())).unwrap());
        // Lose the key (e.g. Keychain reset). The library must not be recreated.
        std::fs::remove_dir_all(tmp.path().join("app-data/dev-keys")).unwrap();
        let db = tmp.path().join("app-data/library-dev/library.db");
        let before = std::fs::read(&db).unwrap();

        let c = Container::init(host(tmp.path())).unwrap();
        assert!(matches!(c.library_status(), LibraryStatus::Locked(m) if m.contains("key")));
        assert_eq!(std::fs::read(&db).unwrap(), before, "library file untouched");
    }

    #[test]
    fn sample_files_are_read_for_preview_without_saving() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(
            c.read_sample_file("a.md", "Salut\n===\nÇa va".as_bytes())
                .unwrap(),
            "Salut\n===\nÇa va"
        );
        assert!(matches!(
            c.read_sample_file("broken.pdf", b"%PDF-1.7 nothing"),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(c.writing_sample_counts(None).unwrap().total, 0);
    }

    #[test]
    fn writing_samples_persist_stay_out_of_the_journal_and_can_be_erased() {
        use pai_domain::style::SampleOrigin;
        let tmp = tempfile::tempdir().unwrap();
        let upload = |path: &str, text: &str| SampleUpload {
            origin: SampleOrigin::File { path: path.into() },
            title: None,
            text: text.into(),
            written_at: None,
        };
        let id = {
            let c = Container::init(host(tmp.path())).unwrap();
            let report = c
                .import_writing_samples(
                    WritingProfileId::DEFAULT,
                    &[
                        upload("posts/launch.md", "Zanzibar launch day"),
                        upload("x.docx", "?"),
                    ],
                    Authorship::Unknown,
                    Some(StyleLabel::Social),
                )
                .unwrap();
            assert_eq!(report.imported.len(), 1);
            assert_eq!(report.skipped.len(), 1);
            report.imported[0].id
        };

        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(c.get_writing_sample(id).unwrap().text, "Zanzibar launch day");
        assert_eq!(c.writing_sample_counts(None).unwrap().needs_review, 1);
        assert!(c.search("zanzibar", None, 10).unwrap().hits.is_empty());
        assert!(c.list_journal_days(10).unwrap().is_empty());

        let v = c.set_sample_authorship(id, Authorship::User).unwrap();
        assert!(v.style_eligible);
        c.delete_writing_sample(id).unwrap();
        assert!(matches!(c.get_writing_sample(id), Err(AppError::NotFound)));
        assert!(
            c.list_writing_samples(&SampleFilter::default(), 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn style_profiles_and_examples_work_end_to_end_without_a_model() {
        use pai_domain::style::SampleOrigin;
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let upload = |text: &str| SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: text.into(),
            written_at: None,
        };
        c.import_writing_samples(
            WritingProfileId::DEFAULT,
            &[
                upload("Salut ! Le café de Noël était top."),
                upload("Salut ! Grosse journée."),
            ],
            Authorship::User,
            Some(StyleLabel::Social),
        )
        .unwrap();
        c.import_writing_samples(
            WritingProfileId::DEFAULT,
            &[upload("Salut ! Café Noël volé.")],
            Authorship::ThirdParty,
            Some(StyleLabel::Social),
        )
        .unwrap();

        let profiles = c.style_profiles(WritingProfileId::DEFAULT).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].stats.samples, 2);
        let key = profiles[0].observations[0].key.clone();
        let p = c
            .set_observation_override(StyleLabel::Social, &key, Some(ObservationOverride::Hidden))
            .unwrap();
        assert_eq!(
            p.observations[0].owner_override,
            Some(ObservationOverride::Hidden)
        );

        let r = c
            .find_style_examples(WritingProfileId::DEFAULT, "noel", StyleLabel::Social, 5)
            .unwrap();
        assert!(!r.used_meaning);
        assert_eq!(r.examples.len(), 2, "the third-party sample is never an example");
        assert!(r.examples[0].sample.title.contains("Noël"));
    }

    #[test]
    fn demo_people_are_added_read_only_survive_a_restart_and_are_removed() {
        use pai_domain::style::SampleOrigin;
        let tmp = tempfile::tempdir().unwrap();
        let mine = {
            let c = Container::init(host(tmp.path())).unwrap();
            let mine = c
                .import_writing_samples(
                    WritingProfileId::DEFAULT,
                    &[SampleUpload {
                        origin: SampleOrigin::Pasted,
                        title: None,
                        text: "Salut, on se voit demain ?".into(),
                        written_at: None,
                    }],
                    Authorship::User,
                    Some(StyleLabel::TextMessages),
                )
                .unwrap()
                .imported[0]
                .id;
            assert!(c.demo_people().unwrap().iter().all(|p| p.profile.is_none()));
            let report = c.add_demo_profiles().unwrap();
            assert_eq!(report.profiles_added as usize, demo::people().len());
            assert!(report.samples_added > 0);
            mine
        };

        // After a restart: the people are there, usable and read-only.
        let c = Container::init(host(tmp.path())).unwrap();
        let people = c.demo_people().unwrap();
        let franklin = people.iter().find(|p| p.key == "franklin").unwrap();
        let id = franklin.profile.expect("franklin was added");
        let counts = c.writing_sample_counts(Some(id)).unwrap();
        assert_eq!(counts.total, franklin.sample_count);
        assert_eq!(
            counts.style_eligible, franklin.sample_count,
            "demo samples teach their person's style"
        );
        let upload = SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: "Not Franklin".into(),
            written_at: None,
        };
        assert!(matches!(
            c.import_writing_samples(id, &[upload], Authorship::User, None),
            Err(AppError::InvalidInput(pai_domain::DomainError::DemoReadOnly))
        ));
        let sample = c
            .list_writing_samples(
                &SampleFilter {
                    profile: Some(id),
                    ..SampleFilter::default()
                },
                1,
            )
            .unwrap()[0]
            .id;
        assert!(matches!(
            c.delete_writing_sample(sample),
            Err(AppError::InvalidInput(pai_domain::DomainError::DemoReadOnly))
        ));
        assert!(c.list_journal_days(10).unwrap().is_empty());

        // Adding again changes nothing.
        let again = c.add_demo_profiles().unwrap();
        assert_eq!((again.profiles_added, again.samples_added), (0, 0));

        // Remove erases the demo people and keeps the owner's sample.
        assert_eq!(c.remove_demo_profiles().unwrap() as usize, people.len());
        assert!(c.demo_people().unwrap().iter().all(|p| p.profile.is_none()));
        assert!(matches!(c.get_writing_sample(sample), Err(AppError::NotFound)));
        assert_eq!(c.writing_profiles().unwrap().len(), 1);
        assert_eq!(
            c.get_writing_sample(mine).unwrap().text,
            "Salut, on se voit demain ?"
        );
    }

    #[test]
    fn blind_style_trial_runs_end_to_end_with_a_fake_model() {
        use pai_application::testing::FakeChat;
        use pai_domain::style::SampleOrigin;
        let tmp = tempfile::tempdir().unwrap();
        let chat = Arc::new(FakeChat::replying_in_turn(&[
            "Brouillon A.",
            "Brouillon B.",
            "Brouillon C.",
        ]));
        let c = Container::init(host_full(
            tmp.path(),
            EmbedderChoice::Disabled,
            ChatChoice::Provided(chat),
        ))
        .unwrap();
        let upload = |text: &str| SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: text.into(),
            written_at: None,
        };
        let ids: Vec<_> = c
            .import_writing_samples(
                WritingProfileId::DEFAULT,
                &[upload("Original tenu à l'écart."), upload("Salut ! Autre texte.")],
                Authorship::User,
                Some(StyleLabel::Social),
            )
            .unwrap()
            .imported
            .into_iter()
            .map(|v| v.id)
            .collect();
        let brief = DraftBrief::new("Un sujet", &[], None).unwrap();
        c.set_style_test_case(ids[0], brief, BriefSource::Owner).unwrap();
        assert_eq!(c.list_style_test_cases(StyleLabel::Social).unwrap().len(), 1);

        let trial = c.create_style_trial(ids[0]).unwrap();
        let view = c.get_blind_trial(trial).unwrap();
        let mut drafts = view.drafts.clone();
        drafts.sort();
        assert_eq!(drafts, ["Brouillon A.", "Brouillon B.", "Brouillon C."]);
        c.judge_style_trial(
            trial,
            &JudgmentInput {
                best_position: 1,
                ratings: [3, 4, 2],
                edit: None,
            },
        )
        .unwrap();
        assert!(c.get_blind_trial(trial).unwrap().drafts.is_empty());
        let results = c.style_test_results().unwrap();
        assert_eq!((results[0].label, results[0].n), (StyleLabel::Social, 1));
    }

    #[test]
    fn keyword_search_works_without_a_model() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let e = c
            .capture_journal_entry("Réunion budget avec l'équipe marketing")
            .unwrap();
        c.capture_journal_entry("Promenade au bord du canal").unwrap();

        let r = c.search("reunion", None, 10).unwrap();
        assert!(!r.used_meaning);
        assert_eq!(r.hits.iter().map(|h| h.entry.id).collect::<Vec<_>>(), [e.id]);
        assert!(matches!(
            c.search_status().semantic,
            SemanticStatus::Unavailable(_)
        ));
    }

    #[test]
    fn missing_model_file_degrades_to_keyword_search() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host_with(tmp.path(), EmbedderChoice::Default)).unwrap();
        c.capture_journal_entry("budget").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while matches!(c.search_status().semantic, SemanticStatus::Loading) {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(c.search_status().semantic, SemanticStatus::Unavailable(m) if m.contains("bge-m3")));
        assert_eq!(c.search("budget", None, 10).unwrap().hits.len(), 1);
    }

    #[test]
    fn narrowed_scope_is_never_returned_to_a_narrower_search() {
        let tmp = tempfile::tempdir().unwrap();
        let model = Arc::new(pai_application::testing::FakeEmbedder::with_synonyms(&[&[
            "budget", "argent",
        ]]));
        let c = Container::init(host_with(tmp.path(), EmbedderChoice::Provided(model))).unwrap();
        let e = c.capture_journal_entry("Le budget du trimestre").unwrap();
        wait_indexed(&c);

        let work = || Some(ScopeFilter::only([PrivacyScope::Professional]).unwrap());
        c.change_entry_scope(e.id, PrivacyScope::Professional).unwrap();
        assert_eq!(c.search("argent budget", work(), 10).unwrap().hits.len(), 1);

        // A real change back to Private Only: neither keyword nor meaning returns it.
        c.change_entry_scope(e.id, PrivacyScope::PrivateOnly).unwrap();
        let r = c.search("argent budget", work(), 10).unwrap();
        assert!(r.used_meaning);
        assert!(r.hits.is_empty(), "{:?}", r.hits);
    }

    #[test]
    fn edited_entries_are_found_by_their_new_text_only() {
        let tmp = tempfile::tempdir().unwrap();
        let model = Arc::new(pai_application::testing::FakeEmbedder::with_synonyms(&[&[
            "jardin", "potager",
        ]]));
        let c = Container::init(host_with(tmp.path(), EmbedderChoice::Provided(model))).unwrap();
        let e = c.capture_journal_entry("Rendez-vous au garage").unwrap();
        wait_indexed(&c);
        let edited = c.edit_journal_entry(e.id, "Rendez-vous au jardin").unwrap();
        wait_indexed(&c);
        assert!(
            c.search("garage", None, 10).unwrap().hits.is_empty(),
            "old text is gone"
        );
        let hits = c.search("jardin", None, 10).unwrap().hits;
        assert_eq!(hits.iter().map(|h| h.entry.id).collect::<Vec<_>>(), [edited.id]);
        assert_eq!(c.get_journal_entry(e.id), Err(AppError::NotFound));
        assert_eq!(c.search_status().index.unwrap().indexed, 1);
    }

    #[test]
    fn forgotten_entries_disappear_from_search() {
        let tmp = tempfile::tempdir().unwrap();
        let model = Arc::new(pai_application::testing::FakeEmbedder::with_synonyms(&[&[
            "secret",
        ]]));
        let c = Container::init(host_with(tmp.path(), EmbedderChoice::Provided(model))).unwrap();
        let e = c.capture_journal_entry("Un secret bien gardé").unwrap();
        wait_indexed(&c);
        c.forget_journal_entry(e.id).unwrap();
        assert!(c.search("secret", None, 10).unwrap().hits.is_empty());
        assert_eq!(c.get_journal_entry(e.id), Err(AppError::NotFound));
        assert_eq!(c.search_status().index.unwrap().indexed, 0);
    }

    /// M2 exit criterion with the real model: a question that shares no word
    /// with the entry, in the other language, finds it.
    #[test]
    fn real_model_finds_an_entry_by_meaning() {
        let Some(model) = real_embedder() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host_with(tmp.path(), EmbedderChoice::Provided(model))).unwrap();
        let target = c
            .capture_journal_entry(
                "Mal dormi encore cette nuit. Je pense que le café de 17h y est pour quelque chose.",
            )
            .unwrap();
        c.capture_journal_entry("Réunion budget : on doit couper 15 % des dépenses marketing.")
            .unwrap();
        c.capture_journal_entry("Booked train tickets to Marseille for the long weekend in May.")
            .unwrap();
        wait_indexed(&c);

        let r = c.search("Why have I been sleeping badly?", None, 5).unwrap();
        assert!(r.used_meaning);
        let first = &r.hits[0];
        assert_eq!(
            first.entry.id,
            target.id,
            "{:?}",
            r.hits.iter().map(|h| &h.entry.text).collect::<Vec<_>>()
        );
        assert!(first.matched_by.meaning && !first.matched_by.keyword);
    }

    /// Quitting while the indexer is busy must stop cleanly: no hang, and no
    /// ggml Metal assertion when the test process exits afterwards.
    #[test]
    fn shutdown_mid_indexing_is_clean() {
        let Some(model) = real_embedder() else { return };
        let tmp = tempfile::tempdir().unwrap();
        {
            // Fill the library with indexing off: ~300 chunks to embed later.
            let c = Container::init(host(tmp.path())).unwrap();
            for i in 0..100 {
                c.capture_journal_entry(&format!(
                    "Entrée {i}. {}",
                    "Une longue phrase de journal. ".repeat(120)
                ))
                .unwrap();
            }
        }
        let c = Container::init(host_with(tmp.path(), EmbedderChoice::Provided(model))).unwrap();
        // Let the indexer start working, then quit in the middle.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while c.search_status().index.unwrap().indexed == 0 {
            assert!(std::time::Instant::now() < deadline, "indexer never started");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let t = std::time::Instant::now();
        c.shutdown();
        assert!(
            t.elapsed() < std::time::Duration::from_secs(5),
            "shutdown waited too long: {:?}",
            t.elapsed()
        );
        let index = c.search_status().index.unwrap();
        assert!(
            index.indexed > 0 && index.pending > 0,
            "stopped mid-way: {index:?}"
        );
        c.shutdown(); // idempotent
    }

    #[test]
    fn agent_answers_from_the_journal_in_a_separate_conversation() {
        use pai_application::testing::{FakeChat, FakeEmbedder};
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host_full(
            tmp.path(),
            EmbedderChoice::Provided(Arc::new(FakeEmbedder::with_synonyms(&[&["lyon", "poste"]]))),
            ChatChoice::Provided(Arc::new(FakeChat::citing_first())),
        ))
        .unwrap();
        let lyon = c
            .capture_journal_entry("J'ai décidé de refuser le poste à Lyon.")
            .unwrap();
        wait_indexed(&c);
        assert_eq!(c.chat_status(), ChatStatus::NotLoaded, "chat loads lazily");

        let mut text = String::new();
        let a = c
            .ask_agent(None, "Qu'ai-je décidé pour Lyon ?", None, &mut |e| {
                if let AgentEvent::Text(t) = e {
                    text.push_str(t);
                }
                StreamControl::Continue
            })
            .unwrap();
        assert_eq!(a.evidence[0].entry.id, lyon.id);
        assert_eq!(a.cited, [1]);
        assert_eq!(text, a.text);
        assert!(matches!(c.chat_status(), ChatStatus::Ready { .. }));
        assert_eq!(c.list_conversations(10).unwrap().len(), 1);
        assert_eq!(
            c.list_journal_days(10).unwrap()[0].entry_count,
            1,
            "journal untouched"
        );

        // Forgetting the entry erases the answer built from it.
        c.forget_journal_entry(lyon.id).unwrap();
        let msgs = c.get_conversation(a.conversation_id).unwrap();
        assert_eq!(msgs.len(), 1, "only the question remains");
    }

    #[test]
    fn the_agent_always_says_tu_with_neutral_agreement() {
        use pai_domain::agent::{GrammaticalGender, Register};
        let tmp = tempfile::tempdir().unwrap();
        // A settings file from before, with the old choice in it, still opens.
        std::fs::create_dir_all(tmp.path().join("config")).ok();
        let c = Container::init(host(tmp.path())).unwrap();
        let p = c.persona_now();
        assert_eq!(p.register, Register::Tu);
        assert_eq!(p.gender, GrammaticalGender::Neutral);
    }

    /// M3 exit criterion with both real models: entries over several days,
    /// "What did I decide about X?" → a streamed answer citing the right entry
    /// (by itself or through the citation follow-up), on five pinned dates.
    #[test]
    fn real_models_answer_a_decision_question_with_the_right_citation() {
        let (Some(embedder), Some(chat)) = (real_embedder(), real_chat()) else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host_full(
            tmp.path(),
            EmbedderChoice::Provided(embedder),
            ChatChoice::Provided(chat),
        ))
        .unwrap();
        let entries = [
            "Offre reçue pour un poste de lead designer à Lyon. Salaire meilleur, mais Thomas et mes amis sont à Paris.",
            "Mal dormi, trop de café après 17h.",
            "Liste pour/contre Lyon : + salaire, + équipe produit solide ; − quitter Paris, − Thomas ne veut pas déménager.",
            "Course de 8 km le long du canal, tête claire toute la matinée.",
            "Réunion budget : il faut couper 15 % du marketing avant la fin du trimestre.",
            "C'est décidé : je refuse le poste à Lyon. Je reste à Paris et je négocie une augmentation ici.",
            "Dîner chez Inès pour ses 30 ans, tajine incroyable.",
            "Premier cours de poterie, mes bols ressemblent à des cendriers.",
            "Booked train tickets to Marseille for the long weekend in May.",
            "Le chat a vomi sur le tapis, rendez-vous chez le vétérinaire jeudi.",
        ];
        // One entry per day from 2026-10-01 (Paris), then the question asked
        // on five pinned days: the prompt states today's date, so a test on
        // the wall clock gave a different answer every day.
        const DAY_MS: i64 = 86_400_000;
        let first = 1_790_841_600_000; // 2026-10-01 08:00 UTC
        let decided = entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                c.clock
                    .pin(Timestamp::new(first + i as i64 * DAY_MS, 120).unwrap());
                c.capture_journal_entry(e).unwrap()
            })
            .nth(5)
            .unwrap();
        wait_indexed(&c);

        for days_later in [10, 13, 21, 40, 75] {
            c.clock
                .pin(Timestamp::new(first + days_later * DAY_MS, 60).unwrap());
            let mut streamed_pieces = 0;
            let a = c
                .ask_agent(
                    None,
                    "Qu'ai-je décidé pour le poste à Lyon ?",
                    None,
                    &mut |e| {
                        if let AgentEvent::Text(_) = e {
                            streamed_pieces += 1;
                        }
                        StreamControl::Continue
                    },
                )
                .unwrap();
            eprintln!(
                "[m3] day +{days_later} ({} pieces, TTFT {} ms, {} prompt tokens, {} generated): {}",
                streamed_pieces,
                a.stats.time_to_first_token_ms,
                a.stats.prompt_tokens,
                a.stats.generated_tokens,
                a.text
            );
            assert!(streamed_pieces > 3, "the answer was streamed");
            let decided_number = a
                .evidence
                .iter()
                .find(|e| e.entry.id == decided.id)
                .expect("the decision entry was retrieved")
                .number;
            assert!(
                a.cited.contains(&decided_number),
                "day +{days_later}: cites the decision entry: {:?} in {}",
                a.cited,
                a.text
            );
            let lower = a.text.to_lowercase();
            assert!(lower.contains("refus"), "states the decision: {}", a.text);
            assert!(a.stats.time_to_first_token_ms < 15_000, "TTFT within budget");
        }
    }

    /// M4 exit test: a week of entries → proposals with exact quotes; an
    /// approved one reaches the agent; a rejected one is not proposed again.
    #[test]
    fn real_models_turn_a_week_into_reviewed_memories() {
        let (Some(embedder), Some(chat)) = (real_embedder(), real_chat()) else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host_full(
            tmp.path(),
            EmbedderChoice::Provided(embedder),
            ChatChoice::Provided(chat),
        ))
        .unwrap();
        let entries = [
            "Course de 8 km le long du canal ce matin. Courir avant le travail me met de bonne humeur pour toute la journée.",
            "Réveillé à 4h du matin, encore. Je crois que c'est le café après 17h.",
            "C'est décidé : je refuse le poste à Lyon. Je reste à Paris et je négocie une augmentation ici.",
            "Premier cours de poterie de la saison, deux heures sans penser au travail.",
            "Booked train tickets to Marseille for the long weekend in May. I really need the sea.",
        ];
        for e in entries {
            c.capture_journal_entry(e).unwrap();
        }
        wait_indexed(&c);

        let started = std::time::Instant::now();
        c.consolidate_now().unwrap();
        let status = loop {
            let s = c.consolidation_status().unwrap();
            if !s.running && s.last_run.is_some() {
                break s;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(600),
                "consolidation finished"
            );
            std::thread::sleep(std::time::Duration::from_millis(200));
        };
        eprintln!("[m4] consolidation in {:?}: {status:?}", started.elapsed());
        assert_eq!(status.pending_entries, 0, "every entry was read");

        let candidates = c.list_memory_candidates(100).unwrap();
        for cand in &candidates {
            eprintln!(
                "[m4] {:<11} {} «{}»",
                cand.kind.code(),
                cand.statement,
                cand.evidence.quote
            );
            assert!(
                entries.iter().any(|e| e.contains(cand.evidence.quote.as_str())),
                "quotes are verbatim: {}",
                cand.evidence.quote
            );
        }
        assert!(
            candidates.len() >= 3,
            "proposes memories from a week: {}",
            candidates.len()
        );

        // The memory the question below is about (other running proposals,
        // such as "ran 8 km", are rightly not retrieved for it).
        let running = candidates
            .iter()
            .find(|cand| cand.evidence.quote.contains("humeur"))
            .or_else(|| {
                candidates.iter().find(|cand| {
                    cand.evidence.quote.contains("ourir") || cand.evidence.quote.contains("ourse")
                })
            })
            .expect("proposes something about running");
        let claim = c
            .approve_memory_candidate(running.id, None, Relation::New, None)
            .unwrap();
        let rejected = candidates.iter().find(|cand| cand.id != running.id).unwrap();
        c.reject_memory_candidate(rejected.id).unwrap();

        // Another run does not bring the rejected proposal back.
        c.consolidate_now().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        while c.consolidation_status().unwrap().running {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert!(
            c.list_memory_candidates(100)
                .unwrap()
                .iter()
                .all(|x| x.id != rejected.id),
            "rejected stays rejected"
        );

        let a = c
            .ask_agent(
                None,
                "Qu'est-ce qui me met de bonne humeur le matin ?",
                None,
                &mut |_| StreamControl::Continue,
            )
            .unwrap();
        eprintln!("[m4] answer (memories cited {:?}): {}", a.cited_memories, a.text);
        assert!(
            a.memories.iter().any(|m| m.claim.id == claim),
            "the approved memory is given to the agent"
        );
    }

    #[test]
    fn a_lost_key_is_restored_with_the_recovery_code() {
        let tmp = tempfile::tempdir().unwrap();
        let (entry, code) = {
            let c = Container::init(host(tmp.path())).unwrap();
            let e = c.capture_journal_entry("Une entrée à ne pas perdre.").unwrap();
            (e, c.recovery_code().unwrap())
        };
        assert_eq!(code.replace('-', "").len(), 55);

        // The key is lost (e.g. Keychain reset): the library is locked, not replaced.
        std::fs::remove_dir_all(tmp.path().join("app-data/dev-keys")).unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        assert!(matches!(c.library_status(), LibraryStatus::Locked(_)));
        assert!(c.recovery_code().is_err(), "no code without an open library");

        // A code for another library is rejected and saves nothing.
        let other = pai_domain::recovery::encode(&[7; 32]);
        assert!(c.restore_with_recovery_code(&other).is_err());
        assert!(!tmp.path().join("app-data/dev-keys/library-main.key").exists());
        // A typo is caught before anything is tried.
        assert!(c.restore_with_recovery_code(&code[1..]).is_err());

        // The right code, typed loosely, unlocks it; after a restart all is back.
        c.restore_with_recovery_code(&code.to_lowercase().replace('-', " "))
            .unwrap();
        drop(c);
        let c = Container::init(host(tmp.path())).unwrap();
        assert_eq!(c.library_status(), LibraryStatus::Ready);
        assert_eq!(
            c.get_journal_entry(entry.id).unwrap().text,
            "Une entrée à ne pas perdre."
        );
        assert!(
            c.restore_with_recovery_code(&code).is_err(),
            "nothing to restore when unlocked"
        );
    }

    #[test]
    fn export_writes_readable_owner_only_files() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let e = c
            .capture_journal_entry("Ligne un.\n\nLigne deux, accentuée : forêt.")
            .unwrap();
        let out = tmp.path().join("Downloads");
        std::fs::create_dir_all(&out).unwrap();

        let summary = c.export_library(&out).unwrap();
        assert_eq!((summary.entries, summary.conversations), (1, 0));
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&summary.folder), 0o700);
        let readme = std::fs::read_to_string(summary.folder.join("README.txt")).unwrap();
        assert!(readme.contains("NOT encrypted"));
        let day = summary.folder.join(format!("journal/{}.md", e.local_date));
        assert_eq!(mode(&day), 0o600);
        assert!(
            std::fs::read_to_string(&day)
                .unwrap()
                .contains("Ligne un.\n\nLigne deux, accentuée : forêt.")
        );
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(summary.folder.join("journal.json")).unwrap())
                .unwrap();
        assert_eq!(json[0]["id"], e.id.to_string());
        assert_eq!(json[0]["scope"], "private_only");
        // A second export the same minute must not overwrite the first.
        assert!(c.export_library(&out).is_err());
    }

    /// The guided journal through the container, as the IPC commands call
    /// it, on an encrypted library. Without a chat model the follow-up is a
    /// built-in question.
    #[test]
    fn guided_sitting_without_a_model_saves_answers_and_falls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        assert!(
            !c.guided_warm_up(QuestionVoice::default()).unwrap(),
            "no chat model"
        );
        assert!(
            c.chat.foreground_held(),
            "memory extraction waits during a sitting"
        );
        let preview = c
            .guided_preview(None, None, "Brouillon.", QuestionVoice::default(), &|| false)
            .unwrap()
            .unwrap();
        assert_eq!(preview.origin.code(), "fallback:no_model");
        assert!(
            c.list_journal_day(None).unwrap().entries.is_empty(),
            "a preview stores nothing"
        );
        let opening = c.guided_question(None, &[]).unwrap();
        assert!(opening.ends_with('?'));
        let shown = ShownQuestion {
            text: opening.clone(),
            shown_at_ms: 0,
        };
        let saved = c
            .capture_guided_answer(None, Some(&shown), "Je me sens un peu dépassé.")
            .unwrap();
        let session = saved.session_id.unwrap();
        let f = c.guided_follow_up(session, QuestionVoice::default()).unwrap();
        assert_eq!(f.origin.code(), "fallback:no_model");
        let day = c.list_journal_day(None).unwrap();
        assert_eq!(day.entries.len(), 1);
        assert_eq!(day.entries[0].question.as_deref(), Some(opening.as_str()));
        c.guided_end();
        assert!(
            !c.chat.foreground_held(),
            "leaving the guided journal releases the model"
        );
        let after = c.remove_guided_question(saved.id).unwrap();
        assert_eq!(
            (after.question, after.text.as_str()),
            (None, "Je me sens un peu dépassé.")
        );
    }

    /// Same, with the real Qwen3.5-4B (skipped when `models/` lacks it).
    #[test]
    fn guided_sitting_with_the_real_model() {
        let Some(chat) = real_chat() else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host_full(
            tmp.path(),
            EmbedderChoice::Disabled,
            ChatChoice::Provided(chat),
        ))
        .unwrap();
        let mut question = c.guided_question(None, &[]).unwrap();
        let mut session = None;
        for answer in [
            "Je me sens un peu dépassé par tout ce qui se passe dans ma journée en ce moment",
            "Surtout le dossier pour le client, je dois le rendre vendredi.",
        ] {
            let shown = ShownQuestion {
                text: question.clone(),
                shown_at_ms: 0,
            };
            let saved = c.capture_guided_answer(session, Some(&shown), answer).unwrap();
            session = saved.session_id;
            let started = std::time::Instant::now();
            let f = c
                .guided_follow_up(session.unwrap(), QuestionVoice::default())
                .unwrap();
            eprintln!(
                "Q: {question}\nA: {answer}\n-> [{} {} ms] {}\n",
                f.origin.code(),
                started.elapsed().as_millis(),
                f.question
            );
            assert!(f.question.ends_with('?'));
            question = f.question;
        }
        let day = c.list_journal_day(None).unwrap();
        assert_eq!(day.entries.len(), 2);
        assert!(day.entries.iter().all(|e| e.question.is_some()));
    }
}
