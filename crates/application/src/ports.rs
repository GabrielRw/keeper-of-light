//! Outbound ports used by the journal use cases (ARCHITECTURE.md §6).
//!
//! Ports are synchronous: storage is local and fast, and callers that must
//! not block (the Tauri host) run use cases on a blocking thread.

use pai_domain::dates::{DateMention, DateRange};
use pai_domain::ids::{
    AgentMessageId, CandidateId, ClaimId, ConversationId, JournalEntryId, JournalSessionId, NoteId,
    SegmentId, SourceId, TrialId, WritingProfileId, WritingSampleId,
};
use pai_domain::journal::{CapturedEntry, JournalEntry};
use pai_domain::memory::{Candidate, Claim, EvidenceSpan, RawCandidate, ReviewStatus};
use pai_domain::note::{NoteChanges, NoteInput, ReferenceNote};
use pai_domain::privacy::{Authorship, PrivacyScope};
use pai_domain::search::{ScopeFilter, SearchQuery};
use pai_domain::source::ContentHash;
use pai_domain::style::{ImportedSample, StyleLabel, WritingProfile, WritingSample};
use pai_domain::style_eval::{Arm, ArmJudgment, TestCase, Trial};
use pai_domain::style_profile::{ObservationKey, ObservationOverride};
use pai_domain::time::{LocalDate, Timestamp};
use thiserror::Error;
use uuid::Uuid;

/// Failures any repository can report. Messages must not contain user content.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum RepoError {
    /// Storage is unreachable: missing volume, locked file, wrong key.
    #[error("{0}")]
    Unavailable(String),
    /// Stored data is not what the schema promises.
    #[error("{0}")]
    Corrupt(String),
    /// A write would overwrite or duplicate an existing record.
    #[error("{0}")]
    Conflict(String),
}

/// Port: current time with the user's UTC offset.
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}

/// Port: new unique ids (UUID v7 in production, sequential in tests).
pub trait IdGenerator: Send + Sync {
    fn new_id(&self) -> Uuid;
}

/// A stored journal entry together with its original text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntryRecord {
    pub entry: JournalEntry,
    /// Exactly what the user wrote.
    pub text: String,
    pub author: Authorship,
    /// The AI-authored question a guided answer responds to (ADR 0008).
    /// Never part of `text`, never indexed or extracted.
    pub question: Option<String>,
}

/// How many entries exist on one day (for the day picker).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DaySummary {
    pub date: LocalDate,
    pub entry_count: u32,
}

/// Which part of the library a calendar item comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CalendarSource {
    /// A journal entry, on the day it was written.
    Journal,
    /// An agent conversation, on each day it has messages.
    Chat,
    /// An approved memory, on the day its evidence was written (`as_of`).
    Memory,
    /// A memory candidate waiting for review, on the day of its source entry.
    Review,
    /// A Style Studio writing sample, on the day it was written (or imported).
    Sample,
    /// A past day an entry mentions ("samedi dernier"), on that day (ADR 0010).
    Mentioned,
    /// A future day an entry mentions ("dentiste jeudi"), on that day.
    Upcoming,
}

/// One thing that happened on a day, for the read-only calendar.
/// The day uses the row's own UTC offset, like the journal does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarItem {
    pub source: CalendarSource,
    pub date: LocalDate,
    /// The earliest moment on that day.
    pub at: Timestamp,
    /// Entry, conversation, claim, candidate or writing-sample id (the
    /// mentioning entry, for mentioned and upcoming days).
    pub id: Uuid,
    /// What labels it: the start of an entry, a chat title, a memory
    /// statement, a sample title. Shortened by the use case.
    pub text: String,
    /// Who may use it, for entries and samples (the only ones with a source row).
    pub scope: Option<PrivacyScope>,
    /// For memories and candidates.
    pub memory_kind: Option<pai_domain::memory::MemoryKind>,
    /// The guided-journal sitting an entry belongs to.
    pub session: Option<JournalSessionId>,
    /// Messages on that day, for chats; 1 otherwise.
    pub count: u32,
    /// A memory replaced by a newer one.
    pub superseded: bool,
    /// For mentioned and upcoming days: the day the entry was written.
    pub written_on: Option<LocalDate>,
}

/// Port: date-bucketed reads across the library. Read-only.
pub trait CalendarRepository: Send + Sync {
    /// Everything dated from `from` to `to` (inclusive), ordered by day then time.
    fn calendar_items(&self, from: LocalDate, to: LocalDate) -> Result<Vec<CalendarItem>, RepoError>;
}

/// One journal entry's own words, for the date resolver (ADR 0010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateWork {
    pub source_id: SourceId,
    /// Segment 0: the user's text, never an AI-authored question.
    pub segment_id: SegmentId,
    pub text: String,
    /// The anchor: the day the entry was written.
    pub written_on: LocalDate,
}

/// A journal entry found by date: written in a range, or mentioning a day in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatedEntry {
    pub entry_id: JournalEntryId,
    pub written_on: LocalDate,
    pub written_in_range: bool,
    /// Its mentions that fall in the range (and are at least as precise).
    pub mentions_in_range: u32,
}

/// Port: the derived index of dates mentioned in entries (ADR 0010). It
/// stores byte spans, never text; forgetting a source erases its rows.
pub trait DateMentionRepository: Send + Sync {
    /// Entries not yet resolved by `resolver_id`, oldest first.
    fn pending_date_work(&self, resolver_id: &str, limit: u32) -> Result<Vec<DateWork>, RepoError>;
    /// Replace the source's mentions and mark it done for `resolver_id`, atomically.
    fn record_date_mentions(
        &self,
        source_id: SourceId,
        segment_id: SegmentId,
        resolver_id: &str,
        mentions: &[DateMention],
        at: Timestamp,
    ) -> Result<(), RepoError>;
    /// Entries written in `range` or mentioning a day inside it, within `scopes`.
    fn entries_for_range(
        &self,
        range: DateRange,
        scopes: &ScopeFilter,
        limit: u32,
    ) -> Result<Vec<DatedEntry>, RepoError>;
}

/// Port: journal persistence.
pub trait JournalRepository: Send + Sync {
    /// Store all records of one capture atomically: all or nothing.
    /// Saving ids that already exist is a [`RepoError::Conflict`] and changes nothing.
    fn save_capture(&self, capture: &CapturedEntry) -> Result<(), RepoError>;

    fn get_entry(&self, id: JournalEntryId) -> Result<Option<JournalEntryRecord>, RepoError>;

    /// Entries written on `date` (user's local day), oldest first.
    fn list_by_date(&self, date: LocalDate) -> Result<Vec<JournalEntryRecord>, RepoError>;

    /// Days that have entries, newest first, at most `limit`.
    fn list_days(&self, limit: u32) -> Result<Vec<DaySummary>, RepoError>;

    /// Set who may use a source and everything derived from it. Scope is
    /// stored once, so every index sees the change immediately.
    /// Returns `false` if the source does not exist.
    fn set_source_scope(&self, id: SourceId, scope: PrivacyScope) -> Result<bool, RepoError>;

    /// Permanently erase a source and everything derived from it (segments,
    /// chunks, keyword index, vectors, journal rows) in one transaction.
    /// Returns `false` if the source does not exist.
    fn forget_source(&self, id: SourceId) -> Result<bool, RepoError>;

    /// Replace an edited entry, in one transaction: save `capture` and erase
    /// source `old` with everything derived from it, exactly as
    /// [`Self::forget_source`] does. Segments stay immutable provenance: an
    /// edit is a new capture, never a rewrite of the old text.
    /// Returns `false` (and saves nothing) if `old` does not exist.
    fn replace_capture(&self, old: SourceId, capture: &CapturedEntry) -> Result<bool, RepoError>;

    /// Entries of one guided-journal sitting, oldest first.
    fn list_session(&self, session: JournalSessionId) -> Result<Vec<JournalEntryRecord>, RepoError>;

    /// Erase the question stored with a guided answer; the answer stays.
    /// Returns `false` if the entry does not exist or has no question.
    fn remove_question(&self, entry: JournalEntryId) -> Result<bool, RepoError>;
}

/// Outcome of an audited operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditOutcome {
    Succeeded,
    Failed,
}

/// A privacy-relevant event. Never holds personal content, only ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub operation: &'static str,
    pub target: String,
    pub at: Timestamp,
    pub outcome: AuditOutcome,
}

/// Port: local audit log (PRIVACY_AND_SECURITY.md §12).
pub trait AuditEventSink: Send + Sync {
    fn record(&self, event: AuditEvent) -> Result<(), RepoError>;
}

/// A 256-bit library encryption key. Not `Debug`/`Display` on purpose.
#[derive(Clone, PartialEq, Eq)]
pub struct LibraryKey([u8; 32]);

impl LibraryKey {
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl std::fmt::Debug for LibraryKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LibraryKey(<redacted>)")
    }
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum KeyStoreError {
    #[error("key store unavailable: {0}")]
    Unavailable(String),
    #[error("stored key is malformed")]
    Malformed,
}

/// Port: where the library key lives (macOS Keychain in production).
pub trait KeyStore: Send + Sync {
    fn load(&self, key_id: &str) -> Result<Option<LibraryKey>, KeyStoreError>;
    /// Save a new key. Never overwrites an existing one.
    fn store(&self, key_id: &str, key: &LibraryKey) -> Result<(), KeyStoreError>;
    /// Overwrite the key. Only for restoring from a recovery code, after the
    /// code has been proven to unlock the library.
    fn replace(&self, key_id: &str, key: &LibraryKey) -> Result<(), KeyStoreError>;
}

// ---------- search (M2) ----------

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum ModelError {
    /// The model file is missing, unverified or failed to load.
    #[error("{0}")]
    Unavailable(String),
    /// The model ran but could not process this input.
    #[error("{0}")]
    Failed(String),
    /// The prompt is longer than the model's context allows.
    #[error("{0}")]
    TooLong(String),
}

/// Port: turns text into vectors whose cosine similarity reflects meaning.
///
/// Vectors are L2-normalised. Documents and queries may be encoded
/// differently (some models want an instruction in front of queries).
pub trait EmbeddingModel: Send + Sync {
    /// Stable identifier, stored with every vector. A different id means the
    /// whole index must be rebuilt.
    fn model_id(&self) -> &str;
    fn dimensions(&self) -> usize;
    fn embed_document(&self, text: &str) -> Result<Vec<f32>, ModelError>;
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError>;
}

/// Storage-assigned integer id of a chunk: the key shared by the keyword
/// index and the vector index. Never reused after a chunk is erased.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkId(pub i64);

/// Part of a search snippet; `highlight` marks matched words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetPart {
    pub text: String,
    pub highlight: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeywordHit {
    pub chunk_id: ChunkId,
    pub entry_id: JournalEntryId,
    pub snippet: Vec<SnippetPart>,
    /// Relevance, higher is better (BM25 in the SQLite adapter). Only its
    /// order is meaningful across stores; score fusion also reads its size.
    pub score: f64,
}

/// Port: full-text search over chunks. Kept consistent at save time.
pub trait KeywordSearch: Send + Sync {
    /// Chunks containing any query term (accent-insensitive; words of 4+
    /// letters also as prefixes), best first: more and rarer matching terms
    /// rank higher. Scope filtering happens inside the query.
    fn search_keywords(
        &self,
        query: &SearchQuery,
        scopes: &ScopeFilter,
        limit: u32,
    ) -> Result<Vec<KeywordHit>, RepoError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingChunk {
    pub chunk_id: ChunkId,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VectorHit {
    pub chunk_id: ChunkId,
    pub entry_id: JournalEntryId,
    /// Cosine similarity in [-1, 1]; higher is closer.
    pub similarity: f32,
    /// The chunk's text, for a snippet.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexStats {
    /// Model whose vectors are stored, if any.
    pub model_id: Option<String>,
    pub indexed: u64,
    pub pending: u64,
}

/// Port: vectors for chunks, filled in the background.
///
/// What still needs a vector is derived from state (chunks without one for
/// the current model), so indexing resumes after a crash with no job table.
pub trait VectorIndex: Send + Sync {
    /// Declare the model whose vectors are stored. If another model's vectors
    /// exist, they are dropped and everything becomes pending again.
    fn use_model(&self, model_id: &str, dimensions: usize) -> Result<(), RepoError>;

    /// Chunks without a vector for the current model, oldest first.
    fn pending_chunks(&self, limit: u32) -> Result<Vec<PendingChunk>, RepoError>;

    /// Store vectors. Chunks erased in the meantime are skipped.
    /// Returns how many were stored.
    fn store_vectors(&self, vectors: &[(ChunkId, Vec<f32>)]) -> Result<u32, RepoError>;

    /// Nearest chunks to `query`, best first. Scope filtering happens inside
    /// the query, so `k` allowed results come back when they exist.
    fn nearest(&self, query: &[f32], scopes: &ScopeFilter, k: u32) -> Result<Vec<VectorHit>, RepoError>;

    fn stats(&self) -> Result<IndexStats, RepoError>;
}

// ---------- chat generation (M3) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::System,
            content: content.into(),
        }
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::User,
            content: content.into(),
        }
    }
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::Assistant,
            content: content.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerationOptions {
    pub max_tokens: u32,
    pub temperature: f32,
    pub seed: u32,
    /// Constrain the output to this GBNF grammar (root rule `root`), e.g. a
    /// JSON shape for structured extraction.
    pub grammar: Option<String>,
}

impl Default for GenerationOptions {
    fn default() -> Self {
        Self {
            max_tokens: 700,
            temperature: 0.6,
            seed: 42,
            grammar: None,
        }
    }
}

/// Returned by the streaming callback: keep going, or stop now (user cancel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControl {
    Continue,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GenerationStats {
    pub prompt_tokens: u32,
    /// Prompt tokens not read again: restored from the previous call's
    /// shared prefix.
    pub reused_prompt_tokens: u32,
    pub generated_tokens: u32,
    /// From submitting the prompt to the first generated text.
    pub time_to_first_token_ms: u32,
    pub total_ms: u32,
    /// `true` if the callback asked to stop before the model finished.
    pub stopped: bool,
}

/// Port: a local chat model. Synchronous with a streaming callback (2026-11-16
/// review): callers that must not block run it on a worker thread.
pub trait InferenceModel: Send + Sync {
    fn model_id(&self) -> &str;

    /// Stream the assistant's reply to `messages`. `on_text` receives text
    /// pieces as they are produced (always whole UTF-8 characters).
    fn generate(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
    ) -> Result<GenerationStats, ModelError>;

    /// `generate` for background work that must give way to the owner:
    /// `give_way` is asked before starting, while the call waits its turn and
    /// reads the prompt, and before each piece. Once it says `true` the call
    /// stops (`stopped` in the stats) and no more text arrives. A model that
    /// cannot be stopped while it reads keeps this default, which asks only
    /// before starting and before each piece.
    fn generate_yielding(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
        give_way: &dyn Fn() -> bool,
    ) -> Result<GenerationStats, ModelError> {
        if give_way() {
            return Ok(GenerationStats {
                stopped: true,
                ..GenerationStats::default()
            });
        }
        self.generate(messages, options, &mut |piece| {
            if give_way() {
                StreamControl::Stop
            } else {
                on_text(piece)
            }
        })
    }
}

// ---------- agent conversations (M3) ----------

/// A private conversation with the agent. Never part of the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    pub id: ConversationId,
    pub title: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRole {
    /// The user's question.
    User,
    /// AI-generated text. Never treated as the user's own writing.
    Assistant,
}

/// A journal entry given to the model for an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceRef {
    pub entry_id: JournalEntryId,
    pub source_id: SourceId,
    /// 1-based number shown to the model as `[n]`.
    pub number: u32,
    /// The answer cites it.
    pub cited: bool,
}

/// An approved memory given to the model for an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryRef {
    pub claim_id: ClaimId,
    /// 1-based number shown to the model as `[Mn]`.
    pub number: u32,
    pub cited: bool,
}

/// A reference note found for a question (ADR 0022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteRef {
    pub note_id: NoteId,
    /// 1-based; the model sees a given note as `[Nn]`. Listed ones come after.
    pub number: u32,
    /// Whether the model was given it. Otherwise it is only listed under the
    /// answer: a note the owner didn't say they wrote.
    pub given: bool,
    pub cited: bool,
}

/// A note ready to store: its id if it turns out to be new, and its passages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote {
    pub id: NoteId,
    pub hash: ContentHash,
    pub chunks: Vec<String>,
    pub input: NoteInput,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteHit {
    pub note_id: NoteId,
    pub similarity: f32,
    /// The passage's text.
    pub text: String,
}

/// Port: reference notes and their own search index (ADR 0022), apart from
/// the journal's so that notes can never change what journal search returns.
///
/// Erasing a note also erases the answers that were given it: they may
/// paraphrase it. Replacing its text keeps them: the note lives in another
/// app and is edited there all the time.
pub trait NoteRepository: Send + Sync {
    /// In one transaction. A note whose path is new and whose hash equals
    /// that of a note in `missing` is that note, moved. A note whose text is
    /// unchanged keeps its vectors; author and date are refreshed.
    fn save_notes(
        &self,
        plugin: &str,
        notes: &[NewNote],
        missing: &[String],
    ) -> Result<NoteChanges, RepoError>;
    /// Paths of one plugin's notes, sorted.
    fn note_paths(&self, plugin: &str) -> Result<Vec<String>, RepoError>;
    /// Erase one plugin's notes at `paths`. Returns how many there were.
    fn delete_notes(&self, plugin: &str, paths: &[String]) -> Result<u32, RepoError>;
    fn get_note(&self, id: NoteId) -> Result<Option<ReferenceNote>, RepoError>;
    /// Notes with a passage containing any query term, best passage first;
    /// a note may repeat.
    fn search_note_words(&self, query: &SearchQuery, limit: u32) -> Result<Vec<NoteId>, RepoError>;
    /// Same meaning as in [`VectorIndex`].
    fn use_note_model(&self, model_id: &str, dimensions: usize) -> Result<(), RepoError>;
    fn pending_note_chunks(&self, limit: u32) -> Result<Vec<PendingChunk>, RepoError>;
    fn pending_note_count(&self) -> Result<u64, RepoError>;
    fn store_note_vectors(&self, vectors: &[(ChunkId, Vec<f32>)]) -> Result<u32, RepoError>;
    fn nearest_notes(&self, query: &[f32], k: u32) -> Result<Vec<NoteHit>, RepoError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMessage {
    pub id: AgentMessageId,
    pub conversation_id: ConversationId,
    pub role: AgentRole,
    pub content: String,
    pub created_at: Timestamp,
    /// Assistant messages: the entries it was given, in prompt order.
    pub evidence: Vec<EvidenceRef>,
    /// Assistant messages: the approved memories it was given (`[Mn]`).
    pub memories: Vec<MemoryRef>,
    /// Assistant messages: the reference notes it was given (`[Nn]`).
    pub notes: Vec<NoteRef>,
    /// Assistant messages: which model produced it and how.
    pub generation: Option<(String, GenerationStats)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationSummary {
    pub conversation: Conversation,
    pub message_count: u32,
    pub last_message_at: Timestamp,
}

/// Port: agent conversations, stored apart from the journal.
///
/// Forgetting a journal source (`JournalRepository::forget_source`) must also
/// erase every assistant message that was given that source as evidence (or a
/// memory derived from it): such an answer may quote or paraphrase it.
/// Forgetting a memory erases the answers that were given it.
pub trait ConversationRepository: Send + Sync {
    fn create_conversation(&self, conversation: &Conversation) -> Result<(), RepoError>;
    fn append_message(&self, message: &AgentMessage) -> Result<(), RepoError>;
    /// Most recently active first.
    fn list_conversations(&self, limit: u32) -> Result<Vec<ConversationSummary>, RepoError>;
    /// Messages oldest first; `None` if the conversation does not exist.
    fn get_messages(&self, id: ConversationId) -> Result<Option<Vec<AgentMessage>>, RepoError>;
    /// Erase a conversation and its messages. `false` if it did not exist.
    fn delete_conversation(&self, id: ConversationId) -> Result<bool, RepoError>;
}

/// An entry a premise check named, for or against the claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckedEntry {
    pub entry_id: JournalEntryId,
    pub source_id: SourceId,
}

/// What a question took for granted about the owner and which of the
/// answer's entries show it or go against it (`pai_domain::premise`). Kept
/// for the Patterns page; never given to the answer model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPremiseCheck {
    /// The answer whose entries were checked.
    pub answer_id: AgentMessageId,
    pub claim: String,
    /// Never [`pai_domain::premise::Verdict::NoClaim`]: those are not kept.
    pub verdict: pai_domain::premise::Verdict,
    pub supporting: Vec<CheckedEntry>,
    pub opposing: Vec<CheckedEntry>,
    pub model_id: String,
    pub checked_at: Timestamp,
}

/// A kept check with the question it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PremiseCheckRecord {
    pub check: StoredPremiseCheck,
    pub conversation_id: ConversationId,
    pub question: String,
    pub asked_at: Timestamp,
}

/// Port: premise checks. Deleting the answer (its conversation, or a source
/// or memory it was given) deletes its check.
pub trait PremiseCheckRepository: Send + Sync {
    /// Keeps a check; a second check of the same answer replaces the first.
    fn save_premise_check(&self, check: &StoredPremiseCheck) -> Result<(), RepoError>;
    /// Newest first.
    fn list_premise_checks(&self, limit: u32) -> Result<Vec<PremiseCheckRecord>, RepoError>;
}

// ---------- documents (ADR 0009) ----------

/// Why a document's text could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DocumentError {
    /// Not a PDF, or a damaged one.
    #[error("not a readable PDF")]
    Unreadable,
    /// The PDF needs a password.
    #[error("the PDF is protected by a password")]
    Encrypted,
}

/// Port: reads the text layer of a PDF, on this Mac only (no network, no
/// cloud service, no text recognition). Pages are separated by a blank line.
/// A scan returns little or no text; the use case decides what that means.
pub trait PdfTextReader: Send + Sync {
    fn pdf_text(&self, bytes: &[u8]) -> Result<String, DocumentError>;
}

// ---------- memories (M4) ----------

/// Port: proposes memories from one journal entry (the local chat model with
/// a JSON grammar in production). Output is unvalidated: the use case checks
/// every quote against the entry.
pub trait MemoryExtractor: Send + Sync {
    /// Model and prompt version. A new id makes every entry pending again.
    fn extractor_id(&self) -> &str;
    fn extract(&self, text: &str, written_at: Timestamp) -> Result<Vec<RawCandidate>, ModelError>;
}

/// One entry waiting for consolidation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidationWork {
    pub source_id: SourceId,
    pub segment_id: SegmentId,
    pub text: String,
    pub written_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConsolidationStats {
    /// Entries not yet consolidated by the current extractor.
    pub pending_sources: u64,
    /// Entries whose extraction failed too often (not retried automatically).
    pub failed_sources: u64,
    pub candidates_waiting: u64,
    pub last_run_at: Option<Timestamp>,
}

/// An approved memory plus its embedding (for similarity and retrieval).
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimVector {
    pub claim_id: ClaimId,
    pub vector: Vec<f32>,
}

/// Port: consolidation state, candidates and approved memories.
///
/// Forgetting a source (`JournalRepository::forget_source`) must also erase
/// its candidates, every memory with evidence from it, and agent answers that
/// used those memories.
pub trait MemoryRepository: Send + Sync {
    /// Entries not yet processed by `extractor_id` (or failed fewer than
    /// `max_attempts` times), oldest first.
    fn pending_sources(
        &self,
        extractor_id: &str,
        max_attempts: u32,
        limit: u32,
    ) -> Result<Vec<ConsolidationWork>, RepoError>;

    /// Record one entry's extraction atomically: its new candidates and its
    /// job state. `Err(message)` records a failed attempt instead.
    fn record_extraction(
        &self,
        source_id: SourceId,
        extractor_id: &str,
        result: Result<&[Candidate], &str>,
        at: Timestamp,
    ) -> Result<(), RepoError>;

    fn consolidation_stats(
        &self,
        extractor_id: &str,
        max_attempts: u32,
    ) -> Result<ConsolidationStats, RepoError>;

    /// Candidates with this status, oldest first.
    fn list_candidates(&self, status: ReviewStatus, limit: u32) -> Result<Vec<Candidate>, RepoError>;
    fn get_candidate(&self, id: CandidateId) -> Result<Option<Candidate>, RepoError>;
    /// Every candidate (any status) proposed from this source: for de-duplication
    /// and to keep rejected ones rejected.
    fn candidates_for_source(&self, source_id: SourceId) -> Result<Vec<Candidate>, RepoError>;
    fn reject_candidate(&self, id: CandidateId, at: Timestamp) -> Result<bool, RepoError>;

    /// Store a new memory from a candidate (marked approved), atomically.
    fn approve_as_new(&self, candidate: CandidateId, claim: &Claim) -> Result<(), RepoError>;
    /// Add the candidate's evidence to an existing memory (marked approved).
    fn approve_as_same(
        &self,
        candidate: CandidateId,
        claim: ClaimId,
        evidence: &EvidenceSpan,
        at: Timestamp,
    ) -> Result<(), RepoError>;
    /// Store `newer` and mark `older` as superseded by it (kept, not erased).
    fn approve_as_update(
        &self,
        candidate: CandidateId,
        older: ClaimId,
        newer: &Claim,
    ) -> Result<(), RepoError>;

    /// Current memories (and, if asked, the superseded ones), newest first.
    fn list_claims(&self, include_superseded: bool, limit: u32) -> Result<Vec<Claim>, RepoError>;
    fn get_claim(&self, id: ClaimId) -> Result<Option<Claim>, RepoError>;
    /// Vectors of current (not superseded) memories made with `model_id`.
    /// Memories without one are embedded lazily by the use cases.
    fn claim_vectors(&self, model_id: &str) -> Result<Vec<ClaimVector>, RepoError>;
    fn set_claim_vector(&self, id: ClaimId, model_id: &str, vector: &[f32]) -> Result<(), RepoError>;
    /// The user forgets a memory: erased, with agent answers that used it.
    fn forget_claim(&self, id: ClaimId) -> Result<bool, RepoError>;
    /// The user checked a memory marked for review and keeps it with
    /// `statement`: it returns to answers and is embedded again.
    fn confirm_claim(&self, id: ClaimId, statement: &str) -> Result<bool, RepoError>;
}

// ---------- Style Studio (ADR 0006) ----------

/// A stored writing sample with its exact text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingSampleRecord {
    pub sample: WritingSample,
    pub text: String,
}

/// A sample for lists: no full text, just a one-line preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingSampleSummary {
    pub sample: WritingSample,
    /// [`pai_domain::style::preview`] of the text.
    pub preview: String,
    pub char_count: u32,
}

/// Which samples to list by label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelFilter {
    #[default]
    Any,
    Unlabelled,
    Is(StyleLabel),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SampleFilter {
    /// `None` lists the samples of every profile.
    pub profile: Option<WritingProfileId>,
    /// `None` lists every authorship.
    pub authorship: Option<Authorship>,
    pub label: LabelFilter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SampleCounts {
    pub total: u32,
    /// Authorship `unknown`: the owner has not said who wrote them.
    pub needs_review: u32,
    /// Usable as the profile's style: authorship `user`, or a bundled demo
    /// sample in a demo profile (ADR 0012).
    pub style_eligible: u32,
}

/// Port: writing samples. Each sample is a library source of kind
/// `writing_sample` (one segment) plus its sample record.
pub trait StyleRepository: Send + Sync {
    /// Store all records of one sample atomically. An existing id, or a
    /// sample with the same content hash, is a [`RepoError::Conflict`] and
    /// changes nothing.
    fn save_sample(&self, sample: &ImportedSample) -> Result<(), RepoError>;

    /// The sample whose text has this hash, if any.
    fn sample_with_hash(&self, hash: &ContentHash) -> Result<Option<WritingSampleId>, RepoError>;

    fn get_sample(&self, id: WritingSampleId) -> Result<Option<WritingSampleRecord>, RepoError>;

    /// Matching samples, most recently imported first (then by title), at most `limit`.
    fn list_samples(&self, filter: &SampleFilter, limit: u32)
    -> Result<Vec<WritingSampleSummary>, RepoError>;

    /// Counts of one profile's samples, or of all with `None`.
    fn sample_counts(&self, profile: Option<WritingProfileId>) -> Result<SampleCounts, RepoError>;

    /// Set who wrote it, on the sample, its source and its segment.
    /// Returns `false` if the sample does not exist.
    fn set_sample_authorship(&self, id: WritingSampleId, authorship: Authorship) -> Result<bool, RepoError>;

    /// Returns `false` if the sample does not exist.
    fn set_sample_label(&self, id: WritingSampleId, label: Option<StyleLabel>) -> Result<bool, RepoError>;

    /// Set who may use a sample (on its source, the one copy of the scope).
    /// Callers enforce that only the owner widens it (privacy rule 2).
    /// Returns `false` if the sample does not exist.
    fn set_sample_scope(&self, id: WritingSampleId, scope: PrivacyScope) -> Result<bool, RepoError>;

    /// Permanently erase the sample and its source in one transaction
    /// (its vectors go with it). Returns `false` if the sample does not exist.
    fn delete_sample(&self, id: WritingSampleId) -> Result<bool, RepoError>;

    // ----- slice 2: profiles and example retrieval -----

    /// Style-eligible samples of one context: authorship `user`, this label,
    /// scope allowed by `scopes`, and **not a held-out test sample**
    /// (ADR 0007 §2). Filtered inside the query. Oldest first.
    fn eligible_samples(
        &self,
        profile: WritingProfileId,
        label: StyleLabel,
        scopes: &ScopeFilter,
    ) -> Result<Vec<WritingSampleRecord>, RepoError>;

    /// Stored vectors made with `model_id` of the style-eligible samples of
    /// one context. Samples without one are embedded by the use case.
    fn sample_vectors(
        &self,
        model_id: &str,
        profile: WritingProfileId,
        label: StyleLabel,
    ) -> Result<Vec<(WritingSampleId, Vec<f32>)>, RepoError>;

    /// Store (or replace) a sample's vector for `model_id`.
    /// Returns `false` if the sample was deleted in the meantime.
    fn set_sample_vector(
        &self,
        id: WritingSampleId,
        model_id: &str,
        vector: &[f32],
    ) -> Result<bool, RepoError>;

    /// Writing profiles, oldest first, each with its number of samples.
    /// There is always at least the default one ("Me").
    fn list_profiles(&self) -> Result<Vec<(WritingProfile, u32)>, RepoError>;

    /// Store a new profile. A name already used (ignoring case), or a demo
    /// key already used, is a [`RepoError::Conflict`].
    fn create_profile(&self, profile: &WritingProfile) -> Result<(), RepoError>;

    /// Permanently erase every demo profile and the samples it holds, in one
    /// transaction, with the same erase as deleting a sample (ADR 0012).
    /// Returns how many profiles were removed.
    fn remove_demo_profiles(&self) -> Result<u32, RepoError>;

    /// The owner's overrides for one profile, by key.
    fn observation_overrides(
        &self,
        label: StyleLabel,
    ) -> Result<Vec<(ObservationKey, ObservationOverride)>, RepoError>;

    /// Set or (with `None`) remove an override.
    fn set_observation_override(
        &self,
        label: StyleLabel,
        key: &ObservationKey,
        value: Option<&ObservationOverride>,
        at: Timestamp,
    ) -> Result<(), RepoError>;
}

// ---------- Style drafting and the blind test (ADR 0007) ----------

/// Port: held-out test samples and blind trials.
///
/// A test case belongs to a writing sample; deleting the sample deletes its
/// test case and trials. Test samples are excluded from
/// [`StyleRepository::eligible_samples`].
pub trait StyleEvalRepository: Send + Sync {
    /// Mark a sample as a test sample (or replace its brief).
    /// Returns `false` if the sample does not exist.
    fn set_test_case(&self, case: &TestCase) -> Result<bool, RepoError>;
    /// Un-mark it. Its trials are kept. `false` if it was not a test sample.
    fn remove_test_case(&self, sample: WritingSampleId) -> Result<bool, RepoError>;
    fn get_test_case(&self, sample: WritingSampleId) -> Result<Option<TestCase>, RepoError>;
    /// Test cases whose sample currently has this label, oldest first.
    fn list_test_cases(&self, label: StyleLabel) -> Result<Vec<TestCase>, RepoError>;

    /// Store a new trial with its drafts. An existing id is a conflict.
    fn save_trial(&self, trial: &Trial) -> Result<(), RepoError>;
    fn get_trial(&self, id: TrialId) -> Result<Option<Trial>, RepoError>;
    /// Trials of one context (the label at creation), newest first.
    fn list_trials(&self, label: StyleLabel) -> Result<Vec<Trial>, RepoError>;
    /// Store the owner's judgment and **erase the draft texts**, atomically.
    /// `false` if the trial does not exist or was already judged.
    fn record_judgment(
        &self,
        id: TrialId,
        judgments: &[(Arm, ArmJudgment)],
        at: Timestamp,
    ) -> Result<bool, RepoError>;
}

// ---------- dictation (ADR 0013) ----------

/// Port: a local speech-to-text model. Takes 16 kHz mono samples in
/// `[-1, 1]` (`pai_domain::speech`) and returns the words it heard.
///
/// The audio is only borrowed: no implementation may store or send it.
/// Synchronous; callers that must not block run it on a worker thread.
pub trait SpeechTranscriber: Send + Sync {
    /// Stable identifier of the model, for diagnostics.
    fn model_id(&self) -> &str;
    fn transcribe(&self, samples: &[f32]) -> Result<String, ModelError>;
}

// ---------- third-party plugins (ADR 0018) ----------

/// A package that was read and whose signature checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPackage {
    pub manifest: pai_domain::plugin::PluginManifest,
    /// SHA-256 of the whole archive, hex.
    pub sha256: String,
    pub files: u32,
    pub unpacked_bytes: u64,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum PluginError {
    #[error("this file is not a valid plugin package: {0}")]
    BadPackage(String),
    #[error("the plugin's signature does not match its files")]
    BadSignature,
    #[error("{0}")]
    InvalidManifest(pai_domain::plugin::PluginProblem),
    #[error("plugin not found")]
    NotFound,
    #[error("the plugin files could not be read or written: {0}")]
    Io(String),
    #[error("the plugin's logic failed: {0}")]
    Runtime(String),
}

/// Port: plugin packages on disk. Reads archives, checks signatures, keeps
/// the unpacked copy of each installed plugin. Never runs plugin code.
pub trait PluginPackages: Send + Sync {
    /// Read and verify an archive. Nothing is written.
    fn inspect(&self, archive: &[u8]) -> Result<PluginPackage, PluginError>;
    /// Make this verified archive the installed copy of its plugin.
    fn unpack(&self, archive: &[u8]) -> Result<(), PluginError>;
    fn remove(&self, id: &str) -> Result<(), PluginError>;
    /// The installed plugin's manifest.
    fn manifest(&self, id: &str) -> Result<pai_domain::plugin::PluginManifest, PluginError>;
    /// A file of the installed plugin. `path` was checked by the caller.
    fn read_file(&self, id: &str, path: &str) -> Result<Vec<u8>, PluginError>;
}

/// What the library keeps about an installed plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRecord {
    pub id: String,
    pub version: String,
    /// The author key pinned at first install.
    pub key: String,
    pub granted: Vec<pai_domain::plugin::Permission>,
    pub installed_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Port: installed plugins and each plugin's own key-value data, in the
/// encrypted library.
pub trait PluginRepository: Send + Sync {
    fn plugins(&self) -> Result<Vec<PluginRecord>, RepoError>;
    fn plugin(&self, id: &str) -> Result<Option<PluginRecord>, RepoError>;
    /// Insert or replace.
    fn save_plugin(&self, record: &PluginRecord) -> Result<(), RepoError>;
    /// Remove the plugin and all its data.
    fn delete_plugin(&self, id: &str) -> Result<(), RepoError>;
    fn storage_get(&self, id: &str, key: &str) -> Result<Option<String>, RepoError>;
    fn storage_set(&self, id: &str, key: &str, value: &str) -> Result<(), RepoError>;
    fn storage_delete(&self, id: &str, key: &str) -> Result<(), RepoError>;
    /// Keys starting with `prefix`, sorted.
    fn storage_keys(&self, id: &str, prefix: &str) -> Result<Vec<String>, RepoError>;
    fn storage_count(&self, id: &str) -> Result<usize, RepoError>;
}

/// What a running plugin calls back into (implemented by the gate).
pub trait PluginHost {
    fn call(
        &self,
        call: pai_domain::plugin::HostCall,
    ) -> Result<pai_domain::plugin::HostReply, pai_domain::plugin::HostCallError>;
}

/// Port: runs a plugin's WebAssembly logic in a sandbox (no files, no
/// network, bounded time and memory). Its only way out is `host`.
pub trait PluginRuntime: Send + Sync {
    fn run(
        &self,
        wasm: &[u8],
        function: &str,
        input: &str,
        host: &dyn PluginHost,
    ) -> Result<String, PluginError>;
}

// ---------- Questionnaire (ADR 0021) ----------

/// The owner's answers to the questionnaire, and when they gave them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerSheet {
    pub answers: pai_domain::questionnaire::Answers,
    pub answered_at: Timestamp,
}

/// A passage of an entry the owner chose to show beside one end of a trait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitExample {
    pub entry_id: JournalEntryId,
    pub factor: pai_domain::questionnaire::Factor,
    /// Beside the high end of the trait, or the low one.
    pub high: bool,
    /// Exact text of the entry.
    pub quote: String,
}

/// Port: the questionnaire and the owner's examples. Only the Map reads it;
/// nothing here is ever given to a model. Editing or forgetting an entry
/// removes its examples.
pub trait QuestionnaireRepository: Send + Sync {
    /// Keep the sheet, replacing the one before.
    fn save_sheet(&self, sheet: &AnswerSheet) -> Result<(), RepoError>;
    fn sheet(&self) -> Result<Option<AnswerSheet>, RepoError>;
    /// Erase the sheet and every example.
    fn delete_sheet(&self) -> Result<(), RepoError>;
    /// The same passage of a trait again only changes its end.
    fn add_example(&self, example: &TraitExample) -> Result<(), RepoError>;
    /// Returns `false` if there is no such example.
    fn remove_example(&self, example: &TraitExample) -> Result<bool, RepoError>;
    /// Oldest entry first.
    fn examples(&self) -> Result<Vec<TraitExample>, RepoError>;
}

// ---------- inference graph (ADR 0019, experimental) ----------

/// One change to a proposition's review or retraction, kept as history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RevisionRecord {
    pub at: Timestamp,
    pub review: pai_domain::inference::Review,
    pub retracted: bool,
}

/// Port: the persistent inference graph (ADR 0019). Writes are validated by
/// the domain graph before they reach this port.
pub trait InferenceGraphRepository: Send + Sync {
    /// The whole graph (one person's statements: small).
    fn load_graph(&self) -> Result<pai_domain::inference::InferenceGraph, RepoError>;

    /// Store a proposition, with an `added` revision at `at`.
    fn add_proposition(
        &self,
        proposition: &pai_domain::inference::Proposition,
        at: Timestamp,
    ) -> Result<(), RepoError>;

    fn add_inference(&self, inference: &pai_domain::inference::Inference) -> Result<(), RepoError>;

    fn add_conflict(
        &self,
        a: pai_domain::ids::PropositionId,
        b: pai_domain::ids::PropositionId,
    ) -> Result<(), RepoError>;

    /// Set a proposition's review and retraction, appending a revision.
    fn record_revision(
        &self,
        id: pai_domain::ids::PropositionId,
        revision: RevisionRecord,
    ) -> Result<(), RepoError>;

    /// A proposition's revisions, oldest first.
    fn revisions(&self, id: pai_domain::ids::PropositionId) -> Result<Vec<RevisionRecord>, RepoError>;

    /// Erase a proposition and every proposition derived from it (their text
    /// was produced from it). Returns how many were erased.
    fn forget_proposition(&self, id: pai_domain::ids::PropositionId) -> Result<u32, RepoError>;
}
