//! Time values. The clock is a port; the domain only does arithmetic.
//!
//! A [`Timestamp`] keeps the UTC instant *and* the user's UTC offset at that
//! moment, so "which day was this written?" stays correct after travel or
//! daylight-saving changes (ARCHITECTURE.md §11 temporal rules).

use std::fmt;
use std::str::FromStr;

use crate::DomainError;

/// An instant plus the local UTC offset when it was recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timestamp {
    unix_ms: i64,
    offset_minutes: i16,
}

impl Timestamp {
    /// Offsets on Earth are within ±18h.
    pub fn new(unix_ms: i64, offset_minutes: i16) -> Result<Self, DomainError> {
        if !(-18 * 60..=18 * 60).contains(&offset_minutes) {
            return Err(DomainError::InvalidTimestamp("UTC offset out of range"));
        }
        Ok(Self {
            unix_ms,
            offset_minutes,
        })
    }

    pub const fn unix_ms(&self) -> i64 {
        self.unix_ms
    }

    pub const fn offset_minutes(&self) -> i16 {
        self.offset_minutes
    }

    /// Wall-clock time as the user saw it, `HH:MM`.
    pub fn local_time_hhmm(&self) -> String {
        let local_ms = self.unix_ms + i64::from(self.offset_minutes) * 60_000;
        let minutes = local_ms.div_euclid(60_000).rem_euclid(24 * 60);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }

    /// The calendar day as the user experienced it.
    pub fn local_date(&self) -> LocalDate {
        let local_ms = self.unix_ms + i64::from(self.offset_minutes) * 60_000;
        LocalDate::from_days_since_epoch(local_ms.div_euclid(86_400_000))
    }
}

/// A calendar day (proleptic Gregorian), e.g. `2026-11-16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalDate {
    year: i32,
    month: u8,
    day: u8,
}

impl LocalDate {
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, DomainError> {
        let date = Self { year, month, day };
        if !(1..=12).contains(&month) || day == 0 || date.to_days_since_epoch().is_none() {
            return Err(DomainError::InvalidTimestamp("not a calendar date"));
        }
        Ok(date)
    }

    pub const fn year(&self) -> i32 {
        self.year
    }
    pub const fn month(&self) -> u8 {
        self.month
    }
    pub const fn day(&self) -> u8 {
        self.day
    }

    /// Day of the week, Monday = 0 … Sunday = 6.
    pub fn weekday(&self) -> u8 {
        let days = self.to_days_since_epoch().expect("valid date");
        // 1970-01-01 was a Thursday (3).
        ((days + 3).rem_euclid(7)) as u8
    }

    /// Days since 1970-01-01 (negative before it).
    pub fn days_since_epoch(self) -> i64 {
        self.to_days_since_epoch().expect("valid date")
    }

    /// The day `n` days later (earlier when negative).
    pub fn add_days(self, n: i64) -> Self {
        Self::from_days_since_epoch(self.days_since_epoch() + n)
    }

    /// Whole days from `self` to `later` (negative if `later` is earlier).
    pub fn days_until(&self, later: LocalDate) -> i64 {
        later.days_since_epoch() - self.days_since_epoch()
    }

    /// The Monday of this day's week (weeks start on Monday).
    pub fn week_start(self) -> Self {
        self.add_days(-i64::from(self.weekday()))
    }

    /// The first day of this day's month.
    pub fn month_start(self) -> Self {
        Self { day: 1, ..self }
    }

    /// The last day of this day's month.
    pub fn month_end(self) -> Self {
        Self {
            day: days_in_month(self.year, self.month),
            ..self
        }
    }

    /// The first day of the month `n` months later (earlier when negative).
    pub fn add_months(self, n: i64) -> Self {
        let index = i64::from(self.year) * 12 + i64::from(self.month) - 1 + n;
        Self {
            year: index.div_euclid(12) as i32,
            month: (index.rem_euclid(12) + 1) as u8,
            day: 1,
        }
    }

    /// Howard Hinnant's `civil_from_days`.
    fn from_days_since_epoch(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    /// Howard Hinnant's `days_from_civil`; `None` if the day does not exist.
    fn to_days_since_epoch(self) -> Option<i64> {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let m = i64::from(self.month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        (Self::from_days_since_epoch(days) == self).then_some(days)
    }
}

/// Days in `month` (1–12) of `year`, leap years included.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl fmt::Display for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for LocalDate {
    type Err = DomainError;
    /// Parses `YYYY-MM-DD`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || DomainError::UnknownValue {
            kind: "date",
            value: s.to_owned(),
        };
        let mut parts = s.split('-');
        let (Some(y), Some(m), Some(d), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(bad());
        };
        if y.len() != 4 || m.len() != 2 || d.len() != 2 {
            return Err(bad());
        }
        Self::new(
            y.parse().map_err(|_| bad())?,
            m.parse().map_err(|_| bad())?,
            d.parse().map_err(|_| bad())?,
        )
        .map_err(|_| bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> LocalDate {
        s.parse().unwrap()
    }

    #[test]
    fn day_arithmetic_crosses_months_years_and_leap_days() {
        assert_eq!(date("1970-01-01").days_since_epoch(), 0);
        assert_eq!(date("2026-11-30").add_days(1), date("2026-12-01"));
        assert_eq!(date("2026-12-31").add_days(1), date("2027-01-01"));
        assert_eq!(date("2028-03-01").add_days(-1), date("2028-02-29"));
        let (a, b) = (date("2026-11-01"), date("2026-12-12"));
        assert_eq!(b.days_since_epoch() - a.days_since_epoch(), 41);
    }

    #[test]
    fn weeks_and_months() {
        // 2026-11-22 is a Sunday.
        assert_eq!(date("2026-11-22").week_start(), date("2026-11-16"));
        assert_eq!(date("2026-11-16").week_start(), date("2026-11-16"));
        assert_eq!(date("2028-02-10").month_end(), date("2028-02-29"));
        assert_eq!(date("2026-02-10").month_end(), date("2026-02-28"));
        assert_eq!(date("2026-11-22").month_start(), date("2026-11-01"));
        assert_eq!(date("2026-11-22").add_months(2), date("2027-01-01"));
        assert_eq!(date("2026-01-31").add_months(-1), date("2025-12-01"));
        assert_eq!(date("2026-11-22").add_months(-23), date("2024-12-01"));
    }

    #[test]
    fn epoch_and_known_dates() {
        assert_eq!(Timestamp::new(0, 0).unwrap().local_date(), date("1970-01-01"));
        // 2026-11-16T10:00:00Z
        assert_eq!(
            Timestamp::new(1_794_823_200_000, 0).unwrap().local_date(),
            date("2026-11-16")
        );
    }

    #[test]
    fn offset_moves_the_local_day() {
        // 2026-11-15T23:30:00Z is already the 16th in Paris (UTC+1)...
        let t = 1_794_785_400_000;
        assert_eq!(Timestamp::new(t, 0).unwrap().local_date(), date("2026-11-15"));
        assert_eq!(Timestamp::new(t, 60).unwrap().local_date(), date("2026-11-16"));
        // ...and still the 15th in New York (UTC-5).
        assert_eq!(Timestamp::new(t, -300).unwrap().local_date(), date("2026-11-15"));
    }

    #[test]
    fn before_epoch_and_leap_days() {
        assert_eq!(Timestamp::new(-1, 0).unwrap().local_date(), date("1969-12-31"));
        assert!(LocalDate::new(2024, 2, 29).is_ok());
        assert!(LocalDate::new(2026, 2, 29).is_err());
        assert!(LocalDate::new(2026, 13, 1).is_err());
    }

    #[test]
    fn parse_and_display_round_trip() {
        assert_eq!(date("2026-01-05").to_string(), "2026-01-05");
        for bad in ["2026-1-05", "26-01-05", "2026-01-05-1", "hello", "2026-02-30"] {
            assert!(bad.parse::<LocalDate>().is_err(), "{bad} should not parse");
        }
    }

    #[test]
    fn days_until_counts_calendar_days() {
        let a: LocalDate = "2024-02-27".parse().unwrap();
        assert_eq!(a.days_until("2024-03-01".parse().unwrap()), 3);
        assert_eq!(a.days_until(a), 0);
        assert_eq!(a.days_until("2023-02-27".parse().unwrap()), -365);
    }

    #[test]
    fn weekday_is_correct() {
        assert_eq!(date("1970-01-01").weekday(), 3); // Thursday
        assert_eq!(date("2026-11-16").weekday(), 0); // Monday
        assert_eq!(date("2026-11-15").weekday(), 6); // Sunday
    }

    #[test]
    fn offset_out_of_range_is_rejected() {
        assert!(Timestamp::new(0, 19 * 60).is_err());
    }
}
