//! Typed identifiers. Generated outside the domain (an `IdGenerator` port),
//! so domain logic stays deterministic. Stored as UUID text.

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;

use crate::DomainError;

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident, $kind:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(Uuid);

        impl $name {
            pub const fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }
            pub const fn as_uuid(&self) -> Uuid {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = DomainError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s).map(Self).map_err(|_| DomainError::UnknownValue {
                    kind: $kind,
                    value: s.to_owned(),
                })
            }
        }
    };
}

id_type!(
    /// A stored original: a journal entry, an imported file, a transcript.
    SourceId,
    "source id"
);
id_type!(
    /// A piece of a source's text, the unit of retrieval and evidence.
    SegmentId,
    "segment id"
);
id_type!(
    /// One journal capture.
    JournalEntryId,
    "journal entry id"
);
id_type!(
    /// One sitting of the guided journal: the entries answered together.
    JournalSessionId,
    "journal session id"
);
id_type!(
    /// A copy of a note kept elsewhere (ADR 0022).
    NoteId,
    "note id"
);
id_type!(
    /// One spoken or written turn inside a journal entry.
    TurnId,
    "turn id"
);
id_type!(
    /// A private conversation with the agent (separate from the journal).
    ConversationId,
    "conversation id"
);
id_type!(
    /// One question or answer in an agent conversation.
    AgentMessageId,
    "agent message id"
);
id_type!(
    /// A memory proposed by consolidation, waiting for review.
    CandidateId,
    "candidate id"
);
id_type!(
    /// A memory the user approved.
    ClaimId,
    "memory id"
);
id_type!(
    /// An authentic (or not yet reviewed) writing sample in Style Studio.
    WritingSampleId,
    "writing sample id"
);
id_type!(
    /// A writing profile: one voice of the owner ("Me", "Work"), with its
    /// own samples per context.
    WritingProfileId,
    "writing profile id"
);

impl WritingProfileId {
    /// The profile every library starts with ("Me"); samples imported before
    /// profiles existed belong to it.
    /// Stored as `00000000-0000-4000-8000-000000000001` (migration 0014).
    pub const DEFAULT: Self = Self::from_uuid(Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0001));
}
id_type!(
    /// One blind style trial: three drafts of one test sample (ADR 0007).
    TrialId,
    "trial id"
);
id_type!(
    /// One statement in the inference graph (ADR 0019): recorded or generated.
    PropositionId,
    "proposition id"
);
id_type!(
    /// One inferential step in the inference graph (ADR 0019): premises to
    /// a conclusion.
    InferenceId,
    "inference id"
);
