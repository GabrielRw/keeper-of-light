//! Patterns (anti-entropic modelling proposal, step 1): what the owner did,
//! next to how they said it felt, across their approved memories. Rule-based
//! and read-only: no model call, nothing stored, nothing given to answers.
//!
//! A *moment* is one entry in which the owner both did something (a memory
//! whose proposal said it shows something done, or a habit) and reported how
//! it felt (a memory of kind experience whose proposal said it shows a
//! feeling). Moments whose activities are the same memory, or similar ones,
//! form a pattern: "this, on these days, and what you wrote about it".
//!
//! Separately, the things the owner has *said* matter (memories of kind value
//! or opinion that are part of no moment) are listed on their own. Keeping
//! the declared apart from the lived is the point: no valence is assigned,
//! no motive is named, and the owner's quotes say what they say.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{ClaimId, SourceId};
use crate::memory::{MemoryKind, Occurrence};
use crate::time::{LocalDate, Timestamp};

/// One quote of an approved memory, with what its proposal said the quote
/// shows (`None` for memories approved before that was recorded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryQuoteRef {
    pub claim: ClaimId,
    pub kind: MemoryKind,
    pub statement: String,
    pub source: SourceId,
    pub quote: String,
    pub written_at: Timestamp,
    pub occurrence: Option<Occurrence>,
}

impl MemoryQuoteRef {
    fn is_activity(&self) -> bool {
        matches!(self.occurrence, Some(Occurrence::Did | Occurrence::Habit))
            && !matches!(self.kind, MemoryKind::Experience | MemoryKind::Interpretation)
    }

    fn is_report(&self) -> bool {
        self.occurrence == Some(Occurrence::FeelsOrThinks) && self.kind == MemoryKind::Experience
    }
}

/// One entry where an activity and a report of how it felt were both written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    pub date: LocalDate,
    pub source: SourceId,
    pub activity_claim: ClaimId,
    pub activity_quote: String,
    pub report_claim: ClaimId,
    pub report_quote: String,
}

/// The same activity, with how it felt, across entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// The approved wording of the activity seen in the most moments.
    pub activity: String,
    pub activity_claims: Vec<ClaimId>,
    /// Distinct days with a moment.
    pub days: usize,
    pub first: LocalDate,
    pub last: LocalDate,
    /// Oldest first.
    pub moments: Vec<Moment>,
}

/// Something the owner said matters to them, with their words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    pub claim: ClaimId,
    pub kind: MemoryKind,
    pub statement: String,
    /// (day written, quote), oldest first.
    pub quotes: Vec<(LocalDate, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Patterns {
    /// Most days first, then the most recent.
    pub lived: Vec<Pattern>,
    /// Most recently written first.
    pub declared: Vec<Declared>,
}

/// Finds the patterns in `quotes`. `similar(a, b)` says whether two activity
/// memories are the same activity (in the app: their vectors are at least
/// as close as for a proposed duplicate).
pub fn find_patterns(quotes: &[MemoryQuoteRef], similar: impl Fn(ClaimId, ClaimId) -> bool) -> Patterns {
    // Moments: an activity and a report from the same entry.
    let mut by_source: BTreeMap<SourceId, Vec<&MemoryQuoteRef>> = BTreeMap::new();
    for q in quotes {
        by_source.entry(q.source).or_default().push(q);
    }
    let mut moments: Vec<Moment> = Vec::new();
    let mut seen = BTreeSet::new();
    for in_entry in by_source.values() {
        for a in in_entry.iter().filter(|q| q.is_activity()) {
            for r in in_entry.iter().filter(|q| q.is_report() && q.claim != a.claim) {
                if seen.insert((a.claim, r.claim, a.source)) {
                    moments.push(Moment {
                        date: a.written_at.local_date(),
                        source: a.source,
                        activity_claim: a.claim,
                        activity_quote: a.quote.clone(),
                        report_claim: r.claim,
                        report_quote: r.quote.clone(),
                    });
                }
            }
        }
    }

    // Group activities: the same memory, or similar ones (union-find).
    let mut activities: Vec<ClaimId> = moments.iter().map(|m| m.activity_claim).collect();
    activities.sort_unstable();
    activities.dedup();
    let mut parent: Vec<usize> = (0..activities.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for i in 0..activities.len() {
        for j in i + 1..activities.len() {
            if similar(activities[i], activities[j]) {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<Moment>> = BTreeMap::new();
    for m in &moments {
        let i = activities.binary_search(&m.activity_claim).unwrap_or(0);
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(m.clone());
    }

    let statement = |claim: ClaimId| {
        quotes
            .iter()
            .find(|q| q.claim == claim)
            .map(|q| q.statement.clone())
            .unwrap_or_default()
    };
    let mut lived: Vec<Pattern> = groups
        .into_values()
        .map(|mut ms| {
            ms.sort_by_key(|m| (m.date, m.source));
            let mut counts: BTreeMap<ClaimId, usize> = BTreeMap::new();
            for m in &ms {
                *counts.entry(m.activity_claim).or_default() += 1;
            }
            // Most moments; on a tie, the activity seen first.
            let label = ms
                .iter()
                .map(|m| m.activity_claim)
                .max_by_key(|c| {
                    let first = ms.iter().position(|m| m.activity_claim == *c).unwrap_or(0);
                    (counts[c], std::cmp::Reverse(first))
                })
                .map(statement)
                .unwrap_or_default();
            let days: BTreeSet<LocalDate> = ms.iter().map(|m| m.date).collect();
            Pattern {
                activity: label,
                activity_claims: counts.keys().copied().collect(),
                days: days.len(),
                // A group always holds at least one moment.
                first: ms[0].date,
                last: ms[ms.len() - 1].date,
                moments: ms,
            }
        })
        .collect();
    lived.sort_by(|a, b| b.days.cmp(&a.days).then(b.last.cmp(&a.last)));

    // Declared: values and opinions that are part of no moment.
    let in_moments: BTreeSet<ClaimId> = moments
        .iter()
        .flat_map(|m| [m.activity_claim, m.report_claim])
        .collect();
    let mut declared: BTreeMap<ClaimId, Declared> = BTreeMap::new();
    for q in quotes.iter().filter(|q| {
        matches!(q.kind, MemoryKind::Value | MemoryKind::Opinion) && !in_moments.contains(&q.claim)
    }) {
        declared
            .entry(q.claim)
            .or_insert_with(|| Declared {
                claim: q.claim,
                kind: q.kind,
                statement: q.statement.clone(),
                quotes: Vec::new(),
            })
            .quotes
            .push((q.written_at.local_date(), q.quote.clone()));
    }
    let mut declared: Vec<Declared> = declared
        .into_values()
        .map(|mut d| {
            d.quotes.sort();
            d.quotes.dedup();
            d
        })
        .collect();
    declared.sort_by(|a, b| {
        let newest = |d: &Declared| d.quotes.last().map(|q| q.0);
        newest(b).cmp(&newest(a))
    });

    Patterns { lived, declared }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn claim(n: u128) -> ClaimId {
        ClaimId::from_uuid(Uuid::from_u128(n))
    }

    fn source(n: u128) -> SourceId {
        SourceId::from_uuid(Uuid::from_u128(1_000 + n))
    }

    fn day(n: i64) -> Timestamp {
        Timestamp::new(n * 86_400_000 + 12 * 3_600_000, 0).unwrap()
    }

    fn q(c: u128, kind: MemoryKind, occ: Option<Occurrence>, src: u128, d: i64) -> MemoryQuoteRef {
        MemoryQuoteRef {
            claim: claim(c),
            kind,
            statement: format!("memory {c}"),
            source: source(src),
            quote: format!("quote {c} in {src}"),
            written_at: day(d),
            occurrence: occ,
        }
    }

    const DID: Option<Occurrence> = Some(Occurrence::Did);
    const FEELS: Option<Occurrence> = Some(Occurrence::FeelsOrThinks);

    #[test]
    fn a_moment_needs_an_activity_and_a_feeling_in_the_same_entry() {
        let p = find_patterns(
            &[
                q(1, MemoryKind::Event, DID, 1, 100),
                q(2, MemoryKind::Experience, FEELS, 1, 100),
                // A feeling in another entry is not about that activity.
                q(3, MemoryKind::Experience, FEELS, 2, 101),
                // An activity alone makes no moment.
                q(4, MemoryKind::Event, DID, 3, 102),
            ],
            |_, _| false,
        );
        assert_eq!(p.lived.len(), 1);
        let m = &p.lived[0].moments;
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].activity_claim, m[0].report_claim), (claim(1), claim(2)));
    }

    #[test]
    fn only_a_reported_experience_counts_as_how_it_felt() {
        let p = find_patterns(
            &[
                q(1, MemoryKind::Event, DID, 1, 100),
                // An experience the proposal said was something done is not a feeling.
                q(2, MemoryKind::Experience, DID, 1, 100),
                // An opinion is a view, not a report of how it felt.
                q(3, MemoryKind::Opinion, FEELS, 1, 100),
                // An interpretation is the assistant's reading, never an activity.
                q(4, MemoryKind::Interpretation, DID, 1, 100),
                // No status recorded: not used.
                q(5, MemoryKind::Experience, None, 1, 100),
            ],
            |_, _| false,
        );
        assert!(p.lived.is_empty());
    }

    #[test]
    fn the_same_or_similar_activities_on_several_days_form_one_pattern() {
        let p = find_patterns(
            &[
                // Memory 1 approved from two entries (same as), memory 5 similar to it.
                q(1, MemoryKind::Event, DID, 1, 100),
                q(2, MemoryKind::Experience, FEELS, 1, 100),
                q(1, MemoryKind::Event, DID, 2, 130),
                q(3, MemoryKind::Experience, FEELS, 2, 130),
                q(5, MemoryKind::Fact, Some(Occurrence::Habit), 3, 160),
                q(6, MemoryKind::Experience, FEELS, 3, 160),
                // Unrelated activity.
                q(7, MemoryKind::Event, DID, 4, 170),
                q(8, MemoryKind::Experience, FEELS, 4, 170),
            ],
            |a, b| (a, b) == (claim(1), claim(5)) || (a, b) == (claim(5), claim(1)),
        );
        assert_eq!(p.lived.len(), 2);
        let first = &p.lived[0];
        assert_eq!(first.days, 3);
        assert_eq!(first.activity, "memory 1");
        assert_eq!(first.activity_claims, vec![claim(1), claim(5)]);
        assert_eq!(first.first, day(100).local_date());
        assert_eq!(first.last, day(160).local_date());
        assert_eq!(p.lived[1].days, 1);
    }

    #[test]
    fn declared_values_are_listed_apart_from_what_was_lived() {
        let p = find_patterns(
            &[
                q(1, MemoryKind::Value, None, 1, 100),
                q(1, MemoryKind::Value, None, 2, 120),
                q(2, MemoryKind::Opinion, FEELS, 3, 90),
                q(3, MemoryKind::Fact, None, 3, 90),
            ],
            |_, _| false,
        );
        assert!(p.lived.is_empty());
        assert_eq!(p.declared.len(), 2);
        assert_eq!(p.declared[0].claim, claim(1));
        assert_eq!(p.declared[0].quotes.len(), 2);
        assert_eq!(p.declared[1].claim, claim(2));
    }

    #[test]
    fn nothing_in_nothing_out() {
        assert_eq!(find_patterns(&[], |_, _| true), Patterns::default());
    }
}
