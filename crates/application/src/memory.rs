//! Memory use cases (M4, ADR-0002): consolidation proposes, the user decides.
//!
//! - [`ConsolidatePending`]: extract candidates from entries not yet
//!   consolidated; every quote is checked against the entry; duplicates and
//!   previously rejected ideas are dropped; likely duplicates or updates of an
//!   existing memory are flagged for the user.
//! - [`ApproveCandidate`] / [`RejectCandidate`]: the only way anything becomes
//!   (or never becomes) a memory.
//! - [`ForgetMemory`], listing and status.

use pai_domain::ids::{CandidateId, ClaimId};
use pai_domain::inference::Scope;
use pai_domain::memory::{
    Candidate, Claim, MemoryKind, Occurrence, Relation, ReviewStatus, fingerprint, validate, validate_edit,
};

use crate::AppError;
use crate::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, Clock, ConsolidationStats, EmbeddingModel, IdGenerator,
    MemoryExtractor, MemoryRepository,
};

/// Extraction attempts per entry before it is left for a manual retry.
pub const MAX_ATTEMPTS: u32 = 3;
/// Above this similarity to an existing memory, a candidate is shown next to
/// it as a possible duplicate or update.
pub const SIMILAR_TO_MEMORY: f32 = 0.85;
/// Above this similarity to a rejected candidate from the same entry, a new
/// proposal is the same idea again: dropped, so rejections stick.
pub const SAME_AS_REJECTED: f32 = 0.88;

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    // Vectors are L2-normalised by the embedding port.
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub struct MemoryDeps<'a> {
    pub memories: &'a dyn MemoryRepository,
    pub embedder: Option<&'a dyn EmbeddingModel>,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdGenerator,
    pub audit: &'a dyn AuditEventSink,
}

impl MemoryDeps<'_> {
    fn audit(&self, operation: &'static str, target: String, ok: bool) {
        let _ = self.audit.record(AuditEvent {
            operation,
            target,
            at: self.clock.now(),
            outcome: if ok {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
    }

    /// Current memories' vectors, embedding any that lack one.
    fn memory_vectors(&self) -> Result<Vec<(ClaimId, Vec<f32>)>, AppError> {
        match self.embedder {
            Some(embedder) => claim_vectors(self.memories, embedder),
            None => Ok(Vec::new()),
        }
    }
}

/// Current memories' vectors, embedding any that lack one (approved while no
/// embedding model was available, or cleared when the text embedded changed).
fn claim_vectors(
    memories: &dyn MemoryRepository,
    embedder: &dyn EmbeddingModel,
) -> Result<Vec<(ClaimId, Vec<f32>)>, AppError> {
    let model = embedder.model_id();
    let mut have: Vec<(ClaimId, Vec<f32>)> = memories
        .claim_vectors(model)?
        .into_iter()
        .map(|v| (v.claim_id, v.vector))
        .collect();
    for claim in memories.list_claims(false, u32::MAX)? {
        if claim.needs_review || have.iter().any(|(id, _)| *id == claim.id) {
            continue;
        }
        let quote = claim.evidence.first().map_or("", |e| e.quote.as_str());
        if let Ok(v) = embedder.embed_document(&memory_text(&claim.statement, quote)) {
            memories.set_claim_vector(claim.id, model, &v)?;
            have.push((claim.id, v));
        }
    }
    Ok(have)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConsolidationProgress {
    pub entries_processed: u32,
    pub candidates_proposed: u32,
    /// Proposals dropped: invalid, ungrounded quote, duplicate or rejected before.
    pub proposals_dropped: u32,
    pub entries_failed: u32,
    pub entries_remaining: u64,
}

pub struct ConsolidatePending<'a> {
    pub deps: MemoryDeps<'a>,
    pub extractor: &'a dyn MemoryExtractor,
}

impl ConsolidatePending<'_> {
    /// Process up to `budget` pending entries. Each entry's result is stored
    /// atomically, so an interruption loses at most the entry in progress.
    pub fn execute(&self, budget: u32) -> Result<ConsolidationProgress, AppError> {
        let d = &self.deps;
        let extractor_id = self.extractor.extractor_id();
        let mut progress = ConsolidationProgress::default();
        let memory_vectors = d.memory_vectors()?;
        let claims = d.memories.list_claims(false, u32::MAX)?;

        for work in d.memories.pending_sources(extractor_id, MAX_ATTEMPTS, budget)? {
            let now = d.clock.now();
            let raw = match self.extractor.extract(&work.text, work.written_at) {
                Ok(raw) => raw,
                Err(e) => {
                    d.memories
                        .record_extraction(work.source_id, extractor_id, Err(&e.to_string()), now)?;
                    progress.entries_failed += 1;
                    continue;
                }
            };
            let earlier = d.memories.candidates_for_source(work.source_id)?;
            let rejected_vectors: Vec<Vec<f32>> = match d.embedder {
                Some(e) => earlier
                    .iter()
                    .filter(|c| c.status == ReviewStatus::Rejected)
                    .filter_map(|c| {
                        e.embed_document(&memory_text(&c.statement, &c.evidence.quote))
                            .ok()
                    })
                    .collect(),
                None => Vec::new(),
            };

            let mut fresh: Vec<Candidate> = Vec::new();
            for r in &raw {
                let Ok((kind, statement, evidence)) =
                    validate(r, &work.text, work.source_id, work.segment_id, work.written_at)
                else {
                    progress.proposals_dropped += 1;
                    continue;
                };
                let fp = fingerprint(&statement);
                let seen = earlier
                    .iter()
                    .chain(&fresh)
                    .any(|c| fingerprint(&c.statement) == fp)
                    || claims.iter().any(|c| fingerprint(&c.statement) == fp);
                if seen {
                    progress.proposals_dropped += 1;
                    continue;
                }
                let vector = d
                    .embedder
                    .and_then(|e| e.embed_document(&memory_text(&statement, &evidence.quote)).ok());
                if let Some(v) = &vector
                    && rejected_vectors.iter().any(|r| cosine(v, r) >= SAME_AS_REJECTED)
                {
                    progress.proposals_dropped += 1;
                    continue;
                }
                let similar_to = vector.as_ref().and_then(|v| {
                    memory_vectors
                        .iter()
                        .map(|(id, m)| (*id, cosine(v, m)))
                        .filter(|(_, s)| *s >= SIMILAR_TO_MEMORY)
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(id, _)| id)
                });
                fresh.push(Candidate {
                    id: CandidateId::from_uuid(d.ids.new_id()),
                    kind,
                    statement,
                    evidence,
                    proposed_at: now,
                    extractor: extractor_id.to_owned(),
                    status: ReviewStatus::Pending,
                    similar_to,
                    doubted: r.doubted,
                    occurrence: r.occurrence.as_deref().and_then(|o| o.parse().ok()),
                });
            }
            d.memories
                .record_extraction(work.source_id, extractor_id, Ok(&fresh), now)?;
            progress.entries_processed += 1;
            progress.candidates_proposed += fresh.len() as u32;
        }
        progress.entries_remaining = d
            .memories
            .consolidation_stats(extractor_id, MAX_ATTEMPTS)?
            .pending_sources;
        d.audit(
            "memory.consolidate",
            format!(
                "entries={} proposed={} dropped={} failed={}",
                progress.entries_processed,
                progress.candidates_proposed,
                progress.proposals_dropped,
                progress.entries_failed
            ),
            true,
        );
        Ok(progress)
    }
}

pub struct ApproveCandidate<'a> {
    pub deps: MemoryDeps<'a>,
}

impl ApproveCandidate<'_> {
    /// Approve a pending candidate, optionally with edited wording, as a new
    /// memory, the same as an existing one, or an update of one. `scope` is
    /// how often the owner says it is true (ADR 0019 phase 2); a "same as"
    /// approval keeps the existing memory's scope.
    pub fn execute(
        &self,
        id: CandidateId,
        edited: Option<&str>,
        relation: Relation,
        scope: Option<Scope>,
    ) -> Result<ClaimId, AppError> {
        let d = &self.deps;
        let candidate = d.memories.get_candidate(id)?.ok_or(AppError::NotFound)?;
        if candidate.status != ReviewStatus::Pending {
            return Err(AppError::InvalidInput(pai_domain::DomainError::InvalidMemory(
                "this proposal was already reviewed",
            )));
        }
        let statement = match edited {
            Some(text) => validate_edit(text)?,
            None => candidate.statement.clone(),
        };
        let now = d.clock.now();
        let new_claim = |id: ClaimId| Claim {
            id,
            kind: candidate.kind,
            statement: statement.clone(),
            as_of: candidate.evidence.written_at,
            approved_at: now,
            evidence: vec![candidate.evidence.clone()],
            superseded_by: None,
            needs_review: false,
            scope,
        };
        let claim_id = match relation {
            Relation::New => {
                let claim = new_claim(ClaimId::from_uuid(d.ids.new_id()));
                d.memories.approve_as_new(id, &claim)?;
                claim.id
            }
            Relation::SameAs(existing) => {
                d.memories.get_claim(existing)?.ok_or(AppError::NotFound)?;
                d.memories
                    .approve_as_same(id, existing, &candidate.evidence, now)?;
                existing
            }
            Relation::Updates(older) => {
                let old = d.memories.get_claim(older)?.ok_or(AppError::NotFound)?;
                if old.superseded_by.is_some() {
                    return Err(AppError::InvalidInput(pai_domain::DomainError::InvalidMemory(
                        "that memory was already updated",
                    )));
                }
                let claim = new_claim(ClaimId::from_uuid(d.ids.new_id()));
                d.memories.approve_as_update(id, older, &claim)?;
                claim.id
            }
        };
        if let (Some(e), Relation::New | Relation::Updates(_)) = (d.embedder, relation)
            && let Ok(v) = e.embed_document(&memory_text(&statement, &candidate.evidence.quote))
        {
            d.memories.set_claim_vector(claim_id, e.model_id(), &v)?;
        }
        d.audit("memory.approve", format!("{id} -> {claim_id}"), true);
        Ok(claim_id)
    }
}

pub struct RejectCandidate<'a> {
    pub deps: MemoryDeps<'a>,
}

impl RejectCandidate<'_> {
    pub fn execute(&self, id: CandidateId) -> Result<(), AppError> {
        let d = &self.deps;
        let candidate = d.memories.get_candidate(id)?.ok_or(AppError::NotFound)?;
        if candidate.status != ReviewStatus::Pending {
            return Err(AppError::InvalidInput(pai_domain::DomainError::InvalidMemory(
                "this proposal was already reviewed",
            )));
        }
        d.memories.reject_candidate(id, d.clock.now())?;
        d.audit("memory.reject", id.to_string(), true);
        Ok(())
    }
}

pub struct ForgetMemory<'a> {
    pub deps: MemoryDeps<'a>,
}

impl ForgetMemory<'_> {
    pub fn execute(&self, id: ClaimId) -> Result<(), AppError> {
        let d = &self.deps;
        let ok = d.memories.forget_claim(id)?;
        d.audit("memory.forget", id.to_string(), ok);
        if ok { Ok(()) } else { Err(AppError::NotFound) }
    }
}

/// The user checked a memory marked for review (an entry it rested on was
/// edited or deleted) and keeps it, with its wording as is or rewritten.
pub struct ConfirmMemory<'a> {
    pub deps: MemoryDeps<'a>,
}

impl ConfirmMemory<'_> {
    pub fn execute(&self, id: ClaimId, edited: Option<&str>) -> Result<Claim, AppError> {
        let d = &self.deps;
        let claim = d.memories.get_claim(id)?.ok_or(AppError::NotFound)?;
        let statement = match edited {
            Some(text) => validate_edit(text)?,
            None => claim.statement.clone(),
        };
        let ok = d.memories.confirm_claim(id, &statement)?;
        d.audit("memory.confirm", id.to_string(), ok);
        d.memories.get_claim(id)?.ok_or(AppError::NotFound)
    }
}

/// The Patterns view (anti-entropic modelling proposal, step 1): what the
/// owner did next to how they said it felt, and what they said matters, from
/// current memories only. Read-only and rule-based: no model call besides
/// embedding memories that lack a vector, and nothing reaches answers.
pub fn memory_patterns(
    memories: &dyn MemoryRepository,
    embedder: Option<&dyn EmbeddingModel>,
) -> Result<pai_domain::patterns::Patterns, AppError> {
    use pai_domain::patterns::{MemoryQuoteRef, find_patterns};

    let claims: Vec<Claim> = memories
        .list_claims(false, u32::MAX)?
        .into_iter()
        .filter(|c| !c.needs_review)
        .collect();
    // What each quote shows was recorded on the proposal it came from.
    let approved = memories.list_candidates(ReviewStatus::Approved, u32::MAX)?;
    let occurrence = |e: &pai_domain::memory::EvidenceSpan| {
        approved
            .iter()
            .find(|c| {
                c.evidence.source_id == e.source_id
                    && c.evidence.byte_start == e.byte_start
                    && c.evidence.byte_end == e.byte_end
            })
            .and_then(|c| c.occurrence)
    };
    let quotes: Vec<MemoryQuoteRef> = claims
        .iter()
        .flat_map(|c| {
            c.evidence.iter().map(|e| MemoryQuoteRef {
                claim: c.id,
                kind: c.kind,
                statement: c.statement.clone(),
                source: e.source_id,
                quote: e.quote.clone(),
                written_at: e.written_at,
                occurrence: occurrence(e),
            })
        })
        .collect();
    let vectors = match embedder {
        Some(e) => claim_vectors(memories, e)?,
        None => Vec::new(),
    };
    let vector = |id: ClaimId| vectors.iter().find(|(c, _)| *c == id).map(|(_, v)| v);
    Ok(find_patterns(&quotes, |a, b| match (vector(a), vector(b)) {
        (Some(x), Some(y)) => cosine(x, y) >= SIMILAR_TO_MEMORY,
        _ => false,
    }))
}

/// Review order within doubted and undoubted proposals: plans and decisions,
/// then habits, feelings and opinions, unlabelled ones, and one-off events
/// last (the eval found `did` proposals are the trivial ones: meals, a
/// beer). Storage sorts the same way.
pub fn review_rank(c: &Candidate) -> u8 {
    match (c.kind, c.occurrence) {
        (_, Some(Occurrence::WantsOrPlans)) | (MemoryKind::Decision, _) => 0,
        (_, Some(Occurrence::Habit)) => 1,
        (_, Some(Occurrence::FeelsOrThinks)) => 2,
        (_, None) => 3,
        (_, Some(Occurrence::Did)) => 4,
    }
}

/// Counts for the consolidation status card.
pub fn consolidation_status(
    memories: &dyn MemoryRepository,
    extractor_id: &str,
) -> Result<ConsolidationStats, AppError> {
    Ok(memories.consolidation_stats(extractor_id, MAX_ATTEMPTS)?)
}

/// What a memory's vector is computed from: the statement and the user's own
/// words. Statements are short paraphrases that can drop the words a question
/// uses ("Préfère courir avant le travail" for "courir me met de bonne
/// humeur"), so the quote is embedded with them.
pub fn memory_text(statement: &str, quote: &str) -> String {
    format!("{statement}\n{quote}")
}

/// Memories to give the agent for a question: the most similar current ones.
pub fn relevant_memories(
    memories: &dyn MemoryRepository,
    embedder: &dyn EmbeddingModel,
    query_vector: &[f32],
    min_similarity: f32,
    limit: usize,
) -> Result<Vec<Claim>, AppError> {
    let mut scored: Vec<(ClaimId, f32)> = claim_vectors(memories, embedder)?
        .into_iter()
        .map(|(id, v)| (id, cosine(query_vector, &v)))
        .filter(|(_, s)| *s >= min_similarity)
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = Vec::new();
    for (id, _) in scored.into_iter().take(limit) {
        if let Some(c) = memories.get_claim(id)?
            && c.superseded_by.is_none()
            && !c.needs_review
        {
            out.push(c);
        }
    }
    Ok(out)
}

/// Readable label for a memory kind (UI and export).
pub fn kind_label(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Fact => "Fact",
        MemoryKind::Experience => "Experience",
        MemoryKind::Event => "Event",
        MemoryKind::Preference => "Preference",
        MemoryKind::Opinion => "Opinion",
        MemoryKind::Value => "Value",
        MemoryKind::Decision => "Decision",
        MemoryKind::Reasoning => "Reasoning",
        MemoryKind::Idea => "Idea",
        MemoryKind::Story => "Story",
        MemoryKind::Interpretation => "Interpretation (hypothesis)",
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::memory::Relation;

    use crate::ports::JournalRepository as _;

    use super::*;
    use crate::journal::{CaptureJournalEntry, JournalDeps};
    use crate::testing::{
        FakeEmbedder, FakeExtractor, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds,
    };

    struct World {
        lib: InMemoryLibrary,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
        embedder: FakeEmbedder,
    }

    impl World {
        fn new() -> Self {
            Self {
                lib: InMemoryLibrary::default(),
                clock: FixedClock::new(1_794_823_200_000, 60),
                ids: SequentialIds::default(),
                audit: RecordingAudit::default(),
                embedder: FakeEmbedder::with_synonyms(&[
                    &["lyon", "poste", "paris"],
                    &["cafe", "dormi", "sommeil"],
                ]),
            }
        }
        fn capture(&self, text: &str) {
            CaptureJournalEntry::new(JournalDeps {
                repo: &self.lib,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            })
            .execute(text)
            .unwrap();
        }
        fn deps(&self) -> MemoryDeps<'_> {
            MemoryDeps {
                memories: &self.lib,
                embedder: Some(&self.embedder),
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            }
        }
        fn consolidate(&self, extractor: &FakeExtractor) -> ConsolidationProgress {
            ConsolidatePending {
                deps: self.deps(),
                extractor,
            }
            .execute(50)
            .unwrap()
        }
        fn pending(&self) -> Vec<Candidate> {
            self.lib.list_candidates(ReviewStatus::Pending, 100).unwrap()
        }
    }

    #[test]
    fn only_grounded_proposals_become_candidates() {
        let w = World::new();
        w.capture("C'est décidé : je refuse le poste à Lyon. Je reste à Paris.");
        let extractor = FakeExtractor::new("x1")
            .propose(
                "Lyon",
                "decision",
                "A refusé le poste à Lyon.",
                "je refuse le poste à Lyon",
            )
            .propose("Lyon", "fact", "A accepté le poste.", "j'accepte le poste à Lyon") // invented quote
            .propose("Lyon", "gossip", "N'importe quoi.", "Je reste à Paris."); // unknown kind
        let p = w.consolidate(&extractor);
        assert_eq!(
            (p.entries_processed, p.candidates_proposed, p.proposals_dropped),
            (1, 1, 2)
        );
        let c = &w.pending()[0];
        assert_eq!(c.evidence.quote, "je refuse le poste à Lyon");
        assert_eq!(
            c.status,
            ReviewStatus::Pending,
            "nothing is a memory before review"
        );
        assert!(w.lib.list_claims(true, 10).unwrap().is_empty());
    }

    #[test]
    fn rejected_ideas_stay_rejected_when_consolidation_runs_again() {
        let w = World::new();
        w.capture("C'est décidé : je refuse le poste à Lyon. Je reste à Paris.");
        let v1 = FakeExtractor::new("x1").propose(
            "Lyon",
            "decision",
            "A refusé le poste à Lyon.",
            "je refuse le poste à Lyon",
        );
        w.consolidate(&v1);
        let id = w.pending()[0].id;
        RejectCandidate { deps: w.deps() }.execute(id).unwrap();

        // A new extractor version re-reads the entry and words it differently.
        let v2 = FakeExtractor::new("x2").propose(
            "Lyon",
            "decision",
            "Refuse le poste de Lyon, reste à Paris.",
            "je refuse le poste à Lyon",
        );
        let p = w.consolidate(&v2);
        assert_eq!(
            (p.entries_processed, p.candidates_proposed, p.proposals_dropped),
            (1, 0, 1)
        );
        assert!(w.pending().is_empty());
        // Even the same wording from the same extractor is dropped.
        let v3 = FakeExtractor::new("x3").propose(
            "Lyon",
            "decision",
            "A refusé le poste à Lyon.",
            "je refuse le poste à Lyon",
        );
        assert_eq!(w.consolidate(&v3).candidates_proposed, 0);
    }

    #[test]
    fn approval_with_edit_creates_a_memory_usable_by_similarity() {
        let w = World::new();
        w.capture("C'est décidé : je refuse le poste à Lyon. Je reste à Paris.");
        w.consolidate(&FakeExtractor::new("x1").propose(
            "Lyon",
            "decision",
            "A refusé Lyon.",
            "je refuse le poste à Lyon",
        ));
        let id = w.pending()[0].id;
        let claim = ApproveCandidate { deps: w.deps() }
            .execute(
                id,
                Some("A refusé le poste à Lyon pour rester à Paris."),
                Relation::New,
                Some(Scope::Particular),
            )
            .unwrap();
        let c = w.lib.get_claim(claim).unwrap().unwrap();
        assert_eq!(c.scope, Some(Scope::Particular), "the owner's scope is kept");
        assert_eq!(c.statement, "A refusé le poste à Lyon pour rester à Paris.");
        assert_eq!(c.evidence[0].quote, "je refuse le poste à Lyon");
        // Embedded for retrieval.
        let q = w.embedder.embed_query("Lyon ?").unwrap();
        assert_eq!(
            relevant_memories(&w.lib, &w.embedder, &q, 0.5, 5).unwrap()[0].id,
            claim
        );
        // Can't be reviewed twice.
        assert!(RejectCandidate { deps: w.deps() }.execute(id).is_err());
    }

    #[test]
    fn similar_proposals_are_flagged_and_can_update_keeping_history() {
        let w = World::new();
        w.capture("J'hésite pour le poste à Lyon, Paris me manquerait.");
        w.capture("C'est décidé : je refuse le poste à Lyon. Je reste à Paris.");
        let x = FakeExtractor::new("x1")
            .propose(
                "J'hésite",
                "opinion",
                "Hésite à accepter le poste à Lyon.",
                "J'hésite pour le poste à Lyon",
            )
            .propose(
                "décidé",
                "decision",
                "Refuse le poste à Lyon et reste à Paris.",
                "je refuse le poste à Lyon",
            );
        w.consolidate(&FakeExtractor::new("x0").propose(
            "J'hésite",
            "opinion",
            "Hésite à accepter le poste à Lyon.",
            "J'hésite pour le poste à Lyon",
        ));
        let first = w.pending()[0].id;
        let older = ApproveCandidate { deps: w.deps() }
            .execute(first, None, Relation::New, None)
            .unwrap();

        w.consolidate(&x);
        let newer = w
            .pending()
            .into_iter()
            .find(|c| c.kind == pai_domain::memory::MemoryKind::Decision)
            .unwrap();
        assert_eq!(newer.similar_to, Some(older), "shown next to the existing memory");
        let updated = ApproveCandidate { deps: w.deps() }
            .execute(newer.id, None, Relation::Updates(older), Some(Scope::Particular))
            .unwrap();
        assert_eq!(
            w.lib.get_claim(older).unwrap().unwrap().superseded_by,
            Some(updated)
        );
        assert_eq!(w.lib.list_claims(false, 10).unwrap().len(), 1);
    }

    /// Patterns view: an activity and how it felt, from the same entry,
    /// across days; a declared value apart; pending proposals ignored.
    #[test]
    fn patterns_pair_what_was_done_with_how_it_felt() {
        let w = World::new();
        w.capture("Atelier vélo ce matin. J'ai perdu la notion du temps.");
        w.clock.set(1_794_823_200_000 + 9 * 86_400_000, 60);
        w.capture("Encore l'atelier vélo. J'ai perdu la notion du temps, encore.");
        w.capture("La famille passe avant tout, je le répète souvent.");
        let x = FakeExtractor::new("x1")
            .propose(
                "Atelier",
                "event",
                "Répare des vélos à l'atelier.",
                "Atelier vélo ce matin",
            )
            .showing(Occurrence::Did)
            .propose(
                "Atelier",
                "experience",
                "Perd la notion du temps à l'atelier.",
                "J'ai perdu la notion du temps",
            )
            .showing(Occurrence::FeelsOrThinks)
            .propose(
                "Encore",
                "event",
                "Répare des vélos à l'atelier.",
                "Encore l'atelier vélo",
            )
            .showing(Occurrence::Did)
            .propose(
                "Encore",
                "experience",
                "Absorbé à l'atelier.",
                "J'ai perdu la notion du temps, encore",
            )
            .showing(Occurrence::FeelsOrThinks)
            .propose(
                "famille",
                "value",
                "La famille passe avant tout.",
                "La famille passe avant tout",
            )
            .propose("famille", "idea", "Pas encore relu.", "je le répète souvent");
        w.consolidate(&x);
        let pending = w.pending();
        let mut first_activity = None;
        for c in &pending {
            if c.statement == "Pas encore relu." {
                continue; // stays pending: never part of a pattern
            }
            let relation = match (c.kind, first_activity) {
                (MemoryKind::Event, Some(older)) => Relation::SameAs(older),
                _ => Relation::New,
            };
            let id = ApproveCandidate { deps: w.deps() }
                .execute(c.id, None, relation, None)
                .unwrap();
            if c.kind == MemoryKind::Event && first_activity.is_none() {
                first_activity = Some(id);
            }
        }

        let p = memory_patterns(&w.lib, Some(&w.embedder)).unwrap();
        assert_eq!(p.lived.len(), 1);
        assert_eq!(p.lived[0].activity, "Répare des vélos à l'atelier.");
        assert_eq!(p.lived[0].days, 2);
        assert_eq!(p.lived[0].moments.len(), 2);
        assert_eq!(p.declared.len(), 1);
        assert_eq!(p.declared[0].statement, "La famille passe avant tout.");
        // Without an embedding model, the same memory still groups its days.
        assert_eq!(memory_patterns(&w.lib, None).unwrap().lived[0].days, 2);
    }

    /// Memory-research experiment 1: correcting one entry keeps a memory
    /// another entry supports, out of answers until the owner checks it.
    #[test]
    fn a_memory_another_entry_supports_survives_and_waits_for_review() {
        let w = World::new();
        w.capture("Je refuse le poste à Lyon, Paris me va.");
        w.capture("Toujours pas de Lyon pour moi, je reste à Paris.");
        let x = FakeExtractor::new("x1")
            .propose(
                "refuse",
                "decision",
                "Reste à Paris plutôt que Lyon.",
                "Je refuse le poste à Lyon",
            )
            .propose(
                "Toujours",
                "decision",
                "Reste à Paris plutôt que Lyon.",
                "je reste à Paris",
            );
        w.consolidate(&x);
        let mut pending = w.pending();
        pending.sort_by_key(|c| c.evidence.written_at.unix_ms());
        let (first, second) = (pending[0].clone(), pending[1].clone());
        let claim = ApproveCandidate { deps: w.deps() }
            .execute(first.id, None, Relation::New, Some(Scope::Most))
            .unwrap();
        ApproveCandidate { deps: w.deps() }
            .execute(second.id, None, Relation::SameAs(claim), Some(Scope::All))
            .unwrap();
        let q = w.embedder.embed_query("Lyon ?").unwrap();
        let found = || relevant_memories(&w.lib, &w.embedder, &q, 0.5, 5).unwrap();
        assert_eq!(found().len(), 1);

        assert!(w.lib.forget_source(first.evidence.source_id).unwrap());
        let kept = w
            .lib
            .get_claim(claim)
            .unwrap()
            .expect("the other entry still supports it");
        assert!(kept.needs_review);
        assert_eq!(
            kept.scope,
            Some(Scope::Most),
            "\"same as\" keeps the memory's scope"
        );
        assert_eq!(kept.evidence, vec![second.evidence.clone()]);
        assert!(found().is_empty(), "not in answers until checked");

        let confirmed = ConfirmMemory { deps: w.deps() }
            .execute(claim, Some("Reste à Paris."))
            .unwrap();
        assert!(!confirmed.needs_review);
        assert_eq!(confirmed.statement, "Reste à Paris.");
        assert_eq!(found()[0].id, claim, "back in answers, embedded again");

        // Without other support, a memory goes with its entry.
        assert!(w.lib.forget_source(second.evidence.source_id).unwrap());
        assert!(w.lib.get_claim(claim).unwrap().is_none());
    }

    #[test]
    fn failing_entries_are_retried_then_left_for_later() {
        let w = World::new();
        w.capture("Entrée qui fait échouer le modèle.");
        let x = FakeExtractor::new("x1").failing_on("échouer");
        for _ in 0..MAX_ATTEMPTS {
            assert_eq!(w.consolidate(&x).entries_failed, 1);
        }
        let p = w.consolidate(&x);
        assert_eq!((p.entries_failed, p.entries_remaining), (0, 0));
        assert_eq!(consolidation_status(&w.lib, "x1").unwrap().failed_sources, 1);
    }

    #[test]
    fn the_in_memory_fake_honours_the_memory_contract() {
        crate::testing::contract::memory_repository(InMemoryLibrary::default);

        crate::testing::contract::note_repository(InMemoryLibrary::default);
    }
}
