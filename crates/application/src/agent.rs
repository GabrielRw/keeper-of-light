//! Agent use cases (M3): ask questions about your own journal.
//!
//! [`QueryPersonalAgent`]:
//! 1. validates the question and stores it in a private conversation,
//! 2. retrieves evidence (keyword + meaning search, all scopes: this is the
//!    user's private chat; owner decision 2026-11-16), plus the entries
//!    written on or mentioning the days the question names (ADR 0010),
//! 3. builds a grounded prompt (journal text fenced as data),
//! 4. streams the model's answer; if it used sources but cited none, a short
//!    constrained follow-up names them ("Sources : [3]"),
//! 5. stores the answer with the entries it was given and those it cited.

use std::collections::HashMap;

use pai_domain::agent::{
    AnswerWording, EvidenceEntry, Language, MAX_MEMORY_QUOTES, MemoryFact, MemoryQuote, NoteEvidence,
    Persona, Question, build_prompt, citation_repair, cited_entries, cited_memories, cited_notes,
    detect_language, parse_repair, with_notes,
};
use pai_domain::chunk::chunk_text;
use pai_domain::evidence::{PackTuning, Passage, keyword_scores, rank_passages, render_passages};
use pai_domain::ids::{AgentMessageId, ConversationId, JournalEntryId};
use pai_domain::inference::check_memory;
use pai_domain::memory::Claim;
use pai_domain::note::ReferenceNote;
use pai_domain::search::{ScopeFilter, SearchQuery};
use pai_domain::time::Timestamp;

use crate::AppError;
use crate::dates::{MAX_DATED_EVIDENCE, dated_entries, question_dates};
use crate::journal::JournalEntryView;
use crate::notes::{NoteView, RelevantNotes, relevant_notes};
use crate::ports::{
    AgentMessage, AgentRole, AuditEvent, AuditEventSink, AuditOutcome, ChatMessage, Clock, Conversation,
    ConversationRepository, ConversationSummary, DateMentionRepository, EmbeddingModel, EvidenceRef,
    GenerationOptions, GenerationStats, IdGenerator, InferenceModel, JournalRepository, KeywordSearch,
    MemoryRef, MemoryRepository, ModelError, NoteRef, NoteRepository, StreamControl, VectorIndex,
};
use crate::search::SearchPersonalLibrary;

/// Entries given to the model per question.
pub const MAX_EVIDENCE: u32 = 6;
/// Characters of journal text given per question. With the rules, three past
/// exchanges and a 700-token answer this stays inside the 4B's 8k window even
/// for French (~3 characters per token). Longer entries give their passages
/// most relevant to the question (see [`pack_evidence`]).
pub const EVIDENCE_CHARS: usize = 10_000;
/// Longest past question or answer kept in the history given to the model.
pub const HISTORY_CHARS: usize = 1_500;
/// Chunks fetched from the vector index to rank the passages of long entries.
const PASSAGE_POOL: u32 = 200;
/// Entries in all when the question names a date: up to
/// [`MAX_DATED_EVIDENCE`] by date, the rest from search.
pub const MAX_EVIDENCE_WITH_DATES: usize = 8;
/// Previous question/answer pairs kept for follow-up questions.
pub const HISTORY_EXCHANGES: usize = 3;
/// Approved memories given to the model per question.
pub const MAX_MEMORIES: usize = 5;
/// Memories below this similarity to the question are not given.
pub const MEMORY_MIN_SIMILARITY: f32 = 0.5;
/// Longest stored conversation title.
const TITLE_CHARS: usize = 60;

/// One entry shown to the user as a source of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceView {
    pub number: u32,
    pub entry: JournalEntryView,
}

/// One approved memory shown to the user as a source of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryView {
    pub number: u32,
    pub claim: Claim,
}

/// What the caller receives while an answer is produced.
#[derive(Debug)]
pub enum AgentEvent<'a> {
    /// The question is stored and these entries were retrieved.
    Started {
        conversation_id: ConversationId,
        question_id: AgentMessageId,
        evidence: &'a [EvidenceView],
        memories: &'a [MemoryView],
        notes: &'a [NoteView],
    },
    /// Next piece of the answer.
    Text(&'a str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentAnswer {
    pub conversation_id: ConversationId,
    pub question_id: AgentMessageId,
    pub answer_id: AgentMessageId,
    pub text: String,
    pub evidence: Vec<EvidenceView>,
    /// Numbers of the evidence entries the answer cites.
    pub cited: Vec<u32>,
    pub memories: Vec<MemoryView>,
    /// Numbers of the memories the answer cites (`[Mn]`).
    pub cited_memories: Vec<u32>,
    /// Notes by the owner that the model was given.
    pub notes: Vec<NoteView>,
    /// Notes by others that fit the question. The model never saw them.
    pub listed_notes: Vec<ReferenceNote>,
    /// Numbers of the notes the answer cites (`[Nn]`).
    pub cited_notes: Vec<u32>,
    pub model_id: String,
    pub stats: GenerationStats,
}

pub struct AgentDeps<'a> {
    pub journal: &'a dyn JournalRepository,
    pub keywords: &'a dyn KeywordSearch,
    pub vectors: &'a dyn VectorIndex,
    pub embedder: Option<&'a dyn EmbeddingModel>,
    pub chat: &'a dyn InferenceModel,
    pub conversations: &'a dyn ConversationRepository,
    /// Approved memories (M4); `None` before memories exist.
    pub memories: Option<&'a dyn MemoryRepository>,
    /// The index of dates mentioned in entries (ADR 0010); `None` to search
    /// by words and meaning only.
    pub dates: Option<&'a dyn DateMentionRepository>,
    /// Reference notes (ADR 0022); `None` to answer without them.
    pub notes: Option<&'a dyn NoteRepository>,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdGenerator,
    pub audit: &'a dyn AuditEventSink,
}

/// Answer in the owner's voice: one writing profile's samples of one context.
#[derive(Clone, Copy)]
pub struct Voice<'a> {
    pub samples: &'a dyn crate::ports::StyleRepository,
    pub profile: pai_domain::ids::WritingProfileId,
    pub label: pai_domain::style::StyleLabel,
}

/// Style examples given to the agent per answer.
const VOICE_EXAMPLES: u32 = 3;

pub struct QueryPersonalAgent<'a> {
    pub deps: AgentDeps<'a>,
    pub persona: Persona,
    pub options: GenerationOptions,
    /// `None`: the agent's own neutral voice.
    pub voice: Option<Voice<'a>>,
}

impl QueryPersonalAgent<'_> {
    /// The voice section of the prompt: the profile's samples of the chosen
    /// context that best fit the question. Finding them never fails the
    /// answer; without samples the agent keeps its own voice.
    fn voice_examples(&self, question: &str) -> Option<String> {
        let v = self.voice?;
        let topic: String = question
            .chars()
            .take(crate::style_profile::MAX_TOPIC_CHARS)
            .collect();
        let found = crate::style_profile::FindStyleExamples {
            repo: v.samples,
            embedder: self.deps.embedder,
            profile: v.profile,
        }
        .execute(&topic, v.label, VOICE_EXAMPLES, &ScopeFilter::all())
        .ok()?;
        let texts: Vec<String> = found
            .examples
            .iter()
            .filter_map(|e| v.samples.get_sample(e.sample.id).ok().flatten())
            .map(|r| r.text)
            .collect();
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        pai_domain::agent::voice_section(v.label, &refs)
    }

    pub fn execute(
        &self,
        conversation: Option<ConversationId>,
        question: &str,
        on_event: &mut dyn FnMut(AgentEvent<'_>) -> StreamControl,
    ) -> Result<AgentAnswer, AppError> {
        let d = &self.deps;
        let question = Question::parse(question)?;
        let now = d.clock.now();

        // 1. The conversation and its history.
        let (conversation_id, history) = match conversation {
            Some(id) => (id, d.conversations.get_messages(id)?.ok_or(AppError::NotFound)?),
            None => {
                let id = ConversationId::from_uuid(d.ids.new_id());
                d.conversations.create_conversation(&Conversation {
                    id,
                    title: title_of(question.as_str()),
                    created_at: now,
                })?;
                (id, Vec::new())
            }
        };
        let question_id = AgentMessageId::from_uuid(d.ids.new_id());
        d.conversations.append_message(&AgentMessage {
            id: question_id,
            conversation_id,
            role: AgentRole::User,
            content: question.as_str().to_owned(),
            created_at: now,
            evidence: Vec::new(),
            memories: Vec::new(),
            notes: Vec::new(),
            generation: None,
        })?;

        // 2. Evidence: the user's own private chat may use every scope.
        let results = SearchPersonalLibrary::new(d.journal, d.keywords, d.vectors, d.embedder).execute(
            question.as_str(),
            &ScopeFilter::all(),
            MAX_EVIDENCE,
        );
        let hits: Vec<JournalEntryId> = match results {
            Ok(r) => r.hits.into_iter().map(|h| h.entry.id).collect(),
            // A question with no searchable words still gets an answer.
            Err(AppError::InvalidInput(_)) => Vec::new(),
            Err(e) => return Err(e),
        };
        // 2b. Dates in the question ("last Saturday"), resolved against today
        // in Rust: entries written on or mentioning those days are always
        // given, next to the search hits (ADR 0010).
        let dated = match d.dates {
            Some(repo) => {
                let wanted = question_dates(question.as_str(), now.local_date());
                dated_entries(repo, &wanted, &ScopeFilter::all(), &hits, MAX_DATED_EVIDENCE)?
            }
            None => Vec::new(),
        };
        let mut ids: Vec<JournalEntryId> = dated.clone();
        let room = if dated.is_empty() {
            MAX_EVIDENCE as usize
        } else {
            MAX_EVIDENCE_WITH_DATES
        };
        for id in hits {
            if ids.len() >= room {
                break;
            }
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut records = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(record) = d.journal.get_entry(id)? {
                records.push(record);
            }
        }
        // Passages of the entries, by meaning (when search by meaning is
        // available) and keywords, for entries too long to give whole.
        let qv = d.embedder.and_then(|e| e.embed_query(question.as_str()).ok());
        let mut similarity: HashMap<String, f32> = HashMap::new();
        if let Some(qv) = &qv
            && !records.is_empty()
            && let Ok(near) = d.vectors.nearest(qv, &ScopeFilter::all(), PASSAGE_POOL)
        {
            for hit in near {
                if records.iter().any(|r| r.entry.id == hit.entry_id) {
                    similarity.entry(hit.text).or_insert(hit.similarity);
                }
            }
        }
        let terms: Vec<String> = SearchQuery::parse(question.as_str())
            .map(|q| q.terms().to_vec())
            .unwrap_or_default();
        let texts: Vec<&str> = records.iter().map(|r| r.text.as_str()).collect();
        // Entries that get no passage are left out, so numbers and citations
        // only cover what the model sees.
        let first = pack_evidence(&texts, &similarity, &terms, EVIDENCE_CHARS, false);
        let (records, first): (Vec<_>, Vec<String>) = records
            .into_iter()
            .zip(first)
            .filter(|(_, t)| !t.is_empty())
            .unzip();
        let texts: Vec<&str> = records.iter().map(|r| r.text.as_str()).collect();
        // Approved memories most similar to the question.
        let memories: Vec<MemoryView> = match (d.memories, d.embedder, &qv) {
            (Some(repo), Some(embedder), Some(v)) => {
                crate::memory::relevant_memories(repo, embedder, v, MEMORY_MIN_SIMILARITY, MAX_MEMORIES)?
                    .into_iter()
                    .enumerate()
                    .map(|(i, claim)| MemoryView {
                        number: i as u32 + 1,
                        claim,
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        let facts: Vec<MemoryFact> = memories
            .iter()
            .map(|m| memory_fact(&m.claim, d.clock.now()))
            .collect();

        // Notes kept from another app, on top of the journal's evidence.
        let RelevantNotes {
            given: mut notes,
            listed: listed_notes,
        } = match d.notes {
            Some(repo) => relevant_notes(repo, question.as_str(), qv.as_deref())?,
            None => RelevantNotes::default(),
        };

        // 3. Fit the evidence to the context. If the model still finds the
        // prompt too long (long history, many memories), the notes go first, then
        // it is tried once more with half the evidence and no history.
        let voice = self.voice_examples(question.as_str());
        let mut budget = EVIDENCE_CHARS;
        let mut with_history = true;
        let evidence: Vec<EvidenceView> = records
            .iter()
            .enumerate()
            .map(|(i, r)| EvidenceView {
                number: i as u32 + 1,
                entry: r.clone().into(),
            })
            .collect();
        // A stop requested here is honoured at the first piece of text.
        let _ = on_event(AgentEvent::Started {
            conversation_id,
            question_id,
            evidence: &evidence,
            memories: &memories,
            notes: &notes,
        });
        let (prompt_evidence, mut text, stats) = loop {
            // On the retry every entry keeps at least its best passage.
            let fitted = if budget == EVIDENCE_CHARS {
                first.clone()
            } else {
                pack_evidence(&texts, &similarity, &terms, budget, true)
            };
            let prompt_evidence: Vec<EvidenceEntry> = records
                .iter()
                .zip(fitted)
                .map(|(r, text)| EvidenceEntry {
                    entry_id: r.entry.id,
                    source_id: r.entry.source_id,
                    written_at: r.entry.created_at,
                    text,
                })
                .collect();
            let prompt = AnswerWording::for_model(d.chat.model_id()).apply(build_prompt(
                self.persona,
                now.local_date(),
                &facts,
                &prompt_evidence,
                &question,
            ));
            let prompt = with_notes(prompt, &note_evidence(&notes, now));
            let mut system = prompt.system;
            if let Some(section) = &voice {
                system.push_str(section);
            }
            let mut messages = vec![ChatMessage::system(system)];
            if with_history {
                for pair in recent_exchanges(&history) {
                    messages.push(ChatMessage::user(pair.0));
                    messages.push(ChatMessage::assistant(pair.1));
                }
            }
            messages.push(ChatMessage::user(prompt.user));

            // 4. Stream the answer.
            let mut text = String::new();
            let result = d.chat.generate(&messages, &self.options, &mut |piece| {
                text.push_str(piece);
                on_event(AgentEvent::Text(piece))
            });
            match result {
                Ok(stats) => break (prompt_evidence, text, stats),
                Err(ModelError::TooLong(_)) if !notes.is_empty() && text.is_empty() => notes.clear(),
                Err(ModelError::TooLong(_)) if with_history && text.is_empty() => {
                    budget /= 2;
                    with_history = false;
                }
                Err(e) => return Err(AppError::ModelUnavailable(e.to_string())),
            }
        };

        // 4b. The 4B model sometimes answers from the sources without citing
        // them. Ask which ones it used; the grammar allows only given ids.
        let uncited = cited_entries(&text, evidence.len()).is_empty()
            && cited_memories(&text, memories.len()).is_empty()
            && cited_notes(&text, notes.len()).is_empty();
        if uncited
            && !stats.stopped
            && let Some(repair) =
                citation_repair(&text, &facts, &prompt_evidence, &note_evidence(&notes, now))
        {
            let mut reply = String::new();
            let options = GenerationOptions {
                max_tokens: 24,
                temperature: 0.0,
                seed: self.options.seed,
                grammar: Some(repair.grammar),
            };
            let asked = d.chat.generate(
                &[
                    ChatMessage::system(repair.prompt.system),
                    ChatMessage::user(repair.prompt.user),
                ],
                &options,
                &mut |piece| {
                    reply.push_str(piece);
                    StreamControl::Continue
                },
            );
            let ids = if asked.is_ok() {
                parse_repair(&reply)
            } else {
                Vec::new()
            };
            if !ids.is_empty() {
                let label = match detect_language(question.as_str()) {
                    Language::English => "Sources:",
                    Language::French => "Sources :",
                };
                let refs: String = ids.iter().map(|id| format!("[{id}]")).collect();
                let suffix = format!("\n\n{label} {refs}");
                on_event(AgentEvent::Text(&suffix));
                text.push_str(&suffix);
            }
        }

        // 5. Store the answer with its evidence and citations.
        let cited: Vec<u32> = cited_entries(&text, evidence.len())
            .into_iter()
            .map(|n| n as u32)
            .collect();
        let cited_mem: Vec<u32> = cited_memories(&text, memories.len())
            .into_iter()
            .map(|n| n as u32)
            .collect();
        let cited_note: Vec<u32> = cited_notes(&text, notes.len())
            .into_iter()
            .map(|n| n as u32)
            .collect();
        let answer_id = AgentMessageId::from_uuid(d.ids.new_id());
        d.conversations.append_message(&AgentMessage {
            id: answer_id,
            conversation_id,
            role: AgentRole::Assistant,
            content: text.clone(),
            created_at: d.clock.now(),
            evidence: prompt_evidence
                .iter()
                .zip(&evidence)
                .map(|(p, v)| EvidenceRef {
                    entry_id: p.entry_id,
                    source_id: p.source_id,
                    number: v.number,
                    cited: cited.contains(&v.number),
                })
                .collect(),
            memories: memories
                .iter()
                .map(|m| MemoryRef {
                    claim_id: m.claim.id,
                    number: m.number,
                    cited: cited_mem.contains(&m.number),
                })
                .collect(),
            notes: notes
                .iter()
                .map(|n| NoteRef {
                    note_id: n.note.id,
                    number: n.number,
                    given: true,
                    cited: cited_note.contains(&n.number),
                })
                .chain(
                    (notes.len() as u32 + 1..)
                        .zip(&listed_notes)
                        .map(|(number, n)| NoteRef {
                            note_id: n.id,
                            number,
                            given: false,
                            cited: false,
                        }),
                )
                .collect(),
            generation: Some((d.chat.model_id().to_owned(), stats)),
        })?;
        // Ids and counts only: never the question or the answer.
        let _ = d.audit.record(AuditEvent {
            operation: "agent.answer",
            target: format!("{answer_id} evidence={} cited={}", evidence.len(), cited.len()),
            at: d.clock.now(),
            outcome: AuditOutcome::Succeeded,
        });

        Ok(AgentAnswer {
            conversation_id,
            question_id,
            answer_id,
            text,
            evidence,
            cited,
            memories,
            cited_memories: cited_mem,
            notes,
            listed_notes,
            cited_notes: cited_note,
            model_id: d.chat.model_id().to_owned(),
            stats,
        })
    }
}

fn title_of(question: &str) -> String {
    let line = question.lines().next().unwrap_or(question).trim();
    if line.chars().count() <= TITLE_CHARS {
        return line.to_owned();
    }
    let cut: String = line.chars().take(TITLE_CHARS).collect();
    format!("{}…", cut.trim_end())
}

/// The last few complete question → answer pairs, oldest first.
fn recent_exchanges(history: &[AgentMessage]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for w in history.windows(2) {
        if w[0].role == AgentRole::User && w[1].role == AgentRole::Assistant {
            pairs.push((clip(&w[0].content), clip(&w[1].content)));
        }
    }
    let skip = pairs.len().saturating_sub(HISTORY_EXCHANGES);
    pairs.into_iter().skip(skip).collect()
}

/// A past question or answer, cut to [`HISTORY_CHARS`].
fn clip(text: &str) -> String {
    match text.char_indices().nth(HISTORY_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

pub struct ListConversations<'a> {
    pub conversations: &'a dyn ConversationRepository,
}

impl ListConversations<'_> {
    pub fn execute(&self, limit: u32) -> Result<Vec<ConversationSummary>, AppError> {
        Ok(self.conversations.list_conversations(limit.clamp(1, 500))?)
    }
}

pub struct GetConversation<'a> {
    pub conversations: &'a dyn ConversationRepository,
}

impl GetConversation<'_> {
    pub fn execute(&self, id: ConversationId) -> Result<Vec<AgentMessage>, AppError> {
        self.conversations.get_messages(id)?.ok_or(AppError::NotFound)
    }
}

/// Permanently erase a conversation (same "forget" meaning as for entries).
pub struct DeleteConversation<'a> {
    pub conversations: &'a dyn ConversationRepository,
}

impl DeleteConversation<'_> {
    pub fn execute(&self, id: ConversationId) -> Result<(), AppError> {
        if self.conversations.delete_conversation(id)? {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }
}

/// Fit entry `texts` into about `budget` characters: whole when they all fit,
/// else their passages most relevant to the question, ranked across entries
/// by meaning (`similarity` by chunk text; unknown chunks rank last) and
/// keywords (LongMemEval-S 2026-11-24: every answer turn in context for 0.56
/// of questions at 10,000 characters, against 0.37 for per-entry
/// round-robin by meaning). An entry may get nothing, unless
/// `every_entry` asks for each entry's best passage first.
pub(crate) fn pack_evidence(
    texts: &[&str],
    similarity: &HashMap<String, f32>,
    terms: &[String],
    budget: usize,
    every_entry: bool,
) -> Vec<String> {
    let total: usize = texts.iter().map(|t| t.chars().count()).sum();
    if total <= budget {
        return texts.iter().map(|t| (*t).to_owned()).collect();
    }
    let chunks: Vec<Vec<pai_domain::chunk::Chunk>> = texts.iter().map(|t| chunk_text(t)).collect();
    let flat: Vec<&str> = chunks.iter().flatten().map(|c| c.text.as_str()).collect();
    let mut keyword = keyword_scores(terms, &flat).into_iter();
    let entries: Vec<Vec<Passage>> = chunks
        .iter()
        .map(|list| {
            list.iter()
                .map(|c| Passage {
                    start: c.byte_start,
                    end: c.byte_end,
                    similarity: similarity.get(&c.text).copied().unwrap_or(-1.0),
                    keyword: keyword.next().flatten(),
                })
                .collect()
        })
        .collect();
    let tuning = PackTuning {
        best_of_each_first: every_entry,
        ..PackTuning::default()
    };
    rank_passages(&entries, budget, tuning)
        .iter()
        .zip(&entries)
        .zip(texts)
        .map(|((chosen, passages), text)| render_passages(text, passages, chosen))
        .collect()
}

/// Notes as the answering prompt shows them, dated in the owner's own day.
fn note_evidence(notes: &[NoteView], now: Timestamp) -> Vec<NoteEvidence> {
    notes
        .iter()
        .map(|n| NoteEvidence {
            title: n.note.title.clone(),
            edited: n
                .note
                .modified_ms
                .and_then(|ms| Timestamp::new(ms, now.offset_minutes()).ok())
                .map(|t| t.local_date()),
            text: n.shown.clone(),
        })
        .collect()
}

/// A memory as the answering prompt shows it (ADR 0019 phase 1): the
/// approved statement with the user's newest quotes and how many distinct
/// entries support it, so one occasion is not read as a habit, and what
/// checking it against those entries found (ADR 0019 phase 2).
fn memory_fact(claim: &Claim, now: Timestamp) -> MemoryFact {
    let mut spans: Vec<_> = claim.evidence.iter().collect();
    spans.sort_by_key(|e| std::cmp::Reverse(e.written_at.unix_ms()));
    let mut sources: Vec<_> = claim.evidence.iter().map(|e| e.source_id).collect();
    sources.sort_unstable();
    sources.dedup();
    MemoryFact {
        kind: claim.kind,
        statement: claim.statement.clone(),
        as_of: claim.as_of,
        approved_at: claim.approved_at,
        quotes: spans
            .into_iter()
            .take(MAX_MEMORY_QUOTES)
            .map(|e| MemoryQuote {
                written_at: e.written_at,
                text: e.quote.clone(),
            })
            .collect(),
        entries: sources.len(),
        occurrence: None,
        doubted: false,
        checks: check_memory(claim, now),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use pai_domain::privacy::Authorship;

    use super::*;
    use crate::journal::{CaptureJournalEntry, JournalDeps};
    use crate::search::IndexPendingChunks;
    use crate::testing::{
        FakeChat, FakeEmbedder, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds,
    };

    struct World {
        lib: InMemoryLibrary,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
        embedder: FakeEmbedder,
        chat: FakeChat,
    }

    impl World {
        fn new() -> Self {
            Self {
                lib: InMemoryLibrary::default(),
                clock: FixedClock::new(1_794_823_200_000, 60),
                ids: SequentialIds::default(),
                audit: RecordingAudit::default(),
                embedder: FakeEmbedder::with_synonyms(&[&["lyon", "poste", "job"], &["dormi", "sleep"]]),
                chat: FakeChat::citing_first(),
            }
        }
        fn capture(&self, text: &str) -> JournalEntryView {
            CaptureJournalEntry::new(JournalDeps {
                repo: &self.lib,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            })
            .execute(text)
            .unwrap()
        }
        fn index(&self) {
            IndexPendingChunks {
                vectors: &self.lib,
                embedder: &self.embedder,
            }
            .execute(100)
            .unwrap();
        }
        fn agent(&self) -> QueryPersonalAgent<'_> {
            QueryPersonalAgent {
                deps: AgentDeps {
                    journal: &self.lib,
                    keywords: &self.lib,
                    vectors: &self.lib,
                    embedder: Some(&self.embedder),
                    chat: &self.chat,
                    conversations: &self.lib,
                    memories: None,
                    dates: Some(&self.lib),
                    notes: None,
                    clock: &self.clock,
                    ids: &self.ids,
                    audit: &self.audit,
                },
                persona: Persona::default(),
                voice: None,
                options: GenerationOptions::default(),
            }
        }
    }

    #[test]
    fn a_dated_question_always_gets_the_entries_of_that_day() {
        let w = World::new();
        // Saturday 2026-11-14, then back to Monday 2026-11-16.
        w.clock.set(1_794_823_200_000 - 2 * 86_400_000, 60);
        let saturday = w.capture("Longue randonnée en forêt avec Léa.");
        w.clock.set(1_794_823_200_000, 60);
        for i in 0..8 {
            w.capture(&format!("Journée de travail numéro {i}, rien fait de spécial."));
        }
        w.index();
        let answer = w
            .agent()
            .execute(None, "Qu'est-ce que j'ai fait samedi dernier ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        assert_eq!(answer.evidence[0].entry.id, saturday.id);
        assert!(answer.evidence.len() <= MAX_EVIDENCE_WITH_DATES);
        let numbers: Vec<u32> = answer.evidence.iter().map(|e| e.number).collect();
        assert_eq!(numbers, (1..=answer.evidence.len() as u32).collect::<Vec<_>>());
    }

    fn add_note(w: &World, author: Authorship, path: &str, text: &str) {
        crate::notes::SaveNotes {
            notes: &w.lib,
            ids: &w.ids,
        }
        .execute(
            "p",
            &[pai_domain::note::NoteInput {
                path: path.into(),
                title: path.trim_end_matches(".md").into(),
                text: text.into(),
                author,
                modified_ms: None,
            }],
            &[],
        )
        .unwrap();
        crate::notes::IndexPendingNotes {
            notes: &w.lib,
            embedder: &w.embedder,
        }
        .execute(100)
        .unwrap();
    }

    #[test]
    fn close_notes_come_on_top_of_the_journal_and_change_nothing_else() {
        let mut w = World::new();
        w.chat = FakeChat::replying("Tes notes en parlent [N1], et ton journal aussi [1].");
        w.capture("J'ai refusé le poste à Lyon.");
        w.index();
        add_note(&w, Authorship::User, "Lyon.md", "lyon poste");
        add_note(&w, Authorship::User, "Astronomie.md", "saturne anneaux");
        add_note(&w, Authorship::ThirdParty, "Clip.md", "lyon poste clippé");
        add_note(&w, Authorship::Unknown, "Loose.md", "lyon poste perdu");
        let ask = |notes: bool| {
            let mut agent = w.agent();
            agent.deps.notes = notes.then_some(&w.lib as &dyn NoteRepository);
            let answer = agent
                .execute(None, "Et le poste à Lyon ?", &mut |_| StreamControl::Continue)
                .unwrap();
            (answer, w.chat.last_prompt().last().unwrap().content.clone())
        };
        let (without, plain) = ask(false);
        assert!(without.notes.is_empty() && !plain.contains("reference_notes"));

        let (with, prompt) = ask(true);
        assert_eq!(with.evidence, without.evidence, "the same entries");
        assert_eq!(with.notes.len(), 1, "a note about something else stays out");
        assert_eq!(with.notes[0].note.title, "Lyon");
        assert_eq!((with.cited.clone(), with.cited_notes.clone()), (vec![1], vec![1]));
        assert!(prompt.contains("title=\"Lyon\""));
        let stored = GetConversation {
            conversations: &w.lib,
        }
        .execute(with.conversation_id)
        .unwrap();
        assert!(stored[1].notes[0].cited && stored[1].notes[0].given);
        // Notes the owner didn't write are listed; the model never sees them.
        assert!(
            !prompt.contains("clippé") && !prompt.contains("perdu"),
            "{prompt}"
        );
        let mut listed: Vec<&str> = with.listed_notes.iter().map(|n| n.title.as_str()).collect();
        listed.sort_unstable();
        assert_eq!(listed, ["Clip", "Loose"]);
        assert_eq!(stored[1].notes.len(), 3);
        assert!(stored[1].notes[1..].iter().all(|n| !n.given && !n.cited));
    }

    #[test]
    fn notes_by_others_leave_the_prompt_byte_for_byte_as_it_was() {
        let w = World::new();
        w.capture("J'ai refusé le poste à Lyon.");
        w.index();
        add_note(&w, Authorship::ThirdParty, "Clip.md", "lyon poste");
        add_note(&w, Authorship::Unknown, "Loose.md", "lyon poste aussi");
        let ask = |notes: bool| {
            let mut agent = w.agent();
            agent.deps.notes = notes.then_some(&w.lib as &dyn NoteRepository);
            let answer = agent
                .execute(None, "Et le poste à Lyon ?", &mut |_| StreamControl::Continue)
                .unwrap();
            let prompt: Vec<String> = w.chat.last_prompt().iter().map(|m| m.content.clone()).collect();
            (answer.listed_notes.len(), prompt)
        };
        let ((none, before), (listed, after)) = (ask(false), ask(true));
        assert_eq!((none, listed), (0, 2));
        assert_eq!(before, after);
    }

    #[test]
    fn a_voice_puts_the_profiles_samples_of_that_context_in_the_prompt() {
        use pai_domain::ids::WritingProfileId;
        use pai_domain::privacy::Authorship;
        use pai_domain::style::{SampleOrigin, StyleLabel};

        use crate::style::{CreateWritingProfile, ImportWritingSamples, SampleUpload, StyleDeps};
        let mut w = World::new();
        w.chat = FakeChat::replying("ok [1]");
        w.capture("J'ai décidé de refuser le poste à Lyon.");
        w.index();
        let deps = StyleDeps {
            repo: &w.lib,
            clock: &w.clock,
            ids: &w.ids,
            audit: &w.audit,
        };
        let upload = |t: &str| SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: t.into(),
            written_at: None,
        };
        let work = CreateWritingProfile::new(deps).execute("Work").unwrap();
        let import = |profile, label, text: &str| {
            ImportWritingSamples::new(deps)
                .execute(profile, &[upload(text)], Authorship::User, Some(label))
                .unwrap()
        };
        import(
            work.id,
            StyleLabel::TextMessages,
            "yo, le job à lyon c'est non 😅",
        );
        import(
            work.id,
            StyleLabel::Essays,
            "Une longue réflexion sur le travail.",
        );
        import(
            WritingProfileId::DEFAULT,
            StyleLabel::TextMessages,
            "coucou, pas dispo ce soir",
        );

        let mut agent = w.agent();
        agent.voice = Some(Voice {
            samples: &w.lib,
            profile: work.id,
            label: StyleLabel::TextMessages,
        });
        agent
            .execute(None, "Qu'ai-je décidé pour le job ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        let system = &w.chat.last_prompt()[0].content;
        assert!(system.contains("in the owner's own voice"));
        assert!(system.contains("text messages"));
        assert!(
            system.contains("le job à lyon c'est non"),
            "the profile's own sample"
        );
        assert!(!system.contains("coucou"), "not another profile's");
        assert!(!system.contains("longue réflexion"), "not another context's");

        // Without samples for that context, no voice is invented.
        let mut agent = w.agent();
        agent.voice = Some(Voice {
            samples: &w.lib,
            profile: work.id,
            label: StyleLabel::Social,
        });
        agent
            .execute(None, "Et le job ?", &mut |_| StreamControl::Continue)
            .unwrap();
        assert!(!w.chat.last_prompt()[0].content.contains("own voice"));
    }

    #[test]
    fn an_answer_without_citations_gets_its_sources_named() {
        let mut w = World::new();
        // The answer cites nothing; the constrained follow-up names entry 1.
        w.chat = FakeChat::replying_in_turn(&["Tu as décidé de refuser le poste à Lyon.", "1"]);
        let lyon = w.capture("J'ai décidé de refuser le poste à Lyon.");
        w.index();
        let streamed = Mutex::new(String::new());
        let answer = w
            .agent()
            .execute(None, "Qu'ai-je décidé pour le job ?", &mut |e| {
                if let AgentEvent::Text(t) = e {
                    streamed.lock().unwrap().push_str(t);
                }
                StreamControl::Continue
            })
            .unwrap();
        assert_eq!(
            answer.text,
            "Tu as décidé de refuser le poste à Lyon.\n\nSources : [1]"
        );
        assert_eq!(
            *streamed.lock().unwrap(),
            answer.text,
            "the sources line is streamed too"
        );
        assert_eq!(answer.evidence[0].entry.id, lyon.id);
        assert_eq!(answer.cited, [1]);
        // The follow-up was constrained to the given ids.
        let repair = w.chat.last_prompt();
        assert!(repair[0].content.contains("match an answer to its sources"));
    }

    fn long_entry(topic: &str) -> String {
        let mut text = String::new();
        for i in 0..60 {
            text.push_str(&format!(
                "Paragraphe {i}. Une longue journée de travail, des réunions et du café, rien de spécial.\n\n"
            ));
            text.push_str(&"Encore une phrase ordinaire sur la journée. ".repeat(6));
            text.push_str("\n\n");
        }
        text.push_str(&format!("À la fin, j'ai parlé du {topic}."));
        text
    }

    fn evidence_chars(prompt: &[ChatMessage]) -> usize {
        let user = &prompt.last().unwrap().content;
        let start = user.find("<journal_entries>").unwrap();
        let end = user.find("</journal_entries>").unwrap();
        user[start..end].chars().count()
    }

    #[test]
    fn long_entries_are_fitted_to_the_evidence_budget() {
        let w = World::new();
        for _ in 0..3 {
            w.capture(&long_entry("poste à Lyon"));
        }
        w.index();
        let answer = w
            .agent()
            .execute(None, "Qu'ai-je dit du poste à Lyon ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        assert_eq!(answer.evidence.len(), 3, "every entry is still given");
        let prompt = w.chat.last_prompt();
        let given = evidence_chars(&prompt);
        assert!(
            given > 1_000 && given < EVIDENCE_CHARS + 1_000,
            "{given} characters given"
        );
        assert!(prompt.last().unwrap().content.contains("[…]"));
    }

    #[test]
    fn the_passage_that_names_the_subject_is_given_from_the_end_of_a_long_entry() {
        let w = World::new();
        for _ in 0..3 {
            w.capture(&long_entry("poste à Lyon"));
        }
        w.index();
        w.agent()
            .execute(None, "Qu'ai-je dit du poste à Lyon ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        let prompt = w.chat.last_prompt();
        let user = &prompt.last().unwrap().content;
        assert!(
            user.contains("j'ai parlé du poste à Lyon"),
            "the last line of an entry is kept"
        );
    }

    #[test]
    fn a_prompt_too_long_for_the_model_is_retried_with_half_the_evidence() {
        let mut w = World::new();
        for _ in 0..3 {
            w.capture(&long_entry("poste à Lyon"));
        }
        w.index();
        // Room for about half the evidence plus the rules, not all of it.
        w.chat = FakeChat::citing_first().with_prompt_limit(EVIDENCE_CHARS / 2 + 6_000);
        let mut started = 0;
        let answer = w
            .agent()
            .execute(None, "Qu'ai-je dit du poste à Lyon ?", &mut |e| {
                if let AgentEvent::Started { .. } = e {
                    started += 1;
                }
                StreamControl::Continue
            })
            .unwrap();
        assert_eq!(started, 1, "sources are announced once");
        assert_eq!(answer.evidence.len(), 3);
        assert!(evidence_chars(&w.chat.last_prompt()) < EVIDENCE_CHARS / 2 + 1_000);
    }

    #[test]
    fn long_history_is_clipped() {
        let long = "x".repeat(HISTORY_CHARS * 3);
        let msg = |role, content: &str| AgentMessage {
            id: AgentMessageId::from_uuid(uuid::Uuid::nil()),
            conversation_id: ConversationId::from_uuid(uuid::Uuid::nil()),
            role,
            content: content.to_owned(),
            created_at: pai_domain::time::Timestamp::new(0, 0).unwrap(),
            evidence: Vec::new(),
            memories: Vec::new(),
            notes: Vec::new(),
            generation: None,
        };
        let pairs = recent_exchanges(&[msg(AgentRole::User, "q"), msg(AgentRole::Assistant, &long)]);
        assert_eq!(pairs[0].1.chars().count(), HISTORY_CHARS + 1);
    }

    #[test]
    fn an_answer_that_cites_needs_no_follow_up() {
        let w = World::new();
        w.capture("J'ai décidé de refuser le poste à Lyon.");
        w.index();
        let answer = w
            .agent()
            .execute(None, "Qu'ai-je décidé pour le job ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        assert!(!answer.text.contains("Sources"));
        assert!(w.chat.last_prompt()[0].content.contains("journal assistant"));
    }

    #[test]
    fn answers_from_evidence_streams_and_stores_a_separate_conversation() {
        let w = World::new();
        let lyon = w.capture("J'ai décidé de refuser le poste à Lyon.");
        w.capture("Promenade au canal.");
        w.index();

        let streamed = Mutex::new(String::new());
        let mut started_with = 0;
        let answer = w
            .agent()
            .execute(None, "Qu'ai-je décidé pour le job ?", &mut |e| {
                match e {
                    AgentEvent::Started { evidence, .. } => started_with = evidence.len(),
                    AgentEvent::Text(t) => streamed.lock().unwrap().push_str(t),
                }
                StreamControl::Continue
            })
            .unwrap();

        assert!(started_with >= 1);
        assert_eq!(answer.evidence[0].entry.id, lyon.id);
        assert_eq!(answer.cited, [1]);
        assert_eq!(*streamed.lock().unwrap(), answer.text);

        // Stored as question + answer in a conversation, not in the journal.
        let msgs = GetConversation {
            conversations: &w.lib,
        }
        .execute(answer.conversation_id)
        .unwrap();
        assert_eq!(
            msgs.iter().map(|m| m.role).collect::<Vec<_>>(),
            [AgentRole::User, AgentRole::Assistant]
        );
        assert!(msgs[1].evidence[0].cited);
        assert_eq!(
            w.lib.list_days(10).unwrap()[0].entry_count,
            2,
            "journal unchanged"
        );

        // The prompt fenced the journal text and carried the persona.
        let prompt = w.chat.last_prompt();
        assert!(prompt[0].content.contains("tutoyant"));
        assert!(prompt.last().unwrap().content.contains("<journal_entries>"));
        assert!(w.audit.events().iter().all(|e| !e.target.contains("Lyon")));
    }

    #[test]
    fn follow_up_questions_include_recent_history() {
        let w = World::new();
        w.capture("J'ai décidé de refuser le poste à Lyon.");
        w.index();
        let first = w
            .agent()
            .execute(None, "Lyon ?", &mut |_| StreamControl::Continue)
            .unwrap();
        w.agent()
            .execute(Some(first.conversation_id), "Et pourquoi ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        let prompt = w.chat.last_prompt();
        assert_eq!(prompt.len(), 4, "system + previous Q/A + new question");
        assert_eq!(prompt[1].content, "Lyon ?");
    }

    #[test]
    fn the_prompt_is_worded_for_the_model_that_answers() {
        let mark = "The question is not evidence.";
        for (model, own_wording) in [
            ("qwen3.5-4b-q4_k_m", false),
            (pai_domain::agent::MINISTRAL_3_8B_ID, true),
        ] {
            let mut w = World::new();
            w.chat = FakeChat::citing_first().with_model_id(model);
            w.agent()
                .execute(None, "Je suis matinal, non ?", &mut |_| StreamControl::Continue)
                .unwrap();
            assert_eq!(
                w.chat.last_prompt()[0].content.contains(mark),
                own_wording,
                "{model}"
            );
        }
    }

    #[test]
    fn no_evidence_still_answers_and_says_so_in_the_prompt() {
        let w = World::new();
        let a = w
            .agent()
            .execute(None, "Quel est mon film préféré ?", &mut |_| {
                StreamControl::Continue
            })
            .unwrap();
        assert!(a.evidence.is_empty() && a.cited.is_empty());
        assert!(
            w.chat
                .last_prompt()
                .last()
                .unwrap()
                .content
                .contains("(no matching entries)")
        );
    }

    #[test]
    fn unknown_conversation_is_not_found() {
        let w = World::new();
        let id = ConversationId::from_uuid(uuid::Uuid::from_u128(999));
        assert_eq!(
            w.agent()
                .execute(Some(id), "x", &mut |_| StreamControl::Continue)
                .unwrap_err(),
            AppError::NotFound
        );
    }

    #[test]
    fn the_in_memory_fake_honours_the_conversation_contract() {
        crate::testing::contract::conversation_repository(InMemoryLibrary::default);
    }

    #[test]
    fn a_memory_reaches_the_prompt_with_its_newest_quotes_and_entry_count() {
        use pai_domain::ids::{ClaimId, SegmentId, SourceId};
        use pai_domain::memory::{EvidenceSpan, MemoryKind};
        use pai_domain::time::Timestamp;
        let day = |d: i64| Timestamp::new(1_790_000_000_000 + d * 86_400_000, 60).unwrap();
        let span = |source: u128, d: i64, quote: &str| EvidenceSpan {
            source_id: SourceId::from_uuid(uuid::Uuid::from_u128(source)),
            segment_id: SegmentId::from_uuid(uuid::Uuid::from_u128(source + 100)),
            byte_start: 0,
            byte_end: quote.len(),
            quote: quote.into(),
            written_at: day(d),
        };
        let claim = Claim {
            id: ClaimId::from_uuid(uuid::Uuid::from_u128(9)),
            kind: MemoryKind::Preference,
            statement: "Boit du matcha l'après-midi.".into(),
            as_of: day(0),
            approved_at: day(5),
            evidence: vec![
                span(1, 0, "matcha à 16h"),
                span(1, 0, "encore un matcha"),
                span(2, 3, "matcha après le déjeuner"),
            ],
            superseded_by: None,
            needs_review: false,
            scope: None,
        };
        let f = memory_fact(&claim, day(6));
        assert!(f.checks.is_empty(), "no scope, no check");
        let always = Claim {
            scope: Some(pai_domain::inference::Scope::All),
            ..claim.clone()
        };
        assert_eq!(
            memory_fact(&always, day(6)).checks,
            vec![pai_domain::inference::MemoryCheck::Overgeneralised {
                days: 2,
                scope: pai_domain::inference::Scope::All
            }],
            "two entries on two days do not make \"always\""
        );
        assert_eq!(f.entries, 2, "two spans of one entry are one entry");
        assert_eq!(f.quotes.len(), MAX_MEMORY_QUOTES);
        assert_eq!(f.quotes[0].text, "matcha après le déjeuner", "newest first");
        assert_eq!(f.approved_at, day(5));
    }
}
