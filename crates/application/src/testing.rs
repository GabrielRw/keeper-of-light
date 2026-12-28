//! Test support (feature `testing`): in-memory fakes for every port and the
//! contract suites that every real adapter must also pass.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use std::collections::HashMap;

use pai_domain::dates::{DateMention, DateRange};
use pai_domain::ids::{
    CandidateId, ClaimId, ConversationId, JournalEntryId, JournalSessionId, SourceId, WritingProfileId,
    WritingSampleId,
};
use pai_domain::ids::{SegmentId, TrialId};
use pai_domain::journal::CapturedEntry;
use pai_domain::memory::{Candidate, Claim, EvidenceSpan, Occurrence, RawCandidate, ReviewStatus};
use pai_domain::privacy::Authorship;
use pai_domain::privacy::PrivacyScope;
use pai_domain::search::{ScopeFilter, SearchQuery};
use pai_domain::source::ContentHash;
use pai_domain::style::{ImportedSample, StyleLabel, WritingProfile};
use pai_domain::style_eval::{Arm, ArmJudgment, TestCase, Trial};
use pai_domain::style_profile::{ObservationKey, ObservationOverride};
use pai_domain::time::{LocalDate, Timestamp};
use uuid::Uuid;

use crate::ports::{
    AgentMessage, AgentRole, AuditEvent, AuditEventSink, ChatMessage, ChunkId, ClaimVector, Clock,
    ConsolidationStats, ConsolidationWork, Conversation, ConversationRepository, ConversationSummary,
    DaySummary, EmbeddingModel, GenerationOptions, GenerationStats, IdGenerator, IndexStats, InferenceModel,
    JournalEntryRecord, JournalRepository, KeywordHit, KeywordSearch, MemoryExtractor, MemoryRepository,
    ModelError, PendingChunk, RepoError, SnippetPart, StreamControl, VectorHit, VectorIndex,
};
use crate::ports::{DateMentionRepository, DateWork, DatedEntry, DocumentError, PdfTextReader};
use crate::ports::{
    LabelFilter, SampleCounts, SampleFilter, StyleEvalRepository, StyleRepository, WritingSampleRecord,
    WritingSampleSummary,
};

/// A clock stuck at one instant (can be moved by tests).
pub struct FixedClock(Mutex<Timestamp>);

impl FixedClock {
    pub fn new(unix_ms: i64, offset_minutes: i16) -> Self {
        Self(Mutex::new(Timestamp::new(unix_ms, offset_minutes).unwrap()))
    }
    pub fn set(&self, unix_ms: i64, offset_minutes: i16) {
        *self.0.lock().unwrap() = Timestamp::new(unix_ms, offset_minutes).unwrap();
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

/// Ids 1, 2, 3, ... as UUIDs.
#[derive(Default)]
pub struct SequentialIds(AtomicU64);

impl IdGenerator for SequentialIds {
    fn new_id(&self) -> Uuid {
        Uuid::from_u128(u128::from(self.0.fetch_add(1, Ordering::Relaxed) + 1))
    }
}

#[derive(Default)]
pub struct RecordingAudit(Mutex<Vec<AuditEvent>>);

impl RecordingAudit {
    pub fn events(&self) -> Vec<AuditEvent> {
        self.0.lock().unwrap().clone()
    }
}

impl AuditEventSink for RecordingAudit {
    fn record(&self, event: AuditEvent) -> Result<(), RepoError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

/// Lowercase and strip French/Western accents, like FTS5's
/// `unicode61 remove_diacritics 2` does for these letters.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

struct StoredChunk {
    entry_id: JournalEntryId,
    source_id: SourceId,
    text: String,
}

#[derive(Default)]
struct LibraryState {
    entries: BTreeMap<JournalEntryId, JournalEntryRecord>,
    chunks: BTreeMap<ChunkId, StoredChunk>,
    next_chunk: i64,
    model: Option<(String, usize)>,
    vectors: BTreeMap<ChunkId, Vec<f32>>,
    conversations: Vec<Conversation>,
    messages: Vec<AgentMessage>,
    candidates: Vec<Candidate>,
    /// Which memory each approved candidate became.
    candidate_claims: HashMap<CandidateId, ClaimId>,
    claims: Vec<Claim>,
    claim_vectors: HashMap<ClaimId, (String, Vec<f32>)>,
    /// (source, extractor) → (done, attempts, last attempt)
    jobs: HashMap<(SourceId, String), (bool, u32, Timestamp)>,
    samples: BTreeMap<WritingSampleId, WritingSampleRecord>,
    /// Profiles created by the owner; the default "Me" always exists besides.
    profiles: Vec<WritingProfile>,
    sample_vectors: HashMap<WritingSampleId, (String, Vec<f32>)>,
    overrides: Vec<(StyleLabel, ObservationKey, ObservationOverride)>,
    test_cases: BTreeMap<WritingSampleId, TestCase>,
    trials: Vec<Trial>,
    /// Segment 0 of each journal source.
    segments: HashMap<SourceId, SegmentId>,
    date_mentions: Vec<(SourceId, DateMention)>,
    /// source → resolver id
    date_jobs: HashMap<SourceId, String>,
    premise_checks: Vec<crate::ports::StoredPremiseCheck>,
    /// Reference notes with their plugin and hash (ADR 0022).
    notes: Vec<(String, String, pai_domain::note::ReferenceNote)>,
    note_chunks: Vec<(ChunkId, pai_domain::ids::NoteId, String, String)>,
    note_vectors: BTreeMap<ChunkId, Vec<f32>>,
    note_model: Option<(String, usize)>,
}

impl LibraryState {
    fn all_profiles(&self) -> Vec<WritingProfile> {
        let mut v = vec![WritingProfile {
            id: WritingProfileId::DEFAULT,
            name: "Me".into(),
            created_at: Timestamp::new(0, 0).expect("epoch"),
            demo_key: None,
        }];
        v.extend(self.profiles.iter().cloned());
        v
    }

    fn scope_of(&self, chunk: &StoredChunk) -> Option<PrivacyScope> {
        self.entries.get(&chunk.entry_id).map(|r| r.entry.scope)
    }
}

/// In-memory library: journal, keyword index and vector index. Behaves like
/// the SQLCipher adapter (the contract suites below run against both).
#[derive(Default)]
pub struct InMemoryLibrary(Mutex<LibraryState>);

/// Older name kept for readability in journal tests.
pub type InMemoryJournalRepository = InMemoryLibrary;

impl DateMentionRepository for InMemoryLibrary {
    fn pending_date_work(&self, resolver_id: &str, limit: u32) -> Result<Vec<DateWork>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<_> = s
            .entries
            .values()
            .filter(|r| s.date_jobs.get(&r.entry.source_id).map(String::as_str) != Some(resolver_id))
            .collect();
        v.sort_by_key(|r| (r.entry.created_at.unix_ms(), r.entry.id));
        Ok(v.into_iter()
            .take(limit as usize)
            .map(|r| DateWork {
                source_id: r.entry.source_id,
                segment_id: s.segments[&r.entry.source_id],
                text: r.text.clone(),
                written_on: r.entry.local_date(),
            })
            .collect())
    }

    fn record_date_mentions(
        &self,
        source_id: SourceId,
        _segment_id: SegmentId,
        resolver_id: &str,
        mentions: &[DateMention],
        _at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        s.date_mentions.retain(|(src, _)| *src != source_id);
        s.date_mentions.extend(mentions.iter().map(|m| (source_id, *m)));
        s.date_jobs.insert(source_id, resolver_id.to_owned());
        Ok(())
    }

    fn entries_for_range(
        &self,
        range: DateRange,
        scopes: &ScopeFilter,
        limit: u32,
    ) -> Result<Vec<DatedEntry>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<DatedEntry> = s
            .entries
            .values()
            .filter(|r| scopes.allows(r.entry.scope))
            .filter_map(|r| {
                let written_on = r.entry.local_date();
                let mentions = s
                    .date_mentions
                    .iter()
                    .filter(|(src, m)| {
                        *src == r.entry.source_id
                            && m.range.overlaps(&range)
                            && m.range.days() <= range.days()
                    })
                    .count() as u32;
                let written = range.contains(written_on);
                (written || mentions > 0).then_some(DatedEntry {
                    entry_id: r.entry.id,
                    written_on,
                    written_in_range: written,
                    mentions_in_range: mentions,
                })
            })
            .collect();
        v.sort_by_key(|e| (e.written_on, e.entry_id));
        v.truncate(limit as usize);
        Ok(v)
    }
}

impl JournalRepository for InMemoryLibrary {
    fn replace_capture(&self, old: SourceId, c: &CapturedEntry) -> Result<bool, RepoError> {
        if !self
            .0
            .lock()
            .unwrap()
            .entries
            .values()
            .any(|r| r.entry.source_id == old)
        {
            return Ok(false);
        }
        self.forget_source(old)?;
        self.save_capture(c)?;
        Ok(true)
    }

    fn save_capture(&self, c: &CapturedEntry) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        if s.entries.contains_key(&c.entry.id) || s.entries.values().any(|r| r.entry.source_id == c.source.id)
        {
            return Err(RepoError::Conflict("entry or source already exists".into()));
        }
        s.entries.insert(
            c.entry.id,
            JournalEntryRecord {
                entry: c.entry.clone(),
                text: c.segment.text.clone(),
                author: c.segment.actual_author,
                question: c.prompt.as_ref().map(|p| p.segment.text.clone()),
            },
        );
        s.segments.insert(c.source.id, c.segment.id);
        for chunk in &c.chunks {
            s.next_chunk += 1;
            let id = ChunkId(s.next_chunk);
            s.chunks.insert(
                id,
                StoredChunk {
                    entry_id: c.entry.id,
                    source_id: c.source.id,
                    text: chunk.text.clone(),
                },
            );
        }
        Ok(())
    }

    fn get_entry(&self, id: JournalEntryId) -> Result<Option<JournalEntryRecord>, RepoError> {
        Ok(self.0.lock().unwrap().entries.get(&id).cloned())
    }

    fn list_by_date(&self, date: LocalDate) -> Result<Vec<JournalEntryRecord>, RepoError> {
        let mut v: Vec<_> = self
            .0
            .lock()
            .unwrap()
            .entries
            .values()
            .filter(|r| r.entry.local_date() == date)
            .cloned()
            .collect();
        v.sort_by_key(|r| (r.entry.created_at.unix_ms(), r.entry.id));
        Ok(v)
    }

    fn list_days(&self, limit: u32) -> Result<Vec<DaySummary>, RepoError> {
        let mut days: BTreeMap<LocalDate, u32> = BTreeMap::new();
        for r in self.0.lock().unwrap().entries.values() {
            *days.entry(r.entry.local_date()).or_default() += 1;
        }
        Ok(days
            .into_iter()
            .rev()
            .take(limit as usize)
            .map(|(date, entry_count)| DaySummary { date, entry_count })
            .collect())
    }

    fn set_source_scope(&self, id: SourceId, scope: PrivacyScope) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let mut found = false;
        for r in s.entries.values_mut().filter(|r| r.entry.source_id == id) {
            r.entry.scope = scope;
            found = true;
        }
        Ok(found)
    }

    fn forget_source(&self, id: SourceId) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let before = s.entries.len();
        s.entries.retain(|_, r| r.entry.source_id != id);
        let gone: Vec<ChunkId> = s
            .chunks
            .iter()
            .filter(|(_, c)| c.source_id == id)
            .map(|(k, _)| *k)
            .collect();
        for k in gone {
            s.chunks.remove(&k);
            s.vectors.remove(&k);
        }
        // Memories lose their evidence from this source. Those left with none
        // are erased; those another entry still supports are kept, marked for
        // review and re-dated. Answers given any of them are erased.
        let affected: Vec<ClaimId> = s
            .claims
            .iter()
            .filter(|c| c.evidence.iter().any(|e| e.source_id == id))
            .map(|c| c.id)
            .collect();
        for c in s.claims.iter_mut().filter(|c| affected.contains(&c.id)) {
            c.evidence.retain(|e| e.source_id != id);
            if let Some(first) = c.evidence.iter().min_by_key(|e| e.written_at.unix_ms()) {
                c.as_of = first.written_at;
                c.needs_review = true;
            }
        }
        let derived: Vec<ClaimId> = s
            .claims
            .iter()
            .filter(|c| affected.contains(&c.id) && c.evidence.is_empty())
            .map(|c| c.id)
            .collect();
        s.claims.retain(|c| !derived.contains(&c.id));
        for c in s.claims.iter_mut() {
            if c.superseded_by.is_some_and(|n| derived.contains(&n)) {
                c.superseded_by = None;
            }
        }
        for c in &affected {
            s.claim_vectors.remove(c);
        }
        s.candidates.retain(|c| c.evidence.source_id != id);
        s.candidate_claims.retain(|_, claim| !derived.contains(claim));
        s.jobs.retain(|(src, _), _| *src != id);
        s.date_mentions.retain(|(src, _)| *src != id);
        s.date_jobs.remove(&id);
        s.segments.remove(&id);
        s.messages.retain(|m| {
            !m.evidence.iter().any(|e| e.source_id == id)
                && !m.memories.iter().any(|r| affected.contains(&r.claim_id))
        });
        Ok(s.entries.len() < before)
    }

    fn list_session(&self, session: JournalSessionId) -> Result<Vec<JournalEntryRecord>, RepoError> {
        let mut v: Vec<_> = self
            .0
            .lock()
            .unwrap()
            .entries
            .values()
            .filter(|r| r.entry.session_id == Some(session))
            .cloned()
            .collect();
        v.sort_by_key(|r| (r.entry.created_at.unix_ms(), r.entry.id));
        Ok(v)
    }

    fn remove_question(&self, entry: JournalEntryId) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        Ok(s.entries
            .get_mut(&entry)
            .and_then(|r| r.question.take())
            .is_some())
    }
}

impl StyleRepository for InMemoryLibrary {
    fn save_sample(&self, i: &ImportedSample) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        let taken = s.samples.contains_key(&i.sample.id)
            || s.samples
                .values()
                .any(|r| r.sample.source_id == i.source.id || r.sample.content_hash == i.sample.content_hash)
            || s.entries.values().any(|r| r.entry.source_id == i.source.id);
        if taken {
            return Err(RepoError::Conflict(
                "sample, source or text already exists".into(),
            ));
        }
        if !s.all_profiles().iter().any(|p| p.id == i.sample.profile) {
            return Err(RepoError::Conflict("that writing profile does not exist".into()));
        }
        s.samples.insert(
            i.sample.id,
            WritingSampleRecord {
                sample: i.sample.clone(),
                text: i.segment.text.clone(),
            },
        );
        Ok(())
    }

    fn sample_with_hash(&self, hash: &ContentHash) -> Result<Option<WritingSampleId>, RepoError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .samples
            .values()
            .find(|r| &r.sample.content_hash == hash)
            .map(|r| r.sample.id))
    }

    fn get_sample(&self, id: WritingSampleId) -> Result<Option<WritingSampleRecord>, RepoError> {
        Ok(self.0.lock().unwrap().samples.get(&id).cloned())
    }

    fn list_samples(
        &self,
        filter: &SampleFilter,
        limit: u32,
    ) -> Result<Vec<WritingSampleSummary>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<&WritingSampleRecord> = s
            .samples
            .values()
            .filter(|r| filter.profile.is_none_or(|p| r.sample.profile == p))
            .filter(|r| filter.authorship.is_none_or(|a| r.sample.authorship == a))
            .filter(|r| match filter.label {
                LabelFilter::Any => true,
                LabelFilter::Unlabelled => r.sample.label.is_none(),
                LabelFilter::Is(l) => r.sample.label == Some(l),
            })
            .collect();
        v.sort_by(|a, b| {
            b.sample
                .imported_at
                .unix_ms()
                .cmp(&a.sample.imported_at.unix_ms())
                .then_with(|| a.sample.title.cmp(&b.sample.title))
                .then_with(|| a.sample.id.cmp(&b.sample.id))
        });
        Ok(v.into_iter()
            .take(limit as usize)
            .map(|r| WritingSampleSummary {
                sample: r.sample.clone(),
                preview: pai_domain::style::preview(&r.text),
                char_count: r.text.chars().count() as u32,
            })
            .collect())
    }

    fn sample_counts(&self, profile: Option<WritingProfileId>) -> Result<SampleCounts, RepoError> {
        let s = self.0.lock().unwrap();
        let mine: Vec<&WritingSampleRecord> = s
            .samples
            .values()
            .filter(|r| profile.is_none_or(|p| r.sample.profile == p))
            .collect();
        let count = |a: Authorship| mine.iter().filter(|r| r.sample.authorship == a).count() as u32;
        Ok(SampleCounts {
            total: mine.len() as u32,
            needs_review: count(Authorship::Unknown),
            style_eligible: mine.iter().filter(|r| r.sample.is_style_eligible()).count() as u32,
        })
    }

    fn set_sample_authorship(&self, id: WritingSampleId, authorship: Authorship) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        Ok(s.samples
            .get_mut(&id)
            .map(|r| r.sample.authorship = authorship)
            .is_some())
    }

    fn set_sample_label(&self, id: WritingSampleId, label: Option<StyleLabel>) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        Ok(s.samples.get_mut(&id).map(|r| r.sample.label = label).is_some())
    }

    fn set_sample_scope(&self, id: WritingSampleId, scope: PrivacyScope) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        Ok(s.samples.get_mut(&id).map(|r| r.sample.scope = scope).is_some())
    }

    fn delete_sample(&self, id: WritingSampleId) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        s.sample_vectors.remove(&id);
        s.test_cases.remove(&id);
        s.trials.retain(|t| t.sample_id != id);
        Ok(s.samples.remove(&id).is_some())
    }

    fn eligible_samples(
        &self,
        profile: WritingProfileId,
        label: StyleLabel,
        scopes: &ScopeFilter,
    ) -> Result<Vec<WritingSampleRecord>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<WritingSampleRecord> = s
            .samples
            .values()
            .filter(|r| {
                r.sample.profile == profile
                    && r.sample.is_style_eligible()
                    && r.sample.label == Some(label)
                    && scopes.allows(r.sample.scope)
                    && !s.test_cases.contains_key(&r.sample.id)
            })
            .cloned()
            .collect();
        v.sort_by_key(|r| (r.sample.imported_at.unix_ms(), r.sample.id));
        Ok(v)
    }

    fn sample_vectors(
        &self,
        model_id: &str,
        profile: WritingProfileId,
        label: StyleLabel,
    ) -> Result<Vec<(WritingSampleId, Vec<f32>)>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<_> = s
            .sample_vectors
            .iter()
            .filter(|(id, (m, _))| {
                m == model_id
                    && s.samples.get(id).is_some_and(|r| {
                        r.sample.profile == profile
                            && r.sample.is_style_eligible()
                            && r.sample.label == Some(label)
                    })
            })
            .map(|(id, (_, vec))| (*id, vec.clone()))
            .collect();
        v.sort_by_key(|(id, _)| *id);
        Ok(v)
    }

    fn set_sample_vector(
        &self,
        id: WritingSampleId,
        model_id: &str,
        vector: &[f32],
    ) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        if !s.samples.contains_key(&id) {
            return Ok(false);
        }
        s.sample_vectors
            .insert(id, (model_id.to_owned(), vector.to_vec()));
        Ok(true)
    }

    fn list_profiles(&self) -> Result<Vec<(WritingProfile, u32)>, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(s.all_profiles()
            .into_iter()
            .map(|p| {
                let n = s.samples.values().filter(|r| r.sample.profile == p.id).count() as u32;
                (p, n)
            })
            .collect())
    }

    fn create_profile(&self, p: &WritingProfile) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        let taken = s.all_profiles().iter().any(|q| {
            q.id == p.id
                || q.name.to_lowercase() == p.name.to_lowercase()
                || (p.demo_key.is_some() && q.demo_key == p.demo_key)
        });
        if taken {
            return Err(RepoError::Conflict(
                "a profile with this name already exists".into(),
            ));
        }
        s.profiles.push(p.clone());
        Ok(())
    }

    fn remove_demo_profiles(&self) -> Result<u32, RepoError> {
        let mut s = self.0.lock().unwrap();
        let demos: Vec<WritingProfileId> = s.profiles.iter().filter(|p| p.is_demo()).map(|p| p.id).collect();
        let gone: Vec<WritingSampleId> = s
            .samples
            .values()
            .filter(|r| demos.contains(&r.sample.profile))
            .map(|r| r.sample.id)
            .collect();
        for id in gone {
            s.samples.remove(&id);
            s.sample_vectors.remove(&id);
            s.test_cases.remove(&id);
            s.trials.retain(|t| t.sample_id != id);
        }
        s.profiles.retain(|p| !p.is_demo());
        Ok(demos.len() as u32)
    }

    fn observation_overrides(
        &self,
        label: StyleLabel,
    ) -> Result<Vec<(ObservationKey, ObservationOverride)>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<_> = s
            .overrides
            .iter()
            .filter(|(l, _, _)| *l == label)
            .map(|(_, k, o)| (k.clone(), o.clone()))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(v)
    }

    fn set_observation_override(
        &self,
        label: StyleLabel,
        key: &ObservationKey,
        value: Option<&ObservationOverride>,
        _at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        s.overrides.retain(|(l, k, _)| !(*l == label && k == key));
        if let Some(v) = value {
            s.overrides.push((label, key.clone(), v.clone()));
        }
        Ok(())
    }
}

impl StyleEvalRepository for InMemoryLibrary {
    fn set_test_case(&self, case: &TestCase) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        if !s.samples.contains_key(&case.sample_id) {
            return Ok(false);
        }
        s.test_cases.insert(case.sample_id, case.clone());
        Ok(true)
    }

    fn remove_test_case(&self, sample: WritingSampleId) -> Result<bool, RepoError> {
        Ok(self.0.lock().unwrap().test_cases.remove(&sample).is_some())
    }

    fn get_test_case(&self, sample: WritingSampleId) -> Result<Option<TestCase>, RepoError> {
        Ok(self.0.lock().unwrap().test_cases.get(&sample).cloned())
    }

    fn list_test_cases(&self, label: StyleLabel) -> Result<Vec<TestCase>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<TestCase> = s
            .test_cases
            .values()
            .filter(|c| {
                s.samples
                    .get(&c.sample_id)
                    .is_some_and(|r| r.sample.label == Some(label))
            })
            .cloned()
            .collect();
        v.sort_by_key(|c| (c.created_at.unix_ms(), c.sample_id));
        Ok(v)
    }

    fn save_trial(&self, trial: &Trial) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        if s.trials.iter().any(|t| t.id == trial.id) || !s.samples.contains_key(&trial.sample_id) {
            return Err(RepoError::Conflict("trial exists or its sample is gone".into()));
        }
        s.trials.push(trial.clone());
        Ok(())
    }

    fn get_trial(&self, id: TrialId) -> Result<Option<Trial>, RepoError> {
        Ok(self.0.lock().unwrap().trials.iter().find(|t| t.id == id).cloned())
    }

    fn list_trials(&self, label: StyleLabel) -> Result<Vec<Trial>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<Trial> = s.trials.iter().filter(|t| t.label == label).cloned().collect();
        v.sort_by(|a, b| {
            b.created_at
                .unix_ms()
                .cmp(&a.created_at.unix_ms())
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(v)
    }

    fn record_judgment(
        &self,
        id: TrialId,
        judgments: &[(Arm, ArmJudgment)],
        at: Timestamp,
    ) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let Some(t) = s.trials.iter_mut().find(|t| t.id == id && t.judged_at.is_none()) else {
            return Ok(false);
        };
        t.judged_at = Some(at);
        for d in &mut t.drafts {
            d.text = None;
            d.judgment = judgments.iter().find(|(a, _)| *a == d.arm).map(|(_, j)| *j);
        }
        Ok(true)
    }
}

impl KeywordSearch for InMemoryLibrary {
    fn search_keywords(
        &self,
        query: &SearchQuery,
        scopes: &ScopeFilter,
        limit: u32,
    ) -> Result<Vec<KeywordHit>, RepoError> {
        let s = self.0.lock().unwrap();
        let terms: Vec<String> = query.terms().iter().map(|t| fold(t)).collect();
        // Same rule as the FTS adapter: 4+ letter terms match as prefixes.
        let matches = |w: &str, t: &str| {
            if t.chars().count() >= 4 {
                w.starts_with(t)
            } else {
                w == t
            }
        };
        let mut hits = Vec::new();
        for (id, chunk) in &s.chunks {
            if !s.scope_of(chunk).is_some_and(|sc| scopes.allows(sc)) {
                continue;
            }
            let folded: Vec<String> = words(&chunk.text).map(fold).collect();
            let matched = terms
                .iter()
                .filter(|t| folded.iter().any(|w| matches(w, t)))
                .count();
            if matched == 0 {
                continue;
            }
            // Snippet: the whole chunk, matched words highlighted.
            let mut snippet = Vec::new();
            let mut plain = String::new();
            let mut last = 0;
            for (start, word) in chunk.text.match_indices(|c: char| c.is_alphanumeric()).fold(
                Vec::<(usize, String)>::new(),
                |mut acc, (i, c)| {
                    match acc.last_mut() {
                        Some((s0, w)) if *s0 + w.len() == i => w.push_str(c),
                        _ => acc.push((i, c.to_owned())),
                    }
                    acc
                },
            ) {
                if terms.iter().any(|t| matches(&fold(&word), t)) {
                    plain.push_str(&chunk.text[last..start]);
                    if !plain.is_empty() {
                        snippet.push(SnippetPart {
                            text: std::mem::take(&mut plain),
                            highlight: false,
                        });
                    }
                    snippet.push(SnippetPart {
                        text: word.clone(),
                        highlight: true,
                    });
                    last = start + word.len();
                }
            }
            plain.push_str(&chunk.text[last..]);
            if !plain.is_empty() {
                snippet.push(SnippetPart {
                    text: plain,
                    highlight: false,
                });
            }
            hits.push((
                matched,
                KeywordHit {
                    chunk_id: *id,
                    entry_id: chunk.entry_id,
                    snippet,
                    score: matched as f64,
                },
            ));
        }
        // More matched terms first (a stand-in for BM25), stable otherwise.
        hits.sort_by_key(|(matched, _)| std::cmp::Reverse(*matched));
        let mut hits: Vec<KeywordHit> = hits.into_iter().map(|(_, h)| h).collect();
        hits.truncate(limit as usize);
        Ok(hits)
    }
}

impl VectorIndex for InMemoryLibrary {
    fn use_model(&self, model_id: &str, dimensions: usize) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        if s.model.as_ref() != Some(&(model_id.to_owned(), dimensions)) {
            s.vectors.clear();
            s.model = Some((model_id.to_owned(), dimensions));
        }
        Ok(())
    }

    fn pending_chunks(&self, limit: u32) -> Result<Vec<PendingChunk>, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(s.chunks
            .iter()
            .filter(|(id, _)| !s.vectors.contains_key(id))
            .take(limit as usize)
            .map(|(id, c)| PendingChunk {
                chunk_id: *id,
                text: c.text.clone(),
            })
            .collect())
    }

    fn store_vectors(&self, vectors: &[(ChunkId, Vec<f32>)]) -> Result<u32, RepoError> {
        let mut s = self.0.lock().unwrap();
        let Some((_, dims)) = s.model.clone() else {
            return Err(RepoError::Conflict("no model declared".into()));
        };
        let mut stored = 0;
        for (id, v) in vectors {
            if v.len() != dims {
                return Err(RepoError::Conflict("vector has the wrong dimensions".into()));
            }
            if s.chunks.contains_key(id) {
                s.vectors.insert(*id, v.clone());
                stored += 1;
            }
        }
        Ok(stored)
    }

    fn nearest(&self, query: &[f32], scopes: &ScopeFilter, k: u32) -> Result<Vec<VectorHit>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut hits: Vec<VectorHit> = s
            .vectors
            .iter()
            .filter_map(|(id, v)| {
                let chunk = s.chunks.get(id)?;
                if !scopes.allows(s.scope_of(chunk)?) {
                    return None;
                }
                Some(VectorHit {
                    chunk_id: *id,
                    entry_id: chunk.entry_id,
                    similarity: v.iter().zip(query).map(|(a, b)| a * b).sum(),
                    text: chunk.text.clone(),
                })
            })
            .collect();
        hits.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
        hits.truncate(k as usize);
        Ok(hits)
    }

    fn stats(&self) -> Result<IndexStats, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(IndexStats {
            model_id: s.model.as_ref().map(|(m, _)| m.clone()),
            indexed: s.vectors.len() as u64,
            pending: (s.chunks.len() - s.vectors.len()) as u64,
        })
    }
}

impl crate::ports::PremiseCheckRepository for InMemoryLibrary {
    fn save_premise_check(&self, c: &crate::ports::StoredPremiseCheck) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        if !s.messages.iter().any(|m| m.id == c.answer_id) {
            return Err(RepoError::Conflict("no such answer".into()));
        }
        s.premise_checks.retain(|x| x.answer_id != c.answer_id);
        s.premise_checks.push(c.clone());
        Ok(())
    }

    /// Checks whose answer is gone are gone too, as with the cascade.
    fn list_premise_checks(&self, limit: u32) -> Result<Vec<crate::ports::PremiseCheckRecord>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut out: Vec<crate::ports::PremiseCheckRecord> = s
            .premise_checks
            .iter()
            .filter_map(|c| {
                let answer = s.messages.iter().find(|m| m.id == c.answer_id)?;
                let question = s.messages.iter().rfind(|m| {
                    m.conversation_id == answer.conversation_id
                        && m.role == AgentRole::User
                        && m.created_at.unix_ms() <= answer.created_at.unix_ms()
                })?;
                Some(crate::ports::PremiseCheckRecord {
                    check: c.clone(),
                    conversation_id: answer.conversation_id,
                    question: question.content.clone(),
                    asked_at: question.created_at,
                })
            })
            .collect();
        out.sort_by_key(|r| std::cmp::Reverse(r.asked_at.unix_ms()));
        out.truncate(limit as usize);
        Ok(out)
    }
}

impl ConversationRepository for InMemoryLibrary {
    fn create_conversation(&self, c: &Conversation) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        if s.conversations.iter().any(|x| x.id == c.id) {
            return Err(RepoError::Conflict("conversation already exists".into()));
        }
        s.conversations.push(c.clone());
        Ok(())
    }

    fn append_message(&self, m: &AgentMessage) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        if !s.conversations.iter().any(|c| c.id == m.conversation_id) {
            return Err(RepoError::Conflict("no such conversation".into()));
        }
        if s.messages.iter().any(|x| x.id == m.id) {
            return Err(RepoError::Conflict("message already exists".into()));
        }
        s.messages.push(m.clone());
        Ok(())
    }

    fn list_conversations(&self, limit: u32) -> Result<Vec<ConversationSummary>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut out: Vec<ConversationSummary> = s
            .conversations
            .iter()
            .map(|c| {
                let msgs: Vec<_> = s.messages.iter().filter(|m| m.conversation_id == c.id).collect();
                ConversationSummary {
                    conversation: c.clone(),
                    message_count: msgs.len() as u32,
                    last_message_at: msgs.last().map_or(c.created_at, |m| m.created_at),
                }
            })
            .collect();
        out.sort_by_key(|x| std::cmp::Reverse((x.last_message_at.unix_ms(), x.conversation.id)));
        out.truncate(limit as usize);
        Ok(out)
    }

    fn get_messages(&self, id: ConversationId) -> Result<Option<Vec<AgentMessage>>, RepoError> {
        let s = self.0.lock().unwrap();
        if !s.conversations.iter().any(|c| c.id == id) {
            return Ok(None);
        }
        Ok(Some(
            s.messages
                .iter()
                .filter(|m| m.conversation_id == id)
                .cloned()
                .collect(),
        ))
    }

    fn delete_conversation(&self, id: ConversationId) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let before = s.conversations.len();
        s.conversations.retain(|c| c.id != id);
        s.messages.retain(|m| m.conversation_id != id);
        Ok(s.conversations.len() < before)
    }
}

impl LibraryState {
    fn set_note_chunks(&mut self, id: pai_domain::ids::NoteId, n: &crate::ports::NewNote) {
        self.drop_note_chunks(id);
        for text in &n.chunks {
            self.next_chunk += 1;
            let chunk = ChunkId(self.next_chunk);
            self.note_chunks
                .push((chunk, id, n.input.title.clone(), text.clone()));
        }
    }

    fn drop_note_chunks(&mut self, id: pai_domain::ids::NoteId) {
        self.note_chunks.retain(|c| c.1 != id);
        let left: Vec<ChunkId> = self.note_chunks.iter().map(|c| c.0).collect();
        self.note_vectors.retain(|c, _| left.contains(c));
    }
}

impl crate::ports::NoteRepository for InMemoryLibrary {
    fn save_notes(
        &self,
        plugin: &str,
        notes: &[crate::ports::NewNote],
        missing: &[String],
    ) -> Result<pai_domain::note::NoteChanges, RepoError> {
        let mut s = self.0.lock().unwrap();
        let mut done = pai_domain::note::NoteChanges::default();
        for n in notes {
            let hash = n.hash.as_hex().to_owned();
            let mine = |x: &&mut (String, String, pai_domain::note::ReferenceNote)| x.0 == plugin;
            let there = s
                .notes
                .iter_mut()
                .filter(mine)
                .position(|x| x.2.path == n.input.path);
            let at = there.or_else(|| {
                s.notes
                    .iter_mut()
                    .filter(mine)
                    .position(|x| x.1 == hash && missing.contains(&x.2.path))
            });
            let Some(at) = at else {
                s.notes.push((
                    plugin.to_owned(),
                    hash,
                    pai_domain::note::ReferenceNote {
                        id: n.id,
                        path: n.input.path.clone(),
                        title: n.input.title.clone(),
                        text: n.input.text.clone(),
                        author: n.input.author,
                        modified_ms: n.input.modified_ms,
                    },
                ));
                s.set_note_chunks(n.id, n);
                done.added += 1;
                continue;
            };
            let row = s.notes.iter_mut().filter(mine).nth(at).expect("found above");
            let (id, same) = (row.2.id, row.1 == hash);
            let same_title = row.2.title == n.input.title;
            row.1 = hash;
            row.2.path = n.input.path.clone();
            row.2.title = n.input.title.clone();
            row.2.text = n.input.text.clone();
            row.2.author = n.input.author;
            row.2.modified_ms = n.input.modified_ms;
            if !(same && same_title) {
                s.set_note_chunks(id, n);
            }
            match (there.is_none(), same) {
                (true, _) => done.moved += 1,
                (false, true) => done.unchanged += 1,
                (false, false) => done.updated += 1,
            }
        }
        Ok(done)
    }

    fn note_paths(&self, plugin: &str) -> Result<Vec<String>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<String> = s
            .notes
            .iter()
            .filter(|n| n.0 == plugin)
            .map(|n| n.2.path.clone())
            .collect();
        v.sort();
        Ok(v)
    }

    fn delete_notes(&self, plugin: &str, paths: &[String]) -> Result<u32, RepoError> {
        let mut s = self.0.lock().unwrap();
        let ids: Vec<_> = s
            .notes
            .iter()
            .filter(|n| n.0 == plugin && paths.contains(&n.2.path))
            .map(|n| n.2.id)
            .collect();
        for id in &ids {
            s.drop_note_chunks(*id);
            s.notes.retain(|n| n.2.id != *id);
            s.messages
                .retain(|m| !m.notes.iter().any(|r| r.given && r.note_id == *id));
            for m in &mut s.messages {
                m.notes.retain(|r| r.note_id != *id);
            }
        }
        Ok(ids.len() as u32)
    }

    fn get_note(
        &self,
        id: pai_domain::ids::NoteId,
    ) -> Result<Option<pai_domain::note::ReferenceNote>, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(s.notes.iter().find(|n| n.2.id == id).map(|n| n.2.clone()))
    }

    fn search_note_words(
        &self,
        query: &SearchQuery,
        limit: u32,
    ) -> Result<Vec<pai_domain::ids::NoteId>, RepoError> {
        let s = self.0.lock().unwrap();
        let terms: Vec<String> = query.terms().iter().map(|t| fold(t)).collect();
        let mut hits: Vec<(usize, pai_domain::ids::NoteId)> = s
            .note_chunks
            .iter()
            .filter_map(|(_, id, title, text)| {
                let all: Vec<String> = words(&format!("{title} {text}")).map(fold).collect();
                let n = terms.iter().filter(|t| all.contains(t)).count();
                (n > 0).then_some((n, *id))
            })
            .collect();
        hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        Ok(hits.into_iter().take(limit as usize).map(|h| h.1).collect())
    }

    fn use_note_model(&self, model_id: &str, dimensions: usize) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        let model = Some((model_id.to_owned(), dimensions));
        if s.note_model != model {
            s.note_vectors.clear();
            s.note_model = model;
        }
        Ok(())
    }

    fn pending_note_chunks(&self, limit: u32) -> Result<Vec<PendingChunk>, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(s.note_chunks
            .iter()
            .filter(|c| !s.note_vectors.contains_key(&c.0))
            .take(limit as usize)
            .map(|c| PendingChunk {
                chunk_id: c.0,
                text: format!("{}\n{}", c.2, c.3),
            })
            .collect())
    }

    fn pending_note_count(&self) -> Result<u64, RepoError> {
        let s = self.0.lock().unwrap();
        Ok((s.note_chunks.len() - s.note_vectors.len()) as u64)
    }

    fn store_note_vectors(&self, vectors: &[(ChunkId, Vec<f32>)]) -> Result<u32, RepoError> {
        let mut s = self.0.lock().unwrap();
        let mut stored = 0;
        for (id, v) in vectors {
            if s.note_chunks.iter().any(|c| c.0 == *id) {
                s.note_vectors.insert(*id, v.clone());
                stored += 1;
            }
        }
        Ok(stored)
    }

    fn nearest_notes(&self, query: &[f32], k: u32) -> Result<Vec<crate::ports::NoteHit>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut hits: Vec<crate::ports::NoteHit> = s
            .note_chunks
            .iter()
            .filter_map(|c| {
                Some(crate::ports::NoteHit {
                    note_id: c.1,
                    similarity: crate::memory::cosine(query, s.note_vectors.get(&c.0)?),
                    text: c.3.clone(),
                })
            })
            .collect();
        hits.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
        hits.truncate(k as usize);
        Ok(hits)
    }
}

impl MemoryRepository for InMemoryLibrary {
    fn pending_sources(
        &self,
        extractor_id: &str,
        max_attempts: u32,
        limit: u32,
    ) -> Result<Vec<ConsolidationWork>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut entries: Vec<&JournalEntryRecord> = s.entries.values().collect();
        entries.sort_by_key(|r| (r.entry.created_at.unix_ms(), r.entry.id));
        Ok(entries
            .into_iter()
            .filter(
                |r| match s.jobs.get(&(r.entry.source_id, extractor_id.to_owned())) {
                    None => true,
                    Some((done, attempts, _)) => !done && *attempts < max_attempts,
                },
            )
            .take(limit as usize)
            .map(|r| ConsolidationWork {
                source_id: r.entry.source_id,
                // The fake keeps one segment per entry; its id is derived.
                segment_id: pai_domain::ids::SegmentId::from_uuid(r.entry.source_id.as_uuid()),
                text: r.text.clone(),
                written_at: r.entry.created_at,
            })
            .collect())
    }

    fn record_extraction(
        &self,
        source_id: SourceId,
        extractor_id: &str,
        result: Result<&[Candidate], &str>,
        at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        let key = (source_id, extractor_id.to_owned());
        let attempts = s.jobs.get(&key).map_or(0, |j| j.1) + 1;
        match result {
            Ok(candidates) => {
                s.candidates.extend(candidates.iter().cloned());
                s.jobs.insert(key, (true, attempts, at));
            }
            Err(_) => {
                s.jobs.insert(key, (false, attempts, at));
            }
        }
        Ok(())
    }

    fn consolidation_stats(
        &self,
        extractor_id: &str,
        max_attempts: u32,
    ) -> Result<ConsolidationStats, RepoError> {
        let pending = self.pending_sources(extractor_id, max_attempts, u32::MAX)?.len() as u64;
        let s = self.0.lock().unwrap();
        let mine = s.jobs.iter().filter(|((_, e), _)| e == extractor_id);
        Ok(ConsolidationStats {
            pending_sources: pending,
            failed_sources: mine
                .clone()
                .filter(|(_, (done, a, _))| !done && *a >= max_attempts)
                .count() as u64,
            candidates_waiting: s
                .candidates
                .iter()
                .filter(|c| c.status == ReviewStatus::Pending)
                .count() as u64,
            last_run_at: mine.map(|(_, (_, _, at))| *at).max_by_key(|t| t.unix_ms()),
        })
    }

    fn list_candidates(&self, status: ReviewStatus, limit: u32) -> Result<Vec<Candidate>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut out: Vec<Candidate> = s
            .candidates
            .iter()
            .filter(|c| c.status == status)
            .cloned()
            .collect();
        // Same order as the library: doubted last, plans and habits first
        // (stable sort keeps proposal order otherwise).
        out.sort_by_key(|c| (c.doubted, crate::memory::review_rank(c)));
        out.truncate(limit as usize);
        Ok(out)
    }

    fn get_candidate(&self, id: CandidateId) -> Result<Option<Candidate>, RepoError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .candidates
            .iter()
            .find(|c| c.id == id)
            .cloned())
    }

    fn candidates_for_source(&self, source_id: SourceId) -> Result<Vec<Candidate>, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(s.candidates
            .iter()
            .filter(|c| c.evidence.source_id == source_id)
            .cloned()
            .collect())
    }

    fn reject_candidate(&self, id: CandidateId, _at: Timestamp) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let Some(c) = s.candidates.iter_mut().find(|c| c.id == id) else {
            return Ok(false);
        };
        c.status = ReviewStatus::Rejected;
        Ok(true)
    }

    fn approve_as_new(&self, candidate: CandidateId, claim: &Claim) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        let c = s
            .candidates
            .iter_mut()
            .find(|c| c.id == candidate)
            .ok_or_else(|| RepoError::Conflict("no such candidate".into()))?;
        c.status = ReviewStatus::Approved;
        s.candidate_claims.insert(candidate, claim.id);
        s.claims.push(claim.clone());
        Ok(())
    }

    fn approve_as_same(
        &self,
        candidate: CandidateId,
        claim: ClaimId,
        evidence: &EvidenceSpan,
        _at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut s = self.0.lock().unwrap();
        let target = s
            .claims
            .iter_mut()
            .find(|c| c.id == claim)
            .ok_or_else(|| RepoError::Conflict("no such memory".into()))?;
        target.evidence.push(evidence.clone());
        let c = s
            .candidates
            .iter_mut()
            .find(|c| c.id == candidate)
            .ok_or_else(|| RepoError::Conflict("no such candidate".into()))?;
        c.status = ReviewStatus::Approved;
        s.candidate_claims.insert(candidate, claim);
        Ok(())
    }

    fn approve_as_update(
        &self,
        candidate: CandidateId,
        older: ClaimId,
        newer: &Claim,
    ) -> Result<(), RepoError> {
        self.approve_as_new(candidate, newer)?;
        let mut s = self.0.lock().unwrap();
        let old = s
            .claims
            .iter_mut()
            .find(|c| c.id == older)
            .ok_or_else(|| RepoError::Conflict("no such memory".into()))?;
        old.superseded_by = Some(newer.id);
        Ok(())
    }

    fn list_claims(&self, include_superseded: bool, limit: u32) -> Result<Vec<Claim>, RepoError> {
        let s = self.0.lock().unwrap();
        let mut v: Vec<Claim> = s
            .claims
            .iter()
            .filter(|c| include_superseded || c.superseded_by.is_none())
            .cloned()
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse((c.approved_at.unix_ms(), c.id)));
        v.truncate(limit as usize);
        Ok(v)
    }

    fn get_claim(&self, id: ClaimId) -> Result<Option<Claim>, RepoError> {
        Ok(self.0.lock().unwrap().claims.iter().find(|c| c.id == id).cloned())
    }

    fn claim_vectors(&self, model_id: &str) -> Result<Vec<ClaimVector>, RepoError> {
        let s = self.0.lock().unwrap();
        Ok(s.claims
            .iter()
            .filter(|c| c.superseded_by.is_none() && !c.needs_review)
            .filter_map(|c| {
                s.claim_vectors
                    .get(&c.id)
                    .filter(|(m, _)| m == model_id)
                    .map(|(_, v)| ClaimVector {
                        claim_id: c.id,
                        vector: v.clone(),
                    })
            })
            .collect())
    }

    fn set_claim_vector(&self, id: ClaimId, model_id: &str, vector: &[f32]) -> Result<(), RepoError> {
        self.0
            .lock()
            .unwrap()
            .claim_vectors
            .insert(id, (model_id.to_owned(), vector.to_vec()));
        Ok(())
    }

    fn confirm_claim(&self, id: ClaimId, statement: &str) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let Some(c) = s.claims.iter_mut().find(|c| c.id == id) else {
            return Ok(false);
        };
        c.statement = statement.to_owned();
        c.needs_review = false;
        s.claim_vectors.remove(&id);
        Ok(true)
    }

    fn forget_claim(&self, id: ClaimId) -> Result<bool, RepoError> {
        let mut s = self.0.lock().unwrap();
        let before = s.claims.len();
        s.claims.retain(|c| c.id != id);
        s.claim_vectors.remove(&id);
        // Keep the proposal as rejected so it is not proposed again.
        let from: Vec<CandidateId> = s
            .candidate_claims
            .iter()
            .filter(|(_, c)| **c == id)
            .map(|(k, _)| *k)
            .collect();
        for c in s.candidates.iter_mut().filter(|c| from.contains(&c.id)) {
            c.status = ReviewStatus::Rejected;
        }
        s.candidate_claims.retain(|_, c| *c != id);
        s.messages
            .retain(|m| !m.memories.iter().any(|r| r.claim_id == id));
        Ok(s.claims.len() < before)
    }
}

/// An extractor for tests: returns scripted proposals for any entry whose
/// text contains the trigger.
pub struct FakeExtractor {
    id: String,
    rules: Vec<(String, RawCandidate)>,
    fail_on: Option<String>,
}

impl FakeExtractor {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            rules: Vec::new(),
            fail_on: None,
        }
    }

    /// When an entry contains `trigger`, propose this memory.
    pub fn propose(mut self, trigger: &str, kind: &str, statement: &str, quote: &str) -> Self {
        self.rules.push((
            trigger.into(),
            RawCandidate {
                kind: kind.into(),
                statement: statement.into(),
                quote: quote.into(),
                doubted: false,
                occurrence: None,
            },
        ));
        self
    }

    /// What the last proposal's quote shows (did, habit, feels_or_thinks…).
    pub fn showing(mut self, occurrence: pai_domain::memory::Occurrence) -> Self {
        if let Some((_, raw)) = self.rules.last_mut() {
            raw.occurrence = Some(occurrence.code().to_owned());
        }
        self
    }

    /// Fail on entries containing `trigger` (to test retries).
    pub fn failing_on(mut self, trigger: &str) -> Self {
        self.fail_on = Some(trigger.into());
        self
    }
}

impl MemoryExtractor for FakeExtractor {
    fn extractor_id(&self) -> &str {
        &self.id
    }

    fn extract(&self, text: &str, _written_at: Timestamp) -> Result<Vec<RawCandidate>, ModelError> {
        if self.fail_on.as_deref().is_some_and(|t| text.contains(t)) {
            return Err(ModelError::Failed("scripted failure".into()));
        }
        Ok(self
            .rules
            .iter()
            .filter(|(t, _)| text.contains(t.as_str()))
            .map(|(_, r)| r.clone())
            .collect())
    }
}

/// A chat model for tests: replies with a fixed text, word by word, and
/// remembers the last prompt it received.
pub struct FakeChat {
    model_id: String,
    reply: String,
    /// Replies used first, one per call, before falling back to `reply`.
    queue: Mutex<std::collections::VecDeque<String>>,
    last: Mutex<Vec<ChatMessage>>,
    /// Prompts longer than this many characters fail as too long.
    max_prompt_chars: Option<usize>,
}

impl FakeChat {
    pub fn replying(reply: &str) -> Self {
        Self {
            model_id: "fake-chat-v1".into(),
            reply: reply.into(),
            queue: Mutex::new(std::collections::VecDeque::new()),
            last: Mutex::new(Vec::new()),
            max_prompt_chars: None,
        }
    }

    /// Answers under another model's id.
    pub fn with_model_id(mut self, id: &str) -> Self {
        self.model_id = id.into();
        self
    }

    /// Fails prompts longer than `chars` characters, like a full context window.
    pub fn with_prompt_limit(mut self, chars: usize) -> Self {
        self.max_prompt_chars = Some(chars);
        self
    }

    /// Replies with each text in turn, then repeats the last one.
    pub fn replying_in_turn(replies: &[&str]) -> Self {
        let last = replies.last().copied().unwrap_or_default();
        let chat = Self::replying(last);
        chat.queue
            .lock()
            .unwrap()
            .extend(replies.iter().map(|r| (*r).to_owned()));
        chat
    }

    /// Answers citing the first evidence entry.
    pub fn citing_first() -> Self {
        Self::replying("D'après ton journal, voici ce que tu as écrit [1].")
    }

    pub fn last_prompt(&self) -> Vec<ChatMessage> {
        self.last.lock().unwrap().clone()
    }
}

impl InferenceModel for FakeChat {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn generate(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
    ) -> Result<GenerationStats, ModelError> {
        *self.last.lock().unwrap() = messages.to_vec();
        let chars: usize = messages.iter().map(|m| m.content.chars().count()).sum();
        if let Some(limit) = self.max_prompt_chars
            && chars > limit
        {
            return Err(ModelError::TooLong(format!("{chars} characters, limit {limit}")));
        }
        let reply = self
            .queue
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| self.reply.clone());
        let mut stats = GenerationStats {
            prompt_tokens: messages
                .iter()
                .map(|m| m.content.split_whitespace().count() as u32)
                .sum(),
            time_to_first_token_ms: 1,
            ..GenerationStats::default()
        };
        for word in reply.split_inclusive(' ').take(options.max_tokens as usize) {
            stats.generated_tokens += 1;
            if on_text(word) == StreamControl::Stop {
                stats.stopped = true;
                break;
            }
        }
        stats.total_ms = 2;
        Ok(stats)
    }
}

/// A repository whose every call fails with the given error.
pub struct FailingJournalRepository(pub RepoError);

impl JournalRepository for FailingJournalRepository {
    fn save_capture(&self, _: &CapturedEntry) -> Result<(), RepoError> {
        Err(self.0.clone())
    }
    fn get_entry(&self, _: JournalEntryId) -> Result<Option<JournalEntryRecord>, RepoError> {
        Err(self.0.clone())
    }
    fn list_by_date(&self, _: LocalDate) -> Result<Vec<JournalEntryRecord>, RepoError> {
        Err(self.0.clone())
    }
    fn list_days(&self, _: u32) -> Result<Vec<DaySummary>, RepoError> {
        Err(self.0.clone())
    }
    fn set_source_scope(&self, _: SourceId, _: PrivacyScope) -> Result<bool, RepoError> {
        Err(self.0.clone())
    }
    fn forget_source(&self, _: SourceId) -> Result<bool, RepoError> {
        Err(self.0.clone())
    }
    fn replace_capture(&self, _: SourceId, _: &CapturedEntry) -> Result<bool, RepoError> {
        Err(self.0.clone())
    }
    fn list_session(&self, _: JournalSessionId) -> Result<Vec<JournalEntryRecord>, RepoError> {
        Err(self.0.clone())
    }
    fn remove_question(&self, _: JournalEntryId) -> Result<bool, RepoError> {
        Err(self.0.clone())
    }
}

/// A deterministic "embedding model" for tests. Words in the same synonym
/// group share a dimension (strongly); all other words share one "noise"
/// dimension (weakly). So texts with related words are close, others are not.
pub struct FakeEmbedder {
    groups: Vec<Vec<String>>,
    id: String,
}

impl FakeEmbedder {
    pub fn with_synonyms(groups: &[&[&str]]) -> Self {
        Self {
            groups: groups
                .iter()
                .map(|g| g.iter().map(|w| fold(w)).collect())
                .collect(),
            id: "fake-embedder-v1".into(),
        }
    }

    /// Same behaviour, different id: simulates switching models.
    pub fn renamed(mut self, id: &str) -> Self {
        self.id = id.into();
        self
    }

    fn vector(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.0f32; self.groups.len() + 1];
        for w in words(text).map(fold) {
            match self
                .groups
                .iter()
                .position(|g| g.iter().any(|s| w.starts_with(s.as_str())))
            {
                Some(i) => v[i] += 1.0,
                None => v[self.groups.len()] += 0.1,
            }
        }
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        v.iter().map(|x| x / norm).collect()
    }
}

impl EmbeddingModel for FakeEmbedder {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dimensions(&self) -> usize {
        self.groups.len() + 1
    }
    fn embed_document(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        Ok(self.vector(text))
    }
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        Ok(self.vector(text))
    }
}

/// A transcriber that returns a fixed text (or error) and records the length
/// of every clip it was given. It never keeps the samples themselves.
pub struct FakeTranscriber {
    result: Result<String, ModelError>,
    calls: Mutex<Vec<usize>>,
}

impl FakeTranscriber {
    pub fn saying(text: &str) -> Self {
        Self {
            result: Ok(text.into()),
            calls: Mutex::new(Vec::new()),
        }
    }

    pub fn failing(message: &str) -> Self {
        Self {
            result: Err(ModelError::Unavailable(message.into())),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// Sample counts of the clips transcribed so far.
    pub fn calls(&self) -> Vec<usize> {
        self.calls.lock().unwrap().clone()
    }
}

impl crate::ports::SpeechTranscriber for FakeTranscriber {
    fn model_id(&self) -> &str {
        "fake-transcriber-v1"
    }
    fn transcribe(&self, samples: &[f32]) -> Result<String, ModelError> {
        self.calls.lock().unwrap().push(samples.len());
        self.result.clone()
    }
}

/// Contract suites. Call them from each adapter's tests with a factory that
/// returns a fresh, empty instance.
pub mod contract {
    use pai_domain::ids::{JournalEntryId, SegmentId, SourceId, TurnId};
    use pai_domain::journal::{CaptureIds, CapturedEntry, capture_text_entry};
    use pai_domain::privacy::{Authorship, PrivacyScope};
    use pai_domain::search::{ScopeFilter, SearchQuery};
    use pai_domain::time::Timestamp;
    use uuid::Uuid;

    use super::*;

    fn ids(n: u128) -> CaptureIds {
        CaptureIds {
            source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 1)),
            segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 2)),
            entry: JournalEntryId::from_uuid(Uuid::from_u128(n * 10 + 3)),
            turn: TurnId::from_uuid(Uuid::from_u128(n * 10 + 4)),
        }
    }

    fn at(unix_ms: i64, offset: i16) -> Timestamp {
        Timestamp::new(unix_ms, offset).unwrap()
    }

    fn save(repo: &impl JournalRepository, n: u128, text: &str) -> CapturedEntry {
        let c = capture_text_entry(text, at(T + n as i64 * 1000, 60), ids(n)).unwrap();
        repo.save_capture(&c).unwrap();
        c
    }

    // 2026-11-16 10:00 UTC
    const T: i64 = 1_794_823_200_000;
    const HOUR: i64 = 3_600_000;

    /// Every `JournalRepository` must pass this.
    pub fn journal_repository<R: JournalRepository>(make: impl Fn() -> R) {
        round_trip_keeps_text_exactly(&make());
        list_by_date_uses_local_day_and_is_ordered(&make());
        list_days_counts_newest_first_and_limits(&make());
        duplicate_save_is_a_conflict_and_changes_nothing(&make());
        unknown_id_is_none(&make());
        scope_change_persists(&make());
        forget_erases_the_entry(&make());
        replace_swaps_the_entry_in_place(&make());
        guided_answers_keep_their_question_apart(&make());
    }

    fn guided(
        repo: &impl JournalRepository,
        n: u128,
        session: u128,
        question: Option<&str>,
        answer: &str,
    ) -> CapturedEntry {
        use pai_domain::ids::JournalSessionId;
        use pai_domain::journal::{AskedQuestion, PromptIds, capture_guided_answer};
        let now = at(T + n as i64 * 1000, 60);
        let c = capture_guided_answer(
            answer,
            question.map(|text| AskedQuestion {
                text,
                asked_at: at(T + n as i64 * 1000 - 500, 60),
            }),
            JournalSessionId::from_uuid(Uuid::from_u128(9_000 + session)),
            now,
            ids(n),
            PromptIds {
                segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 5)),
                turn: TurnId::from_uuid(Uuid::from_u128(n * 10 + 6)),
            },
        )
        .unwrap();
        repo.save_capture(&c).unwrap();
        c
    }

    fn guided_answers_keep_their_question_apart(repo: &impl JournalRepository) {
        let plain = save(repo, 20, "Une entrée libre.");
        let a = guided(
            repo,
            21,
            1,
            Some("Qu'est-ce qui te préoccupe ?"),
            "Le dossier Martin.",
        );
        let b = guided(repo, 22, 1, None, "Et la fatigue.");
        let other = guided(repo, 23, 2, Some("Autre séance ?"), "Autre chose.");

        let r = repo.get_entry(a.entry.id).unwrap().unwrap();
        assert_eq!(r.text, "Le dossier Martin.", "the answer alone is the entry text");
        assert_eq!(r.question.as_deref(), Some("Qu'est-ce qui te préoccupe ?"));
        assert_eq!(r.author, Authorship::User);
        assert_eq!(r.entry, a.entry, "kind and session round-trip");
        assert_eq!(repo.get_entry(plain.entry.id).unwrap().unwrap().question, None);

        let session = a.entry.session_id.unwrap();
        let listed = repo.list_session(session).unwrap();
        assert_eq!(
            listed.iter().map(|r| r.entry.id).collect::<Vec<_>>(),
            [a.entry.id, b.entry.id],
            "only this sitting, oldest first"
        );
        assert_eq!(
            repo.list_by_date(a.entry.local_date()).unwrap().len(),
            4,
            "guided answers are ordinary entries of the day"
        );

        assert!(repo.remove_question(a.entry.id).unwrap());
        let r = repo.get_entry(a.entry.id).unwrap().unwrap();
        assert_eq!(r.question, None);
        assert_eq!(r.text, "Le dossier Martin.", "the answer stays");
        assert!(!repo.remove_question(a.entry.id).unwrap(), "already removed");
        assert!(!repo.remove_question(b.entry.id).unwrap(), "had none");
        assert!(
            !repo
                .remove_question(JournalEntryId::from_uuid(Uuid::from_u128(424_242)))
                .unwrap()
        );

        assert!(repo.forget_source(other.source.id).unwrap());
        assert!(
            repo.list_session(other.entry.session_id.unwrap())
                .unwrap()
                .is_empty()
        );
    }

    fn round_trip_keeps_text_exactly(repo: &impl JournalRepository) {
        let text = "  Noël à la forêt 🌲\n\n\"Quotes\" & 'apostrophes'; DROP TABLE x; --\t";
        let c = capture_text_entry(text, at(T, 60), ids(1)).unwrap();
        repo.save_capture(&c).unwrap();

        let r = repo.get_entry(c.entry.id).unwrap().expect("saved entry is found");
        assert_eq!(r.text, text, "text must round-trip byte for byte");
        assert_eq!(r.entry, c.entry, "entry fields round-trip");
        assert_eq!(r.author, Authorship::User);
        assert_eq!(r.entry.scope, PrivacyScope::PrivateOnly);
    }

    fn list_by_date_uses_local_day_and_is_ordered(repo: &impl JournalRepository) {
        // Saved out of order. 23:30 UTC on the 15th is the 16th in Paris.
        let late = capture_text_entry("second", at(T + 2 * HOUR, 60), ids(2)).unwrap();
        let early = capture_text_entry("first", at(T - 10 * HOUR - 30 * 60_000, 60), ids(3)).unwrap();
        let other_day = capture_text_entry("yesterday", at(T - 24 * HOUR, 60), ids(4)).unwrap();
        for c in [&late, &early, &other_day] {
            repo.save_capture(c).unwrap();
        }

        let day = repo.list_by_date("2026-11-16".parse().unwrap()).unwrap();
        assert_eq!(
            day.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            ["first", "second"]
        );
        let prev = repo.list_by_date("2026-11-15".parse().unwrap()).unwrap();
        assert_eq!(
            prev.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            ["yesterday"]
        );
        assert!(
            repo.list_by_date("2026-01-01".parse().unwrap())
                .unwrap()
                .is_empty()
        );
    }

    fn list_days_counts_newest_first_and_limits(repo: &impl JournalRepository) {
        for (n, day_offset) in [(5, 0), (6, 0), (7, -1), (8, -3)] {
            let c = capture_text_entry("x", at(T + day_offset * 24 * HOUR, 0), ids(n)).unwrap();
            repo.save_capture(&c).unwrap();
        }
        let days = repo.list_days(10).unwrap();
        let got: Vec<_> = days.iter().map(|d| (d.date.to_string(), d.entry_count)).collect();
        assert_eq!(
            got,
            [
                ("2026-11-16".to_string(), 2),
                ("2026-11-15".to_string(), 1),
                ("2026-11-13".to_string(), 1)
            ]
        );
        assert_eq!(repo.list_days(1).unwrap().len(), 1);
    }

    fn duplicate_save_is_a_conflict_and_changes_nothing(repo: &impl JournalRepository) {
        let c = capture_text_entry("original", at(T, 0), ids(9)).unwrap();
        repo.save_capture(&c).unwrap();

        let mut again = capture_text_entry("overwritten?", at(T, 0), ids(9)).unwrap();
        again.entry.scope = PrivacyScope::PublicContentApproved;
        assert!(matches!(repo.save_capture(&again), Err(RepoError::Conflict(_))));

        let r = repo.get_entry(c.entry.id).unwrap().unwrap();
        assert_eq!(r.text, "original");
        assert_eq!(r.entry.scope, PrivacyScope::PrivateOnly);
    }

    fn unknown_id_is_none(repo: &impl JournalRepository) {
        let id = JournalEntryId::from_uuid(Uuid::from_u128(424_242));
        assert_eq!(repo.get_entry(id).unwrap(), None);
        let source = SourceId::from_uuid(Uuid::from_u128(424_242));
        assert!(!repo.set_source_scope(source, PrivacyScope::Professional).unwrap());
        assert!(!repo.forget_source(source).unwrap());
    }

    fn scope_change_persists(repo: &impl JournalRepository) {
        let c = save(repo, 11, "travail");
        assert!(
            repo.set_source_scope(c.source.id, PrivacyScope::Professional)
                .unwrap()
        );
        assert_eq!(
            repo.get_entry(c.entry.id).unwrap().unwrap().entry.scope,
            PrivacyScope::Professional
        );
    }

    fn replace_swaps_the_entry_in_place(repo: &impl JournalRepository) {
        let before = save(repo, 14, "before");
        let old = save(repo, 15, "typo here");
        let after = save(repo, 16, "after");
        // Same time as the old capture, so it keeps its place in the day.
        let edited = capture_text_entry("no typo here", old.entry.created_at, ids(17)).unwrap();
        assert!(repo.replace_capture(old.source.id, &edited).unwrap());
        assert_eq!(repo.get_entry(old.entry.id).unwrap(), None);
        let day = repo.list_by_date(old.entry.local_date()).unwrap();
        assert_eq!(
            day.iter()
                .map(|r| (r.entry.id, r.text.as_str()))
                .collect::<Vec<_>>(),
            [
                (before.entry.id, "before"),
                (edited.entry.id, "no typo here"),
                (after.entry.id, "after")
            ]
        );
        // An unknown source replaces nothing and saves nothing.
        let stray = capture_text_entry("stray", old.entry.created_at, ids(18)).unwrap();
        assert!(!repo.replace_capture(old.source.id, &stray).unwrap());
        assert_eq!(repo.get_entry(stray.entry.id).unwrap(), None);
    }

    fn forget_erases_the_entry(repo: &impl JournalRepository) {
        let keep = save(repo, 12, "keep me");
        let gone = save(repo, 13, "forget me");
        assert!(repo.forget_source(gone.source.id).unwrap());
        assert_eq!(repo.get_entry(gone.entry.id).unwrap(), None);
        let day = repo.list_by_date(gone.entry.local_date()).unwrap();
        assert_eq!(
            day.iter().map(|r| r.entry.id).collect::<Vec<_>>(),
            [keep.entry.id]
        );
        // The id can be saved again only as a brand-new capture; forgetting twice is a no-op.
        assert!(!repo.forget_source(gone.source.id).unwrap());
    }

    /// Every `KeywordSearch` (on top of its journal) must pass this.
    pub fn keyword_search<R: JournalRepository + KeywordSearch>(make: impl Fn() -> R) {
        let repo = make();
        let cafe = save(&repo, 1, "Trop de café hier soir, mal dormi.");
        let budget = save(&repo, 2, "Réunion budget : couper 15 % du marketing.");
        let all = ScopeFilter::all();
        let find = |q: &str, scopes: &ScopeFilter| -> Vec<JournalEntryId> {
            repo.search_keywords(&SearchQuery::parse(q).unwrap(), scopes, 10)
                .unwrap()
                .into_iter()
                .map(|h| h.entry_id)
                .collect()
        };

        // Accent- and case-insensitive, prefix, all terms required.
        assert_eq!(find("CAFE", &all), [cafe.entry.id]);
        assert_eq!(find("reunion budg", &all), [budget.entry.id]);
        // Any term matches; more matching terms rank first.
        assert_eq!(
            find("réunion budget café", &all),
            [budget.entry.id, cafe.entry.id]
        );
        assert_eq!(
            find("mal", &all),
            [cafe.entry.id],
            "short words match exactly, not as prefixes"
        );
        assert!(find("introuvable", &all).is_empty());

        // Snippet highlights the matched word.
        let hit = &repo
            .search_keywords(&SearchQuery::parse("cafe").unwrap(), &all, 10)
            .unwrap()[0];
        let highlighted: Vec<_> = hit.snippet.iter().filter(|p| p.highlight).collect();
        assert!(!highlighted.is_empty());
        assert!(
            highlighted.iter().all(|p| fold(&p.text).starts_with("cafe")),
            "{highlighted:?}"
        );

        // Scope filtering happens in the query, and follows scope changes.
        let work = ScopeFilter::only([PrivacyScope::Professional]).unwrap();
        assert!(
            find("budget", &work).is_empty(),
            "private entry hidden from a professional search"
        );
        repo.set_source_scope(budget.source.id, PrivacyScope::Professional)
            .unwrap();
        assert_eq!(find("budget", &work), [budget.entry.id]);
        repo.set_source_scope(budget.source.id, PrivacyScope::PrivateOnly)
            .unwrap();
        assert!(
            find("budget", &work).is_empty(),
            "narrowing takes effect immediately"
        );

        // A guided question is AI-authored: never indexed, only the answer is.
        let g = guided(
            &repo,
            3,
            1,
            Some("Quelle zorglub te préoccupe ?"),
            "Le dossier Martin.",
        );
        assert!(find("zorglub", &all).is_empty(), "questions are not searchable");
        assert_eq!(find("dossier martin", &all), [g.entry.id]);

        // Forgotten entries are not found.
        repo.forget_source(cafe.source.id).unwrap();
        assert!(find("cafe", &all).is_empty());
    }

    /// Every `NoteRepository` (with its journal and conversations) must pass this.
    pub fn note_repository<
        R: crate::ports::NoteRepository
            + JournalRepository
            + VectorIndex
            + KeywordSearch
            + ConversationRepository,
    >(
        make: impl Fn() -> R,
    ) {
        use pai_domain::ids::{AgentMessageId, NoteId};
        use pai_domain::note::{NoteChanges, NoteInput};
        use pai_domain::privacy::Authorship;

        use crate::ports::{NewNote, NoteRef};

        let repo = make();
        let note = |n: u128, path: &str, text: &str| NewNote {
            id: NoteId::from_uuid(Uuid::from_u128(n)),
            hash: pai_domain::source::ContentHash::of_text(text),
            chunks: vec![text.to_owned()],
            input: NoteInput {
                path: path.into(),
                title: path.trim_end_matches(".md").into(),
                text: text.into(),
                author: Authorship::Unknown,
                modified_ms: Some(T),
            },
        };
        let id = |n: u128| NoteId::from_uuid(Uuid::from_u128(n));
        let changes = |added, updated, moved, unchanged| NoteChanges {
            added,
            updated,
            moved,
            unchanged,
        };
        let entry = save(&repo, 1, "Du levain dans la cuisine");
        let q = |t: &str| SearchQuery::parse(t).unwrap();

        // Saving, and saving the same again.
        let first = [
            note(10, "a.md", "levain et farine"),
            note(11, "b.md", "les anneaux"),
        ];
        assert_eq!(repo.save_notes("p", &first, &[]).unwrap(), changes(2, 0, 0, 0));
        assert_eq!(
            repo.save_notes("p", &[note(12, "a.md", "levain et farine")], &[])
                .unwrap(),
            changes(0, 0, 0, 1)
        );
        assert_eq!(repo.note_paths("p").unwrap(), ["a.md", "b.md"]);
        assert!(repo.note_paths("other").unwrap().is_empty());
        assert_eq!(repo.get_note(id(10)).unwrap().unwrap().text, "levain et farine");
        assert!(repo.get_note(id(12)).unwrap().is_none(), "the first id stays");

        // Vectors, and the journal's index does not see any of it.
        assert_eq!(repo.pending_note_count().unwrap(), 2);
        repo.use_note_model("m", 2).unwrap();
        repo.use_model("m", 2).unwrap();
        let pending = repo.pending_note_chunks(10).unwrap();
        assert_eq!(
            pending[0].text, "a\nlevain et farine",
            "a passage is embedded with its title"
        );
        let vectors = [
            (pending[0].chunk_id, vec![1.0, 0.0]),
            (pending[1].chunk_id, vec![0.0, 1.0]),
        ];
        assert_eq!(repo.store_note_vectors(&vectors).unwrap(), 2);
        assert_eq!(repo.pending_note_count().unwrap(), 0);
        let near = repo.nearest_notes(&[1.0, 0.1], 5).unwrap();
        assert_eq!(near[0].note_id, id(10));
        assert_eq!(near[0].text, "levain et farine");
        assert!(near[0].similarity > near[1].similarity);
        assert_eq!(repo.pending_chunks(10).unwrap().len(), 1, "only the entry");
        assert!(
            repo.nearest(&[1.0, 0.0], &ScopeFilter::all(), 5)
                .unwrap()
                .is_empty()
        );
        let hits = repo
            .search_keywords(&q("levain"), &ScopeFilter::all(), 5)
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entry_id, entry.entry.id);
        assert_eq!(repo.search_note_words(&q("LEVAIN"), 5).unwrap(), [id(10)]);
        assert_eq!(
            repo.search_note_words(&q("b"), 5).unwrap(),
            [id(11)],
            "titles are searched"
        );

        // An answer that was given both notes.
        let conversation = Conversation {
            id: ConversationId::from_uuid(Uuid::from_u128(900)),
            title: "t".into(),
            created_at: at(T, 60),
        };
        repo.create_conversation(&conversation).unwrap();
        let refs = vec![
            NoteRef {
                note_id: id(10),
                number: 1,
                given: true,
                cited: true,
            },
            NoteRef {
                note_id: id(11),
                number: 2,
                given: true,
                cited: false,
            },
        ];
        repo.append_message(&AgentMessage {
            id: AgentMessageId::from_uuid(Uuid::from_u128(901)),
            conversation_id: conversation.id,
            role: AgentRole::Assistant,
            content: "[N1]".into(),
            created_at: at(T, 60),
            evidence: Vec::new(),
            memories: Vec::new(),
            notes: refs.clone(),
            generation: None,
        })
        .unwrap();
        let answers = || repo.get_messages(conversation.id).unwrap().unwrap();
        assert_eq!(answers()[0].notes, refs);

        // New text: same note, old words gone, vector pending, answer kept.
        assert_eq!(
            repo.save_notes("p", &[note(13, "a.md", "seigle")], &[]).unwrap(),
            changes(0, 1, 0, 0)
        );
        assert!(repo.search_note_words(&q("levain"), 5).unwrap().is_empty());
        assert_eq!(repo.pending_note_count().unwrap(), 1);
        assert_eq!(repo.nearest_notes(&[1.0, 0.0], 5).unwrap().len(), 1);
        assert_eq!(repo.get_note(id(10)).unwrap().unwrap().text, "seigle");
        assert_eq!(answers().len(), 1);

        // Moved: same note. The same text under a path still there is a copy.
        let gone = ["a.md".to_owned()];
        assert_eq!(
            repo.save_notes("p", &[note(14, "sub/a.md", "seigle")], &gone)
                .unwrap(),
            changes(0, 0, 1, 0)
        );
        assert_eq!(repo.get_note(id(10)).unwrap().unwrap().path, "sub/a.md");
        assert_eq!(
            repo.save_notes("p", &[note(15, "copy.md", "seigle")], &[])
                .unwrap(),
            changes(1, 0, 0, 0)
        );
        assert_eq!(
            repo.delete_notes("p", &gone).unwrap(),
            0,
            "moved, so nothing is there"
        );
        assert_eq!(answers().len(), 1);

        // Erasing takes the answer with it, and only this plugin's notes.
        assert_eq!(repo.delete_notes("other", &["b.md".into()]).unwrap(), 0);
        assert_eq!(repo.delete_notes("p", &["b.md".into()]).unwrap(), 1);
        assert!(answers().is_empty());
        assert!(repo.get_note(id(11)).unwrap().is_none());
        assert!(repo.nearest_notes(&[0.0, 1.0], 5).unwrap().is_empty());
        assert!(repo.get_entry(entry.entry.id).unwrap().is_some());

        // Said to be the owner's later: the label follows, nothing is redone.
        let mut mine = note(16, "copy.md", "seigle");
        mine.input.author = Authorship::User;
        assert_eq!(repo.save_notes("p", &[mine], &[]).unwrap(), changes(0, 0, 0, 1));
        assert_eq!(repo.get_note(id(15)).unwrap().unwrap().author, Authorship::User);

        // A note that was only listed: erasing it leaves the answer.
        repo.append_message(&AgentMessage {
            id: AgentMessageId::from_uuid(Uuid::from_u128(902)),
            conversation_id: conversation.id,
            role: AgentRole::Assistant,
            content: "[1]".into(),
            created_at: at(T, 60),
            evidence: Vec::new(),
            memories: Vec::new(),
            notes: vec![NoteRef {
                note_id: id(15),
                number: 1,
                given: false,
                cited: false,
            }],
            generation: None,
        })
        .unwrap();
        assert!(!answers()[0].notes[0].given);
        assert_eq!(repo.delete_notes("p", &["copy.md".into()]).unwrap(), 1);
        assert_eq!(answers().len(), 1);
        assert!(answers()[0].notes.is_empty());

        // Another model: every vector is due again.
        repo.use_note_model("m2", 3).unwrap();
        assert_eq!(repo.pending_note_count().unwrap(), 1);
    }

    /// Every `ConversationRepository` (on top of its journal) must pass this.
    pub fn conversation_repository<R: JournalRepository + ConversationRepository>(make: impl Fn() -> R) {
        use pai_domain::ids::AgentMessageId;

        use crate::ports::EvidenceRef;

        let repo = make();
        let cited = save(&repo, 1, "Le poste à Lyon");
        let other = save(&repo, 2, "Le canal");
        let conv = |n: u128, ms: i64| Conversation {
            id: ConversationId::from_uuid(Uuid::from_u128(1000 + n)),
            title: format!("Conversation {n}"),
            created_at: at(T + ms, 60),
        };
        let msg =
            |n: u128, c: &Conversation, role: AgentRole, ms: i64, evidence: Vec<EvidenceRef>| AgentMessage {
                id: AgentMessageId::from_uuid(Uuid::from_u128(2000 + n)),
                conversation_id: c.id,
                role,
                content: format!("message {n}"),
                created_at: at(T + ms, 60),
                evidence,
                memories: Vec::new(),
                notes: Vec::new(),
                generation: (role == AgentRole::Assistant).then(|| {
                    (
                        "model-x".to_string(),
                        GenerationStats {
                            prompt_tokens: 10,
                            reused_prompt_tokens: 0,
                            generated_tokens: 5,
                            time_to_first_token_ms: 300,
                            total_ms: 900,
                            stopped: false,
                        },
                    )
                }),
            };
        let ev = |c: &CapturedEntry, number: u32, cited: bool| EvidenceRef {
            entry_id: c.entry.id,
            source_id: c.source.id,
            number,
            cited,
        };

        let a = conv(1, 0);
        let b = conv(2, 10);
        repo.create_conversation(&a).unwrap();
        repo.create_conversation(&b).unwrap();
        assert!(matches!(
            repo.create_conversation(&a),
            Err(RepoError::Conflict(_))
        ));

        let q1 = msg(1, &a, AgentRole::User, 100, vec![]);
        let a1 = msg(
            2,
            &a,
            AgentRole::Assistant,
            200,
            vec![ev(&cited, 1, true), ev(&other, 2, false)],
        );
        let q2 = msg(3, &a, AgentRole::User, 300, vec![]);
        let a2 = msg(4, &a, AgentRole::Assistant, 400, vec![ev(&other, 1, true)]);
        for m in [&q1, &a1, &q2, &a2] {
            repo.append_message(m).unwrap();
        }
        repo.append_message(&msg(5, &b, AgentRole::User, 50, vec![]))
            .unwrap();

        // Round trip, oldest first, with evidence and generation details.
        assert_eq!(
            repo.get_messages(a.id).unwrap().unwrap(),
            vec![q1.clone(), a1.clone(), q2.clone(), a2.clone()]
        );
        assert_eq!(
            repo.get_messages(ConversationId::from_uuid(Uuid::from_u128(7)))
                .unwrap(),
            None
        );

        // Most recently active first.
        let list = repo.list_conversations(10).unwrap();
        assert_eq!(
            list.iter().map(|s| s.conversation.id).collect::<Vec<_>>(),
            [a.id, b.id]
        );
        assert_eq!(list[0].message_count, 4);
        assert_eq!(list[0].last_message_at, a2.created_at);
        assert_eq!(repo.list_conversations(1).unwrap().len(), 1);

        // Forgetting a source erases the answers that were given it (they may
        // paraphrase it); questions and unrelated answers stay.
        repo.forget_source(cited.source.id).unwrap();
        assert_eq!(repo.get_messages(a.id).unwrap().unwrap(), vec![q1, q2, a2]);

        // Deleting a conversation erases its messages.
        assert!(repo.delete_conversation(a.id).unwrap());
        assert_eq!(repo.get_messages(a.id).unwrap(), None);
        assert!(!repo.delete_conversation(a.id).unwrap());
        assert_eq!(repo.list_conversations(10).unwrap().len(), 1);
    }

    /// Every `MemoryRepository` (with its journal and conversations) must pass this.
    /// The calendar read: every source on its own local day, nothing outside the range.
    pub fn calendar_repository<
        R: JournalRepository
            + ConversationRepository
            + MemoryRepository
            + StyleRepository
            + crate::ports::CalendarRepository,
    >(
        make: impl Fn() -> R,
    ) {
        use pai_domain::ids::{AgentMessageId, CandidateId, ClaimId};
        use pai_domain::memory::{Candidate, Claim, RawCandidate, ReviewStatus, validate};

        use crate::ports::CalendarSource;

        let repo = make();
        let day = |s: &str| s.parse::<LocalDate>().unwrap();
        // 2026-11-16 11:00 local, and 2026-11-17 00:30 local (23:30 UTC the day before).
        let monday = capture_text_entry("Lundi au parc avec Léa.", at(T, 60), ids(1)).unwrap();
        repo.save_capture(&monday).unwrap();
        let late = capture_text_entry("Minuit passé.", at(T + 13 * HOUR + HOUR / 2, 60), ids(2)).unwrap();
        repo.save_capture(&late).unwrap();

        let conv = Conversation {
            id: ConversationId::from_uuid(Uuid::from_u128(1001)),
            title: "Le parc".into(),
            created_at: at(T + HOUR, 60),
        };
        repo.create_conversation(&conv).unwrap();
        let msg = |n: u128, role: AgentRole, ms: i64| AgentMessage {
            id: AgentMessageId::from_uuid(Uuid::from_u128(2000 + n)),
            conversation_id: conv.id,
            role,
            content: format!("message {n}"),
            created_at: at(ms, 60),
            evidence: Vec::new(),
            memories: Vec::new(),
            notes: Vec::new(),
            generation: None,
        };
        repo.append_message(&msg(1, AgentRole::User, T + HOUR)).unwrap();
        repo.append_message(&msg(2, AgentRole::Assistant, T + 2 * HOUR))
            .unwrap();
        // Same conversation, bucketed by its own offset onto the next day.
        repo.append_message(&msg(3, AgentRole::User, T + 13 * HOUR + HOUR / 2))
            .unwrap();

        let work = repo.pending_sources("x-v1", 3, 10).unwrap();
        let cand = |n: u128, statement: &str, quote: &str| {
            let w = &work[0];
            let (kind, statement, evidence) = validate(
                &RawCandidate {
                    kind: "experience".into(),
                    statement: statement.into(),
                    quote: quote.into(),
                    doubted: false,
                    occurrence: None,
                },
                &w.text,
                w.source_id,
                w.segment_id,
                w.written_at,
            )
            .unwrap();
            Candidate {
                id: CandidateId::from_uuid(Uuid::from_u128(5000 + n)),
                kind,
                statement,
                evidence,
                proposed_at: at(T + 30 * HOUR, 60),
                extractor: "x-v1".into(),
                status: ReviewStatus::Pending,
                similar_to: None,
                doubted: false,
                occurrence: None,
            }
        };
        assert_eq!(work[0].source_id, monday.source.id);
        let kept = cand(1, "Est allé au parc avec Léa.", "au parc avec Léa");
        let waiting = cand(2, "Va au parc le lundi.", "Lundi au parc");
        repo.record_extraction(
            monday.source.id,
            "x-v1",
            Ok(&[kept.clone(), waiting.clone()]),
            at(T + 30 * HOUR, 60),
        )
        .unwrap();
        let claim = Claim {
            id: ClaimId::from_uuid(Uuid::from_u128(6001)),
            kind: kept.kind,
            statement: kept.statement.clone(),
            as_of: kept.evidence.written_at,
            approved_at: at(T + 40 * HOUR, 60),
            evidence: vec![kept.evidence.clone()],
            superseded_by: None,
            needs_review: false,
            scope: None,
        };
        repo.approve_as_new(kept.id, &claim).unwrap();

        // Samples: on the day written when known, else the day imported.
        use pai_domain::style::{SampleInput, SampleOrigin, import_sample};
        let sample = |n: u128, title: &str, written_at: Option<Timestamp>| {
            let s = import_sample(
                SampleInput {
                    profile: WritingProfileId::DEFAULT,
                    origin: SampleOrigin::Pasted,
                    title: Some(title),
                    text: &format!("Texte numéro {n} pour le calendrier."),
                    written_at,
                    authorship: Authorship::User,
                    label: None,
                },
                at(T + 2 * HOUR, 60),
                sample_ids(100 + n),
            )
            .unwrap();
            repo.save_sample(&s).unwrap();
            s
        };
        let imported = sample(1, "Importé lundi", None);
        let written = sample(2, "Écrit mardi", Some(at(T + 30 * HOUR, 60)));
        let old = sample(3, "Écrit il y a longtemps", Some(at(T - 400 * 24 * HOUR, 60)));

        let items = repo.calendar_items(day("2026-11-16"), day("2026-11-17")).unwrap();
        let mut seen: Vec<_> = items
            .iter()
            .map(|i| (i.date.to_string(), i.source, i.id, i.count))
            .collect();
        seen.sort();
        assert_eq!(
            seen,
            [
                (
                    "2026-11-16".into(),
                    CalendarSource::Journal,
                    monday.entry.id.as_uuid(),
                    1
                ),
                ("2026-11-16".into(), CalendarSource::Chat, conv.id.as_uuid(), 2),
                ("2026-11-16".into(), CalendarSource::Memory, claim.id.as_uuid(), 1),
                (
                    "2026-11-16".into(),
                    CalendarSource::Review,
                    waiting.id.as_uuid(),
                    1
                ),
                (
                    "2026-11-16".into(),
                    CalendarSource::Sample,
                    imported.sample.id.as_uuid(),
                    1
                ),
                (
                    "2026-11-17".into(),
                    CalendarSource::Journal,
                    late.entry.id.as_uuid(),
                    1
                ),
                ("2026-11-17".into(), CalendarSource::Chat, conv.id.as_uuid(), 1),
                (
                    "2026-11-17".into(),
                    CalendarSource::Sample,
                    written.sample.id.as_uuid(),
                    1
                ),
            ]
        );
        let entry = items
            .iter()
            .find(|i| i.source == CalendarSource::Journal)
            .unwrap();
        assert_eq!(entry.text, "Lundi au parc avec Léa.");
        assert_eq!(entry.scope, Some(PrivacyScope::PrivateOnly));
        let chat = items.iter().find(|i| i.source == CalendarSource::Chat).unwrap();
        assert_eq!((chat.text.as_str(), chat.at), ("Le parc", at(T + HOUR, 60)));
        let memory = items.iter().find(|i| i.source == CalendarSource::Memory).unwrap();
        assert_eq!(memory.memory_kind, Some(kept.kind));
        assert!(!memory.superseded);
        assert!(items.iter().all(|i| i.id != old.sample.id.as_uuid()));

        // The range is inclusive and exact, in local days.
        let only_monday = repo.calendar_items(day("2026-11-16"), day("2026-11-16")).unwrap();
        assert!(only_monday.iter().all(|i| i.date == day("2026-11-16")));
        assert_eq!(only_monday.len(), 5);
        assert!(
            repo.calendar_items(day("2026-11-18"), day("2026-11-30"))
                .unwrap()
                .is_empty()
        );

        // Forgetting an entry removes it, its review and its memory from the calendar.
        assert!(repo.forget_source(monday.source.id).unwrap());
        let after = repo.calendar_items(day("2026-11-16"), day("2026-11-17")).unwrap();
        assert!(after.iter().all(|i| {
            matches!(i.source, CalendarSource::Chat | CalendarSource::Sample)
                || i.id == late.entry.id.as_uuid()
        }));
        assert!(!after.iter().any(|i| i.id == monday.entry.id.as_uuid()));
    }

    pub fn memory_repository<R: JournalRepository + MemoryRepository + ConversationRepository>(
        make: impl Fn() -> R,
    ) {
        use pai_domain::ids::{AgentMessageId, CandidateId, ClaimId};
        use pai_domain::memory::{Candidate, Claim, MemoryKind, RawCandidate, ReviewStatus, validate};

        use crate::ports::MemoryRef;

        let repo = make();
        let lyon = save(
            &repo,
            1,
            "C'est décidé : je refuse le poste à Lyon. Je reste à Paris.",
        );
        let cafe = save(&repo, 2, "Trop de café après 17h, mal dormi encore.");
        let now = at(T + 10_000, 60);

        // Pending, oldest first.
        let pending = repo.pending_sources("x-v1", 3, 10).unwrap();
        assert_eq!(
            pending.iter().map(|w| w.source_id).collect::<Vec<_>>(),
            [lyon.source.id, cafe.source.id]
        );
        assert_eq!(pending[0].text, lyon.segment.text);

        let cand = |n: u128, w: &ConsolidationWork, kind: &str, statement: &str, quote: &str| {
            let (kind, statement, evidence) = validate(
                &RawCandidate {
                    kind: kind.into(),
                    statement: statement.into(),
                    quote: quote.into(),
                    doubted: false,
                    occurrence: None,
                },
                &w.text,
                w.source_id,
                w.segment_id,
                w.written_at,
            )
            .unwrap();
            Candidate {
                id: CandidateId::from_uuid(Uuid::from_u128(5000 + n)),
                kind,
                statement,
                evidence,
                proposed_at: now,
                extractor: "x-v1".into(),
                status: ReviewStatus::Pending,
                similar_to: None,
                // The first one is doubted by the extractor's check; the
                // third is a plan (listed before the undoubted event).
                doubted: n == 1,
                occurrence: match n {
                    2 => Some(Occurrence::Did),
                    3 => Some(Occurrence::WantsOrPlans),
                    _ => None,
                },
            }
        };
        let c1 = cand(
            1,
            &pending[0],
            "decision",
            "A refusé le poste à Lyon.",
            "je refuse le poste à Lyon",
        );
        let c2 = cand(
            2,
            &pending[0],
            "opinion",
            "Préfère rester à Paris.",
            "Je reste à Paris.",
        );
        let c3 = cand(
            3,
            &pending[1],
            "experience",
            "Dort mal à cause du café tardif.",
            "Trop de café après 17h",
        );

        // Recording a source's extraction stores its candidates and its job state.
        repo.record_extraction(lyon.source.id, "x-v1", Ok(&[c1.clone(), c2.clone()]), now)
            .unwrap();
        // Failures are retried up to the limit.
        for _ in 0..3 {
            repo.record_extraction(cafe.source.id, "x-v1", Err("model busy"), now)
                .unwrap();
        }
        assert!(repo.pending_sources("x-v1", 3, 10).unwrap().is_empty());
        let stats = repo.consolidation_stats("x-v1", 3).unwrap();
        assert_eq!(
            (
                stats.pending_sources,
                stats.failed_sources,
                stats.candidates_waiting
            ),
            (0, 1, 2)
        );
        assert_eq!(stats.last_run_at, Some(now));
        // A new extractor makes every entry pending again.
        assert_eq!(repo.pending_sources("x-v2", 3, 10).unwrap().len(), 2);
        repo.record_extraction(cafe.source.id, "x-v2", Ok(std::slice::from_ref(&c3)), now)
            .unwrap();

        // Candidates round-trip.
        assert_eq!(repo.get_candidate(c1.id).unwrap().unwrap(), c1);
        assert_eq!(repo.candidates_for_source(lyon.source.id).unwrap().len(), 2);
        let listed = repo.list_candidates(ReviewStatus::Pending, 10).unwrap();
        assert_eq!(
            listed.iter().map(|c| c.id).collect::<Vec<_>>(),
            [c3.id, c2.id, c1.id],
            "plans first, one-off events next, doubted last"
        );
        assert!(listed[2].doubted);
        assert_eq!(listed[0].occurrence, Some(Occurrence::WantsOrPlans));

        // Reject.
        assert!(repo.reject_candidate(c2.id, now).unwrap());
        assert_eq!(
            repo.get_candidate(c2.id).unwrap().unwrap().status,
            ReviewStatus::Rejected
        );

        // Approve as new, then the same memory again, then an update.
        let claim = |n: u128, c: &Candidate| Claim {
            id: ClaimId::from_uuid(Uuid::from_u128(6000 + n)),
            kind: c.kind,
            statement: c.statement.clone(),
            as_of: c.evidence.written_at,
            approved_at: at(T + 20_000 + n as i64, 60),
            evidence: vec![c.evidence.clone()],
            superseded_by: None,
            needs_review: false,
            scope: None,
        };
        let m1 = claim(1, &c1);
        repo.approve_as_new(c1.id, &m1).unwrap();
        assert_eq!(repo.get_claim(m1.id).unwrap().unwrap(), m1);
        assert_eq!(
            repo.get_candidate(c1.id).unwrap().unwrap().status,
            ReviewStatus::Approved
        );
        repo.approve_as_same(c3.id, m1.id, &c3.evidence, now).unwrap();
        assert_eq!(repo.get_claim(m1.id).unwrap().unwrap().evidence.len(), 2);

        let c4 = cand(
            4,
            &pending[0],
            "decision",
            "Reste à Paris finalement.",
            "Je reste à Paris.",
        );
        repo.record_extraction(lyon.source.id, "x-v3", Ok(std::slice::from_ref(&c4)), now)
            .unwrap();
        let m2 = Claim {
            kind: MemoryKind::Decision,
            ..claim(2, &c4)
        };
        repo.approve_as_update(c4.id, m1.id, &m2).unwrap();
        assert_eq!(
            repo.get_claim(m1.id).unwrap().unwrap().superseded_by,
            Some(m2.id),
            "old kept, superseded"
        );
        assert_eq!(
            repo.list_claims(false, 10)
                .unwrap()
                .iter()
                .map(|c| c.id)
                .collect::<Vec<_>>(),
            [m2.id]
        );
        assert_eq!(repo.list_claims(true, 10).unwrap().len(), 2);

        // Vectors: per model, current memories only.
        repo.set_claim_vector(m1.id, "emb", &[1.0, 0.0]).unwrap();
        repo.set_claim_vector(m2.id, "emb", &[0.0, 1.0]).unwrap();
        let vs = repo.claim_vectors("emb").unwrap();
        assert_eq!(vs.iter().map(|v| v.claim_id).collect::<Vec<_>>(), [m2.id]);
        assert_eq!(vs[0].vector, [0.0, 1.0]);
        assert!(repo.claim_vectors("other").unwrap().is_empty());

        // An answer that used m2 is erased with it; its proposal stays rejected.
        let conv = Conversation {
            id: ConversationId::from_uuid(Uuid::from_u128(7000)),
            title: "q".into(),
            created_at: now,
        };
        repo.create_conversation(&conv).unwrap();
        let answer = |n: u128, claim_id: ClaimId| AgentMessage {
            id: AgentMessageId::from_uuid(Uuid::from_u128(7100 + n)),
            conversation_id: conv.id,
            role: AgentRole::Assistant,
            content: "Tu restes à Paris [M1].".into(),
            created_at: now,
            evidence: Vec::new(),
            memories: vec![MemoryRef {
                claim_id,
                number: 1,
                cited: true,
            }],
            notes: Vec::new(),
            generation: None,
        };
        repo.append_message(&answer(1, m2.id)).unwrap();
        assert!(repo.forget_claim(m2.id).unwrap());
        assert_eq!(repo.get_claim(m2.id).unwrap(), None);
        assert_eq!(
            repo.get_candidate(c4.id).unwrap().unwrap().status,
            ReviewStatus::Rejected
        );
        assert!(repo.get_messages(conv.id).unwrap().unwrap().is_empty());
        assert!(!repo.forget_claim(m2.id).unwrap());

        // Forgetting a source erases its candidates, its evidence and the
        // answers that used its memories. m1 has evidence from both entries:
        // it stays on the other one's, out of answers until reviewed.
        repo.append_message(&answer(2, m1.id)).unwrap();
        repo.forget_source(cafe.source.id).unwrap();
        let m1_after = repo
            .get_claim(m1.id)
            .unwrap()
            .expect("still supported by the other entry");
        assert!(m1_after.needs_review);
        assert!(!m1_after.evidence.is_empty());
        assert!(m1_after.evidence.iter().all(|e| e.source_id != cafe.source.id));
        assert!(
            repo.claim_vectors("emb")
                .unwrap()
                .iter()
                .all(|v| v.claim_id != m1.id)
        );
        assert!(repo.candidates_for_source(cafe.source.id).unwrap().is_empty());
        assert!(repo.get_messages(conv.id).unwrap().unwrap().is_empty());
        assert_eq!(
            repo.candidates_for_source(lyon.source.id).unwrap().len(),
            3,
            "other entry untouched"
        );
    }

    /// Every `VectorIndex` (on top of its journal) must pass this.
    pub fn vector_index<R: JournalRepository + VectorIndex>(make: impl Fn() -> R) {
        let repo = make();
        let model = FakeEmbedder::with_synonyms(&[&["sleep", "nuit", "dormi"], &["budget", "argent"]]);
        let a = save(&repo, 1, "Mal dormi cette nuit");
        let b = save(&repo, 2, "Le budget du trimestre");
        let c = save(&repo, 3, "Une nuit blanche");

        // Before any model: everything is pending.
        assert_eq!(repo.stats().unwrap().pending, 3);
        repo.use_model(model.model_id(), model.dimensions()).unwrap();
        let pending = repo.pending_chunks(10).unwrap();
        assert_eq!(pending.len(), 3);
        // Index in two rounds: resumes where it stopped.
        let first: Vec<_> = pending[..2]
            .iter()
            .map(|p| (p.chunk_id, model.embed_document(&p.text).unwrap()))
            .collect();
        assert_eq!(repo.store_vectors(&first).unwrap(), 2);
        let rest = repo.pending_chunks(10).unwrap();
        assert_eq!(rest.len(), 1);
        let rest: Vec<_> = rest
            .iter()
            .map(|p| (p.chunk_id, model.embed_document(&p.text).unwrap()))
            .collect();
        repo.store_vectors(&rest).unwrap();
        assert_eq!(
            repo.stats().unwrap(),
            IndexStats {
                model_id: Some(model.model_id().into()),
                indexed: 3,
                pending: 0
            }
        );

        // Nearest, best first.
        let q = model.embed_query("sleep").unwrap();
        let all = ScopeFilter::all();
        let hits = repo.nearest(&q, &all, 2).unwrap();
        let got: Vec<_> = hits.iter().map(|h| h.entry_id).collect();
        assert!(got.contains(&a.entry.id) && got.contains(&c.entry.id), "{got:?}");
        assert!(hits[0].similarity >= hits[1].similarity);

        // Scope filter inside the query: k allowed results still come back.
        repo.set_source_scope(b.source.id, PrivacyScope::Professional)
            .unwrap();
        let work = ScopeFilter::only([PrivacyScope::Professional]).unwrap();
        let hits = repo.nearest(&q, &work, 2).unwrap();
        assert_eq!(hits.iter().map(|h| h.entry_id).collect::<Vec<_>>(), [b.entry.id]);
        repo.set_source_scope(b.source.id, PrivacyScope::PrivateOnly)
            .unwrap();
        assert!(
            repo.nearest(&q, &work, 2).unwrap().is_empty(),
            "narrowing takes effect immediately"
        );

        // Forgetting removes vectors; storing for an erased chunk is skipped.
        let a_chunks: Vec<_> = repo
            .nearest(&q, &all, 10)
            .unwrap()
            .into_iter()
            .filter(|h| h.entry_id == a.entry.id)
            .map(|h| h.chunk_id)
            .collect();
        repo.forget_source(a.source.id).unwrap();
        assert!(
            repo.nearest(&q, &all, 10)
                .unwrap()
                .iter()
                .all(|h| h.entry_id != a.entry.id)
        );
        assert_eq!(repo.stats().unwrap().indexed, 2);
        let late = vec![(a_chunks[0], model.embed_document("x").unwrap())];
        assert_eq!(repo.store_vectors(&late).unwrap(), 0);

        // A different model drops old vectors: everything is pending again.
        let other = FakeEmbedder::with_synonyms(&[&["x"]]).renamed("fake-embedder-v2");
        repo.use_model(other.model_id(), other.dimensions()).unwrap();
        let stats = repo.stats().unwrap();
        assert_eq!((stats.indexed, stats.pending), (0, 2));
        assert_eq!(stats.model_id.as_deref(), Some("fake-embedder-v2"));
    }

    // ---------- Style Studio (ADR 0006) ----------

    fn sample_ids(n: u128) -> pai_domain::style::SampleIds {
        pai_domain::style::SampleIds {
            sample: WritingSampleId::from_uuid(Uuid::from_u128(n * 10 + 5)),
            source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 6)),
            segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 7)),
        }
    }

    fn sample(
        n: u128,
        path: &str,
        text: &str,
        authorship: Authorship,
        label: Option<StyleLabel>,
        imported_ms: i64,
    ) -> ImportedSample {
        use pai_domain::style::{SampleInput, SampleOrigin, import_sample};
        import_sample(
            SampleInput {
                profile: WritingProfileId::DEFAULT,
                origin: SampleOrigin::File { path: path.into() },
                title: None,
                text,
                written_at: None,
                authorship,
                label,
            },
            at(imported_ms, 60),
            sample_ids(n),
        )
        .unwrap()
    }

    /// Every `StyleRepository` must pass this.
    pub fn style_repository<R: StyleRepository>(make: impl Fn() -> R) {
        sample_round_trips_exactly(&make());
        duplicate_sample_is_a_conflict_and_changes_nothing(&make());
        samples_list_newest_first_with_filters(&make());
        authorship_and_label_changes_persist(&make());
        delete_erases_the_sample(&make());
        profiles_scope_samples(&make());
        demo_profiles_are_eligible_alone_and_removed_whole(&make());
    }

    fn profiles_scope_samples(repo: &impl StyleRepository) {
        use pai_domain::style::WritingProfile;
        let listed = repo.list_profiles().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            listed[0].0.id,
            WritingProfileId::DEFAULT,
            "the default profile is stored"
        );
        assert_eq!(listed[0].0.name, "Me");

        let work = WritingProfile {
            id: WritingProfileId::from_uuid(Uuid::from_u128(900)),
            name: "Work".into(),
            created_at: at(T, 60),
            demo_key: None,
        };
        repo.create_profile(&work).unwrap();
        let again = WritingProfile {
            id: WritingProfileId::from_uuid(Uuid::from_u128(901)),
            name: "WORK".into(),
            ..work.clone()
        };
        assert!(matches!(repo.create_profile(&again), Err(RepoError::Conflict(_))));

        let essays = Some(StyleLabel::Essays);
        let mut mine = sample(30, "w.md", "for work", Authorship::User, essays, T);
        mine.sample.profile = work.id;
        let me = sample(31, "m.md", "for me", Authorship::User, essays, T);
        repo.save_sample(&mine).unwrap();
        repo.save_sample(&me).unwrap();
        let ghost = WritingProfileId::from_uuid(Uuid::from_u128(902));
        let mut stray = sample(32, "g.md", "nobody", Authorship::User, essays, T);
        stray.sample.profile = ghost;
        assert!(matches!(repo.save_sample(&stray), Err(RepoError::Conflict(_))));

        let texts = |p| {
            repo.eligible_samples(p, StyleLabel::Essays, &ScopeFilter::all())
                .unwrap()
                .into_iter()
                .map(|r| r.text)
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(work.id), ["for work"]);
        assert_eq!(texts(WritingProfileId::DEFAULT), ["for me"]);
        assert_eq!(
            repo.get_sample(mine.sample.id).unwrap().unwrap().sample.profile,
            work.id
        );
        assert_eq!(repo.sample_counts(Some(work.id)).unwrap().total, 1);
        assert_eq!(repo.sample_counts(None).unwrap().total, 2);
        repo.set_sample_vector(mine.sample.id, "m", &[1.0]).unwrap();
        repo.set_sample_vector(me.sample.id, "m", &[2.0]).unwrap();
        let vecs = repo.sample_vectors("m", work.id, StyleLabel::Essays).unwrap();
        assert_eq!(vecs, [(mine.sample.id, vec![1.0])]);
        let counts: Vec<_> = repo
            .list_profiles()
            .unwrap()
            .into_iter()
            .map(|(p, n)| (p.name, n))
            .collect();
        assert_eq!(counts, [("Me".to_string(), 1), ("Work".to_string(), 1)]);
    }

    fn sample_round_trips_exactly(repo: &impl StyleRepository) {
        use pai_domain::style::{SampleInput, SampleOrigin, import_sample};
        let text = "  # Lancement 🚀\n\n\"On a livré\" & 'ça'; DROP TABLE x; --\t\n";
        let pasted = import_sample(
            SampleInput {
                profile: WritingProfileId::DEFAULT,
                origin: SampleOrigin::Pasted,
                title: Some("Mon post"),
                text,
                written_at: Some(at(T - 400 * 24 * HOUR, -300)),
                authorship: Authorship::User,
                label: Some(StyleLabel::Social),
            },
            at(T, 60),
            sample_ids(1),
        )
        .unwrap();
        repo.save_sample(&pasted).unwrap();
        let r = repo
            .get_sample(pasted.sample.id)
            .unwrap()
            .expect("saved sample is found");
        assert_eq!(r.text, text, "text must round-trip byte for byte");
        assert_eq!(r.sample, pasted.sample, "sample fields round-trip");
        assert_eq!(r.sample.scope, PrivacyScope::PrivateOnly);

        let from_file = sample(
            2,
            "dossier/Lettre à Paul.md",
            "Cher Paul",
            Authorship::Unknown,
            None,
            T,
        );
        repo.save_sample(&from_file).unwrap();
        let r = repo.get_sample(from_file.sample.id).unwrap().unwrap();
        assert_eq!(r.sample, from_file.sample);
        assert_eq!(r.sample.origin.path(), Some("dossier/Lettre à Paul.md"));
        assert_eq!(r.sample.written_at, None);

        assert_eq!(
            repo.sample_with_hash(&ContentHash::of_text(text)).unwrap(),
            Some(pasted.sample.id)
        );
        assert_eq!(
            repo.sample_with_hash(&ContentHash::of_text("absent")).unwrap(),
            None
        );
        let unknown = WritingSampleId::from_uuid(Uuid::from_u128(424_242));
        assert_eq!(repo.get_sample(unknown).unwrap(), None);
        assert!(!repo.set_sample_authorship(unknown, Authorship::User).unwrap());
        assert!(!repo.set_sample_label(unknown, None).unwrap());
        assert!(!repo.delete_sample(unknown).unwrap());
    }

    fn duplicate_sample_is_a_conflict_and_changes_nothing(repo: &impl StyleRepository) {
        let original = sample(3, "a.md", "original", Authorship::User, None, T);
        repo.save_sample(&original).unwrap();

        // Same ids, other text.
        let mut same_ids = sample(3, "b.md", "other", Authorship::ThirdParty, None, T);
        same_ids.sample.title = "changed".into();
        assert!(matches!(repo.save_sample(&same_ids), Err(RepoError::Conflict(_))));
        // Other ids, same text.
        let same_text = sample(4, "c.md", "original", Authorship::ThirdParty, None, T);
        assert!(matches!(
            repo.save_sample(&same_text),
            Err(RepoError::Conflict(_))
        ));

        let r = repo.get_sample(original.sample.id).unwrap().unwrap();
        assert_eq!(r.text, "original");
        assert_eq!(r.sample, original.sample);
        assert_eq!(repo.get_sample(same_text.sample.id).unwrap(), None);
        assert_eq!(repo.sample_counts(None).unwrap().total, 1);
    }

    fn samples_list_newest_first_with_filters(repo: &impl StyleRepository) {
        use crate::ports::{LabelFilter, SampleCounts, SampleFilter};
        let long = "mot ".repeat(200);
        for s in [
            sample(5, "b.md", &long, Authorship::User, Some(StyleLabel::Essays), T),
            sample(6, "a.md", "court", Authorship::User, None, T),
            sample(
                7,
                "old.md",
                "vieux",
                Authorship::ThirdParty,
                Some(StyleLabel::Essays),
                T - HOUR,
            ),
            sample(
                8,
                "new.md",
                "neuf",
                Authorship::Unknown,
                Some(StyleLabel::Social),
                T + HOUR,
            ),
        ] {
            repo.save_sample(&s).unwrap();
        }
        let titles = |filter: SampleFilter, limit| {
            repo.list_samples(&filter, limit)
                .unwrap()
                .into_iter()
                .map(|s| s.sample.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(SampleFilter::default(), 10), ["new", "a", "b", "old"]);
        assert_eq!(titles(SampleFilter::default(), 2), ["new", "a"]);
        let mine = SampleFilter {
            profile: None,
            authorship: Some(Authorship::User),
            label: LabelFilter::Any,
        };
        assert_eq!(titles(mine, 10), ["a", "b"]);
        let essays = SampleFilter {
            profile: None,
            authorship: None,
            label: LabelFilter::Is(StyleLabel::Essays),
        };
        assert_eq!(titles(essays, 10), ["b", "old"]);
        let unlabelled = SampleFilter {
            profile: None,
            authorship: None,
            label: LabelFilter::Unlabelled,
        };
        assert_eq!(titles(unlabelled, 10), ["a"]);
        let my_social = SampleFilter {
            profile: None,
            authorship: Some(Authorship::User),
            label: LabelFilter::Is(StyleLabel::Social),
        };
        assert!(titles(my_social, 10).is_empty());

        let b = repo
            .list_samples(&SampleFilter::default(), 10)
            .unwrap()
            .into_iter()
            .find(|s| s.sample.title == "b")
            .unwrap();
        assert_eq!(b.char_count, 800);
        assert_eq!(b.preview, pai_domain::style::preview(&long));
        assert_eq!(
            repo.sample_counts(None).unwrap(),
            SampleCounts {
                total: 4,
                needs_review: 1,
                style_eligible: 2
            }
        );
    }

    fn authorship_and_label_changes_persist(repo: &impl StyleRepository) {
        let s = sample(9, "x.md", "texte", Authorship::Unknown, None, T);
        repo.save_sample(&s).unwrap();
        assert!(repo.set_sample_authorship(s.sample.id, Authorship::User).unwrap());
        assert!(
            repo.set_sample_label(s.sample.id, Some(StyleLabel::Professional))
                .unwrap()
        );
        let r = repo.get_sample(s.sample.id).unwrap().unwrap();
        assert_eq!(r.sample.authorship, Authorship::User);
        assert!(r.sample.is_style_eligible());
        assert_eq!(r.sample.label, Some(StyleLabel::Professional));
        assert!(repo.set_sample_label(s.sample.id, None).unwrap());
        assert!(
            repo.set_sample_authorship(s.sample.id, Authorship::AiGenerated)
                .unwrap()
        );
        let r = repo.get_sample(s.sample.id).unwrap().unwrap();
        assert_eq!(r.sample.label, None);
        assert_eq!(r.sample.authorship, Authorship::AiGenerated);
        assert_eq!(r.text, "texte");

        // Scope lives on the source; the LinkedIn label round-trips.
        assert!(
            repo.set_sample_scope(s.sample.id, PrivacyScope::PublicContentApproved)
                .unwrap()
        );
        assert!(
            repo.set_sample_label(s.sample.id, Some(StyleLabel::Social))
                .unwrap()
        );
        let r = repo.get_sample(s.sample.id).unwrap().unwrap();
        assert_eq!(r.sample.scope, PrivacyScope::PublicContentApproved);
        assert_eq!(r.sample.label, Some(StyleLabel::Social));
        let missing = WritingSampleId::from_uuid(Uuid::from_u128(424_243));
        assert!(
            !repo
                .set_sample_scope(missing, PrivacyScope::Professional)
                .unwrap()
        );

        // LinkedIn origins keep their link, or none.
        use pai_domain::style::{SampleInput, SampleOrigin, import_sample};
        for (n, origin) in [
            (
                70,
                SampleOrigin::LinkedInPost {
                    link: Some("https://www.linkedin.com/feed/update/urn:li:share:1".into()),
                },
            ),
            (71, SampleOrigin::LinkedInComment { link: None }),
        ] {
            let li = import_sample(
                SampleInput {
                    origin: origin.clone(),
                    title: None,
                    text: &format!("LinkedIn text number {n}"),
                    written_at: Some(at(T, 0)),
                    authorship: Authorship::User,
                    label: Some(StyleLabel::Social),
                    profile: pai_domain::ids::WritingProfileId::DEFAULT,
                },
                at(T, 60),
                sample_ids(n),
            )
            .unwrap();
            repo.save_sample(&li).unwrap();
            let back = repo.get_sample(li.sample.id).unwrap().unwrap();
            assert_eq!(back.sample.origin, origin);
            assert_eq!(back.sample, li.sample);
        }
    }

    fn demo_profiles_are_eligible_alone_and_removed_whole(repo: &impl StyleRepository) {
        use pai_domain::style::{SampleInput, SampleOrigin, import_sample};
        let demo = WritingProfile {
            id: WritingProfileId::from_uuid(Uuid::from_u128(950)),
            name: "Ada".into(),
            created_at: at(T, 60),
            demo_key: Some("ada".into()),
        };
        repo.create_profile(&demo).unwrap();
        // One profile per demo key, whatever its name.
        let twin = WritingProfile {
            id: WritingProfileId::from_uuid(Uuid::from_u128(951)),
            name: "Ada (demo)".into(),
            ..demo.clone()
        };
        assert!(matches!(repo.create_profile(&twin), Err(RepoError::Conflict(_))));
        let social = Some(StyleLabel::Social);
        let d = import_sample(
            SampleInput {
                profile: demo.id,
                origin: SampleOrigin::Demo {
                    source: "https://www.gutenberg.org/ebooks/1".into(),
                },
                title: Some("Line"),
                text: "A public-domain line.",
                written_at: None,
                authorship: Authorship::ThirdParty,
                label: social,
            },
            at(T, 60),
            sample_ids(40),
        )
        .unwrap();
        repo.save_sample(&d).unwrap();
        // A third-party sample the owner pasted stays ineligible.
        let theirs = sample(41, "t.md", "someone else", Authorship::ThirdParty, social, T);
        repo.save_sample(&theirs).unwrap();
        let mine = sample(42, "m.md", "my words", Authorship::User, social, T);
        repo.save_sample(&mine).unwrap();

        assert_eq!(repo.get_sample(d.sample.id).unwrap().unwrap().sample, d.sample);
        let all = ScopeFilter::all();
        let ids = |p| -> Vec<WritingSampleId> {
            repo.eligible_samples(p, StyleLabel::Social, &all)
                .unwrap()
                .into_iter()
                .map(|r| r.sample.id)
                .collect()
        };
        assert_eq!(ids(demo.id), [d.sample.id]);
        assert_eq!(ids(WritingProfileId::DEFAULT), [mine.sample.id]);
        assert_eq!(repo.sample_counts(Some(demo.id)).unwrap().style_eligible, 1);
        let listed = repo.list_profiles().unwrap();
        assert_eq!(
            listed
                .iter()
                .find(|(p, _)| p.id == demo.id)
                .unwrap()
                .0
                .demo_key
                .as_deref(),
            Some("ada")
        );

        assert_eq!(repo.remove_demo_profiles().unwrap(), 1);
        assert_eq!(repo.get_sample(d.sample.id).unwrap(), None);
        assert!(repo.get_sample(mine.sample.id).unwrap().is_some());
        assert!(repo.get_sample(theirs.sample.id).unwrap().is_some());
        assert!(repo.list_profiles().unwrap().iter().all(|(p, _)| !p.is_demo()));
        assert_eq!(repo.remove_demo_profiles().unwrap(), 0);
    }

    fn delete_erases_the_sample(repo: &impl StyleRepository) {
        let keep = sample(10, "keep.md", "keep me", Authorship::User, None, T);
        let gone = sample(11, "gone.md", "forget me", Authorship::User, None, T);
        repo.save_sample(&keep).unwrap();
        repo.save_sample(&gone).unwrap();
        assert!(repo.delete_sample(gone.sample.id).unwrap());
        assert_eq!(repo.get_sample(gone.sample.id).unwrap(), None);
        assert_eq!(repo.sample_with_hash(&gone.sample.content_hash).unwrap(), None);
        let left: Vec<_> = repo
            .list_samples(&crate::ports::SampleFilter::default(), 10)
            .unwrap()
            .into_iter()
            .map(|s| s.sample.id)
            .collect();
        assert_eq!(left, [keep.sample.id]);
        assert!(!repo.delete_sample(gone.sample.id).unwrap());
        // The same text can come back as a new sample.
        let again = sample(12, "gone.md", "forget me", Authorship::User, None, T);
        repo.save_sample(&again).unwrap();
    }

    // ---------- Style Studio slice 2: profiles and retrieval ----------

    /// Every `StyleRepository` must also pass this (slice 2 methods).
    pub fn style_profile_repository<R: StyleRepository>(make: impl Fn() -> R) {
        eligible_samples_are_owner_authored_of_the_label_and_scope(&make());
        sample_vectors_follow_model_eligibility_and_deletion(&make());
        observation_overrides_round_trip_per_label(&make());
    }

    fn eligible_samples_are_owner_authored_of_the_label_and_scope(repo: &impl StyleRepository) {
        let essays = Some(StyleLabel::Essays);
        let mine_new = sample(20, "new.md", "mine new", Authorship::User, essays, T + HOUR);
        let mine_old = sample(21, "old.md", "mine old", Authorship::User, essays, T);
        let theirs = sample(22, "t.md", "theirs", Authorship::ThirdParty, essays, T);
        let unknown = sample(23, "u.md", "unknown", Authorship::Unknown, essays, T);
        let other_label = sample(
            24,
            "s.md",
            "social",
            Authorship::User,
            Some(StyleLabel::Social),
            T,
        );
        let unlabelled = sample(25, "n.md", "none", Authorship::User, None, T);
        for s in [&mine_new, &mine_old, &theirs, &unknown, &other_label, &unlabelled] {
            repo.save_sample(s).unwrap();
        }
        let ids = |scopes: &ScopeFilter| {
            repo.eligible_samples(WritingProfileId::DEFAULT, StyleLabel::Essays, scopes)
                .unwrap()
                .into_iter()
                .map(|r| r.sample.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&ScopeFilter::all()), [mine_old.sample.id, mine_new.sample.id]);
        let full = repo
            .eligible_samples(WritingProfileId::DEFAULT, StyleLabel::Essays, &ScopeFilter::all())
            .unwrap();
        assert_eq!(full[0].text, "mine old");
        assert_eq!(full[0].sample, mine_old.sample);

        // Samples are Private Only: a request allowing only other scopes sees none.
        let public =
            ScopeFilter::only([PrivacyScope::Professional, PrivacyScope::PublicContentApproved]).unwrap();
        assert!(ids(&public).is_empty());

        // Re-attributing or re-labelling takes effect at once.
        repo.set_sample_authorship(theirs.sample.id, Authorship::User)
            .unwrap();
        repo.set_sample_label(mine_new.sample.id, None).unwrap();
        assert_eq!(ids(&ScopeFilter::all()), [mine_old.sample.id, theirs.sample.id]);
    }

    fn sample_vectors_follow_model_eligibility_and_deletion(repo: &impl StyleRepository) {
        let social = Some(StyleLabel::Social);
        let a = sample(30, "a.md", "aaa", Authorship::User, social, T);
        let b = sample(31, "b.md", "bbb", Authorship::User, social, T);
        repo.save_sample(&a).unwrap();
        repo.save_sample(&b).unwrap();
        assert!(repo.set_sample_vector(a.sample.id, "m1", &[1.0, 0.0]).unwrap());
        assert!(repo.set_sample_vector(b.sample.id, "m1", &[0.0, 1.0]).unwrap());
        assert!(
            repo.set_sample_vector(b.sample.id, "m1", &[0.6, 0.8]).unwrap(),
            "replace"
        );
        let mut got = repo
            .sample_vectors("m1", WritingProfileId::DEFAULT, StyleLabel::Social)
            .unwrap();
        got.sort_by_key(|(id, _)| *id);
        assert_eq!(
            got,
            [(a.sample.id, vec![1.0, 0.0]), (b.sample.id, vec![0.6, 0.8])]
        );
        assert!(
            repo.sample_vectors("m2", WritingProfileId::DEFAULT, StyleLabel::Social)
                .unwrap()
                .is_empty()
        );
        assert!(
            repo.sample_vectors("m1", WritingProfileId::DEFAULT, StyleLabel::Essays)
                .unwrap()
                .is_empty()
        );

        // No longer the owner's: its vector is not returned.
        repo.set_sample_authorship(a.sample.id, Authorship::AiGenerated)
            .unwrap();
        let ids: Vec<_> = repo
            .sample_vectors("m1", WritingProfileId::DEFAULT, StyleLabel::Social)
            .unwrap()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, [b.sample.id]);

        assert!(repo.delete_sample(b.sample.id).unwrap());
        assert!(
            repo.sample_vectors("m1", WritingProfileId::DEFAULT, StyleLabel::Social)
                .unwrap()
                .is_empty()
        );
        assert!(!repo.set_sample_vector(b.sample.id, "m1", &[1.0, 0.0]).unwrap());
    }

    fn observation_overrides_round_trip_per_label(repo: &impl StyleRepository) {
        use pai_domain::style_profile::{ObservationKey, ObservationOverride};
        let emoji: ObservationKey = "emoji".parse().unwrap();
        let phrase: ObservationKey = "phrase:0123456789ab".parse().unwrap();
        assert!(repo.observation_overrides(StyleLabel::Social).unwrap().is_empty());

        let corrected = ObservationOverride::Corrected("Mes phrases sont courtes, « vraiment » 😉".into());
        repo.set_observation_override(StyleLabel::Social, &phrase, Some(&corrected), at(T, 60))
            .unwrap();
        repo.set_observation_override(
            StyleLabel::Social,
            &emoji,
            Some(&ObservationOverride::Hidden),
            at(T, 60),
        )
        .unwrap();
        repo.set_observation_override(
            StyleLabel::Essays,
            &emoji,
            Some(&ObservationOverride::Hidden),
            at(T, 60),
        )
        .unwrap();
        assert_eq!(
            repo.observation_overrides(StyleLabel::Social).unwrap(),
            [
                (emoji.clone(), ObservationOverride::Hidden),
                (phrase.clone(), corrected)
            ]
        );

        // Replace, then reset.
        repo.set_observation_override(
            StyleLabel::Social,
            &emoji,
            Some(&ObservationOverride::Corrected("Rare".into())),
            at(T, 60),
        )
        .unwrap();
        repo.set_observation_override(StyleLabel::Social, &phrase, None, at(T, 60))
            .unwrap();
        repo.set_observation_override(StyleLabel::Social, &phrase, None, at(T, 60))
            .unwrap();
        assert_eq!(
            repo.observation_overrides(StyleLabel::Social).unwrap(),
            [(emoji.clone(), ObservationOverride::Corrected("Rare".into()))]
        );
        assert_eq!(
            repo.observation_overrides(StyleLabel::Essays).unwrap(),
            [(emoji, ObservationOverride::Hidden)]
        );
    }

    // ---------- Style drafting and the blind test (ADR 0007) ----------

    fn brief(topic: &str) -> pai_domain::style_eval::DraftBrief {
        pai_domain::style_eval::DraftBrief::new(
            topic,
            &["premier point".into()],
            Some(pai_domain::style_eval::DraftLanguage::French),
        )
        .unwrap()
    }

    fn test_trial(n: u128, sample: WritingSampleId, label: StyleLabel, created_ms: i64) -> Trial {
        use pai_domain::style_eval::{ArmOrder, Screening, TrialDraft};
        Trial {
            id: TrialId::from_uuid(Uuid::from_u128(n)),
            sample_id: sample,
            label,
            model_id: "fake-chat-v1".into(),
            seed: 4_294_967_295,
            order: ArmOrder::from_random(n),
            created_at: at(created_ms, 60),
            judged_at: None,
            drafts: Arm::ALL
                .into_iter()
                .map(|arm| TrialDraft {
                    arm,
                    text: Some(format!("Brouillon {} « é » 🚀\n", arm.code())),
                    example_ids: if arm.uses_examples() { vec![sample] } else { vec![] },
                    screening: Screening {
                        profile_distance: (arm != Arm::A).then_some(0.25),
                        longest_copy: 3,
                        copy_share: 0.125,
                        unsupported: 2,
                        lifted: 1,
                        rewrites: if arm == Arm::B { 2 } else { 0 },
                        off_brief: if arm == Arm::C { 0.375 } else { 0.0 },
                        drift_rewrites: if arm == Arm::C { 1 } else { 0 },
                        borrowed: (arm != Arm::A).then_some(0.25),
                    },
                    judgment: None,
                })
                .collect(),
        }
    }

    /// Every `StyleEvalRepository` (on top of its `StyleRepository`) must pass this.
    pub fn style_eval_repository<R: StyleRepository + StyleEvalRepository>(make: impl Fn() -> R) {
        test_cases_round_trip_and_are_held_out(&make());
        trials_round_trip_and_judging_erases_drafts(&make());
        deleting_a_sample_deletes_its_test_case_and_trials(&make());
    }

    fn test_cases_round_trip_and_are_held_out(repo: &(impl StyleRepository + StyleEvalRepository)) {
        use pai_domain::style_eval::{BriefSource, TestCase};
        let essays = Some(StyleLabel::Essays);
        let held = sample(40, "held.md", "held out", Authorship::User, essays, T);
        let kept = sample(41, "kept.md", "kept", Authorship::User, essays, T);
        repo.save_sample(&held).unwrap();
        repo.save_sample(&kept).unwrap();
        let case = TestCase {
            sample_id: held.sample.id,
            brief: brief("Sujet « test »"),
            source: BriefSource::ModelEdited,
            created_at: at(T, 60),
        };
        assert!(repo.set_test_case(&case).unwrap());
        assert_eq!(repo.get_test_case(held.sample.id).unwrap(), Some(case.clone()));
        assert_eq!(
            repo.list_test_cases(StyleLabel::Essays).unwrap(),
            std::slice::from_ref(&case)
        );
        assert!(repo.list_test_cases(StyleLabel::Social).unwrap().is_empty());

        // Held out of retrieval and profiles.
        let eligible: Vec<_> = repo
            .eligible_samples(WritingProfileId::DEFAULT, StyleLabel::Essays, &ScopeFilter::all())
            .unwrap()
            .into_iter()
            .map(|r| r.sample.id)
            .collect();
        assert_eq!(eligible, [kept.sample.id]);

        // Replace the brief; brief without language and points.
        let replaced = TestCase {
            brief: pai_domain::style_eval::DraftBrief::new("Autre", &[], None).unwrap(),
            source: BriefSource::Owner,
            ..case
        };
        assert!(repo.set_test_case(&replaced).unwrap());
        assert_eq!(repo.get_test_case(held.sample.id).unwrap(), Some(replaced));

        // A missing sample cannot be a test sample.
        let ghost = TestCase {
            sample_id: WritingSampleId::from_uuid(Uuid::from_u128(424_242)),
            brief: brief("x"),
            source: BriefSource::Owner,
            created_at: at(T, 60),
        };
        assert!(!repo.set_test_case(&ghost).unwrap());

        assert!(repo.remove_test_case(held.sample.id).unwrap());
        assert!(!repo.remove_test_case(held.sample.id).unwrap());
        assert_eq!(repo.get_test_case(held.sample.id).unwrap(), None);
        assert_eq!(
            repo.eligible_samples(WritingProfileId::DEFAULT, StyleLabel::Essays, &ScopeFilter::all())
                .unwrap()
                .len(),
            2
        );
    }

    fn trials_round_trip_and_judging_erases_drafts(repo: &(impl StyleRepository + StyleEvalRepository)) {
        use pai_domain::style_eval::{ArmJudgment, EditStats};
        let s = sample(
            50,
            "s.md",
            "sample",
            Authorship::User,
            Some(StyleLabel::Social),
            T,
        );
        repo.save_sample(&s).unwrap();
        let older = test_trial(51, s.sample.id, StyleLabel::Social, T);
        let newer = test_trial(52, s.sample.id, StyleLabel::Social, T + HOUR);
        repo.save_trial(&older).unwrap();
        repo.save_trial(&newer).unwrap();
        assert!(matches!(repo.save_trial(&older), Err(RepoError::Conflict(_))));

        assert_eq!(repo.get_trial(older.id).unwrap(), Some(older.clone()));
        let ids: Vec<_> = repo
            .list_trials(StyleLabel::Social)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, [newer.id, older.id]);
        assert!(repo.list_trials(StyleLabel::Essays).unwrap().is_empty());

        let edit = EditStats {
            words: 7,
            ratio: 0.5,
            seconds: 42,
        };
        let judgments = [
            (
                Arm::A,
                ArmJudgment {
                    rating: 2,
                    best: false,
                    edit: None,
                },
            ),
            (
                Arm::B,
                ArmJudgment {
                    rating: 5,
                    best: true,
                    edit: Some(edit),
                },
            ),
            (
                Arm::C,
                ArmJudgment {
                    rating: 3,
                    best: false,
                    edit: None,
                },
            ),
        ];
        assert!(
            repo.record_judgment(older.id, &judgments, at(T + 2 * HOUR, 60))
                .unwrap()
        );
        assert!(
            !repo
                .record_judgment(older.id, &judgments, at(T + 3 * HOUR, 60))
                .unwrap(),
            "judged once"
        );
        assert!(
            !repo
                .record_judgment(TrialId::from_uuid(Uuid::from_u128(9_999)), &judgments, at(T, 60))
                .unwrap()
        );
        let judged = repo.get_trial(older.id).unwrap().unwrap();
        assert_eq!(judged.judged_at, Some(at(T + 2 * HOUR, 60)));
        assert!(judged.drafts.iter().all(|d| d.text.is_none()), "drafts erased");
        let b = judged.drafts.iter().find(|d| d.arm == Arm::B).unwrap();
        assert_eq!(b.judgment, Some(judgments[1].1));
        assert_eq!(b.screening, older.drafts[1].screening, "screening kept");
        assert_eq!(b.example_ids, [s.sample.id]);
        // The other trial is untouched.
        assert_eq!(repo.get_trial(newer.id).unwrap(), Some(newer));
    }

    fn deleting_a_sample_deletes_its_test_case_and_trials(
        repo: &(impl StyleRepository + StyleEvalRepository),
    ) {
        use pai_domain::style_eval::{BriefSource, TestCase};
        let s = sample(
            60,
            "gone.md",
            "gone",
            Authorship::User,
            Some(StyleLabel::Other),
            T,
        );
        repo.save_sample(&s).unwrap();
        repo.set_test_case(&TestCase {
            sample_id: s.sample.id,
            brief: brief("x"),
            source: BriefSource::Owner,
            created_at: at(T, 60),
        })
        .unwrap();
        let t = test_trial(61, s.sample.id, StyleLabel::Other, T);
        repo.save_trial(&t).unwrap();
        assert!(repo.delete_sample(s.sample.id).unwrap());
        assert_eq!(repo.get_test_case(s.sample.id).unwrap(), None);
        assert_eq!(repo.get_trial(t.id).unwrap(), None);
        assert!(repo.list_trials(StyleLabel::Other).unwrap().is_empty());
    }
}

/// A PDF reader for tests: returns a fixed text (or error) and counts calls.
pub struct FakePdfReader {
    result: Result<String, DocumentError>,
    calls: AtomicU64,
}

impl FakePdfReader {
    pub fn text(text: &str) -> Self {
        Self {
            result: Ok(text.into()),
            calls: AtomicU64::new(0),
        }
    }

    pub fn failing(error: DocumentError) -> Self {
        Self {
            result: Err(error),
            calls: AtomicU64::new(0),
        }
    }

    pub fn calls(&self) -> u64 {
        self.calls.load(Ordering::SeqCst)
    }
}

impl PdfTextReader for FakePdfReader {
    fn pdf_text(&self, _bytes: &[u8]) -> Result<String, DocumentError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.result.clone()
    }
}
