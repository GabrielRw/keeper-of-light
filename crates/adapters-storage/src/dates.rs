//! `DateMentionRepository` on the encrypted library (ADR 0010).
//!
//! Spans only: a mention's words are read back from its segment when needed.

use pai_application::ports::{DateMentionRepository, DateWork, DatedEntry, RepoError};
use pai_domain::dates::{DateMention, DateRange};
use pai_domain::ids::{SegmentId, SourceId};
use pai_domain::search::ScopeFilter;
use pai_domain::time::{LocalDate, Timestamp};
use rusqlite::params;

use crate::Library;
use crate::journal::corrupt;

/// `IN (...)` list of the allowed scopes, as SQL literals (codes are fixed).
pub(crate) fn scope_list(scopes: &ScopeFilter) -> String {
    let list: Vec<String> = scopes.scopes().map(|s| format!("'{}'", s.code())).collect();
    if list.is_empty() {
        "''".into()
    } else {
        list.join(", ")
    }
}

impl DateMentionRepository for Library {
    fn pending_date_work(&self, resolver_id: &str, limit: u32) -> Result<Vec<DateWork>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<DateWork>> {
            let mut stmt = conn.prepare_cached(
                "SELECT e.source_id, s.id, s.text, e.local_date
                 FROM journal_entries e
                 JOIN source_segments s ON s.source_id = e.source_id AND s.segment_index = 0
                 LEFT JOIN date_mention_jobs j ON j.source_id = e.source_id
                 WHERE j.source_id IS NULL OR j.resolver_id <> ?1
                 ORDER BY e.created_at_ms, e.id
                 LIMIT ?2",
            )?;
            stmt.query_map(params![resolver_id, limit], |row| {
                Ok(DateWork {
                    source_id: row.get::<_, String>(0)?.parse().map_err(corrupt("source id"))?,
                    segment_id: row.get::<_, String>(1)?.parse().map_err(corrupt("segment id"))?,
                    text: row.get(2)?,
                    written_on: row.get::<_, String>(3)?.parse().map_err(corrupt("local date"))?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn record_date_mentions(
        &self,
        source_id: SourceId,
        segment_id: SegmentId,
        resolver_id: &str,
        mentions: &[DateMention],
        at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            // Forgotten meanwhile (the backfill runs in the background): nothing to do.
            let exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM sources WHERE id = ?1)",
                [source_id.to_string()],
                |r| r.get(0),
            )?;
            if !exists {
                return Ok(());
            }
            tx.execute(
                "DELETE FROM date_mentions WHERE source_id = ?1",
                [source_id.to_string()],
            )?;
            {
                let mut insert = tx.prepare_cached(
                    "INSERT INTO date_mentions (source_id, segment_id, byte_start, byte_end, date_from, date_to,
                                                precision, tense, resolver_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )?;
                for m in mentions {
                    insert.execute(params![
                        source_id.to_string(),
                        segment_id.to_string(),
                        m.byte_start as i64,
                        m.byte_end as i64,
                        m.range.from.to_string(),
                        m.range.to.to_string(),
                        m.precision.code(),
                        m.tense.code(),
                        resolver_id,
                    ])?;
                }
            }
            tx.execute(
                "INSERT INTO date_mention_jobs (source_id, resolver_id, resolved_at_ms)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (source_id) DO UPDATE SET
                     resolver_id = excluded.resolver_id, resolved_at_ms = excluded.resolved_at_ms",
                params![source_id.to_string(), resolver_id, at.unix_ms()],
            )?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn entries_for_range(
        &self,
        range: DateRange,
        scopes: &ScopeFilter,
        limit: u32,
    ) -> Result<Vec<DatedEntry>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<DatedEntry>> {
            // A mention counts if it overlaps the range and is at least as
            // precise (so "this year" never pulls in every entry).
            let sql = format!(
                "SELECT e.id, e.local_date,
                        e.local_date BETWEEN ?1 AND ?2,
                        (SELECT count(*) FROM date_mentions m
                         WHERE m.source_id = e.source_id AND m.date_from <= ?2 AND m.date_to >= ?1
                           AND julianday(m.date_to) - julianday(m.date_from) <= ?3) AS mentions
                 FROM journal_entries e
                 JOIN sources src ON src.id = e.source_id
                 WHERE src.scope IN ({})
                   AND (e.local_date BETWEEN ?1 AND ?2
                        OR e.source_id IN (SELECT source_id FROM date_mentions
                                           WHERE date_from <= ?2 AND date_to >= ?1))
                 ORDER BY e.local_date, e.id
                 LIMIT ?4",
                scope_list(scopes)
            );
            let mut stmt = conn.prepare(&sql)?;
            stmt.query_map(
                params![
                    range.from.to_string(),
                    range.to.to_string(),
                    range.days() - 1,
                    limit
                ],
                |row| {
                    Ok(DatedEntry {
                        entry_id: row.get::<_, String>(0)?.parse().map_err(corrupt("entry id"))?,
                        written_on: row
                            .get::<_, String>(1)?
                            .parse::<LocalDate>()
                            .map_err(corrupt("local date"))?,
                        written_in_range: row.get(2)?,
                        mentions_in_range: row.get(3)?,
                    })
                },
            )?
            .filter(|r| {
                r.as_ref()
                    .map_or(true, |e| e.written_in_range || e.mentions_in_range > 0)
            })
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }
}

#[cfg(test)]
mod tests {
    use pai_application::dates::IndexDateMentions;
    use pai_application::ports::{
        CalendarRepository, CalendarSource, DateMentionRepository, JournalRepository, LibraryKey,
    };
    use pai_application::testing::{FixedClock, RecordingAudit};
    use pai_domain::dates::{DateRange, RESOLVER_ID};
    use pai_domain::ids::{JournalEntryId, SegmentId, SourceId, TurnId};
    use pai_domain::journal::{CaptureIds, capture_text_entry};
    use pai_domain::privacy::PrivacyScope;
    use pai_domain::search::ScopeFilter;
    use pai_domain::time::{LocalDate, Timestamp};
    use uuid::Uuid;

    use crate::{Library, OpenMode};

    fn ids(n: u128) -> CaptureIds {
        CaptureIds {
            source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 1)),
            segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 2)),
            entry: JournalEntryId::from_uuid(Uuid::from_u128(n * 10 + 3)),
            turn: TurnId::from_uuid(Uuid::from_u128(n * 10 + 4)),
        }
    }

    fn date(s: &str) -> LocalDate {
        s.parse().unwrap()
    }

    // Monday 2026-11-16 10:00 UTC.
    const MON: i64 = 1_794_823_200_000;

    #[test]
    fn indexes_finds_by_date_and_shows_on_the_calendar() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("l.db"),
            &LibraryKey::from_bytes([5; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap();
        let now = Timestamp::new(MON, 60).unwrap();
        let plan = capture_text_entry(
            "Été chez Léa samedi dernier. Rendez-vous chez le dentiste jeudi.",
            now,
            ids(1),
        )
        .unwrap();
        let plain = capture_text_entry("Rien à signaler.", now, ids(2)).unwrap();
        lib.save_capture(&plan).unwrap();
        lib.save_capture(&plain).unwrap();

        let clock = FixedClock::new(MON, 60);
        let audit = RecordingAudit::default();
        let uc = IndexDateMentions {
            repo: &lib,
            clock: &clock,
            audit: &audit,
        };
        let p = uc.execute(10).unwrap();
        assert_eq!((p.entries, p.mentions), (2, 2));
        assert!(lib.pending_date_work(RESOLVER_ID, 10).unwrap().is_empty());
        assert_eq!(
            lib.pending_date_work("date-rules/next", 10).unwrap().len(),
            2,
            "a new resolver re-runs everything"
        );

        // Thursday: found by its mention; Monday: by the day it was written.
        let thu = lib
            .entries_for_range(DateRange::day(date("2026-11-19")), &ScopeFilter::all(), 10)
            .unwrap();
        assert_eq!(thu.len(), 1);
        assert_eq!((thu[0].entry_id, thu[0].mentions_in_range), (plan.entry.id, 1));
        let mon = lib
            .entries_for_range(DateRange::day(date("2026-11-16")), &ScopeFilter::all(), 10)
            .unwrap();
        assert_eq!(mon.len(), 2);
        // A week range counts the day mentions inside it.
        let week = DateRange::new(date("2026-11-09"), date("2026-11-15")).unwrap();
        let found = lib.entries_for_range(week, &ScopeFilter::all(), 10).unwrap();
        assert_eq!(found.len(), 1);
        // Scope filter applies.
        let none = lib
            .entries_for_range(
                DateRange::day(date("2026-11-19")),
                &ScopeFilter::only([PrivacyScope::Professional]).unwrap(),
                10,
            )
            .unwrap();
        assert!(none.is_empty());

        // Calendar: Saturday "mentioned", Thursday "upcoming", labelled with the sentence.
        let items = lib
            .calendar_items(date("2026-11-09"), date("2026-11-22"))
            .unwrap();
        let sat = items
            .iter()
            .find(|i| i.source == CalendarSource::Mentioned)
            .unwrap();
        assert_eq!(sat.date, date("2026-11-14"));
        assert_eq!(sat.id, plan.entry.id.as_uuid());
        assert_eq!(sat.text, "Été chez Léa samedi dernier.");
        let thu = items
            .iter()
            .find(|i| i.source == CalendarSource::Upcoming)
            .unwrap();
        assert_eq!(thu.date, date("2026-11-19"));
        assert_eq!(thu.text, "Rendez-vous chez le dentiste jeudi.");

        // A forgotten source is skipped, not an error.
        lib.record_date_mentions(
            SourceId::from_uuid(Uuid::from_u128(999)),
            plan.segment.id,
            RESOLVER_ID,
            &[],
            now,
        )
        .unwrap();
        // Re-recording replaces, never duplicates.
        lib.record_date_mentions(plan.source.id, plan.segment.id, RESOLVER_ID, &[], now)
            .unwrap();
        assert!(
            lib.entries_for_range(DateRange::day(date("2026-11-19")), &ScopeFilter::all(), 10)
                .unwrap()
                .is_empty()
        );
    }
}
