//! `CalendarRepository` on the encrypted library: one read over every dated
//! table, bucketed by local day.
//!
//! Only `journal_entries` stores its local day. Every other row is bucketed
//! with its *own* UTC offset (`Timestamp::local_date` semantics), never the
//! current timezone, so the calendar agrees with the journal after travel.
//! Rows are first narrowed by a UTC window padded by the widest offset.

use pai_application::ports::{CalendarItem, CalendarRepository, CalendarSource, RepoError};
use pai_domain::time::{LocalDate, Timestamp};
use rusqlite::{Row, params};

use crate::Library;
use crate::journal::corrupt;

const DAY_MS: i64 = 86_400_000;
/// `Timestamp` allows offsets up to ±18 h.
const MAX_OFFSET_MS: i64 = 18 * 3_600_000;

/// Columns: source, day, at_ms, at_offset, id, text, scope, memory kind,
/// session, count, superseded. ?1/?2 are the local days, ?3/?4 the UTC window.
const SELECT_ITEMS: &str = "
    SELECT 'journal', e.local_date, e.created_at_ms, e.created_at_offset_min, e.id,
           substr(s.text, 1, 400), src.scope, NULL, e.session_id, 1, 0
    FROM journal_entries e
    JOIN sources src ON src.id = e.source_id
    JOIN source_segments s ON s.source_id = e.source_id AND s.segment_index = 0
    WHERE e.local_date BETWEEN ?1 AND ?2

    UNION ALL
    SELECT 'chat', day, at_ms, at_off, id, title, NULL, NULL, NULL, n, 0 FROM (
        SELECT date((m.created_at_ms + m.created_at_offset_min * 60000) / 1000, 'unixepoch') AS day,
               min(m.created_at_ms) AS at_ms, m.created_at_offset_min AS at_off,
               c.id AS id, c.title AS title, count(*) AS n
        FROM agent_messages m
        JOIN agent_conversations c ON c.id = m.conversation_id
        WHERE m.created_at_ms BETWEEN ?3 AND ?4
        GROUP BY day, c.id
    ) WHERE day BETWEEN ?1 AND ?2

    UNION ALL
    SELECT 'memory', day, as_of_ms, as_of_offset_min, id, statement, NULL, kind, NULL, 1,
           superseded_by IS NOT NULL
    FROM (SELECT *, date((as_of_ms + as_of_offset_min * 60000) / 1000, 'unixepoch') AS day
          FROM memory_claims WHERE as_of_ms BETWEEN ?3 AND ?4)
    WHERE day BETWEEN ?1 AND ?2

    UNION ALL
    SELECT 'review', day, written_at_ms, written_at_offset_min, id, statement, NULL, kind, NULL, 1, 0
    FROM (SELECT *, date((written_at_ms + written_at_offset_min * 60000) / 1000, 'unixepoch') AS day
          FROM memory_candidates WHERE status = 'pending' AND written_at_ms BETWEEN ?3 AND ?4)
    WHERE day BETWEEN ?1 AND ?2

    UNION ALL
    SELECT 'sample', day, at_ms, at_off, id, title, scope, NULL, NULL, 1, 0 FROM (
        SELECT *, date((at_ms + at_off * 60000) / 1000, 'unixepoch') AS day FROM (
            SELECT w.id AS id, w.title AS title, src.scope AS scope,
                   coalesce(w.written_at_ms, src.imported_at_ms) AS at_ms,
                   coalesce(w.written_at_offset_min, src.imported_at_offset_min) AS at_off
            FROM writing_samples w JOIN sources src ON src.id = w.source_id
        ) WHERE at_ms BETWEEN ?3 AND ?4
    ) WHERE day BETWEEN ?1 AND ?2";

/// Day-precision mentions (ADR 0010) on the day they name: past ones as
/// "mentioned", future ones as "upcoming". Labelled from the segment, at read
/// time: the index stores spans, not text.
const SELECT_MENTIONS: &str = "
    SELECT m.tense, m.date_from, e.created_at_ms, e.created_at_offset_min, e.id,
           s.text, m.byte_start, m.byte_end, src.scope, e.session_id
    FROM date_mentions m
    JOIN journal_entries e ON e.source_id = m.source_id
    JOIN sources src ON src.id = m.source_id
    JOIN source_segments s ON s.id = m.segment_id
    WHERE m.precision = 'day' AND m.tense IN ('past', 'future') AND m.date_from BETWEEN ?1 AND ?2
    ORDER BY m.date_from, e.created_at_ms, m.byte_start";

/// The sentence around `start..end`, or a window ending shortly after it
/// when the sentence is long. Falls back to the start of the text if the
/// span is not on char boundaries (a corrupt row must not panic).
pub(crate) fn sentence_around(text: &str, start: usize, end: usize) -> String {
    if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return text.chars().take(200).collect();
    }
    let is_stop = |c: char| matches!(c, '.' | '!' | '?' | '\n');
    let from = text[..start]
        .char_indices()
        .rev()
        .find(|(_, c)| is_stop(*c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let to = text[end..]
        .char_indices()
        .find(|(_, c)| is_stop(*c))
        .map_or(text.len(), |(i, c)| {
            end + i + if c == '\n' { 0 } else { c.len_utf8() }
        });
    let sentence = text[from..to].trim();
    if sentence.chars().count() <= 110 {
        return sentence.to_owned();
    }
    // Keep the mention visible: start about 60 characters before it.
    let lead: usize = text[from..start]
        .char_indices()
        .rev()
        .nth(60)
        .map_or(from, |(i, _)| from + i);
    format!("…{}", text[lead..to].trim())
}

fn mention_to_item(row: &Row<'_>) -> rusqlite::Result<CalendarItem> {
    let source = match row.get::<_, String>(0)?.as_str() {
        "future" => CalendarSource::Upcoming,
        _ => CalendarSource::Mentioned,
    };
    let text: String = row.get(5)?;
    let (start, end) = (row.get::<_, i64>(6)?, row.get::<_, i64>(7)?);
    let id = row.get::<_, String>(4)?;
    let at = Timestamp::new(row.get(2)?, row.get(3)?).map_err(corrupt("timestamp"))?;
    Ok(CalendarItem {
        source,
        date: row
            .get::<_, String>(1)?
            .parse()
            .map_err(corrupt("calendar day"))?,
        at,
        id: uuid::Uuid::parse_str(&id).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
        })?,
        text: sentence_around(&text, start.max(0) as usize, end.max(0) as usize),
        scope: row
            .get::<_, Option<String>>(8)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("scope"))?,
        memory_kind: None,
        session: row
            .get::<_, Option<String>>(9)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("session id"))?,
        count: 1,
        superseded: false,
        written_on: Some(at.local_date()),
    })
}

fn row_to_item(row: &Row<'_>) -> rusqlite::Result<CalendarItem> {
    let source = match row.get::<_, String>(0)?.as_str() {
        "journal" => CalendarSource::Journal,
        "chat" => CalendarSource::Chat,
        "memory" => CalendarSource::Memory,
        "review" => CalendarSource::Review,
        _ => CalendarSource::Sample,
    };
    let date: LocalDate = row
        .get::<_, String>(1)?
        .parse()
        .map_err(corrupt("calendar day"))?;
    let at = Timestamp::new(row.get(2)?, row.get(3)?).map_err(corrupt("timestamp"))?;
    let id = row.get::<_, String>(4)?;
    Ok(CalendarItem {
        source,
        date,
        at,
        id: uuid::Uuid::parse_str(&id).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
        })?,
        text: row.get(5)?,
        scope: row
            .get::<_, Option<String>>(6)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("scope"))?,
        memory_kind: row
            .get::<_, Option<String>>(7)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("memory kind"))?,
        session: row
            .get::<_, Option<String>>(8)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("session id"))?,
        count: row.get(9)?,
        superseded: row.get(10)?,
        written_on: None,
    })
}

impl CalendarRepository for Library {
    fn calendar_items(&self, from: LocalDate, to: LocalDate) -> Result<Vec<CalendarItem>, RepoError> {
        let lo = from.days_since_epoch() * DAY_MS - MAX_OFFSET_MS;
        let hi = (to.days_since_epoch() + 1) * DAY_MS + MAX_OFFSET_MS;
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<CalendarItem>> {
            let mut stmt = conn.prepare_cached(SELECT_ITEMS)?;
            let mut items: Vec<CalendarItem> = stmt
                .query_map(params![from.to_string(), to.to_string(), lo, hi], row_to_item)?
                .collect::<rusqlite::Result<_>>()?;
            // One item per entry and day, even if it names the day twice.
            let mut seen = std::collections::HashSet::new();
            let mut stmt = conn.prepare_cached(SELECT_MENTIONS)?;
            for item in stmt.query_map(params![from.to_string(), to.to_string()], mention_to_item)? {
                let item = item?;
                if seen.insert((item.source, item.date, item.id)) {
                    items.push(item);
                }
            }
            Ok(items)
        };
        query().map_err(|e| self.repo_error(e))
    }
}

#[cfg(test)]
mod tests {
    use super::sentence_around;

    #[test]
    fn labels_are_the_sentence_around_the_mention() {
        let t = "Bonne journée. Dentiste jeudi à 9 h ! Puis le travail.";
        let s = t.find("jeudi").unwrap();
        assert_eq!(sentence_around(t, s, s + 5), "Dentiste jeudi à 9 h !");
        let long = format!("{} samedi dernier, fin.", "mot ".repeat(60));
        let s = long.find("samedi").unwrap();
        let label = sentence_around(&long, s, s + 6);
        assert!(label.starts_with('…') && label.contains("samedi dernier, fin."));
        // A span off a char boundary never panics.
        assert_eq!(sentence_around("Été", 1, 2), "Été");
    }
}
