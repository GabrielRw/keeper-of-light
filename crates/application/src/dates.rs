//! Dates mentioned in entries (ADR 0010): indexing, and finding entries for
//! the dates in a question.
//!
//! [`IndexDateMentions`] resolves pending entries in batches. Pending work is
//! derived from storage (entries without a job row for [`RESOLVER_ID`]), so it
//! is both the "at save" step and the resumable backfill.

use std::collections::HashMap;

use pai_domain::dates::{DateMention, Precision, RESOLVER_ID, Tense, resolve_dates_any};
use pai_domain::ids::JournalEntryId;
use pai_domain::search::ScopeFilter;
use pai_domain::time::LocalDate;

use crate::AppError;
use crate::ports::{AuditEvent, AuditEventSink, AuditOutcome, Clock, DateMentionRepository};

/// What one batch did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DateIndexProgress {
    pub entries: u32,
    pub mentions: u32,
    /// The batch was full: there may be more pending.
    pub more: bool,
}

pub struct IndexDateMentions<'a> {
    pub repo: &'a dyn DateMentionRepository,
    pub clock: &'a dyn Clock,
    pub audit: &'a dyn AuditEventSink,
}

impl IndexDateMentions<'_> {
    pub fn execute(&self, batch: u32) -> Result<DateIndexProgress, AppError> {
        let work = self.repo.pending_date_work(RESOLVER_ID, batch)?;
        let mut progress = DateIndexProgress {
            more: work.len() as u32 >= batch,
            ..DateIndexProgress::default()
        };
        for w in &work {
            let mentions = mentions_to_store(&w.text, w.written_on);
            self.repo.record_date_mentions(
                w.source_id,
                w.segment_id,
                RESOLVER_ID,
                &mentions,
                self.clock.now(),
            )?;
            progress.entries += 1;
            progress.mentions += mentions.len() as u32;
        }
        if progress.entries > 0 {
            // Ids and counts only.
            let _ = self.audit.record(AuditEvent {
                operation: "dates.index",
                target: format!("{} entries, {} mentions", progress.entries, progress.mentions),
                at: self.clock.now(),
                outcome: AuditOutcome::Succeeded,
            });
        }
        Ok(progress)
    }
}

/// The mentions worth storing: not the entry's own day ("today", "ce soir"),
/// which the calendar already shows.
pub fn mentions_to_store(text: &str, written_on: LocalDate) -> Vec<DateMention> {
    resolve_dates_any(text, written_on)
        .into_iter()
        .filter(|m| !(m.range.from == written_on && m.range.to == written_on))
        .collect()
}

/// Dated evidence per question: at most this many entries.
pub const MAX_DATED_EVIDENCE: usize = 3;
/// A question range longer than this is too broad to pull entries by date.
pub const MAX_RETRIEVAL_DAYS: i64 = 62;

/// Entries for the dates in a question, best first: those the search also
/// found (in its order), then those that mention a day in the range, then
/// those written closest to it.
pub fn dated_entries(
    repo: &dyn DateMentionRepository,
    question_dates: &[DateMention],
    scopes: &ScopeFilter,
    search_hits: &[JournalEntryId],
    limit: usize,
) -> Result<Vec<JournalEntryId>, AppError> {
    let mut best: HashMap<JournalEntryId, (usize, u8, i64)> = HashMap::new();
    for q in question_dates {
        if q.range.days() > MAX_RETRIEVAL_DAYS {
            continue;
        }
        for e in repo.entries_for_range(q.range, scopes, 50)? {
            let hit_rank = search_hits
                .iter()
                .position(|h| *h == e.entry_id)
                .unwrap_or(usize::MAX);
            let by_mention = u8::from(e.mentions_in_range == 0);
            let distance = if q.range.contains(e.written_on) {
                0
            } else {
                e.written_on
                    .days_until(q.range.from)
                    .abs()
                    .min(e.written_on.days_until(q.range.to).abs())
            };
            let key = (hit_rank, by_mention, distance);
            best.entry(e.entry_id)
                .and_modify(|k| *k = (*k).min(key))
                .or_insert(key);
        }
    }
    let mut ranked: Vec<_> = best.into_iter().collect();
    ranked.sort_by_key(|(id, key)| (*key, *id));
    Ok(ranked.into_iter().take(limit).map(|(id, _)| id).collect())
}

/// Date expressions in a question, resolved against today. Only those that
/// can select entries: a day, a week, a month (not "this year").
pub fn question_dates(question: &str, today: LocalDate) -> Vec<DateMention> {
    resolve_dates_any(question, today)
        .into_iter()
        .filter(|m| m.precision != Precision::Year || m.tense != Tense::Present)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::{CaptureJournalEntry, JournalDeps};
    use crate::ports::DateMentionRepository;
    use crate::testing::{FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds};

    // 2026-11-16 10:00 UTC, a Monday.
    const MON: i64 = 1_794_823_200_000;
    const DAY: i64 = 86_400_000;

    fn capture(lib: &InMemoryLibrary, clock: &FixedClock, ids: &SequentialIds, text: &str) -> JournalEntryId {
        let audit = RecordingAudit::default();
        CaptureJournalEntry::new(JournalDeps {
            repo: lib,
            clock,
            ids,
            audit: &audit,
        })
        .execute(text)
        .unwrap()
        .id
    }

    #[test]
    fn indexes_pending_entries_once_and_skips_the_entry_s_own_day() {
        let lib = InMemoryLibrary::default();
        let (clock, ids, audit) = (
            FixedClock::new(MON, 60),
            SequentialIds::default(),
            RecordingAudit::default(),
        );
        capture(&lib, &clock, &ids, "Dentiste jeudi. Aujourd'hui, rien.");
        capture(&lib, &clock, &ids, "Rien de daté.");
        let uc = IndexDateMentions {
            repo: &lib,
            clock: &clock,
            audit: &audit,
        };
        let p = uc.execute(1).unwrap();
        assert_eq!((p.entries, p.mentions, p.more), (1, 1, true));
        let p = uc.execute(10).unwrap();
        assert_eq!((p.entries, p.mentions, p.more), (1, 0, false));
        assert_eq!(uc.execute(10).unwrap().entries, 0, "nothing left");
        // Thursday of that week, found by date.
        let thu: LocalDate = "2026-11-19".parse().unwrap();
        let found = lib
            .entries_for_range(pai_domain::dates::DateRange::day(thu), &ScopeFilter::all(), 10)
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].mentions_in_range, 1);
        assert!(!found[0].written_in_range);
        let events = audit.events();
        assert!(events.iter().all(|e| e.operation == "dates.index"));
        assert!(events.iter().all(|e| !e.target.contains("Dentiste")));
    }

    #[test]
    fn question_dates_pick_entries_written_or_mentioned_in_range() {
        let lib = InMemoryLibrary::default();
        let (clock, ids, audit) = (
            FixedClock::new(MON, 60),
            SequentialIds::default(),
            RecordingAudit::default(),
        );
        // Saturday 2026-11-14 and Sunday 2026-11-15.
        clock.set(MON - 2 * DAY, 60);
        let sat = capture(&lib, &clock, &ids, "Randonnée en forêt.");
        clock.set(MON - DAY, 60);
        let sun = capture(&lib, &clock, &ids, "Hier, la randonnée m'a épuisé.");
        clock.set(MON, 60);
        let other = capture(&lib, &clock, &ids, "Travail.");
        IndexDateMentions {
            repo: &lib,
            clock: &clock,
            audit: &audit,
        }
        .execute(10)
        .unwrap();

        let q = question_dates(
            "Qu'est-ce que j'ai fait samedi dernier ?",
            clock.now().local_date(),
        );
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].range.from.to_string(), "2026-11-14");
        let found = dated_entries(&lib, &q, &ScopeFilter::all(), &[], 3).unwrap();
        // Written that day first is a tie on hit rank; the mention wins.
        assert_eq!(found, vec![sun, sat]);
        // A search hit comes first.
        let found = dated_entries(&lib, &q, &ScopeFilter::all(), &[other, sat], 3).unwrap();
        assert_eq!(found, vec![sat, sun]);
        // "this year" selects nothing.
        assert!(question_dates("What did I do this year?", clock.now().local_date()).is_empty());
    }
}
