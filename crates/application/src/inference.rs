//! Inference graph use cases (ADR 0019, experimental; not wired to the UI).
//!
//! - [`AddToGraph`]: add propositions, steps and conflicts; every change is
//!   validated by the domain graph before it is stored.
//! - [`CheckInferences`]: run the structural verifier against the user's
//!   recorded reports (the default basis).
//! - [`ReviseProposition`]: confirm, reject or withdraw a proposition, keep
//!   the revision, and report what lost its footing.

use pai_domain::ids::PropositionId;
use pai_domain::inference::{Finding, Inference, Proposition, Review};
use pai_domain::privacy::Authorship;

use crate::AppError;
use crate::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, Clock, InferenceGraphRepository, RevisionRecord,
};

/// Whose recorded particular reports count as foundations by default: the
/// user's own (ADR 0008: only the user's words are the user's).
pub const USER_BASIS: &[Authorship] = &[Authorship::User];

pub struct GraphDeps<'a> {
    pub repo: &'a dyn InferenceGraphRepository,
    pub clock: &'a dyn Clock,
    pub audit: &'a dyn AuditEventSink,
}

impl GraphDeps<'_> {
    fn audit(&self, operation: &'static str, target: String) {
        let _ = self.audit.record(AuditEvent {
            operation,
            target,
            at: self.clock.now(),
            outcome: AuditOutcome::Succeeded,
        });
    }
}

pub struct AddToGraph<'a> {
    pub deps: GraphDeps<'a>,
}

impl AddToGraph<'_> {
    pub fn proposition(&self, p: &Proposition) -> Result<(), AppError> {
        let mut g = self.deps.repo.load_graph()?;
        g.add_proposition(p.clone())?;
        self.deps.repo.add_proposition(p, self.deps.clock.now())?;
        self.deps.audit("inference.add_proposition", p.id.to_string());
        Ok(())
    }

    pub fn inference(&self, i: &Inference) -> Result<(), AppError> {
        let mut g = self.deps.repo.load_graph()?;
        g.add_inference(i.clone())?;
        self.deps.repo.add_inference(i)?;
        self.deps.audit("inference.add_step", i.id.to_string());
        Ok(())
    }

    pub fn conflict(&self, a: PropositionId, b: PropositionId) -> Result<(), AppError> {
        let mut g = self.deps.repo.load_graph()?;
        g.add_conflict(a, b)?;
        self.deps.repo.add_conflict(a, b)?;
        Ok(())
    }
}

pub struct CheckInferences<'a> {
    pub repo: &'a dyn InferenceGraphRepository,
    pub clock: &'a dyn Clock,
}

impl CheckInferences<'_> {
    pub fn execute(&self) -> Result<Vec<Finding>, AppError> {
        Ok(self.repo.load_graph()?.verify(USER_BASIS, self.clock.now()))
    }
}

pub struct ReviseProposition<'a> {
    pub deps: GraphDeps<'a>,
}

impl ReviseProposition<'_> {
    /// Returns the other propositions that are no longer anchored.
    pub fn execute(
        &self,
        id: PropositionId,
        review: Review,
        retracted: bool,
    ) -> Result<Vec<PropositionId>, AppError> {
        let d = &self.deps;
        let mut g = d.repo.load_graph()?;
        let lost = g.revise(id, review, retracted, USER_BASIS)?;
        d.repo.record_revision(
            id,
            RevisionRecord {
                at: d.clock.now(),
                review,
                retracted,
            },
        )?;
        d.audit("inference.revise", format!("{id} lost={}", lost.len()));
        Ok(lost)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use pai_domain::ids::{InferenceId, SegmentId, SourceId};
    use pai_domain::inference::{Derivation, InferenceGraph, InferenceKind, Origin, Premise, Scope};
    use pai_domain::memory::EvidenceSpan;
    use pai_domain::time::Timestamp;
    use uuid::Uuid;

    use super::*;
    use crate::ports::RepoError;

    /// The graph in memory, as the port describes it.
    #[derive(Default)]
    struct Fake {
        graph: Mutex<InferenceGraph>,
        revisions: Mutex<Vec<(PropositionId, RevisionRecord)>>,
    }

    impl InferenceGraphRepository for Fake {
        fn load_graph(&self) -> Result<InferenceGraph, RepoError> {
            Ok(self.graph.lock().unwrap().clone())
        }
        fn add_proposition(&self, p: &Proposition, _at: Timestamp) -> Result<(), RepoError> {
            self.graph
                .lock()
                .unwrap()
                .add_proposition(p.clone())
                .map_err(|e| RepoError::Conflict(e.to_string()))
        }
        fn add_inference(&self, i: &Inference) -> Result<(), RepoError> {
            self.graph
                .lock()
                .unwrap()
                .add_inference(i.clone())
                .map_err(|e| RepoError::Conflict(e.to_string()))
        }
        fn add_conflict(&self, a: PropositionId, b: PropositionId) -> Result<(), RepoError> {
            self.graph
                .lock()
                .unwrap()
                .add_conflict(a, b)
                .map_err(|e| RepoError::Conflict(e.to_string()))
        }
        fn record_revision(&self, id: PropositionId, r: RevisionRecord) -> Result<(), RepoError> {
            self.graph
                .lock()
                .unwrap()
                .revise(id, r.review, r.retracted, USER_BASIS)
                .map_err(|e| RepoError::Conflict(e.to_string()))?;
            self.revisions.lock().unwrap().push((id, r));
            Ok(())
        }
        fn revisions(&self, id: PropositionId) -> Result<Vec<RevisionRecord>, RepoError> {
            Ok(self
                .revisions
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _)| *p == id)
                .map(|(_, r)| *r)
                .collect())
        }
        fn forget_proposition(&self, _id: PropositionId) -> Result<u32, RepoError> {
            Ok(0)
        }
    }

    struct Clock0;
    impl Clock for Clock0 {
        fn now(&self) -> Timestamp {
            Timestamp::new(1_794_823_200_000, 60).unwrap()
        }
    }

    #[derive(Default)]
    struct Audit(Mutex<Vec<&'static str>>);
    impl AuditEventSink for Audit {
        fn record(&self, e: AuditEvent) -> Result<(), RepoError> {
            self.0.lock().unwrap().push(e.operation);
            Ok(())
        }
    }

    fn pid(n: u128) -> PropositionId {
        PropositionId::from_uuid(Uuid::from_u128(n))
    }

    fn report(n: u128, text: &str) -> Proposition {
        let at = Clock0.now();
        Proposition {
            id: pid(n),
            text: text.into(),
            origin: Origin::Recorded {
                span: EvidenceSpan {
                    source_id: SourceId::from_uuid(Uuid::from_u128(n)),
                    segment_id: SegmentId::from_uuid(Uuid::from_u128(n + 100)),
                    byte_start: 0,
                    byte_end: text.len(),
                    quote: text.into(),
                    written_at: at,
                },
                author: Authorship::User,
            },
            as_of: at,
            scope: Scope::Particular,
            review: Review::Unreviewed,
            retracted: false,
            limits: vec![],
        }
    }

    #[test]
    fn invalid_changes_never_reach_storage_and_revisions_report_what_fell() {
        let repo = Fake::default();
        let audit = Audit::default();
        let deps = || GraphDeps {
            repo: &repo,
            clock: &Clock0,
            audit: &audit,
        };
        let add = AddToGraph { deps: deps() };
        add.proposition(&report(1, "Slept four hours on Monday."))
            .unwrap();
        let mut tired = report(2, "Was exhausted all week.");
        tired.origin = Origin::Generated {
            by: "test/reconstruct".into(),
        };
        tired.scope = Scope::Most;
        add.proposition(&tired).unwrap();
        let step = Inference {
            id: InferenceId::from_uuid(Uuid::from_u128(9)),
            premises: vec![Premise {
                proposition: pid(1),
                explicit: true,
            }],
            conclusion: pid(2),
            kind: InferenceKind::Generalisation,
            derivation: Derivation::Reconstructed {
                by: "test/reconstruct".into(),
            },
            retracted: false,
        };
        add.inference(&step).unwrap();
        assert!(add.inference(&step).is_err(), "duplicate refused by the domain");
        assert!(add.conflict(pid(1), pid(77)).is_err());

        let findings = CheckInferences {
            repo: &repo,
            clock: &Clock0,
        }
        .execute()
        .unwrap();
        assert!(
            findings
                .iter()
                .any(|f| matches!(f, Finding::Overgeneralised { situations: 1, .. })),
            "{findings:?}"
        );

        let lost = ReviseProposition { deps: deps() }
            .execute(pid(1), Review::Rejected, false)
            .unwrap();
        assert_eq!(lost, vec![pid(2)]);
        assert_eq!(repo.revisions(pid(1)).unwrap().len(), 1);
        assert!(audit.0.lock().unwrap().contains(&"inference.revise"));
    }
}
