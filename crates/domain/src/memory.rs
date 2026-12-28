//! Memories: candidates proposed from the journal, and claims the user
//! approved (ADR-0002, ARCHITECTURE.md §11).
//!
//! Trust rules:
//! - Nothing becomes a memory without the user's approval (M4: every
//!   candidate is reviewed; nothing is auto-promoted).
//! - Every candidate quotes its source **verbatim**; a quote that cannot be
//!   found in the entry is discarded (guards against invented memories).
//! - Interpretations stay labelled as interpretations, even once approved.
//! - A rejected candidate is never proposed again silently.
//! - Earlier versions are kept: an update supersedes a memory, it does not
//!   erase it.

use std::str::FromStr;

use crate::DomainError;
use crate::ids::{CandidateId, ClaimId, SegmentId, SourceId};
use crate::time::Timestamp;

/// Longest statement accepted (characters).
pub const MAX_STATEMENT_CHARS: usize = 300;
/// Shortest quote accepted: shorter ones are too ambiguous to locate.
pub const MIN_QUOTE_CHARS: usize = 8;

/// What a memory is about (ARCHITECTURE.md §11, candidate memory types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryKind {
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
    /// The model's reading between the lines. A hypothesis, always labelled.
    Interpretation,
}

impl MemoryKind {
    pub const ALL: [Self; 11] = [
        Self::Fact,
        Self::Experience,
        Self::Event,
        Self::Preference,
        Self::Opinion,
        Self::Value,
        Self::Decision,
        Self::Reasoning,
        Self::Idea,
        Self::Story,
        Self::Interpretation,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Fact => "fact",
            Self::Experience => "experience",
            Self::Event => "event",
            Self::Preference => "preference",
            Self::Opinion => "opinion",
            Self::Value => "value",
            Self::Decision => "decision",
            Self::Reasoning => "reasoning",
            Self::Idea => "idea",
            Self::Story => "story",
            Self::Interpretation => "interpretation",
        }
    }

    /// Kinds that can change over time: a newer one may update an older one.
    pub const fn can_change(self) -> bool {
        matches!(
            self,
            Self::Opinion | Self::Preference | Self::Value | Self::Decision
        )
    }

    pub const fn is_hypothesis(self) -> bool {
        matches!(self, Self::Interpretation)
    }
}

impl FromStr for MemoryKind {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|k| k.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "memory kind",
                value: s.to_owned(),
            })
    }
}

/// Exactly where a memory comes from: a verbatim span of a segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSpan {
    pub source_id: SourceId,
    pub segment_id: SegmentId,
    /// UTF-8 byte offsets into the segment text (start inclusive, end exclusive).
    pub byte_start: usize,
    pub byte_end: usize,
    /// The exact text at those offsets.
    pub quote: String,
    /// When the source was written (memories are true "as of" then).
    pub written_at: Timestamp,
}

/// Whether a memory happened, is wanted, felt or habitual (prompt v6's
/// `status`). Orders the review queue: plans and habits before one-off events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occurrence {
    Did,
    WantsOrPlans,
    FeelsOrThinks,
    Habit,
}

impl Occurrence {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Did => "did",
            Self::WantsOrPlans => "wants_or_plans",
            Self::FeelsOrThinks => "feels_or_thinks",
            Self::Habit => "habit",
        }
    }
}

impl FromStr for Occurrence {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [Self::Did, Self::WantsOrPlans, Self::FeelsOrThinks, Self::Habit]
            .into_iter()
            .find(|o| o.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "memory occurrence",
                value: s.to_owned(),
            })
    }
}

/// What the model proposed, before validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCandidate {
    pub kind: String,
    pub statement: String,
    pub quote: String,
    /// The extractor's own check doubts it: shown last, with a warning.
    pub doubted: bool,
    /// The model's `status` label, if it gave one (did, wants_or_plans, …).
    pub occurrence: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Pending,
    Approved,
    Rejected,
}

impl ReviewStatus {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }
}

impl FromStr for ReviewStatus {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(Self::Pending),
            "approved" => Ok(Self::Approved),
            "rejected" => Ok(Self::Rejected),
            other => Err(DomainError::UnknownValue {
                kind: "review status",
                value: other.to_owned(),
            }),
        }
    }
}

/// A proposed memory waiting for (or past) review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: CandidateId,
    pub kind: MemoryKind,
    pub statement: String,
    pub evidence: EvidenceSpan,
    pub proposed_at: Timestamp,
    /// Which extractor produced it (model + prompt version).
    pub extractor: String,
    pub status: ReviewStatus,
    /// An existing memory this looks like (possible duplicate or update).
    pub similar_to: Option<ClaimId>,
    /// The extractor's check doubts the statement: listed last, with a warning.
    pub doubted: bool,
    /// Plans and habits are reviewed before one-off events.
    pub occurrence: Option<Occurrence>,
}

/// A memory the user approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub id: ClaimId,
    pub kind: MemoryKind,
    pub statement: String,
    /// When the evidence was written (for "when did I think this?").
    pub as_of: Timestamp,
    pub approved_at: Timestamp,
    pub evidence: Vec<EvidenceSpan>,
    /// Set when a newer memory replaced this one; the old one is kept.
    pub superseded_by: Option<ClaimId>,
    /// An entry it rested on was edited or deleted while another still
    /// supports it. Its wording may echo the removed text, so it is kept out
    /// of answers until the owner checks it.
    pub needs_review: bool,
    /// How often the owner said it is true, chosen when approving (ADR 0019
    /// phase 2). `None` for memories approved before that was asked.
    pub scope: Option<crate::inference::Scope>,
}

/// How a candidate relates to the similar existing memory, chosen by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Unrelated: a new memory.
    New,
    /// The same memory again: add this evidence to it.
    SameAs(ClaimId),
    /// A newer version: the old memory is kept but marked superseded.
    Updates(ClaimId),
}

/// Find `quote` in `text`, tolerating differences in whitespace and quote
/// marks. Returns byte offsets of the matching span in `text`.
pub fn locate_quote(text: &str, quote: &str) -> Option<(usize, usize)> {
    let quote = quote
        .trim()
        .trim_matches(|c| matches!(c, '"' | '«' | '»' | '“' | '”'))
        .trim();
    if quote.chars().count() < MIN_QUOTE_CHARS {
        return None;
    }
    if let Some(start) = text.find(quote) {
        return Some((start, start + quote.len()));
    }
    // Whitespace-insensitive and apostrophe-insensitive match.
    let norm = |c: char| match c {
        '’' | '‘' => '\'',
        c => c,
    };
    let wanted: Vec<char> = quote.chars().filter(|c| !c.is_whitespace()).map(norm).collect();
    let chars: Vec<(usize, char)> = text.char_indices().filter(|(_, c)| !c.is_whitespace()).collect();
    if wanted.is_empty() || chars.len() < wanted.len() {
        return None;
    }
    (0..=chars.len() - wanted.len()).find_map(|i| {
        let matches = chars[i..i + wanted.len()]
            .iter()
            .zip(&wanted)
            .all(|((_, a), b)| norm(*a) == *b);
        matches.then(|| {
            let (start, _) = chars[i];
            let (last, c) = chars[i + wanted.len() - 1];
            (start, last + c.len_utf8())
        })
    })
}

/// Normalised statement, for exact-duplicate checks.
pub fn fingerprint(statement: &str) -> String {
    statement
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Turn a raw model proposal into a validated candidate, or explain why not.
pub fn validate(
    raw: &RawCandidate,
    segment_text: &str,
    source_id: SourceId,
    segment_id: SegmentId,
    written_at: Timestamp,
) -> Result<(MemoryKind, String, EvidenceSpan), DomainError> {
    let kind: MemoryKind = raw.kind.trim().to_lowercase().parse()?;
    let statement = raw.statement.trim();
    if statement.is_empty() {
        return Err(DomainError::InvalidMemory("the statement is empty"));
    }
    if statement.chars().count() > MAX_STATEMENT_CHARS {
        return Err(DomainError::InvalidMemory("the statement is too long"));
    }
    let (byte_start, byte_end) = locate_quote(segment_text, &raw.quote)
        .ok_or(DomainError::InvalidMemory("its quote is not in the entry"))?;
    Ok((
        kind,
        statement.to_owned(),
        EvidenceSpan {
            source_id,
            segment_id,
            byte_start,
            byte_end,
            quote: segment_text[byte_start..byte_end].to_owned(),
            written_at,
        },
    ))
}

/// Edited text the user approves instead of the proposal.
pub fn validate_edit(statement: &str) -> Result<String, DomainError> {
    let s = statement.trim();
    if s.is_empty() {
        return Err(DomainError::InvalidMemory("the statement is empty"));
    }
    if s.chars().count() > MAX_STATEMENT_CHARS {
        return Err(DomainError::InvalidMemory("the statement is too long"));
    }
    Ok(s.to_owned())
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn ids() -> (SourceId, SegmentId) {
        (
            SourceId::from_uuid(Uuid::from_u128(1)),
            SegmentId::from_uuid(Uuid::from_u128(2)),
        )
    }

    fn at() -> Timestamp {
        Timestamp::new(1_794_823_200_000, 60).unwrap()
    }

    const TEXT: &str = "Mal dormi.  C'est décidé :\nje refuse le poste à Lyon. Je reste à Paris.";

    #[test]
    fn quotes_are_found_verbatim_or_with_whitespace_and_apostrophe_differences() {
        let (s, e) = locate_quote(TEXT, "je refuse le poste à Lyon").unwrap();
        assert_eq!(&TEXT[s..e], "je refuse le poste à Lyon");
        let (s, e) = locate_quote(TEXT, "C’est décidé : je refuse").unwrap();
        assert_eq!(&TEXT[s..e], "C'est décidé :\nje refuse");
        assert_eq!(
            locate_quote(TEXT, "« je reste à Paris »").map(|(s, e)| &TEXT[s..e]),
            None,
            "case differs"
        );
        assert!(
            locate_quote(TEXT, "J'accepte le poste à Lyon").is_none(),
            "invented quote"
        );
        assert!(locate_quote(TEXT, "Lyon").is_none(), "too short to be evidence");
    }

    #[test]
    fn validation_keeps_only_grounded_well_formed_candidates() {
        let (src, seg) = ids();
        let ok = RawCandidate {
            kind: "Decision".into(),
            statement: "A refusé le poste à Lyon pour rester à Paris.".into(),
            quote: "je refuse le poste à Lyon".into(),
            doubted: false,
            occurrence: None,
        };
        let (kind, statement, ev) = validate(&ok, TEXT, src, seg, at()).unwrap();
        assert_eq!(kind, MemoryKind::Decision);
        assert!(statement.starts_with("A refusé"));
        assert_eq!(&TEXT[ev.byte_start..ev.byte_end], ev.quote);

        let invented = RawCandidate {
            quote: "j'ai accepté Lyon".into(),
            ..ok.clone()
        };
        assert!(matches!(
            validate(&invented, TEXT, src, seg, at()),
            Err(DomainError::InvalidMemory(_))
        ));
        let bad_kind = RawCandidate {
            kind: "gossip".into(),
            ..ok.clone()
        };
        assert!(validate(&bad_kind, TEXT, src, seg, at()).is_err());
        let empty = RawCandidate {
            statement: "  ".into(),
            ..ok
        };
        assert!(validate(&empty, TEXT, src, seg, at()).is_err());
    }

    #[test]
    fn kinds_round_trip_and_know_what_can_change() {
        for k in MemoryKind::ALL {
            assert_eq!(k.code().parse::<MemoryKind>(), Ok(k));
        }
        assert!(MemoryKind::Opinion.can_change() && !MemoryKind::Fact.can_change());
        assert!(MemoryKind::Interpretation.is_hypothesis());
    }

    #[test]
    fn fingerprints_ignore_case_punctuation_and_spacing() {
        assert_eq!(
            fingerprint("Refuse  le poste, à Lyon !"),
            fingerprint("refuse le poste à lyon")
        );
    }
}
