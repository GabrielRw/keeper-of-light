//! The read-only calendar: everything in the library, placed on its local day.
//!
//! Nothing here writes. Items are labelled with a short preview so a month of
//! entries never ships whole texts to the UI.

use pai_domain::DomainError;
use pai_domain::time::LocalDate;

use crate::AppError;
use crate::ports::{CalendarItem, CalendarRepository, Clock};

/// A range of days and what happened on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarRange {
    pub from: LocalDate,
    pub to: LocalDate,
    /// Today in the user's current timezone, to highlight it.
    pub today: LocalDate,
    pub items: Vec<CalendarItem>,
}

pub struct ListCalendarRange<'a> {
    repo: &'a dyn CalendarRepository,
    clock: &'a dyn Clock,
}

impl<'a> ListCalendarRange<'a> {
    /// Six weeks of month grid plus slack; a longer range is a caller bug.
    pub const MAX_DAYS: i64 = 100;
    /// Longest label, in characters.
    pub const PREVIEW_CHARS: usize = 120;

    pub fn new(repo: &'a dyn CalendarRepository, clock: &'a dyn Clock) -> Self {
        Self { repo, clock }
    }

    pub fn execute(&self, from: LocalDate, to: LocalDate) -> Result<CalendarRange, AppError> {
        let days = to.days_since_epoch() - from.days_since_epoch() + 1;
        if days < 1 {
            return Err(DomainError::InvalidCalendarRange("it ends before it starts").into());
        }
        if days > Self::MAX_DAYS {
            return Err(DomainError::InvalidCalendarRange("at most 100 days at a time").into());
        }
        let mut items = self.repo.calendar_items(from, to)?;
        items.retain(|i| i.date >= from && i.date <= to);
        items.sort_by(|a, b| {
            (a.date, a.at.unix_ms(), a.source, a.id).cmp(&(b.date, b.at.unix_ms(), b.source, b.id))
        });
        for item in &mut items {
            item.text = preview(&item.text, Self::PREVIEW_CHARS);
        }
        Ok(CalendarRange {
            from,
            to,
            today: self.clock.now().local_date(),
            items,
        })
    }
}

/// One line, at most `max` characters, ending with "…" when cut.
pub fn preview(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use pai_domain::time::Timestamp;
    use uuid::Uuid;

    use super::*;
    use crate::ports::{CalendarSource, RepoError};
    use crate::testing::FixedClock;

    struct Fake(Mutex<Vec<(LocalDate, LocalDate)>>, Vec<CalendarItem>);

    impl CalendarRepository for Fake {
        fn calendar_items(&self, from: LocalDate, to: LocalDate) -> Result<Vec<CalendarItem>, RepoError> {
            self.0.lock().unwrap().push((from, to));
            Ok(self.1.clone())
        }
    }

    fn date(s: &str) -> LocalDate {
        s.parse().unwrap()
    }

    fn item(day: &str, ms: i64, source: CalendarSource, text: &str) -> CalendarItem {
        CalendarItem {
            source,
            date: date(day),
            at: Timestamp::new(ms, 60).unwrap(),
            id: Uuid::from_u128(ms as u128),
            text: text.into(),
            scope: None,
            memory_kind: None,
            session: None,
            count: 1,
            superseded: false,
            written_on: None,
        }
    }

    // 2026-11-16 10:00 UTC
    const T: i64 = 1_794_823_200_000;

    #[test]
    fn orders_by_day_then_time_and_shortens_labels() {
        let long = "mot ".repeat(100);
        let repo = Fake(
            Mutex::new(Vec::new()),
            vec![
                item("2026-11-17", T + 5, CalendarSource::Chat, "Plus tard"),
                item("2026-11-16", T + 9, CalendarSource::Journal, &long),
                item("2026-11-16", T + 1, CalendarSource::Memory, "  Aime\n le   café "),
            ],
        );
        let clock = FixedClock::new(T, 60);
        let r = ListCalendarRange::new(&repo, &clock)
            .execute(date("2026-11-01"), date("2026-11-30"))
            .unwrap();
        assert_eq!(r.today, date("2026-11-16"));
        let labels: Vec<_> = r.items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(labels[0], "Aime le café");
        assert_eq!(labels[2], "Plus tard");
        assert_eq!(labels[1].chars().count(), ListCalendarRange::PREVIEW_CHARS);
        assert!(labels[1].ends_with('…'));
        assert_eq!(
            *repo.0.lock().unwrap(),
            [(date("2026-11-01"), date("2026-11-30"))]
        );
    }

    #[test]
    fn rejects_reversed_and_oversized_ranges() {
        let repo = Fake(Mutex::new(Vec::new()), Vec::new());
        let clock = FixedClock::new(T, 0);
        let uc = ListCalendarRange::new(&repo, &clock);
        assert!(matches!(
            uc.execute(date("2026-11-02"), date("2026-11-01")),
            Err(AppError::InvalidInput(_))
        ));
        assert!(uc.execute(date("2026-11-01"), date("2027-02-08")).is_ok());
        assert!(uc.execute(date("2026-11-01"), date("2027-02-09")).is_err());
        assert!(
            repo.0.lock().unwrap().len() == 1,
            "invalid ranges never reach storage"
        );
    }

    #[test]
    fn preview_keeps_short_text_whole() {
        assert_eq!(preview("Bonjour", 10), "Bonjour");
        assert_eq!(preview("abcdefghijk", 5), "abcd…");
    }
}
