//! Dates mentioned in text, worked out by rules (ADR 0010).
//!
//! "hier", "samedi dernier", "il y a deux semaines", "next Thursday", "le 12",
//! "12 mars 2026": each becomes a range of calendar days. Every expression is
//! resolved against an *anchor* the caller passes in: the day an entry was
//! written, or today for a question. Never the current clock, so re-indexing
//! an old entry gives the same answer forever.
//!
//! Pure and deterministic: no regex engine, no model. The small local model
//! is bad at date arithmetic (LongMemEval temporal subset, 2026-11-21), so
//! dates are computed here and handed to it as facts.
//!
//! Known limits, on purpose:
//! - A bare weekday ("jeudi", "on Thursday") is the nearest one, unless the
//!   sentence has a clear past or future verb cue.
//! - "next Saturday" / "samedi prochain" is the first Saturday *after* the
//!   anchor (never the anchor itself).
//! - Text with no clue at all ("début mars", "a few days ago") is skipped:
//!   a missing date is better than a wrong one.

use std::fmt;
use std::str::FromStr;

use crate::DomainError;
use crate::agent::Language;
use crate::time::{LocalDate, days_in_month};

/// Version of these rules. Stored with every mention; changing the rules
/// means a new id, and the backfill re-resolves every entry.
pub const RESOLVER_ID: &str = "date-rules/1";

/// How exact a mention is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Precision {
    Day,
    /// A week, a weekend, or "two weeks ago" (± 3 days).
    Week,
    Month,
    Year,
}

impl Precision {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }
}

impl FromStr for Precision {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "day" => Self::Day,
            "week" => Self::Week,
            "month" => Self::Month,
            "year" => Self::Year,
            _ => {
                return Err(DomainError::UnknownValue {
                    kind: "date precision",
                    value: s.to_owned(),
                });
            }
        })
    }
}

/// Where the mentioned range sits relative to the anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tense {
    /// Entirely before the anchor.
    Past,
    /// Contains the anchor ("cette semaine", "today").
    Present,
    /// Entirely after the anchor: something planned.
    Future,
}

impl Tense {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Past => "past",
            Self::Present => "present",
            Self::Future => "future",
        }
    }
}

impl FromStr for Tense {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "past" => Self::Past,
            "present" => Self::Present,
            "future" => Self::Future,
            _ => {
                return Err(DomainError::UnknownValue {
                    kind: "date tense",
                    value: s.to_owned(),
                });
            }
        })
    }
}

/// Calendar days from `from` to `to`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DateRange {
    pub from: LocalDate,
    pub to: LocalDate,
}

impl DateRange {
    pub fn new(from: LocalDate, to: LocalDate) -> Result<Self, DomainError> {
        if to < from {
            return Err(DomainError::InvalidCalendarRange("it ends before it starts"));
        }
        Ok(Self { from, to })
    }

    pub const fn day(d: LocalDate) -> Self {
        Self { from: d, to: d }
    }

    /// How many days it covers (at least 1).
    pub fn days(&self) -> i64 {
        self.from.days_until(self.to) + 1
    }

    pub fn contains(&self, d: LocalDate) -> bool {
        self.from <= d && d <= self.to
    }

    pub fn overlaps(&self, other: &DateRange) -> bool {
        self.from <= other.to && other.from <= self.to
    }

    /// Past, present or future, seen from `anchor`.
    pub fn tense(&self, anchor: LocalDate) -> Tense {
        if self.to < anchor {
            Tense::Past
        } else if self.from > anchor {
            Tense::Future
        } else {
            Tense::Present
        }
    }

    /// Days from the anchor to the nearest end (0 if it contains it).
    fn distance(&self, anchor: LocalDate) -> i64 {
        if self.to < anchor {
            self.to.days_until(anchor)
        } else if self.from > anchor {
            anchor.days_until(self.from)
        } else {
            0
        }
    }
}

/// One date expression found in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateMention {
    /// Byte span of the expression in the text (on char boundaries).
    pub byte_start: usize,
    pub byte_end: usize,
    pub range: DateRange,
    pub precision: Precision,
    pub tense: Tense,
}

/// Every date expression in `text`, in one language, resolved against `anchor`.
/// Mentions never overlap and come in text order.
pub fn resolve_dates(text: &str, anchor: LocalDate, language: Language) -> Vec<DateMention> {
    Scan::new(text, anchor, language).run()
}

/// Both languages, for text whose language is unknown (a journal often
/// mixes them). Where French and English rules overlap, the longer
/// expression wins.
pub fn resolve_dates_any(text: &str, anchor: LocalDate) -> Vec<DateMention> {
    let mut all = resolve_dates(text, anchor, Language::French);
    all.extend(resolve_dates(text, anchor, Language::English));
    all.sort_by_key(|m| (m.byte_start, std::cmp::Reverse(m.byte_end)));
    let mut out: Vec<DateMention> = Vec::with_capacity(all.len());
    for m in all {
        match out.last() {
            Some(last) if m.byte_start < last.byte_end => {}
            _ => out.push(m),
        }
    }
    out
}

// ---------- vocabulary ----------

const WEEKDAYS_FR: [&str; 7] = [
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
];
const WEEKDAYS_EN: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Month names, (name, month number).
const MONTHS_FR: &[(&str, u8)] = &[
    ("janvier", 1),
    ("février", 2),
    ("fevrier", 2),
    ("mars", 3),
    ("avril", 4),
    ("mai", 5),
    ("juin", 6),
    ("juillet", 7),
    ("août", 8),
    ("aout", 8),
    ("septembre", 9),
    ("octobre", 10),
    ("novembre", 11),
    ("décembre", 12),
    ("decembre", 12),
];
const MONTHS_EN: &[(&str, u8)] = &[
    ("january", 1),
    ("february", 2),
    ("march", 3),
    ("april", 4),
    ("may", 5),
    ("june", 6),
    ("july", 7),
    ("august", 8),
    ("september", 9),
    ("october", 10),
    ("november", 11),
    ("december", 12),
];
/// English abbreviations, accepted only next to a day number ("Mar 12").
const MONTHS_EN_SHORT: &[(&str, u8)] = &[
    ("jan", 1),
    ("feb", 2),
    ("mar", 3),
    ("apr", 4),
    ("jun", 6),
    ("jul", 7),
    ("aug", 8),
    ("sep", 9),
    ("sept", 9),
    ("oct", 10),
    ("nov", 11),
    ("dec", 12),
];

const NUMBERS_FR: &[(&str, i64)] = &[
    ("un", 1),
    ("une", 1),
    ("deux", 2),
    ("trois", 3),
    ("quatre", 4),
    ("cinq", 5),
    ("six", 6),
    ("sept", 7),
    ("huit", 8),
    ("neuf", 9),
    ("dix", 10),
    ("onze", 11),
    ("douze", 12),
    ("quinze", 15),
    ("vingt", 20),
    ("trente", 30),
];
const NUMBERS_EN: &[(&str, i64)] = &[
    ("a", 1),
    ("an", 1),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("fifteen", 15),
    ("twenty", 20),
    ("thirty", 30),
];

/// Words that mean the number after "le" is not a day ("le 12 h", "le 3 mois").
const NOT_A_DAY_FR: &[&str] = &[
    "h",
    "heure",
    "heures",
    "min",
    "minute",
    "minutes",
    "an",
    "ans",
    "mois",
    "jour",
    "jours",
    "semaine",
    "semaines",
    "fois",
    "euro",
    "euros",
    "e",
    "ème",
    "eme",
    "km",
    "kg",
    "g",
    "m",
    "cm",
    "mètres",
    "metres",
    "personnes",
    "pages",
    "page",
    "points",
    "pour",
    "sur",
    "000",
];

const FUTURE_CUES_FR: &[&str] = &[
    "vais",
    "vas",
    "va",
    "allons",
    "allez",
    "vont",
    "aurai",
    "auras",
    "aura",
    "aurons",
    "serai",
    "sera",
    "serons",
    "prévu",
    "prévue",
    "prevu",
    "prevue",
    "rdv",
    "rendez",
    "devrai",
    "devra",
    "prochain",
    "prochaine",
    "demain",
    "compte",
];
const PAST_CUES_FR: &[&str] = &[
    "ai",
    "as",
    "avons",
    "avez",
    "ont",
    "eu",
    "été",
    "étais",
    "était",
    "étions",
    "étiez",
    "étaient",
    "fus",
    "fut",
    "hier",
    "dernier",
    "dernière",
    "passé",
    "passée",
];
const FUTURE_CUES_EN: &[&str] = &[
    "will",
    "ll",
    "going",
    "gonna",
    "shall",
    "plan",
    "plans",
    "planning",
    "planned",
    "scheduled",
    "appointment",
    "next",
    "tomorrow",
    "upcoming",
    "coming",
];
const PAST_CUES_EN: &[&str] = &[
    "was",
    "were",
    "did",
    "had",
    "went",
    "ago",
    "last",
    "yesterday",
    "spent",
    "met",
    "saw",
    "got",
    "made",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cue {
    Past,
    Future,
    None,
}

/// Which occurrence of a weekday.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    /// Strictly before the anchor.
    Last,
    /// Strictly after the anchor.
    Next,
    /// In the anchor's own Monday-to-Sunday week.
    This,
    /// Nearest, or as the sentence's verbs suggest.
    Guess(Cue),
}

// ---------- scanner ----------

struct Tok<'a> {
    start: usize,
    end: usize,
    raw: &'a str,
    low: String,
}

/// A match: tokens `start..end` (exclusive) mean `range`.
struct Hit {
    start: usize,
    end: usize,
    range: DateRange,
    precision: Precision,
}

struct Scan<'a> {
    text: &'a str,
    toks: Vec<Tok<'a>>,
    anchor: LocalDate,
    lang: Language,
}

impl<'a> Scan<'a> {
    fn new(text: &'a str, anchor: LocalDate, lang: Language) -> Self {
        let mut toks = Vec::new();
        let mut start = None;
        for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
            match (c.is_alphanumeric(), start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    let raw = &text[s..i];
                    toks.push(Tok {
                        start: s,
                        end: i,
                        raw,
                        low: raw.to_lowercase(),
                    });
                    start = None;
                }
                _ => {}
            }
        }
        Self {
            text,
            toks,
            anchor,
            lang,
        }
    }

    fn run(&self) -> Vec<DateMention> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.toks.len() {
            match self.at(i) {
                Some(hit) => {
                    out.push(DateMention {
                        byte_start: self.toks[hit.start].start,
                        byte_end: self.toks[hit.end - 1].end,
                        range: hit.range,
                        precision: hit.precision,
                        tense: hit.range.tense(self.anchor),
                    });
                    i = hit.end;
                }
                None => i += 1,
            }
        }
        out
    }

    // ----- token helpers -----

    fn low(&self, i: usize) -> Option<&str> {
        self.toks.get(i).map(|t| t.low.as_str())
    }

    fn is(&self, i: usize, words: &[&str]) -> bool {
        self.low(i).is_some_and(|w| words.contains(&w))
    }

    /// The text between token `i - 1` and token `i`.
    fn gap(&self, i: usize) -> &str {
        let Some(t) = self.toks.get(i) else { return "" };
        let from = if i == 0 { 0 } else { self.toks[i - 1].end };
        &self.text[from..t.start]
    }

    /// Token `i` follows the previous one inside the same phrase: only
    /// spaces, hyphens or apostrophes between them.
    fn joined(&self, i: usize) -> bool {
        i < self.toks.len()
            && self
                .gap(i)
                .chars()
                .all(|c| c.is_whitespace() || matches!(c, '-' | '\'' | '’'))
            && !self.gap(i).contains('\n')
    }

    /// `words` follow each other from token `i`, inside one phrase.
    fn seq(&self, i: usize, words: &[&[&str]]) -> bool {
        words
            .iter()
            .enumerate()
            .all(|(k, w)| self.is(i + k, w) && (k == 0 || self.joined(i + k)))
    }

    fn digits(&self, i: usize) -> Option<i64> {
        let t = self.toks.get(i)?;
        (t.raw.len() <= 4 && t.raw.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.raw.parse().ok())
            .flatten()
    }

    fn year(&self, i: usize) -> Option<i32> {
        let t = self.toks.get(i)?;
        let y = self.digits(i)?;
        (t.raw.len() == 4 && (1900..=2100).contains(&y)).then_some(y as i32)
    }

    /// A day of the month: "12", "1er" (French), "12th" (English).
    fn day_number(&self, i: usize) -> Option<u8> {
        let t = self.toks.get(i)?;
        let digits: String = t.raw.chars().take_while(char::is_ascii_digit).collect();
        let suffix = &t.low[digits.len()..];
        let ok = match (self.lang, suffix) {
            (_, "") => true,
            (Language::French, "er") => digits == "1",
            (Language::English, "st" | "nd" | "rd" | "th") => true,
            _ => false,
        };
        let n: u8 = digits.parse().ok()?;
        (ok && !digits.is_empty() && digits.len() <= 2 && (1..=31).contains(&n)).then_some(n)
    }

    fn number(&self, i: usize) -> Option<i64> {
        if let Some(n) = self.digits(i) {
            return Some(n);
        }
        let w = self.low(i)?;
        let table = match self.lang {
            Language::French => NUMBERS_FR,
            Language::English => NUMBERS_EN,
        };
        table.iter().find(|(k, _)| *k == w).map(|(_, n)| *n)
    }

    fn unit(&self, i: usize) -> Option<Unit> {
        let w = self.low(i)?;
        Some(match (self.lang, w) {
            (Language::French, "jour" | "jours") => Unit::Day,
            (Language::French, "semaine" | "semaines") => Unit::Week,
            (Language::French, "mois") => Unit::Month,
            (Language::French, "an" | "ans" | "année" | "années" | "annee" | "annees") => Unit::Year,
            (Language::English, "day" | "days") => Unit::Day,
            (Language::English, "week" | "weeks") => Unit::Week,
            (Language::English, "month" | "months") => Unit::Month,
            (Language::English, "year" | "years") => Unit::Year,
            _ => return None,
        })
    }

    fn weekday(&self, i: usize) -> Option<u8> {
        let w = self.low(i)?;
        let names = match self.lang {
            Language::French => &WEEKDAYS_FR,
            Language::English => &WEEKDAYS_EN,
        };
        names.iter().position(|n| *n == w).map(|p| p as u8)
    }

    /// A month name. `near_number`: an English month next to a day number
    /// may be lowercase or abbreviated; alone it must be capitalised ("May"
    /// the month, not "may" the verb).
    fn month(&self, i: usize, near_number: bool) -> Option<u8> {
        let t = self.toks.get(i)?;
        let w = t.low.as_str();
        match self.lang {
            Language::French => MONTHS_FR.iter().find(|(k, _)| *k == w).map(|(_, m)| *m),
            Language::English => {
                let capital = t.raw.chars().next().is_some_and(char::is_uppercase);
                let full = MONTHS_EN.iter().find(|(k, _)| *k == w).map(|(_, m)| *m);
                let short = MONTHS_EN_SHORT.iter().find(|(k, _)| *k == w).map(|(_, m)| *m);
                match (full, short) {
                    (Some(m), _) if capital || (near_number && w != "may") => Some(m),
                    (None, Some(m)) if near_number && capital => Some(m),
                    _ => None,
                }
            }
        }
    }

    /// Verb cues in the sentence around tokens `from..to`.
    fn cue(&self, from: usize, to: usize) -> Cue {
        let breaks = |k: usize| {
            self.gap(k)
                .chars()
                .any(|c| matches!(c, '.' | '!' | '?' | ';' | '\n'))
        };
        let mut lo = from;
        while lo > 0 && from - lo < 8 && !breaks(lo) {
            lo -= 1;
        }
        let mut hi = to;
        while hi < self.toks.len() && hi - to < 8 && !breaks(hi) {
            hi += 1;
        }
        let (future, past) = match self.lang {
            Language::French => (FUTURE_CUES_FR, PAST_CUES_FR),
            Language::English => (FUTURE_CUES_EN, PAST_CUES_EN),
        };
        let words = || {
            (lo..hi)
                .filter(|k| *k < from || *k >= to)
                .map(|k| self.toks[k].low.as_str())
        };
        if words().any(|w| future.contains(&w)) {
            Cue::Future
        } else if words().any(|w| {
            past.contains(&w) || (self.lang == Language::English && w.len() >= 5 && w.ends_with("ed"))
        }) {
            Cue::Past
        } else {
            Cue::None
        }
    }

    fn hit(&self, start: usize, end: usize, range: DateRange, precision: Precision) -> Option<Hit> {
        Some(Hit {
            start,
            end,
            range,
            precision,
        })
    }

    fn day_hit(&self, start: usize, end: usize, offset: i64) -> Option<Hit> {
        self.hit(
            start,
            end,
            DateRange::day(self.anchor.add_days(offset)),
            Precision::Day,
        )
    }

    // ----- rules, tried in order at each token -----

    fn at(&self, i: usize) -> Option<Hit> {
        self.numeric(i)
            .or_else(|| self.with_weekday(i))
            .or_else(|| self.explicit(i))
            .or_else(|| match self.lang {
                Language::French => self.relative_fr(i),
                Language::English => self.relative_en(i),
            })
            .or_else(|| self.offset(i))
            .or_else(|| self.weekday_phrase(i))
            .or_else(|| self.day_of_month(i, None))
    }

    /// `2026-03-12`; `12/03/2026` (day first in French, month first in English).
    fn numeric(&self, i: usize) -> Option<Hit> {
        let sep = |k: usize| self.gap(k);
        if let (Some(y), Some(m), Some(d)) = (self.year(i), self.digits(i + 1), self.digits(i + 2))
            && sep(i + 1) == "-"
            && sep(i + 2) == "-"
        {
            let date = LocalDate::new(y, u8::try_from(m).ok()?, u8::try_from(d).ok()?).ok()?;
            return self.hit(i, i + 3, DateRange::day(date), Precision::Day);
        }
        let (a, b) = (self.digits(i)?, self.digits(i + 1)?);
        let s = sep(i + 1);
        if !matches!(s, "/" | ".") || sep(i + 2) != s || self.toks[i].raw.len() > 2 {
            return None;
        }
        let y_tok = self.toks.get(i + 2)?;
        let y = self.digits(i + 2)?;
        let y = match y_tok.raw.len() {
            4 => y,
            2 => 2000 + y,
            _ => return None,
        };
        let (d, m) = match self.lang {
            Language::French => (a, b),
            Language::English if a > 12 => (a, b),
            Language::English => (b, a),
        };
        let date = LocalDate::new(y as i32, u8::try_from(m).ok()?, u8::try_from(d).ok()?).ok()?;
        self.hit(i, i + 3, DateRange::day(date), Precision::Day)
    }

    /// A weekday right before an explicit date or a day number:
    /// "samedi 14 novembre", "Saturday, November 14", "samedi 14".
    fn with_weekday(&self, i: usize) -> Option<Hit> {
        let wd = self.weekday(i)?;
        let next = i + 1;
        if next >= self.toks.len() || !self.gap(next).chars().all(|c| c.is_whitespace() || c == ',') {
            return None;
        }
        if let Some(h) = self.explicit(next).filter(|h| h.precision == Precision::Day) {
            return self.hit(i, h.end, h.range, h.precision);
        }
        let h = self.day_of_month_number(next, Some(wd))?;
        self.hit(i, h.end, h.range, h.precision)
    }

    /// Day + month (+ year), month + year, "en mars", "en 2025", "in March".
    fn explicit(&self, i: usize) -> Option<Hit> {
        // "12 mars [2026]", "12th of March", "12 March"
        if let Some(d) = self.day_number(i) {
            let mut k = i + 1;
            if self.lang == Language::English && self.is(k, &["of"]) && self.joined(k) {
                k += 1;
            }
            if self.joined(k)
                && let Some(m) = self.month(k, true)
            {
                return self.day_month_year(i, k + 1, d, m);
            }
        }
        // "March 12[th][, 2026]"
        if self.lang == Language::English
            && let Some(m) = self.month(i, true)
            && self.joined(i + 1)
            && let Some(d) = self.day_number(i + 1)
            && self.gap(i + 2).trim() != ":"
        {
            return self.day_month_year(i, i + 2, d, m);
        }
        // "mars 2026", "March 2026"
        if let Some(m) = self.month(i, true)
            && self.joined(i + 1)
            && let Some(y) = self.year(i + 1)
        {
            let first = LocalDate::new(y, m, 1).ok()?;
            return self.hit(i, i + 2, month_range(first), Precision::Month);
        }
        // "en mars", "in March", "en 2025", "in 2025"
        let prep = match self.lang {
            Language::French => "en",
            Language::English => "in",
        };
        if self.is(i, &[prep]) && self.joined(i + 1) {
            if let Some(y) = self.year(i + 1) {
                let range =
                    DateRange::new(LocalDate::new(y, 1, 1).ok()?, LocalDate::new(y, 12, 31).ok()?).ok()?;
                return self.hit(i, i + 2, range, Precision::Year);
            }
            if let Some(m) = self.month(i + 1, false) {
                if self.joined(i + 2)
                    && let Some(y) = self.year(i + 2)
                {
                    let first = LocalDate::new(y, m, 1).ok()?;
                    return self.hit(i, i + 3, month_range(first), Precision::Month);
                }
                let cue = self.cue(i, i + 2);
                let range = pick_year(self.anchor, cue, |y| {
                    LocalDate::new(y, m, 1).ok().map(month_range)
                })?;
                return self.hit(i, i + 2, range, Precision::Month);
            }
        }
        None
    }

    /// The year after a day and month, if any, else the likeliest year.
    fn day_month_year(&self, start: usize, k: usize, d: u8, m: u8) -> Option<Hit> {
        if k < self.toks.len()
            && self.gap(k).chars().all(|c| c.is_whitespace() || c == ',')
            && let Some(y) = self.year(k)
        {
            let date = LocalDate::new(y, m, d).ok()?;
            return self.hit(start, k + 1, DateRange::day(date), Precision::Day);
        }
        let cue = self.cue(start, k);
        let range = pick_year(self.anchor, cue, |y| {
            LocalDate::new(y, m, d).ok().map(DateRange::day)
        })?;
        self.hit(start, k, range, Precision::Day)
    }

    fn relative_fr(&self, i: usize) -> Option<Hit> {
        let a = self.anchor;
        if self.seq(i, &[&["aujourd"], &["hui"]]) {
            return self.day_hit(i, i + 2, 0);
        }
        if self.seq(i, &[&["avant"], &["hier"]]) {
            return self.day_hit(i, i + 2, -2);
        }
        if self.seq(i, &[&["après", "apres"], &["demain"]]) {
            return self.day_hit(i, i + 2, 2);
        }
        if self.is(i, &["hier"]) {
            return self.day_hit(i, i + 1, -1);
        }
        if self.is(i, &["demain"]) {
            return self.day_hit(i, i + 1, 1);
        }
        if self.seq(i, &[&["ce"], &["soir", "matin"]]) {
            return self.day_hit(i, i + 2, 0);
        }
        const LAST: &[&str] = &[
            "dernier",
            "dernière",
            "derniere",
            "passé",
            "passée",
            "passe",
            "passee",
        ];
        const NEXT: &[&str] = &["prochain", "prochaine"];
        // "[la] semaine dernière", "cette semaine", "le week-end dernier", "ce week-end"
        let week_noun = |k: usize| -> Option<usize> {
            if self.is(k, &["semaine", "weekend"]) {
                Some(1)
            } else if self.seq(k, &[&["week"], &["end"]]) {
                Some(2)
            } else {
                None
            }
        };
        let (this, start) = if self.is(i, &["cette", "ce"]) {
            (true, i + 1)
        } else {
            (false, i)
        };
        if (start == i || self.joined(start))
            && let Some(len) = week_noun(start)
        {
            let weekend = !self.is(start, &["semaine"]);
            let after = start + len;
            let shift = if this {
                Some(0)
            } else if self.is(after, LAST) && self.joined(after) {
                Some(-1)
            } else if self.is(after, NEXT) && self.joined(after) {
                Some(1)
            } else {
                None
            };
            if let Some(shift) = shift {
                let end = if this { after } else { after + 1 };
                return self.hit(i, end, week_range(a, shift, weekend), Precision::Week);
            }
        }
        // "le mois dernier", "ce mois-ci", "le mois prochain"
        if self.is(start, &["mois"]) && (start == i || self.joined(start)) {
            let after = start + 1;
            let shift = if this {
                Some((
                    0,
                    if self.seq(after, &[&["ci"]]) && self.joined(after) {
                        1
                    } else {
                        0
                    },
                ))
            } else if self.is(after, LAST) && self.joined(after) {
                Some((-1, 1))
            } else if self.is(after, NEXT) && self.joined(after) {
                Some((1, 1))
            } else {
                None
            };
            if let Some((shift, extra)) = shift {
                return self.hit(
                    i,
                    after + extra,
                    month_range(a.add_months(shift)),
                    Precision::Month,
                );
            }
        }
        // "l'an dernier", "l'année prochaine", "cette année"
        if self.is(start, &["an", "année", "annee"]) && (start == i || self.joined(start)) {
            let after = start + 1;
            let shift = if this {
                Some(0)
            } else if self.is(after, LAST) && self.joined(after) {
                Some(-1)
            } else if self.is(after, NEXT) && self.joined(after) {
                Some(1)
            } else {
                None
            };
            if let Some(shift) = shift {
                let end = if this { after } else { after + 1 };
                return self.hit(i, end, year_range(a.year() + shift)?, Precision::Year);
            }
        }
        None
    }

    fn relative_en(&self, i: usize) -> Option<Hit> {
        let a = self.anchor;
        if self.seq(i, &[&["the"], &["day"], &["before"], &["yesterday"]]) {
            return self.day_hit(i, i + 4, -2);
        }
        if self.seq(i, &[&["the"], &["day"], &["after"], &["tomorrow"]]) {
            return self.day_hit(i, i + 4, 2);
        }
        if self.is(i, &["yesterday"]) {
            return self.day_hit(i, i + 1, -1);
        }
        if self.is(i, &["tomorrow"]) {
            return self.day_hit(i, i + 1, 1);
        }
        if self.is(i, &["today", "tonight"]) {
            return self.day_hit(i, i + 1, 0);
        }
        if self.seq(i, &[&["last"], &["night"]]) {
            return self.day_hit(i, i + 2, -1);
        }
        if self.seq(i, &[&["this"], &["morning", "afternoon", "evening"]]) {
            return self.day_hit(i, i + 2, 0);
        }
        let shift = match self.low(i)? {
            "last" => -1,
            "next" => 1,
            "this" => 0,
            _ => return None,
        };
        let k = i + 1;
        if !self.joined(k) {
            return None;
        }
        if self.is(k, &["week"]) {
            return self.hit(i, k + 1, week_range(a, shift, false), Precision::Week);
        }
        if self.is(k, &["weekend"]) {
            return self.hit(i, k + 1, week_range(a, shift, true), Precision::Week);
        }
        if self.seq(k, &[&["week"], &["end"]]) {
            return self.hit(i, k + 2, week_range(a, shift, true), Precision::Week);
        }
        if self.is(k, &["month"]) {
            return self.hit(i, k + 1, month_range(a.add_months(shift)), Precision::Month);
        }
        if self.is(k, &["year"]) {
            return self.hit(
                i,
                k + 1,
                year_range(a.year() + i32::try_from(shift).ok()?)?,
                Precision::Year,
            );
        }
        None
    }

    /// "il y a 3 jours", "dans deux semaines", "two weeks ago", "in 3 days",
    /// "a couple of days ago", "3 days from now".
    fn offset(&self, i: usize) -> Option<Hit> {
        let (n_at, sign, end_extra) = match self.lang {
            Language::French if self.seq(i, &[&["il"], &["y"], &["a"]]) => (i + 3, -1, 0),
            Language::French if self.is(i, &["dans"]) => (i + 1, 1, 0),
            Language::English if self.is(i, &["in"]) => (i + 1, 1, 0),
            Language::English => (i, 0, 0),
            Language::French => return None,
        };
        if n_at != i && !self.joined(n_at) {
            return None;
        }
        let (n, unit_at) =
            if self.lang == Language::English && self.seq(n_at, &[&["a"], &["couple"], &["of"]]) {
                (2, n_at + 3)
            } else {
                (self.number(n_at)?, n_at + 1)
            };
        if !self.joined(unit_at) {
            return None;
        }
        let unit = self.unit(unit_at)?;
        let mut end = unit_at + 1 + end_extra;
        let sign = match sign {
            0 if self.is(end, &["ago"]) && self.joined(end) => {
                end += 1;
                -1
            }
            0 if self.seq(end, &[&["from"], &["now"]]) && self.joined(end) => {
                end += 2;
                1
            }
            0 => return None,
            s => s,
        };
        let max = match unit {
            Unit::Day => 3660,
            Unit::Week => 520,
            Unit::Month => 240,
            Unit::Year => 100,
        };
        if !(1..=max).contains(&n) {
            return None;
        }
        let a = self.anchor;
        let (range, precision) = match unit {
            Unit::Day => (DateRange::day(a.add_days(sign * n)), Precision::Day),
            Unit::Week => {
                let c = a.add_days(sign * 7 * n);
                (
                    DateRange {
                        from: c.add_days(-3),
                        to: c.add_days(3),
                    },
                    Precision::Week,
                )
            }
            Unit::Month => (month_range(a.add_months(sign * n)), Precision::Month),
            Unit::Year => (
                year_range(a.year() + i32::try_from(sign * n).ok()?)?,
                Precision::Year,
            ),
        };
        self.hit(i, end, range, precision)
    }

    /// "samedi", "samedi dernier", "ce samedi", "last Saturday", "next Friday",
    /// "this past Sunday".
    fn weekday_phrase(&self, i: usize) -> Option<Hit> {
        match self.lang {
            Language::French => {
                let (start, wd_at, this) =
                    if self.is(i, &["ce"]) && self.joined(i + 1) && self.weekday(i + 1).is_some() {
                        (i, i + 1, true)
                    } else {
                        (i, i, false)
                    };
                let wd = self.weekday(wd_at)?;
                let after = wd_at + 1;
                let (which, end) = if this {
                    (Which::This, after)
                } else if self.is(after, &["dernier", "passé", "passe"]) && self.joined(after) {
                    (Which::Last, after + 1)
                } else if self.is(after, &["prochain"]) && self.joined(after) {
                    (Which::Next, after + 1)
                } else {
                    (Which::Guess(self.cue(start, after)), after)
                };
                let d = weekday_date(self.anchor, wd, which);
                self.hit(start, end, DateRange::day(d), Precision::Day)
            }
            Language::English => {
                let (which, wd_at) = if self.seq(i, &[&["this"], &["past"]]) {
                    (Some(Which::Last), i + 2)
                } else if self.seq(i, &[&["this"], &["coming"]]) {
                    (Some(Which::Next), i + 2)
                } else {
                    match self.low(i)? {
                        "last" => (Some(Which::Last), i + 1),
                        "next" | "coming" => (Some(Which::Next), i + 1),
                        "this" => (Some(Which::This), i + 1),
                        _ => (None, i),
                    }
                };
                if wd_at != i && !self.joined(wd_at) {
                    return None;
                }
                let wd = self.weekday(wd_at)?;
                let which = which.unwrap_or_else(|| Which::Guess(self.cue(i, wd_at + 1)));
                let d = weekday_date(self.anchor, wd, which);
                self.hit(i, wd_at + 1, DateRange::day(d), Precision::Day)
            }
        }
    }

    /// "le 12" (French), "the 12th" / "on the 3rd" (English): the nearest
    /// month that has that day, unless the sentence points to past or future.
    fn day_of_month(&self, i: usize, weekday: Option<u8>) -> Option<Hit> {
        let article = match self.lang {
            Language::French => "le",
            Language::English => "the",
        };
        if !self.is(i, &[article]) || !self.joined(i + 1) {
            return None;
        }
        // "le 12 mars" is an explicit date, matched at the number.
        if self.explicit(i + 1).is_some() {
            return None;
        }
        // "the 12" is not a date in English: an ordinal suffix is required.
        if self.lang == Language::English && self.digits(i + 1).is_some() {
            return None;
        }
        let h = self.day_of_month_number(i + 1, weekday)?;
        self.hit(i, h.end, h.range, h.precision)
    }

    /// A bare day number at `i`, followed by nothing that makes it a quantity.
    fn day_of_month_number(&self, i: usize, weekday: Option<u8>) -> Option<Hit> {
        let d = self.day_number(i)?;
        let after = self.text[self.toks[i].end..].chars().next();
        let then = self.text[self.toks[i].end..].chars().nth(1);
        if matches!(after, Some('%' | '€' | '$' | '°'))
            || (matches!(after, Some(',' | '.' | ':' | '/' | 'h'))
                && then.is_some_and(|c| c.is_ascii_digit()))
        {
            return None;
        }
        if self.joined(i + 1)
            && (self.is(i + 1, NOT_A_DAY_FR)
                || self.unit(i + 1).is_some()
                || self.month(i + 1, true).is_some())
        {
            return None;
        }
        let a = self.anchor;
        let candidates: Vec<LocalDate> = (-2..=2)
            .filter_map(|k| {
                let first = a.add_months(k);
                LocalDate::new(first.year(), first.month(), d).ok()
            })
            .collect();
        let date = match weekday.and_then(|wd| {
            candidates
                .iter()
                .copied()
                .filter(|c| c.weekday() == wd)
                .min_by_key(|c| c.days_until(a).abs())
        }) {
            Some(d) => d,
            None => {
                let cue = self.cue(i, i + 1);
                choose(a, cue, candidates.into_iter().map(DateRange::day), false)?.from
            }
        };
        self.hit(i, i + 1, DateRange::day(date), Precision::Day)
    }
}

// ---------- date arithmetic ----------

fn month_range(first: LocalDate) -> DateRange {
    DateRange {
        from: first.month_start(),
        to: first.month_end(),
    }
}

fn year_range(year: i32) -> Option<DateRange> {
    Some(DateRange {
        from: LocalDate::new(year, 1, 1).ok()?,
        to: LocalDate::new(year, 12, days_in_month(year, 12)).ok()?,
    })
}

/// The Monday-to-Sunday week `shift` weeks from the anchor's, or its weekend.
fn week_range(anchor: LocalDate, shift: i64, weekend: bool) -> DateRange {
    let monday = anchor.week_start().add_days(7 * shift);
    if weekend {
        DateRange {
            from: monday.add_days(5),
            to: monday.add_days(6),
        }
    } else {
        DateRange {
            from: monday,
            to: monday.add_days(6),
        }
    }
}

fn weekday_date(anchor: LocalDate, wd: u8, which: Which) -> LocalDate {
    let today = i64::from(anchor.weekday());
    let wd = i64::from(wd);
    let back = (today - wd).rem_euclid(7);
    let ahead = (wd - today).rem_euclid(7);
    match which {
        Which::Last => anchor.add_days(-(if back == 0 { 7 } else { back })),
        Which::Next => anchor.add_days(if ahead == 0 { 7 } else { ahead }),
        Which::This => anchor.week_start().add_days(wd),
        Which::Guess(_) if back == 0 => anchor,
        Which::Guess(Cue::Past) => anchor.add_days(-back),
        Which::Guess(Cue::Future) => anchor.add_days(ahead),
        Which::Guess(Cue::None) if back <= ahead => anchor.add_days(-back),
        Which::Guess(Cue::None) => anchor.add_days(ahead),
    }
}

/// A day or month without a year: the year before, this one or the next.
/// Without a cue a journal mostly looks back, so the past wins unless the
/// future candidate is less than a third as far.
fn pick_year(anchor: LocalDate, cue: Cue, make: impl Fn(i32) -> Option<DateRange>) -> Option<DateRange> {
    let y = anchor.year();
    choose(anchor, cue, (y - 1..=y + 1).filter_map(make), true)
}

fn choose(
    anchor: LocalDate,
    cue: Cue,
    candidates: impl Iterator<Item = DateRange>,
    lean_past: bool,
) -> Option<DateRange> {
    let all: Vec<DateRange> = candidates.collect();
    if let Some(r) = all.iter().find(|r| r.contains(anchor)) {
        return Some(*r);
    }
    let past = all.iter().filter(|r| r.to < anchor).max();
    let future = all.iter().filter(|r| r.from > anchor).min();
    match (cue, past, future) {
        (Cue::Past, Some(p), _) => Some(*p),
        (Cue::Future, _, Some(f)) => Some(*f),
        (_, Some(p), Some(f)) => {
            let weight = if lean_past { 3 } else { 1 };
            Some(if f.distance(anchor) * weight < p.distance(anchor) {
                *f
            } else {
                *p
            })
        }
        (_, p, f) => p.or(f).copied(),
    }
}

impl fmt::Display for DateRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.from == self.to {
            write!(f, "{}", self.from)
        } else {
            write!(f, "{} to {}", self.from, self.to)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> LocalDate {
        s.parse().unwrap()
    }

    /// (expression, from, to) for every mention, anchored on Sunday 2026-11-22.
    fn found(text: &str, lang: Language) -> Vec<(String, String, String)> {
        found_at(text, "2026-11-22", lang)
    }

    fn found_at(text: &str, anchor: &str, lang: Language) -> Vec<(String, String, String)> {
        resolve_dates(text, date(anchor), lang)
            .into_iter()
            .map(|m| {
                (
                    text[m.byte_start..m.byte_end].to_owned(),
                    m.range.from.to_string(),
                    m.range.to.to_string(),
                )
            })
            .collect()
    }

    fn one(text: &str, lang: Language) -> (String, String) {
        let all = found(text, lang);
        assert_eq!(all.len(), 1, "{text}: {all:?}");
        let (_, from, to) = all.into_iter().next().unwrap();
        (from, to)
    }

    fn day(text: &str, lang: Language) -> String {
        let (from, to) = one(text, lang);
        assert_eq!(from, to, "{text}");
        from
    }

    use Language::{English as En, French as Fr};

    #[test]
    fn yesterday_tomorrow_and_today() {
        assert_eq!(day("Hier j'ai vu Paul.", Fr), "2026-11-21");
        assert_eq!(day("On part demain matin.", Fr), "2026-11-23");
        assert_eq!(day("C'était avant-hier.", Fr), "2026-11-20");
        assert_eq!(day("On se voit après-demain.", Fr), "2026-11-24");
        assert_eq!(day("Aujourd'hui il pleut.", Fr), "2026-11-22");
        assert_eq!(day("I saw Paul yesterday.", En), "2026-11-21");
        assert_eq!(day("See you tomorrow!", En), "2026-11-23");
        assert_eq!(day("It was the day before yesterday.", En), "2026-11-20");
        assert_eq!(day("I slept badly last night.", En), "2026-11-21");
    }

    #[test]
    fn weekdays_with_last_and_next() {
        // Anchor: Sunday 2026-11-22.
        assert_eq!(day("Samedi dernier on est allés au cinéma.", Fr), "2026-11-21");
        assert_eq!(day("Jeudi prochain, dentiste.", Fr), "2026-11-26");
        assert_eq!(day("Dimanche dernier c'était calme.", Fr), "2026-11-15");
        assert_eq!(day("Dimanche prochain, repas.", Fr), "2026-11-29");
        assert_eq!(day("I went hiking last Saturday.", En), "2026-11-21");
        assert_eq!(day("Next Thursday I see the dentist.", En), "2026-11-26");
        assert_eq!(day("This past Monday was rough.", En), "2026-11-16");
        assert_eq!(day("this coming Friday", En), "2026-11-27");
        assert_eq!(day("Ce lundi, réunion.", Fr), "2026-11-16");
    }

    #[test]
    fn a_bare_weekday_is_the_nearest_unless_the_verbs_say_otherwise() {
        // Anchor Monday 2026-11-16: Thursday is 3 days ahead, 4 back.
        let mon = "2026-11-16";
        let dentist = found_at("Dentiste jeudi.", mon, Fr);
        assert_eq!(dentist[0].1, "2026-11-19");
        let saw = found_at("Thursday I saw the dentist.", mon, En);
        assert_eq!(saw[0].1, "2026-11-12");
        let sat = found_at("Samedi on était chez Julie.", mon, Fr);
        assert_eq!(sat[0].1, "2026-11-14");
        let party = found_at("Samedi je vais à une fête.", mon, Fr);
        assert_eq!(party[0].1, "2026-11-21");
        // The same weekday as the anchor is the anchor itself.
        assert_eq!(found_at("Lundi, enfin.", mon, Fr)[0].1, mon);
    }

    #[test]
    fn offsets_ago_and_in() {
        assert_eq!(day("Il y a 3 jours j'ai couru.", Fr), "2026-11-19");
        assert_eq!(day("il y a quinze jours", Fr), "2026-11-07");
        assert_eq!(day("dans deux jours", Fr), "2026-11-24");
        assert_eq!(day("I started three days ago.", En), "2026-11-19");
        assert_eq!(day("in 10 days", En), "2026-12-02");
        assert_eq!(day("a couple of days ago", En), "2026-11-20");
        assert_eq!(day("5 days from now", En), "2026-11-27");
        // Weeks are approximate: ± 3 days around the point.
        assert_eq!(
            one("il y a deux semaines", Fr),
            ("2026-11-05".into(), "2026-11-11".into())
        );
        assert_eq!(one("a week ago", En), ("2026-11-12".into(), "2026-11-18".into()));
        assert_eq!(
            one("dans une semaine", Fr),
            ("2026-11-26".into(), "2026-12-02".into())
        );
        // Months and years are whole calendar months and years.
        assert_eq!(
            one("two months ago", En),
            ("2026-09-01".into(), "2026-09-30".into())
        );
        assert_eq!(
            one("il y a un an", Fr),
            ("2025-01-01".into(), "2025-12-31".into())
        );
        // Not dates.
        assert!(found("Il y a des jours comme ça.", Fr).is_empty());
        assert!(found("in a few days", En).is_empty());
        assert!(found("dans 3 heures", Fr).is_empty());
    }

    #[test]
    fn weeks_months_and_years() {
        assert_eq!(
            one("La semaine dernière était dure.", Fr),
            ("2026-11-09".into(), "2026-11-15".into())
        );
        assert_eq!(
            one("la semaine prochaine", Fr),
            ("2026-11-23".into(), "2026-11-29".into())
        );
        assert_eq!(
            one("cette semaine", Fr),
            ("2026-11-16".into(), "2026-11-22".into())
        );
        assert_eq!(
            one("le week-end dernier", Fr),
            ("2026-11-14".into(), "2026-11-15".into())
        );
        assert_eq!(one("ce week-end", Fr), ("2026-11-21".into(), "2026-11-22".into()));
        assert_eq!(one("last week", En), ("2026-11-09".into(), "2026-11-15".into()));
        assert_eq!(
            one("next weekend", En),
            ("2026-11-28".into(), "2026-11-29".into())
        );
        assert_eq!(
            one("le mois dernier", Fr),
            ("2026-10-01".into(), "2026-10-31".into())
        );
        assert_eq!(one("ce mois-ci", Fr), ("2026-11-01".into(), "2026-11-30".into()));
        assert_eq!(one("next month", En), ("2026-12-01".into(), "2026-12-31".into()));
        assert_eq!(
            one("l'an dernier", Fr),
            ("2025-01-01".into(), "2025-12-31".into())
        );
        assert_eq!(
            one("l'année prochaine", Fr),
            ("2027-01-01".into(), "2027-12-31".into())
        );
        assert_eq!(one("last year", En), ("2025-01-01".into(), "2025-12-31".into()));
        // "dernier" alone is not a date.
        assert!(found("Mon dernier livre.", Fr).is_empty());
    }

    #[test]
    fn explicit_dates() {
        assert_eq!(day("le 12 mars 2026", Fr), "2026-03-12");
        assert_eq!(day("Le 1er mai on va défiler.", Fr), "2027-05-01");
        assert_eq!(day("Le 1er mai on a défilé.", Fr), "2026-05-01");
        assert_eq!(day("March 12, 2026", En), "2026-03-12");
        assert_eq!(day("on the 3rd of March 2025", En), "2025-03-03");
        assert_eq!(day("12 December", En), "2026-12-12");
        assert_eq!(day("2026-02-28", Fr), "2026-02-28");
        assert_eq!(day("12/03/2026", Fr), "2026-03-12");
        assert_eq!(day("12/03/2026", En), "2026-12-03");
        assert_eq!(day("25/12/2026", En), "2026-12-25");
        assert_eq!(day("samedi 14 novembre", Fr), "2026-11-14");
        assert_eq!(day("Saturday, November 14", En), "2026-11-14");
        assert_eq!(one("mars 2026", Fr), ("2026-03-01".into(), "2026-03-31".into()));
        assert_eq!(one("en mars", Fr), ("2026-03-01".into(), "2026-03-31".into()));
        assert_eq!(one("in January", En), ("2027-01-01".into(), "2027-01-31".into()));
        assert_eq!(one("en 2024", Fr), ("2024-01-01".into(), "2024-12-31".into()));
        // Impossible days are not dates.
        assert!(found("31/02/2026", Fr).is_empty());
        // "may" the verb is not May.
        assert!(found("I may come.", En).is_empty());
        assert!(found("in may", En).is_empty());
    }

    #[test]
    fn day_of_month_alone() {
        // Anchor Sunday 2026-11-22.
        assert_eq!(day("Rendez-vous le 25.", Fr), "2026-11-25");
        assert_eq!(day("Le 3 on était à Lyon.", Fr), "2026-11-03");
        assert_eq!(day("le 2, je vais à Lyon", Fr), "2026-12-02");
        assert_eq!(day("on the 3rd", En), "2026-12-03");
        assert_eq!(day("samedi 14", Fr), "2026-11-14");
        // Quantities are not days.
        assert!(found("le 12 h", Fr).is_empty());
        assert!(found("le 3 mois", Fr).is_empty());
        assert!(found("le 12%", Fr).is_empty());
        assert!(found("le 12,5", Fr).is_empty());
        assert!(found("the 12 apostles", En).is_empty());
    }

    #[test]
    fn spans_are_exact_and_tense_follows_the_anchor() {
        let text = "Hier, réunion. Jeudi prochain : dentiste. 🎉 Le 12 mars 2026, fête.";
        let ms = resolve_dates(text, date("2026-11-22"), Fr);
        let spans: Vec<_> = ms.iter().map(|m| &text[m.byte_start..m.byte_end]).collect();
        assert_eq!(spans, ["Hier", "Jeudi prochain", "12 mars 2026"]);
        let tenses: Vec<_> = ms.iter().map(|m| m.tense).collect();
        assert_eq!(tenses, [Tense::Past, Tense::Future, Tense::Past]);
        assert_eq!(ms[0].precision, Precision::Day);
    }

    #[test]
    fn anchored_on_the_entry_not_today() {
        // Written on 2023-05-20: "yesterday" is 2023-05-19 forever.
        assert_eq!(found_at("yesterday", "2023-05-20", En)[0].1, "2023-05-19");
        // Crosses month and year boundaries.
        assert_eq!(found_at("demain", "2026-12-31", Fr)[0].1, "2027-01-01");
        assert_eq!(found_at("le mois dernier", "2026-01-15", Fr)[0].1, "2025-12-01");
    }

    #[test]
    fn both_languages_without_overlap() {
        let text = "Hier I went out; last Saturday too. Samedi dernier aussi.";
        let ms = resolve_dates_any(text, date("2026-11-22"));
        let spans: Vec<_> = ms.iter().map(|m| &text[m.byte_start..m.byte_end]).collect();
        assert_eq!(spans, ["Hier", "last Saturday", "Samedi dernier"]);
    }

    #[test]
    fn never_panics_on_odd_text() {
        for text in [
            "",
            "le",
            "il y a",
            "dans",
            "the",
            "last",
            "9999-99-99",
            "le 99",
            "12/",
            "1/2 cup",
            "ⅫⅫ le ⑫ mars",
            "İstanbul le 3",
        ] {
            let _ = resolve_dates_any(text, date("2026-11-22"));
        }
        assert!(found("1/2 cup", En).is_empty());
    }

    #[test]
    fn codes_round_trip() {
        for p in [Precision::Day, Precision::Week, Precision::Month, Precision::Year] {
            assert_eq!(p.code().parse::<Precision>().unwrap(), p);
        }
        for t in [Tense::Past, Tense::Present, Tense::Future] {
            assert_eq!(t.code().parse::<Tense>().unwrap(), t);
        }
    }
}
