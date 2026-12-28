//! The inference graph on the encrypted library (ADR 0019): round trip,
//! revisions, and forgetting a source erases what was derived from it.

use pai_adapters_storage::{Library, OpenMode};
use pai_application::ports::{InferenceGraphRepository, JournalRepository, LibraryKey, RevisionRecord};
use pai_domain::ids::{InferenceId, JournalEntryId, PropositionId, SegmentId, SourceId, TurnId};
use pai_domain::inference::{
    Anchor, Derivation, Inference, InferenceKind, Origin, Premise, Proposition, Review, Scope,
};
use pai_domain::journal::{CaptureIds, capture_text_entry};
use pai_domain::memory::EvidenceSpan;
use pai_domain::privacy::Authorship;
use pai_domain::time::Timestamp;
use uuid::Uuid;

const USER: &[Authorship] = &[Authorship::User];

fn now() -> Timestamp {
    Timestamp::new(1_794_823_200_000, 60).unwrap()
}

fn pid(n: u128) -> PropositionId {
    PropositionId::from_uuid(Uuid::from_u128(n))
}

/// Capture an entry; returns its source and segment.
fn entry(lib: &Library, n: u128, text: &str) -> (SourceId, SegmentId) {
    let ids = CaptureIds {
        source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 1)),
        segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 2)),
        entry: JournalEntryId::from_uuid(Uuid::from_u128(n * 10 + 3)),
        turn: TurnId::from_uuid(Uuid::from_u128(n * 10 + 4)),
    };
    lib.save_capture(&capture_text_entry(text, now(), ids).unwrap())
        .unwrap();
    (ids.source, ids.segment)
}

fn report(n: u128, (source, segment): (SourceId, SegmentId), text: &str) -> Proposition {
    Proposition {
        id: pid(n),
        text: text.into(),
        origin: Origin::Recorded {
            span: EvidenceSpan {
                source_id: source,
                segment_id: segment,
                byte_start: 0,
                byte_end: text.len(),
                quote: text.into(),
                written_at: now(),
            },
            author: Authorship::User,
        },
        as_of: now(),
        scope: Scope::Particular,
        review: Review::Unreviewed,
        retracted: false,
        limits: vec!["one meeting only".into()],
    }
}

fn generated(n: u128, text: &str, scope: Scope) -> Proposition {
    Proposition {
        id: pid(n),
        text: text.into(),
        origin: Origin::Generated {
            by: "test/reconstruct-v1".into(),
        },
        as_of: now(),
        scope,
        review: Review::Unreviewed,
        retracted: false,
        limits: vec![],
    }
}

fn step(n: u128, premises: &[u128], conclusion: u128) -> Inference {
    Inference {
        id: InferenceId::from_uuid(Uuid::from_u128(500 + n)),
        premises: premises
            .iter()
            .map(|&p| Premise {
                proposition: pid(p),
                explicit: p != 3,
            })
            .collect(),
        conclusion: pid(conclusion),
        kind: InferenceKind::Interpretation,
        derivation: Derivation::Reconstructed {
            by: "test/reconstruct-v1".into(),
        },
        retracted: false,
    }
}

#[test]
fn the_graph_round_trips_and_forgetting_an_entry_erases_what_was_derived_from_it() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(
        &tmp.path().join("lib.db"),
        &LibraryKey::from_bytes([3; 32]),
        OpenMode::CreateIfMissing,
    )
    .unwrap();
    let e1 = entry(&lib, 1, "Marc talked over me twice in the meeting.");
    let e2 = entry(&lib, 2, "Léa asked what I thought and waited.");
    lib.add_proposition(&report(1, e1, "Marc talked over me twice in the meeting."), now())
        .unwrap();
    lib.add_proposition(&report(2, e2, "Léa asked what I thought and waited."), now())
        .unwrap();
    lib.add_proposition(
        &generated(3, "Being talked over is disrespect.", Scope::All),
        now(),
    )
    .unwrap();
    lib.add_proposition(
        &generated(4, "Marc did not respect the user.", Scope::Particular),
        now(),
    )
    .unwrap();
    lib.add_proposition(
        &generated(5, "Colleagues do not respect the user.", Scope::Most),
        now(),
    )
    .unwrap();
    lib.add_inference(&step(1, &[1, 3], 4)).unwrap();
    lib.add_inference(&step(2, &[4], 5)).unwrap();
    lib.add_conflict(pid(5), pid(2)).unwrap();

    let g = lib.load_graph().unwrap();
    assert_eq!(g.propositions().count(), 5);
    assert_eq!(g.inferences().count(), 2);
    assert_eq!(g.conflicts().count(), 1);
    assert_eq!(
        g.proposition(pid(1)).unwrap().limits,
        vec!["one meeting only".to_owned()]
    );
    let rebuilt = g.inferences().find(|i| i.conclusion == pid(4)).unwrap();
    assert_eq!(
        rebuilt,
        &step(1, &[1, 3], 4),
        "premise order and explicitness kept"
    );
    assert_eq!(
        g.anchoring(USER)[&pid(5)],
        Anchor::Unanchored,
        "the assumed norm is not anchored"
    );

    // The user confirms the norm as theirs.
    lib.record_revision(
        pid(3),
        RevisionRecord {
            at: now(),
            review: Review::Confirmed,
            retracted: false,
        },
    )
    .unwrap();
    assert!(lib.load_graph().unwrap().anchoring(USER)[&pid(5)].is_anchored());
    assert_eq!(lib.revisions(pid(3)).unwrap().len(), 2, "added, then confirmed");

    // Forgetting the first entry erases its report and everything derived
    // from it (4 and 5), not the unrelated report or the confirmed norm.
    assert!(lib.forget_source(e1.0).unwrap());
    let g = lib.load_graph().unwrap();
    let left: Vec<PropositionId> = g.propositions().map(|p| p.id).collect();
    assert_eq!(left, vec![pid(2), pid(3)]);
    assert_eq!(g.inferences().count(), 0);
    assert_eq!(g.conflicts().count(), 0);
}

#[test]
fn forgetting_a_proposition_takes_its_dependents_and_drops_steps_that_used_it() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(
        &tmp.path().join("lib.db"),
        &LibraryKey::from_bytes([4; 32]),
        OpenMode::CreateIfMissing,
    )
    .unwrap();
    let e1 = entry(&lib, 1, "Slept four hours.");
    lib.add_proposition(&report(1, e1, "Slept four hours."), now())
        .unwrap();
    lib.add_proposition(
        &generated(3, "Tiredness explains the bad day.", Scope::Particular),
        now(),
    )
    .unwrap();
    lib.add_proposition(&generated(4, "Was irritable.", Scope::Particular), now())
        .unwrap();
    lib.add_inference(&step(1, &[1, 3], 4)).unwrap();
    assert_eq!(
        lib.forget_proposition(pid(3)).unwrap(),
        2,
        "3 and what was derived from it"
    );
    let g = lib.load_graph().unwrap();
    assert_eq!(g.propositions().count(), 1);
    assert_eq!(g.inferences().count(), 0);
    assert!(
        lib.record_revision(
            pid(9),
            RevisionRecord {
                at: now(),
                review: Review::Rejected,
                retracted: false
            }
        )
        .is_err()
    );
}
