//! Style profiles: transparent, model-free observations about how the owner
//! writes in one context (ADR 0006 §6–§7, PRODUCT_SPEC.md §2.2).
//!
//! Everything here is a plain count over the owner's own samples. Callers
//! pass only style-eligible texts (authorship `user`); this module never sees
//! anyone else's writing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use sha2::{Digest, Sha256};

use crate::DomainError;
use crate::style::StyleLabel;

/// Below this many samples a profile is shown as thin. Not a guarantee of
/// anything above it (no sample count guarantees a style match).
pub const THIN_PROFILE_SAMPLES: u32 = 5;
/// Characters of a sample given to the embedding model.
pub const EMBED_CHARS: usize = 4_000;
/// Longest corrected wording the owner can store.
pub const MAX_CORRECTION_CHARS: usize = 300;
/// A shared opening, closing or phrase must appear in this many samples.
const MIN_SHARED_SAMPLES: u32 = 2;
const MAX_OPENINGS: usize = 3;
const MAX_CLOSINGS: usize = 3;
const MAX_PHRASES: usize = 8;
const MAX_CLOSING_WORDS: usize = 5;

/// Weight of topic similarity in example ranking; the rest is style fit.
pub const TOPIC_WEIGHT: f32 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ObservationKind {
    SentenceLength,
    ParagraphLength,
    Emoji,
    Exclamations,
    Questions,
    Register,
    Opening,
    Closing,
    Phrase,
}

impl ObservationKind {
    pub const ALL: [Self; 9] = [
        Self::SentenceLength,
        Self::ParagraphLength,
        Self::Emoji,
        Self::Exclamations,
        Self::Questions,
        Self::Register,
        Self::Opening,
        Self::Closing,
        Self::Phrase,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::SentenceLength => "sentence_length",
            Self::ParagraphLength => "paragraph_length",
            Self::Emoji => "emoji",
            Self::Exclamations => "exclamations",
            Self::Questions => "questions",
            Self::Register => "register",
            Self::Opening => "opening",
            Self::Closing => "closing",
            Self::Phrase => "phrase",
        }
    }

    /// Observations about a piece of text (keyed by a hash of it).
    const fn is_textual(self) -> bool {
        matches!(self, Self::Opening | Self::Closing | Self::Phrase)
    }
}

/// What was observed. Numbers are rounded for display by the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum Observed {
    SentenceLength {
        mean_words: f32,
    },
    ParagraphLength {
        mean_sentences: f32,
    },
    Emoji {
        per_100_words: f32,
    },
    /// Share of sentences ending with `!`, in [0, 1].
    Exclamations {
        share: f32,
    },
    /// Share of sentences ending with `?`, in [0, 1].
    Questions {
        share: f32,
    },
    /// French second person: informal *tu* forms against formal *vous* forms.
    Register {
        tu: u32,
        vous: u32,
    },
    Opening {
        text: String,
        samples: u32,
    },
    Closing {
        text: String,
        samples: u32,
    },
    Phrase {
        text: String,
        samples: u32,
    },
}

impl Observed {
    pub const fn kind(&self) -> ObservationKind {
        match self {
            Self::SentenceLength { .. } => ObservationKind::SentenceLength,
            Self::ParagraphLength { .. } => ObservationKind::ParagraphLength,
            Self::Emoji { .. } => ObservationKind::Emoji,
            Self::Exclamations { .. } => ObservationKind::Exclamations,
            Self::Questions { .. } => ObservationKind::Questions,
            Self::Register { .. } => ObservationKind::Register,
            Self::Opening { .. } => ObservationKind::Opening,
            Self::Closing { .. } => ObservationKind::Closing,
            Self::Phrase { .. } => ObservationKind::Phrase,
        }
    }

    /// Stable key for the owner's override. Never contains sample text.
    pub fn key(&self) -> ObservationKey {
        let kind = self.kind();
        match self {
            Self::Opening { text, .. } | Self::Closing { text, .. } | Self::Phrase { text, .. } => {
                let digest = Sha256::digest(format!("{}:{text}", kind.code()).as_bytes());
                let hash: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();
                ObservationKey(format!("{}:{hash}", kind.code()))
            }
            _ => ObservationKey(kind.code().to_owned()),
        }
    }
}

/// `sentence_length`, or `phrase:<12 hex>` for textual observations.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObservationKey(String);

impl ObservationKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn kind(&self) -> ObservationKind {
        let code = self.0.split(':').next().unwrap_or_default();
        ObservationKind::ALL
            .into_iter()
            .find(|k| k.code() == code)
            .expect("validated on construction")
    }
}

impl fmt::Display for ObservationKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ObservationKey {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let unknown = || DomainError::UnknownValue {
            kind: "observation key",
            value: s.chars().take(40).collect(),
        };
        let (code, hash) = match s.split_once(':') {
            Some((code, hash)) => (code, Some(hash)),
            None => (s, None),
        };
        let kind = ObservationKind::ALL
            .into_iter()
            .find(|k| k.code() == code)
            .ok_or_else(unknown)?;
        let hash_ok = |h: &str| h.len() == 12 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        match (kind.is_textual(), hash) {
            (true, Some(h)) if hash_ok(h) => Ok(Self(s.to_owned())),
            (false, None) => Ok(Self(s.to_owned())),
            _ => Err(unknown()),
        }
    }
}

/// The owner's override of one observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObservationOverride {
    Hidden,
    /// The owner's own wording, shown instead of the computed one.
    Corrected(String),
}

impl ObservationOverride {
    /// Validate a correction: one trimmed line of text, not too long.
    pub fn corrected(text: &str) -> Result<Self, DomainError> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Err(DomainError::InvalidCorrection("it is empty"));
        }
        if text.chars().count() > MAX_CORRECTION_CHARS {
            return Err(DomainError::InvalidCorrection("it is longer than 300 characters"));
        }
        Ok(Self::Corrected(text))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub key: ObservationKey,
    pub observed: Observed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProfileStats {
    pub samples: u32,
    pub words: u32,
    pub sentences: u32,
}

impl ProfileStats {
    pub fn is_thin(&self) -> bool {
        self.samples < THIN_PROFILE_SAMPLES
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedProfile {
    pub label: StyleLabel,
    pub stats: ProfileStats,
    /// Mean words per sentence, used for style fit (0 when no sentence).
    pub mean_sentence_words: f32,
    pub observations: Vec<Observation>,
}

/// Counts for one text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextStats {
    pub words: u32,
    pub sentences: u32,
    pub paragraphs: u32,
    pub emoji: u32,
    pub exclamations: u32,
    pub questions: u32,
    pub tu: u32,
    pub vous: u32,
}

impl TextStats {
    pub fn mean_sentence_words(&self) -> f32 {
        if self.sentences == 0 {
            0.0
        } else {
            self.words as f32 / self.sentences as f32
        }
    }

    fn add(&mut self, o: &Self) {
        self.words += o.words;
        self.sentences += o.sentences;
        self.paragraphs += o.paragraphs;
        self.emoji += o.emoji;
        self.exclamations += o.exclamations;
        self.questions += o.questions;
        self.tu += o.tu;
        self.vous += o.vous;
    }
}

const TU: [&str; 6] = ["tu", "te", "toi", "ton", "ta", "tes"];
const VOUS: [&str; 3] = ["vous", "votre", "vos"];

/// Common words that make a phrase uninformative on their own (FR + EN).
const STOPWORDS: &[&str] = &[
    "a", "à", "about", "an", "and", "are", "as", "at", "au", "aux", "avec", "be", "but", "by", "c'est", "ça",
    "ce", "ces", "cette", "dans", "de", "des", "du", "elle", "en", "est", "et", "for", "from", "have", "i",
    "il", "in", "is", "it", "j'ai", "je", "la", "le", "les", "leur", "mais", "me", "mes", "mon", "my", "ne",
    "nous", "of", "on", "or", "ou", "par", "pas", "plus", "pour", "qu'il", "que", "qui", "sa", "se", "ses",
    "so", "son", "sur", "that", "the", "this", "to", "un", "une", "was", "we", "with", "y", "you", "your",
];

fn is_emoji(c: char) -> bool {
    matches!(u32::from(c), 0x1F300..=0x1FAFF | 0x2600..=0x27BF | 0x1F1E6..=0x1F1FF)
}

/// A word token: contains a letter or digit. Normalised to lowercase with
/// surrounding punctuation removed (inner apostrophes kept: `c'est`).
fn normalize_word(token: &str) -> Option<String> {
    let trimmed = token.trim_matches(|c: char| !c.is_alphanumeric());
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_lowercase().replace('’', "'"))
}

/// Normalised word tokens of a text (lowercase, outer punctuation removed).
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().filter_map(normalize_word).collect()
}

/// Split a paragraph into sentences: at `.`, `!`, `?` or `…` followed by
/// whitespace or the end, and at line breaks (messages often have no final
/// punctuation). Returns (word count, ends with `!`, ends with `?`).
fn sentences(paragraph: &str) -> Vec<(u32, bool, bool)> {
    let mut out = Vec::new();
    for line in logical_lines(paragraph) {
        let chars: Vec<char> = line.chars().collect();
        let mut start = 0;
        let mut i = 0;
        while i < chars.len() {
            if matches!(chars[i], '.' | '!' | '?' | '…') {
                let mut end = i;
                while end + 1 < chars.len() && matches!(chars[end + 1], '.' | '!' | '?' | '…') {
                    end += 1;
                }
                if end + 1 == chars.len() || chars[end + 1].is_whitespace() {
                    let run: String = chars[i..=end].iter().collect();
                    let body: String = chars[start..i].iter().collect();
                    let n = words(&body).len() as u32;
                    if n > 0 {
                        out.push((n, run.contains('!'), run.contains('?')));
                    }
                    start = end + 1;
                }
                i = end + 1;
            } else {
                i += 1;
            }
        }
        let rest: String = chars[start.min(chars.len())..].iter().collect();
        let n = words(&rest).len() as u32;
        if n > 0 {
            out.push((n, false, false));
        }
    }
    out
}

/// Lines of a paragraph with hard wrapping undone. A line break ends a
/// sentence (short messages often have no final punctuation) unless the line
/// was wrapped: it has no closing punctuation and is long (60+ characters), or
/// the next line starts in lowercase. E-mail and Gutenberg texts wrap at ~70.
fn logical_lines(paragraph: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut joining = false;
    for line in paragraph.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let starts_lower = line.chars().next().is_some_and(char::is_lowercase);
        match out.last_mut() {
            Some(prev) if joining || (starts_lower && !ends_sentence(prev)) => {
                prev.push(' ');
                prev.push_str(line);
            }
            _ => out.push(line.to_owned()),
        }
        joining = !ends_sentence(line) && line.chars().count() >= 60;
    }
    out
}

fn ends_sentence(line: &str) -> bool {
    line.trim_end()
        .trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}', ')', '*', '_'])
        .ends_with(['.', '!', '?', '\u{2026}', ':', ';'])
}

const MONTH_PREFIXES: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// A date header such as "HARTFORD, Sept. 19, 1877." or "12/03/2024": a
/// short line with a year, or with a month name next to a number. Neither an
/// opening nor a phrase of the writer's.
fn looks_like_dateline(line: &str) -> bool {
    let w = words(line);
    if w.is_empty() || w.len() > 8 {
        return false;
    }
    let year = w.iter().any(|t| {
        let digits: String = t.chars().filter(char::is_ascii_digit).collect();
        (digits.len() == 4 && matches!(digits.parse::<u32>(), Ok(1700..=2199)))
            || (t.contains('/') && digits.len() >= 4)
    });
    let is_month = |t: &str| t.chars().count() >= 3 && MONTH_PREFIXES.iter().any(|m| t.starts_with(m));
    let is_day = |t: &str| t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.len() <= 4;
    let month_day = w
        .windows(2)
        .any(|p| (is_month(&p[0]) && is_day(&p[1])) || (is_day(&p[0]) && is_month(&p[1])));
    year || month_day
}

/// The non-empty lines that are the writer's prose: date headers and the
/// final sign-off line are left out (for openings and phrases).
fn prose_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !looks_like_dateline(l))
        .collect();
    if lines.len() > 1 && closing_of(text).is_some() {
        lines.pop();
    }
    lines
}

fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.trim().is_empty() {
                out.push(std::mem::take(&mut current));
            }
            current.clear();
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// Plain counts for one text.
pub fn text_stats(text: &str) -> TextStats {
    let mut s = TextStats::default();
    for p in paragraphs(text) {
        let sents = sentences(&p);
        if sents.is_empty() {
            continue;
        }
        s.paragraphs += 1;
        for (n, excl, quest) in sents {
            s.sentences += 1;
            s.words += n;
            s.exclamations += u32::from(excl);
            s.questions += u32::from(quest);
        }
    }
    s.emoji = text.chars().filter(|c| is_emoji(*c)).count() as u32;
    for w in words(text) {
        if TU.contains(&w.as_str()) || w.starts_with("t'") {
            s.tu += 1;
        } else if VOUS.contains(&w.as_str()) {
            s.vous += 1;
        }
    }
    s
}

/// Counts summed over several texts.
pub fn total_stats(texts: &[&str]) -> TextStats {
    let mut total = TextStats::default();
    for t in texts {
        total.add(&text_stats(t));
    }
    total
}

/// How close a sample's sentence length is to the profile's, in (0, 1].
pub fn style_fit(sample_mean: f32, profile_mean: f32) -> f32 {
    if profile_mean <= 0.0 || sample_mean <= 0.0 {
        return 0.0;
    }
    1.0 / (1.0 + (sample_mean - profile_mean).abs() / profile_mean)
}

fn opening_of(text: &str) -> (Option<String>, Option<String>) {
    let line = prose_lines(text).first().copied().unwrap_or_default();
    let w = words(line);
    (
        w.first().cloned(),
        (w.len() >= 2).then(|| format!("{} {}", w[0], w[1])),
    )
}

fn closing_of(text: &str) -> Option<String> {
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    let w = words(line);
    (!w.is_empty() && w.len() <= MAX_CLOSING_WORDS).then(|| w.join(" "))
}

fn ngrams(text: &str) -> BTreeSet<(usize, String)> {
    let mut out = BTreeSet::new();
    {
        for line in prose_lines(text) {
            let w = words(line);
            for n in [2, 3] {
                for window in w.windows(n) {
                    if window.iter().all(|x| STOPWORDS.contains(&x.as_str())) {
                        continue;
                    }
                    if window.iter().any(|x| x.chars().all(|c| c.is_ascii_digit())) {
                        continue;
                    }
                    out.insert((n, window.join(" ")));
                }
            }
        }
    }
    out
}

/// Text observations seen in at least two samples, most frequent first.
fn shared(counts: BTreeMap<String, u32>, max: usize) -> Vec<(String, u32)> {
    let mut v: Vec<_> = counts
        .into_iter()
        .filter(|(_, n)| *n >= MIN_SHARED_SAMPLES)
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(max);
    v
}

/// Compute a profile from the owner's own samples of one context.
pub fn compute_profile(label: StyleLabel, texts: &[&str]) -> ComputedProfile {
    let mut total = TextStats::default();
    let mut first_words: BTreeMap<String, u32> = BTreeMap::new();
    let mut first_pairs: BTreeMap<String, u32> = BTreeMap::new();
    let mut closings: BTreeMap<String, u32> = BTreeMap::new();
    let mut phrases: BTreeMap<(usize, String), u32> = BTreeMap::new();
    for text in texts {
        total.add(&text_stats(text));
        let (one, two) = opening_of(text);
        if let Some(one) = one {
            *first_words.entry(one).or_default() += 1;
        }
        if let Some(two) = two {
            *first_pairs.entry(two).or_default() += 1;
        }
        if let Some(c) = closing_of(text) {
            *closings.entry(c).or_default() += 1;
        }
        for g in ngrams(text) {
            *phrases.entry(g).or_default() += 1;
        }
    }

    let mut obs = Vec::new();
    let mean_sentence_words = total.mean_sentence_words();
    if total.sentences > 0 {
        let sentences = total.sentences as f32;
        obs.push(Observed::SentenceLength {
            mean_words: mean_sentence_words,
        });
        obs.push(Observed::ParagraphLength {
            mean_sentences: sentences / total.paragraphs.max(1) as f32,
        });
        obs.push(Observed::Exclamations {
            share: total.exclamations as f32 / sentences,
        });
        obs.push(Observed::Questions {
            share: total.questions as f32 / sentences,
        });
    }
    if total.words > 0 {
        obs.push(Observed::Emoji {
            per_100_words: total.emoji as f32 * 100.0 / total.words as f32,
        });
    }
    if total.tu + total.vous >= 2 {
        obs.push(Observed::Register {
            tu: total.tu,
            vous: total.vous,
        });
    }

    // Openings: two-word ones first; a single word only when it says more
    // (shared by more samples than any two-word opening starting with it).
    let pairs = shared(first_pairs, MAX_OPENINGS);
    let mut openings = pairs.clone();
    for (word, n) in shared(first_words, MAX_OPENINGS) {
        let covered = pairs
            .iter()
            .any(|(p, pn)| p.split(' ').next() == Some(word.as_str()) && *pn >= n);
        if !covered {
            openings.push((word, n));
        }
    }
    openings.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    openings.truncate(MAX_OPENINGS);
    for (text, samples) in openings {
        obs.push(Observed::Opening { text, samples });
    }
    for (text, samples) in shared(closings, MAX_CLOSINGS) {
        obs.push(Observed::Closing { text, samples });
    }

    // Phrases: prefer a three-word phrase over a two-word one inside it
    // that is not more frequent.
    let mut candidates: Vec<((usize, String), u32)> = phrases
        .into_iter()
        .filter(|(_, n)| *n >= MIN_SHARED_SAMPLES)
        .collect();
    candidates.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.0.0.cmp(&a.0.0))
            .then_with(|| a.0.1.cmp(&b.0.1))
    });
    let mut kept: Vec<(String, u32)> = Vec::new();
    for ((_, text), n) in candidates {
        let inside_kept = kept
            .iter()
            .any(|(k, kn)| *kn >= n && format!(" {k} ").contains(&format!(" {text} ")));
        if !inside_kept {
            kept.push((text, n));
        }
        if kept.len() == MAX_PHRASES {
            break;
        }
    }
    for (text, samples) in kept {
        obs.push(Observed::Phrase { text, samples });
    }

    ComputedProfile {
        label,
        stats: ProfileStats {
            samples: texts.len() as u32,
            words: total.words,
            sentences: total.sentences,
        },
        mean_sentence_words,
        observations: obs
            .into_iter()
            .map(|observed| Observation {
                key: observed.key(),
                observed,
            })
            .collect(),
    }
}

fn fold_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

fn content_words(text: &str) -> BTreeSet<String> {
    words(text)
        .into_iter()
        .filter(|w| w.chars().count() >= 3 && !STOPWORDS.contains(&w.as_str()))
        .map(|w| w.chars().map(fold_char).collect())
        .collect()
}

/// Topic fit without an embedding model: the share of the topic's content
/// words (accent-insensitive, 3+ letters, not common words) found in the text.
pub fn word_overlap(topic: &str, text: &str) -> f32 {
    let wanted = content_words(topic);
    if wanted.is_empty() {
        return 0.0;
    }
    let have = content_words(text);
    wanted.intersection(&have).count() as f32 / wanted.len() as f32
}

/// The start of a sample given to the embedding model.
pub fn embedding_text(text: &str) -> &str {
    match text.char_indices().nth(EMBED_CHARS) {
        Some((i, _)) => &text[..i],
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(p: &ComputedProfile, kind: ObservationKind) -> Vec<&Observed> {
        p.observations
            .iter()
            .map(|o| &o.observed)
            .filter(|o| o.kind() == kind)
            .collect()
    }

    #[test]
    fn counts_sentences_paragraphs_and_punctuation() {
        let s = text_stats("Salut ! Tu viens ce soir ?\nOn se voit à 20h...\n\nBises 😘");
        assert_eq!(s.paragraphs, 2);
        assert_eq!(s.sentences, 4);
        assert_eq!(s.exclamations, 1);
        assert_eq!(s.questions, 1);
        assert_eq!(s.words, 1 + 4 + 5 + 1);
        assert_eq!(s.emoji, 1);
        assert_eq!(s.tu, 1);
    }

    #[test]
    fn hard_wrapped_lines_are_one_sentence() {
        let wrapped = "DEAR HOWELLS,--I don't really see how the story of the runaway horse\n\
                       could read well with the little details of names and places and things\n\
                       left out. They are the true life of all narrative.";
        assert_eq!(text_stats(wrapped).sentences, 2);
        // Short message lines without punctuation stay separate sentences.
        assert_eq!(
            text_stats("Salut\nTu viens ce soir ?\nOk on se voit").sentences,
            3
        );
    }

    #[test]
    fn datelines_and_sign_offs_are_not_openings_or_phrases() {
        for d in [
            "HARTFORD, Sept. 19, 1877.",
            "Paris, le 3 mars 2024",
            "12/03/2024",
            "Oct. 5th",
        ] {
            assert!(looks_like_dateline(d), "{d}");
        }
        for not in [
            "Salut Léa,",
            "My dear Howells, I am here",
            "The 3 of us met in May at noon and talked",
        ] {
            assert!(!looks_like_dateline(not), "{not}");
        }
        let letters = [
            "HARTFORD, Sept. 19, 1877.\n\nMY DEAR HOWELLS,--I am well.\n\nYours ever,\nS. L. CLEMENS.",
            "ELMIRA, Aug. 2, 1878.\n\nMY DEAR TWICHELL,--I am back.\n\nYours ever,\nS. L. CLEMENS.",
        ];
        let p = compute_profile(StyleLabel::Essays, &letters);
        let texts: Vec<String> = p
            .observations
            .iter()
            .filter_map(|o| match &o.observed {
                Observed::Opening { text, .. } | Observed::Phrase { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"my dear".to_owned()), "{texts:?}");
        assert!(
            texts
                .iter()
                .all(|t| !t.contains("clemens") && !t.contains("hartford")),
            "{texts:?}"
        );
    }

    #[test]
    fn decimals_and_urls_do_not_split_sentences() {
        let s = text_stats("Version 2.5 est sortie sur example.com aujourd'hui");
        assert_eq!(s.sentences, 1);
        assert_eq!(s.words, 7);
    }

    #[test]
    fn register_counts_tu_and_vous_forms() {
        let s = text_stats("Je t’aime, toi et tes idées. Vous et votre équipe, merci à vos parents.");
        assert_eq!((s.tu, s.vous), (3, 3));
        let english = text_stats("The ton of steel");
        assert_eq!(english.vous, 0);
    }

    #[test]
    fn profile_finds_shared_openings_closings_and_phrases() {
        let texts = [
            "Salut Léa,\nOn se voit demain pour le projet Zanzibar ?\nBises",
            "Salut Paul,\nLe projet Zanzibar avance bien !\nBises",
            "Hello,\nRien à voir.\nÀ plus",
        ];
        let p = compute_profile(StyleLabel::TextMessages, &texts);
        assert_eq!(p.stats.samples, 3);
        assert_eq!(
            obs(&p, ObservationKind::Opening),
            [&Observed::Opening {
                text: "salut".into(),
                samples: 2
            }]
        );
        assert_eq!(
            obs(&p, ObservationKind::Closing),
            [&Observed::Closing {
                text: "bises".into(),
                samples: 2
            }]
        );
        let phrases: Vec<_> = obs(&p, ObservationKind::Phrase)
            .into_iter()
            .map(|o| match o {
                Observed::Phrase { text, .. } => text.as_str(),
                _ => unreachable!(),
            })
            .collect();
        // The three-word phrase wins over "projet zanzibar" inside it.
        assert_eq!(phrases, ["le projet zanzibar"]);
        assert!(obs(&p, ObservationKind::Register).is_empty(), "no tu/vous here");
    }

    #[test]
    fn two_word_opening_is_kept_when_shared() {
        let texts = ["Hi team, quick update.", "Hi team, all good.", "Thanks!"];
        let p = compute_profile(StyleLabel::Professional, &texts);
        assert_eq!(
            obs(&p, ObservationKind::Opening),
            [&Observed::Opening {
                text: "hi team".into(),
                samples: 2
            }]
        );
    }

    #[test]
    fn measured_observations_have_sane_values() {
        let p = compute_profile(
            StyleLabel::Social,
            &["Un deux trois. Quatre cinq !", "Six sept huit neuf ?"],
        );
        let [Observed::SentenceLength { mean_words }] = obs(&p, ObservationKind::SentenceLength)[..] else {
            panic!()
        };
        assert!((mean_words - 3.0).abs() < 1e-6);
        let [Observed::Exclamations { share }] = obs(&p, ObservationKind::Exclamations)[..] else {
            panic!()
        };
        assert!((share - 1.0 / 3.0).abs() < 1e-6);
        assert!(p.stats.is_thin());
        let empty = compute_profile(StyleLabel::Social, &[]);
        assert!(empty.observations.is_empty());
        assert_eq!(empty.mean_sentence_words, 0.0);
    }

    #[test]
    fn keys_never_contain_text_and_parse_back() {
        let o = Observed::Phrase {
            text: "projet secret".into(),
            samples: 2,
        };
        let key = o.key();
        assert!(key.as_str().starts_with("phrase:"));
        assert!(!key.as_str().contains("secret"));
        assert_eq!(key.as_str().parse::<ObservationKey>(), Ok(key.clone()));
        assert_eq!(key.kind(), ObservationKind::Phrase);
        assert_eq!(Observed::Emoji { per_100_words: 1.0 }.key().as_str(), "emoji");
        for bad in [
            "phrase",
            "phrase:xyz",
            "emoji:abcdefabcdef",
            "unknown",
            "phrase:ABCDEFABCDEF",
        ] {
            assert!(bad.parse::<ObservationKey>().is_err(), "{bad}");
        }
    }

    #[test]
    fn corrections_are_one_trimmed_line() {
        assert_eq!(
            ObservationOverride::corrected("  Short,\n punchy  sentences "),
            Ok(ObservationOverride::Corrected("Short, punchy sentences".into()))
        );
        assert!(ObservationOverride::corrected("  ").is_err());
        assert!(ObservationOverride::corrected(&"x".repeat(301)).is_err());
    }

    #[test]
    fn style_fit_is_one_at_the_profile_mean() {
        assert_eq!(style_fit(10.0, 10.0), 1.0);
        assert!((style_fit(20.0, 10.0) - 0.5).abs() < 1e-6);
        assert_eq!(style_fit(5.0, 0.0), 0.0);
    }

    #[test]
    fn word_overlap_ignores_accents_and_common_words() {
        assert_eq!(word_overlap("le café de Noël", "Noel au cafe"), 1.0);
        assert_eq!(word_overlap("budget réunion", "le budget"), 0.5);
        assert_eq!(word_overlap("de la", "de la"), 0.0);
    }

    #[test]
    fn embedding_text_cuts_on_characters() {
        let long = "é".repeat(EMBED_CHARS + 10);
        assert_eq!(embedding_text(&long).chars().count(), EMBED_CHARS);
        assert_eq!(embedding_text("court"), "court");
    }
}
