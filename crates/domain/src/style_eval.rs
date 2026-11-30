//! Drafting arms and the blind style test (ADR 0007).
//!
//! Pure rules: briefs, the hidden order of drafts, automatic screening
//! (profile distance, copying, possibly unsupported facts), edit size and
//! the per-context results. No model and no storage here.

use std::collections::BTreeSet;
use std::str::FromStr;

use crate::DomainError;
use crate::ids::{TrialId, WritingSampleId};
use crate::style::StyleLabel;
use crate::style_profile::{Observed, TextStats, total_stats, words};
use crate::time::Timestamp;

pub const MAX_TOPIC_CHARS: usize = 300;
pub const MAX_KEY_POINTS: usize = 8;
pub const MAX_POINT_CHARS: usize = 300;
/// Examples given to arms B and C.
pub const EXAMPLES_PER_DRAFT: u32 = 3;
/// Below this many judged trials, results are flagged as too few.
pub const MIN_TRIALS_TO_READ: u32 = 10;
/// Length of the word sequences checked for copying.
pub const COPY_NGRAM: usize = 8;
/// Words of an example shown to arms B and C (ADR 0007 §1): an excerpt, not
/// the whole text, so there is less to copy.
pub const EXAMPLE_EXCERPT_WORDS: usize = 120;
/// A draft sharing a run of at least this many words with an example it was
/// shown is written again (the copy guard, ADR 0007 §1).
pub const COPY_GUARD_RUN: u32 = 10;
/// Rewrites the copy guard may ask for, per draft.
pub const MAX_COPY_REWRITES: u32 = 2;
/// Length of the short word sequences that catch near-copies: an example's
/// sentence with one word swapped breaks a long run but keeps most of its
/// five-word sequences.
pub const NEAR_COPY_NGRAM: usize = 5;
/// A draft is also written again when at least this share of its five-word
/// sequences come from an example it was shown (2026-11-24: drafts that
/// followed an example sentence by sentence had 0.35 to 0.40, drafts in the
/// voice without copying 0.00 to 0.04).
pub const NEAR_COPY_SHARE: f32 = 0.08;
/// The drift guard (ADR 0007 §1) has a draft written again when at least this
/// share of its sentences share no content word with the brief…
pub const DRIFT_GUARD_SHARE: f32 = 0.25;
/// …and at least this many sentences are off the brief.
pub const DRIFT_GUARD_MIN_SENTENCES: u32 = 2;
/// Rewrites the drift guard may ask for, per draft.
pub const MAX_DRIFT_REWRITES: u32 = 1;
/// A draft sentence is "borrowed" when its meaning (embedding cosine) is
/// closer to a sentence of an example it was shown than to the brief by at
/// least this margin (the meaning-level drift check, ADR 0007 §1).
pub const BORROWED_MARGIN: f32 = 0.05;

/// The meaning-level drift rule: closer to an example than to the brief.
pub fn is_borrowed(to_brief: f32, to_example: f32) -> bool {
    to_example >= to_brief + BORROWED_MARGIN
}

/// A drafting arm. Never shown to the owner before judging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Arm {
    /// The brief only.
    A,
    /// A + retrieved owner examples.
    B,
    /// B + the profile's observations.
    C,
}

impl Arm {
    pub const ALL: [Self; 3] = [Self::A, Self::B, Self::C];

    pub const fn code(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::C => "c",
        }
    }

    pub const fn uses_examples(self) -> bool {
        matches!(self, Self::B | Self::C)
    }
}

impl FromStr for Arm {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|a| a.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "arm",
                value: s.to_owned(),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftLanguage {
    French,
    English,
}

impl DraftLanguage {
    pub const fn code(self) -> &'static str {
        match self {
            Self::French => "fr",
            Self::English => "en",
        }
    }
}

impl FromStr for DraftLanguage {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "fr" => Ok(Self::French),
            "en" => Ok(Self::English),
            other => Err(DomainError::UnknownValue {
                kind: "draft language",
                value: other.to_owned(),
            }),
        }
    }
}

/// What a draft should say. The drafting prompt receives only this, never
/// the test sample itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftBrief {
    topic: String,
    key_points: Vec<String>,
    language: Option<DraftLanguage>,
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl DraftBrief {
    /// Validate: a topic, at most 8 non-empty key points, each one line.
    pub fn new(
        topic: &str,
        key_points: &[String],
        language: Option<DraftLanguage>,
    ) -> Result<Self, DomainError> {
        let topic = one_line(topic);
        if topic.is_empty() {
            return Err(DomainError::InvalidBrief("it needs a topic"));
        }
        if topic.chars().count() > MAX_TOPIC_CHARS {
            return Err(DomainError::InvalidBrief(
                "the topic is longer than 300 characters",
            ));
        }
        let key_points: Vec<String> = key_points
            .iter()
            .map(|p| one_line(p))
            .filter(|p| !p.is_empty())
            .collect();
        if key_points.len() > MAX_KEY_POINTS {
            return Err(DomainError::InvalidBrief("it has more than 8 key points"));
        }
        if key_points.iter().any(|p| p.chars().count() > MAX_POINT_CHARS) {
            return Err(DomainError::InvalidBrief(
                "a key point is longer than 300 characters",
            ));
        }
        Ok(Self {
            topic,
            key_points,
            language,
        })
    }

    pub fn topic(&self) -> &str {
        &self.topic
    }
    pub fn key_points(&self) -> &[String] {
        &self.key_points
    }
    pub fn language(&self) -> Option<DraftLanguage> {
        self.language
    }

    /// The whole brief as one text (for screening against it).
    pub fn full_text(&self) -> String {
        let mut s = self.topic.clone();
        for p in &self.key_points {
            s.push('\n');
            s.push_str(p);
        }
        s
    }

    /// Parse a model's proposal: a `Topic:` line, then `-` key points.
    /// Lenient: the first non-empty line is the topic if no `Topic:` line.
    pub fn parse_proposal(text: &str, language: Option<DraftLanguage>) -> Result<Self, DomainError> {
        let mut topic = None;
        let mut points = Vec::new();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let lower = line.to_lowercase();
            if let Some(rest) = ["topic:", "sujet :", "sujet:"]
                .iter()
                .find_map(|p| lower.starts_with(p).then(|| &line[p.len()..]))
            {
                topic = Some(rest.trim().to_owned());
            } else if let Some(rest) = line.strip_prefix(['-', '*', '•']) {
                points.push(rest.trim().to_owned());
            } else if topic.is_none() {
                topic = Some(line.to_owned());
            }
        }
        points.truncate(MAX_KEY_POINTS);
        let points: Vec<String> = points
            .into_iter()
            .map(|p| p.chars().take(MAX_POINT_CHARS).collect())
            .collect();
        let topic: String = topic.unwrap_or_default().chars().take(MAX_TOPIC_CHARS).collect();
        Self::new(&topic, &points, language)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BriefSource {
    Owner,
    /// Proposed by the model from the original, then edited or accepted by the owner.
    ModelEdited,
}

impl BriefSource {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::ModelEdited => "model_edited",
        }
    }
}

impl FromStr for BriefSource {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "owner" => Ok(Self::Owner),
            "model_edited" => Ok(Self::ModelEdited),
            other => Err(DomainError::UnknownValue {
                kind: "brief source",
                value: other.to_owned(),
            }),
        }
    }
}

/// A held-out sample with its brief. Excluded from retrieval and profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    pub sample_id: WritingSampleId,
    pub brief: DraftBrief,
    pub source: BriefSource,
    pub created_at: Timestamp,
}

/// The order the three drafts are shown in (position → arm).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmOrder([Arm; 3]);

impl ArmOrder {
    const ALL: [[Arm; 3]; 6] = [
        [Arm::A, Arm::B, Arm::C],
        [Arm::A, Arm::C, Arm::B],
        [Arm::B, Arm::A, Arm::C],
        [Arm::B, Arm::C, Arm::A],
        [Arm::C, Arm::A, Arm::B],
        [Arm::C, Arm::B, Arm::A],
    ];

    /// One of the six orders, chosen by a random number.
    pub fn from_random(n: u128) -> Self {
        Self(Self::ALL[(n % 6) as usize])
    }

    pub fn arm_at(&self, position: usize) -> Option<Arm> {
        self.0.get(position).copied()
    }

    pub fn position_of(&self, arm: Arm) -> usize {
        self.0
            .iter()
            .position(|a| *a == arm)
            .expect("every arm is placed")
    }

    pub fn code(&self) -> String {
        self.0.iter().map(|a| a.code()).collect()
    }
}

impl FromStr for ArmOrder {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .map(Self)
            .find(|o| o.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "arm order",
                value: s.to_owned(),
            })
    }
}

/// Automatic checks on one draft. Shown, never used to promote (ADR 0007 §4).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Screening {
    /// Mean capped relative difference to the profile; `None` without profile.
    pub profile_distance: Option<f32>,
    /// Longest run of words shared with a retrieved example.
    pub longest_copy: u32,
    /// Share of the draft's 8-word sequences found in an example.
    pub copy_share: f32,
    /// Heuristic: names and numbers in the draft that are not in the brief.
    pub unsupported: u32,
    /// Of `unsupported`, those found in an example the draft was shown:
    /// facts taken from the examples rather than made up.
    pub lifted: u32,
    /// Times the copy guard had the draft written again.
    pub rewrites: u32,
    /// Share of sentences that share no content word with the brief
    /// (heuristic; flags elaboration as well as drift), in [0, 1].
    pub off_brief: f32,
    /// Times the drift guard had the draft written again.
    pub drift_rewrites: u32,
    /// Share of sentences closer in meaning to a shown example than to the
    /// brief (embedding check); `None` when no embedding model was available.
    pub borrowed: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditStats {
    /// Word-level Levenshtein distance between draft and edit.
    pub words: u32,
    /// `words` divided by the draft's word count.
    pub ratio: f32,
    pub seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmJudgment {
    /// 1–5, "sounds like me".
    pub rating: u8,
    /// Picked as "most like me".
    pub best: bool,
    pub edit: Option<EditStats>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrialDraft {
    pub arm: Arm,
    /// Erased once the trial is judged.
    pub text: Option<String>,
    /// Samples given as examples (arms B and C).
    pub example_ids: Vec<WritingSampleId>,
    pub screening: Screening,
    pub judgment: Option<ArmJudgment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    pub id: TrialId,
    pub sample_id: WritingSampleId,
    pub label: StyleLabel,
    pub model_id: String,
    pub seed: u32,
    pub order: ArmOrder,
    pub created_at: Timestamp,
    pub judged_at: Option<Timestamp>,
    /// One per arm, in arm order (A, B, C).
    pub drafts: Vec<TrialDraft>,
}

/// The owner's judgment, by **position** on the blind screen.
#[derive(Debug, Clone, PartialEq)]
pub struct BlindJudgment {
    pub best_position: usize,
    pub ratings: [u8; 3],
    /// Position of the edited draft and the edit's numbers.
    pub edit: Option<(usize, EditStats)>,
}

impl BlindJudgment {
    /// Validate and map positions back to arms.
    pub fn to_arms(&self, order: ArmOrder) -> Result<Vec<(Arm, ArmJudgment)>, DomainError> {
        if self.best_position > 2 {
            return Err(DomainError::InvalidJudgment("pick one of the three drafts"));
        }
        if self.ratings.iter().any(|r| !(1..=5).contains(r)) {
            return Err(DomainError::InvalidJudgment("ratings go from 1 to 5"));
        }
        if self.edit.is_some_and(|(p, _)| p > 2) {
            return Err(DomainError::InvalidJudgment("the edited draft does not exist"));
        }
        Ok((0..3)
            .map(|pos| {
                let arm = order.arm_at(pos).expect("three positions");
                (
                    arm,
                    ArmJudgment {
                        rating: self.ratings[pos],
                        best: pos == self.best_position,
                        edit: self.edit.and_then(|(p, e)| (p == pos).then_some(e)),
                    },
                )
            })
            .collect())
    }
}

// ---------- screening ----------

fn per_100(n: u32, d: u32) -> Option<f32> {
    (d > 0).then(|| n as f32 * 100.0 / d as f32)
}

fn measures(s: &TextStats) -> [Option<f32>; 5] {
    [
        (s.sentences > 0).then(|| s.mean_sentence_words()),
        (s.paragraphs > 0).then(|| s.sentences as f32 / s.paragraphs as f32),
        per_100(s.emoji, s.words),
        (s.sentences > 0).then(|| s.exclamations as f32 / s.sentences as f32),
        (s.tu + s.vous > 0).then(|| s.tu as f32 / (s.tu + s.vous) as f32),
    ]
}

/// Mean relative difference between a draft and the profile's texts on
/// sentence length, paragraph length, emoji rate, exclamation share and
/// *tu* share. Each difference is capped at 1; 0 means identical.
pub fn profile_distance(draft: &str, profile_texts: &[&str]) -> Option<f32> {
    if profile_texts.is_empty() {
        return None;
    }
    let d = measures(&crate::style_profile::text_stats(draft));
    let p = measures(&total_stats(profile_texts));
    let diffs: Vec<f32> = d
        .iter()
        .zip(p.iter())
        .filter_map(|(d, p)| match (d, p) {
            (Some(d), Some(p)) => Some(if *p == 0.0 && *d == 0.0 {
                0.0
            } else {
                ((d - p).abs() / p.abs().max(d.abs())).min(1.0)
            }),
            // The profile has the measure but the draft does not show it
            // (e.g. no tu/vous at all): skip, it is not comparable.
            _ => None,
        })
        .collect();
    (!diffs.is_empty()).then(|| diffs.iter().sum::<f32>() / diffs.len() as f32)
}

/// Where the longest run of words shared with any example sits in the
/// draft: (index of its first word, length in words).
fn longest_run(d: &[String], example_words: &[Vec<String>]) -> (usize, usize) {
    let (mut start, mut longest) = (0usize, 0usize);
    for e in example_words {
        // Longest common substring over words (dynamic programming, one row).
        let mut prev = vec![0usize; e.len() + 1];
        for (i, dw) in d.iter().enumerate() {
            let mut cur = vec![0usize; e.len() + 1];
            for (j, ew) in e.iter().enumerate() {
                if dw == ew {
                    cur[j + 1] = prev[j] + 1;
                    if cur[j + 1] > longest {
                        longest = cur[j + 1];
                        start = i + 1 - longest;
                    }
                }
            }
            prev = cur;
        }
    }
    (start, longest)
}

/// Longest run of words shared with any example, and the share of the
/// draft's 8-word sequences found in an example.
pub fn copying(draft: &str, examples: &[&str]) -> (u32, f32) {
    let d = words(draft);
    let example_words: Vec<Vec<String>> = examples.iter().map(|e| words(e)).collect();
    let (_, longest) = longest_run(&d, &example_words);
    let mut grams: BTreeSet<&[String]> = BTreeSet::new();
    for e in &example_words {
        for g in e.windows(COPY_NGRAM) {
            grams.insert(g);
        }
    }
    let total = d.len().saturating_sub(COPY_NGRAM - 1);
    let copied = d.windows(COPY_NGRAM).filter(|g| grams.contains(g)).count();
    let share = if total == 0 {
        0.0
    } else {
        copied as f32 / total as f32
    };
    (longest as u32, share)
}

/// The share of the draft's five-word sequences found in an example.
pub fn near_copy_share(draft: &str, examples: &[&str]) -> f32 {
    let d = words(draft);
    let grams = example_grams(examples, NEAR_COPY_NGRAM);
    let total = d.len().saturating_sub(NEAR_COPY_NGRAM - 1);
    if total == 0 {
        return 0.0;
    }
    let copied = d
        .windows(NEAR_COPY_NGRAM)
        .filter(|g| grams.contains(&g.join(" ")))
        .count();
    copied as f32 / total as f32
}

fn example_grams(examples: &[&str], n: usize) -> BTreeSet<String> {
    let mut grams = BTreeSet::new();
    for e in examples {
        for g in words(e).windows(n) {
            grams.insert(g.join(" "));
        }
    }
    grams
}

/// The draft's passages made of five-word sequences from an example, as
/// written in the draft, longest first (at most `max`), for the copy guard
/// to quote back.
pub fn near_copied_passages(draft: &str, examples: &[&str], max: usize) -> Vec<String> {
    let tokens: Vec<&str> = draft
        .split_whitespace()
        .filter(|t| t.chars().any(char::is_alphanumeric))
        .collect();
    let d = words(draft);
    if tokens.len() != d.len() || d.len() < NEAR_COPY_NGRAM {
        return Vec::new();
    }
    let grams = example_grams(examples, NEAR_COPY_NGRAM);
    let mut covered = vec![false; d.len()];
    for (i, g) in d.windows(NEAR_COPY_NGRAM).enumerate() {
        if grams.contains(&g.join(" ")) {
            covered[i..i + NEAR_COPY_NGRAM].iter_mut().for_each(|c| *c = true);
        }
    }
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < covered.len() {
        if covered[i] {
            let start = i;
            while i < covered.len() && covered[i] {
                i += 1;
            }
            spans.push((start, i));
        } else {
            i += 1;
        }
    }
    spans.sort_by_key(|(s, e)| std::cmp::Reverse(e - s));
    spans
        .into_iter()
        .take(max)
        .map(|(s, e)| tokens[s..e].join(" "))
        .collect()
}

/// The text without sentences it already said: a sentence of at least four
/// words whose words repeat an earlier sentence is dropped, and lines left
/// empty go with it. Small models sometimes loop on a list of sayings.
pub fn drop_repeated_sentences(text: &str) -> String {
    let mut seen: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut kept = String::new();
        for sentence in line.split_inclusive(['.', '!', '?', '…']) {
            let w = words(sentence);
            if w.len() >= 4 && !seen.insert(w) {
                continue;
            }
            kept.push_str(sentence);
        }
        let kept = kept.trim();
        if kept.is_empty() {
            if !line.trim().is_empty() {
                continue;
            }
            // A blank line: keep one, never two in a row or at the start.
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
        } else {
            out.push(kept.to_owned());
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

/// The draft's longest passage shared with an example, as written in the
/// draft, when it is at least `min_run` words long (for the copy guard).
pub fn copied_passage(draft: &str, examples: &[&str], min_run: u32) -> Option<String> {
    let tokens: Vec<&str> = draft
        .split_whitespace()
        .filter(|t| t.chars().any(char::is_alphanumeric))
        .collect();
    let d = words(draft);
    let example_words: Vec<Vec<String>> = examples.iter().map(|e| words(e)).collect();
    let (start, len) = longest_run(&d, &example_words);
    (len > 0 && len as u32 >= min_run && tokens.len() == d.len())
        .then(|| tokens[start..start + len].join(" "))
}

fn word_count(text: &str) -> usize {
    words(text).len()
}

/// Cut a paragraph after the last sentence that ends within `max_words`
/// (or after `max_words` words when no sentence ends there).
fn cut_paragraph(paragraph: &str, max_words: usize) -> String {
    let mut out = String::new();
    let mut last_sentence_end = None;
    let mut n = 0;
    for token in paragraph.split_inclusive(char::is_whitespace) {
        let word = token.trim();
        if word.chars().any(char::is_alphanumeric) {
            if n == max_words {
                break;
            }
            n += 1;
        }
        out.push_str(token);
        if word.ends_with(['.', '!', '?', '…']) {
            last_sentence_end = Some(out.len());
        }
    }
    if let Some(end) = last_sentence_end {
        out.truncate(end);
    }
    out.trim_end().to_owned()
}

/// The part of an example shown to the drafting model: its opening
/// paragraphs up to `max_words`, then `[…]` and its short closing lines
/// (the sign-off), so greetings and endings stay visible. A text within
/// the limit is returned whole.
pub fn example_excerpt(text: &str, max_words: usize) -> String {
    const SIGN_OFF_WORDS: usize = 12;
    let text = text.trim();
    if word_count(text) <= max_words {
        return text.to_owned();
    }
    let paragraphs: Vec<&str> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let mut head: Vec<String> = Vec::new();
    let mut used = 0;
    let mut taken = 0;
    for p in &paragraphs {
        let n = word_count(p);
        if used + n > max_words {
            // Always show some body: cut the paragraph that overflows when
            // little has been taken so far.
            if used < max_words / 2 {
                let cut = cut_paragraph(p, max_words - used);
                if !cut.is_empty() {
                    head.push(cut);
                    taken += 1;
                }
            }
            break;
        }
        head.push((*p).to_owned());
        used += n;
        taken += 1;
    }
    // The closing: up to three short last paragraphs not already shown.
    let mut tail: Vec<&str> = paragraphs[taken.min(paragraphs.len())..]
        .iter()
        .rev()
        .take(3)
        .take_while(|p| word_count(p) <= SIGN_OFF_WORDS)
        .copied()
        .collect();
    tail.reverse();
    let mut out = head.join("\n\n");
    out.push_str("\n\n[…]");
    for p in tail {
        out.push_str("\n\n");
        out.push_str(p);
    }
    out
}

/// Heuristic for personal facts not in the brief: capitalised words that do
/// not start a sentence, and numbers, found in the draft but not in the
/// brief (case-insensitive). Over-flags by design; label it as heuristic.
pub fn unsupported_tokens(draft: &str, brief: &str) -> Vec<String> {
    let known: BTreeSet<String> = words(brief).into_iter().collect();
    let mut found = BTreeSet::new();
    for line in draft.lines() {
        let mut sentence_start = true;
        for token in line.split_whitespace() {
            let raw = token.trim_matches(|c: char| !c.is_alphanumeric());
            let starts = sentence_start;
            sentence_start = token.ends_with(['.', '!', '?', ':', '…']);
            if raw.is_empty() {
                continue;
            }
            let capitalised = raw.chars().next().is_some_and(char::is_uppercase);
            let numeric = raw.chars().any(|c| c.is_ascii_digit());
            if (capitalised && !starts) || numeric {
                let w = raw.to_lowercase().replace('’', "'");
                // The English pronoun is capitalised but is no name.
                if w == "i" || w.starts_with("i'") {
                    continue;
                }
                if !known.contains(&w) {
                    found.insert(raw.to_owned());
                }
            }
        }
    }
    found.into_iter().collect()
}

/// Screen one draft against the brief, the examples it was shown and the
/// profile's texts. `rewrites` and `drift_rewrites` are left at 0 for the
/// caller to set.
pub fn screen(draft: &str, brief: &DraftBrief, examples: &[&str], profile_texts: &[&str]) -> Screening {
    let (longest_copy, copy_share) = copying(draft, examples);
    let unsupported = unsupported_tokens(draft, &brief.full_text());
    let in_examples: BTreeSet<String> = examples.iter().flat_map(|e| words(e)).collect();
    let lifted = unsupported
        .iter()
        .filter(|t| in_examples.contains(&t.to_lowercase().replace('’', "'")))
        .count();
    Screening {
        profile_distance: profile_distance(draft, profile_texts),
        longest_copy,
        copy_share,
        unsupported: unsupported.len() as u32,
        lifted: lifted as u32,
        rewrites: 0,
        off_brief: off_brief_share(draft, brief),
        drift_rewrites: 0,
        borrowed: None,
    }
}

// ---------- drift: sentences the brief does not support ----------

/// Function words left out when matching a draft sentence against the brief
/// (English and French), on top of the profile's common words.
const DRIFT_STOPWORDS: &[&str] = &[
    "about", "above", "after", "again", "against", "also", "although", "among", "because", "been", "before",
    "being", "both", "could", "does", "doing", "during", "each", "either", "even", "every", "first", "from",
    "further", "have", "having", "here", "however", "into", "itself", "just", "less", "like", "made", "make",
    "many", "might", "more", "most", "much", "must", "only", "other", "over", "perhaps", "rather", "same",
    "should", "some", "such", "than", "that", "their", "them", "then", "there", "these", "they", "thing",
    "things", "this", "those", "though", "through", "thus", "under", "until", "upon", "very", "were", "what",
    "when", "where", "whether", "which", "while", "whom", "whose", "will", "with", "within", "without",
    "would", "your", "yours", "aussi", "avec", "avoir", "cette", "comme", "dans", "donc", "elle", "elles",
    "encore", "être", "leur", "leurs", "mais", "même", "nous", "pour", "quand", "sans", "sont", "tout",
    "tous", "très", "vous",
];

/// Rough stems of a text's content words: words of 4+ letters that are not
/// function words, cut to their first 5 letters ("thinking" ~ "think").
fn content_stems(text: &str) -> BTreeSet<String> {
    words(text)
        .into_iter()
        .map(|w| strip_elision(&w).to_owned())
        .filter(|w| w.chars().count() >= 4 && !DRIFT_STOPWORDS.contains(&w.as_str()))
        .map(|w| w.chars().take(5).collect())
        .collect()
}

/// French elided articles and pronouns: "l'équipe" is compared as "équipe".
fn strip_elision(word: &str) -> &str {
    const ELIDED: [&str; 10] = ["l'", "d'", "j'", "m'", "n'", "s'", "t'", "c'", "qu'", "jusqu'"];
    ELIDED
        .iter()
        .find_map(|p| word.strip_prefix(p))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(word)
}

/// Sentences of 6+ words (shorter ones carry too little to judge).
pub fn drift_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        cur.push(*c);
        let end =
            matches!(c, '.' | '!' | '?' | ';' | '\n') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        if end {
            let s = cur.trim().to_owned();
            if s.split_whitespace().count() >= 6 {
                out.push(s);
            }
            cur.clear();
        }
    }
    let s = cur.trim().to_owned();
    if s.split_whitespace().count() >= 6 {
        out.push(s);
    }
    out
}

/// Sentences of the draft that share no content word with the brief, and
/// how many sentences were counted. A heuristic: it flags elaboration as
/// well as true drift (a new topic, a story, a claim taken from an example).
pub fn off_brief_sentences(draft: &str, brief: &DraftBrief) -> (Vec<String>, u32) {
    let wanted = content_stems(&brief.full_text());
    let sentences = drift_sentences(draft);
    let total = sentences.len() as u32;
    let off = sentences
        .into_iter()
        .filter(|s| content_stems(s).is_disjoint(&wanted))
        .collect();
    (off, total)
}

/// Share of the draft's sentences that the brief does not support, in [0, 1].
pub fn off_brief_share(draft: &str, brief: &DraftBrief) -> f32 {
    let (off, total) = off_brief_sentences(draft, brief);
    if total == 0 {
        0.0
    } else {
        off.len() as f32 / total as f32
    }
}

/// The drift guard's trigger: at least [`DRIFT_GUARD_MIN_SENTENCES`] and
/// [`DRIFT_GUARD_SHARE`] of the `total` sentences are off the brief.
pub fn drift_trigger(off: usize, total: u32) -> bool {
    total > 0 && off as u32 >= DRIFT_GUARD_MIN_SENTENCES && off as f32 / total as f32 >= DRIFT_GUARD_SHARE
}

/// [`drift_trigger`] on the word-overlap check alone (no embedding model).
pub fn drifts(draft: &str, brief: &DraftBrief) -> Option<Vec<String>> {
    let (off, total) = off_brief_sentences(draft, brief);
    let share = if total == 0 {
        0.0
    } else {
        off.len() as f32 / total as f32
    };
    (off.len() as u32 >= DRIFT_GUARD_MIN_SENTENCES && share >= DRIFT_GUARD_SHARE).then_some(off)
}

/// Word-level Levenshtein distance (case-sensitive tokens split on whitespace).
pub fn word_edit_distance(a: &str, b: &str) -> u32 {
    let a: Vec<&str> = a.split_whitespace().collect();
    let b: Vec<&str> = b.split_whitespace().collect();
    let mut prev: Vec<u32> = (0..=b.len() as u32).collect();
    for (i, aw) in a.iter().enumerate() {
        let mut cur = vec![i as u32 + 1; b.len() + 1];
        for (j, bw) in b.iter().enumerate() {
            let sub = prev[j] + u32::from(aw != bw);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Edit numbers for an edited draft.
pub fn edit_stats(draft: &str, edited: &str, seconds: u32) -> EditStats {
    let words = word_edit_distance(draft, edited);
    let n = draft.split_whitespace().count().max(1);
    EditStats {
        words,
        ratio: words as f32 / n as f32,
        seconds,
    }
}

// ---------- results ----------

#[derive(Debug, Clone, PartialEq)]
pub struct ArmResult {
    pub arm: Arm,
    pub wins: u32,
    pub win_rate: f32,
    pub mean_rating: f32,
    pub edits: u32,
    pub mean_edit_ratio: Option<f32>,
    pub mean_edit_seconds: Option<f32>,
    pub mean_profile_distance: Option<f32>,
    pub mean_copy_share: f32,
    pub mean_longest_copy: f32,
    pub mean_unsupported: f32,
    pub mean_lifted: f32,
    /// Copy-guard rewrites per draft.
    pub mean_rewrites: f32,
    /// Share of off-brief sentences per draft.
    pub mean_off_brief: f32,
    /// Drift-guard rewrites per draft.
    pub mean_drift_rewrites: f32,
    /// Share of borrowed sentences per draft, over drafts where it was measured.
    pub mean_borrowed: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextResults {
    pub label: StyleLabel,
    /// Judged trials.
    pub n: u32,
    /// Fewer than [`MIN_TRIALS_TO_READ`] judged trials.
    pub too_few: bool,
    pub arms: Vec<ArmResult>,
}

fn mean(v: &[f32]) -> Option<f32> {
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

/// Per-arm summary of the judged trials of one context.
pub fn summarize(label: StyleLabel, trials: &[Trial]) -> ContextResults {
    let judged: Vec<&Trial> = trials
        .iter()
        .filter(|t| t.label == label && t.judged_at.is_some())
        .collect();
    let n = judged.len() as u32;
    let arms = Arm::ALL
        .into_iter()
        .map(|arm| {
            let drafts: Vec<&TrialDraft> = judged
                .iter()
                .filter_map(|t| t.drafts.iter().find(|d| d.arm == arm))
                .collect();
            let judgments: Vec<ArmJudgment> = drafts.iter().filter_map(|d| d.judgment).collect();
            let wins = judgments.iter().filter(|j| j.best).count() as u32;
            let edits: Vec<EditStats> = judgments.iter().filter_map(|j| j.edit).collect();
            let f = |g: &dyn Fn(&Screening) -> Option<f32>| {
                mean(&drafts.iter().filter_map(|d| g(&d.screening)).collect::<Vec<_>>())
            };
            ArmResult {
                arm,
                wins,
                win_rate: if n == 0 { 0.0 } else { wins as f32 / n as f32 },
                mean_rating: mean(&judgments.iter().map(|j| f32::from(j.rating)).collect::<Vec<_>>())
                    .unwrap_or(0.0),
                edits: edits.len() as u32,
                mean_edit_ratio: mean(&edits.iter().map(|e| e.ratio).collect::<Vec<_>>()),
                mean_edit_seconds: mean(&edits.iter().map(|e| e.seconds as f32).collect::<Vec<_>>()),
                mean_profile_distance: f(&|s| s.profile_distance),
                mean_copy_share: f(&|s| Some(s.copy_share)).unwrap_or(0.0),
                mean_longest_copy: f(&|s| Some(s.longest_copy as f32)).unwrap_or(0.0),
                mean_unsupported: f(&|s| Some(s.unsupported as f32)).unwrap_or(0.0),
                mean_lifted: f(&|s| Some(s.lifted as f32)).unwrap_or(0.0),
                mean_rewrites: f(&|s| Some(s.rewrites as f32)).unwrap_or(0.0),
                mean_off_brief: f(&|s| Some(s.off_brief)).unwrap_or(0.0),
                mean_drift_rewrites: f(&|s| Some(s.drift_rewrites as f32)).unwrap_or(0.0),
                mean_borrowed: f(&|s| s.borrowed),
            }
        })
        .collect();
    ContextResults {
        label,
        n,
        too_few: n < MIN_TRIALS_TO_READ,
        arms,
    }
}

/// Plain English wording of an observation for the arm C prompt.
pub fn prompt_wording(o: &Observed) -> String {
    match o {
        Observed::SentenceLength { mean_words } => format!("Sentences average {mean_words:.0} words."),
        Observed::ParagraphLength { mean_sentences } => {
            format!("Paragraphs average {mean_sentences:.1} sentences.")
        }
        Observed::Emoji { per_100_words } if *per_100_words < 0.05 => "Uses no emoji.".to_owned(),
        Observed::Emoji { per_100_words } => format!("About {per_100_words:.1} emoji per 100 words."),
        Observed::Exclamations { share } => {
            format!("{:.0}% of sentences end with an exclamation mark.", share * 100.0)
        }
        Observed::Questions { share } => format!("{:.0}% of sentences are questions.", share * 100.0),
        Observed::Register { tu, vous } => {
            if tu > vous {
                "Addresses people with \u{201c}tu\u{201d}.".to_owned()
            } else if vous > tu {
                "Addresses people with \u{201c}vous\u{201d}.".to_owned()
            } else {
                "Uses both \u{201c}tu\u{201d} and \u{201c}vous\u{201d}.".to_owned()
            }
        }
        Observed::Opening { text, .. } => format!("Often opens with \u{201c}{text}\u{201d}."),
        Observed::Closing { text, .. } => format!("Often ends with \u{201c}{text}\u{201d}."),
        Observed::Phrase { text, .. } => format!("Often uses \u{201c}{text}\u{201d}."),
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn briefs_are_validated_and_cleaned() {
        let b = DraftBrief::new(
            "  Annonce   du nouveau poste ",
            &["Je rejoins Acme".into(), "  ".into(), "en janvier\n".into()],
            Some(DraftLanguage::French),
        )
        .unwrap();
        assert_eq!(b.topic(), "Annonce du nouveau poste");
        assert_eq!(b.key_points(), ["Je rejoins Acme", "en janvier"]);
        assert_eq!(
            b.full_text(),
            "Annonce du nouveau poste\nJe rejoins Acme\nen janvier"
        );
        assert!(DraftBrief::new(" ", &[], None).is_err());
        assert!(DraftBrief::new("x", &vec!["p".to_string(); 9], None).is_err());
        assert!(DraftBrief::new(&"x".repeat(301), &[], None).is_err());
    }

    #[test]
    fn model_proposals_parse_leniently() {
        let b = DraftBrief::parse_proposal("Topic: Lancement v2\n- livré hier\n* merci l'équipe\n", None)
            .unwrap();
        assert_eq!(b.topic(), "Lancement v2");
        assert_eq!(b.key_points(), ["livré hier", "merci l'équipe"]);
        let b = DraftBrief::parse_proposal("Remercier un collègue\n- pour son aide", None).unwrap();
        assert_eq!(b.topic(), "Remercier un collègue");
        assert!(DraftBrief::parse_proposal("- only points", None).is_err());
    }

    #[test]
    fn every_order_round_trips_and_maps_positions() {
        for n in 0..6u128 {
            let o = ArmOrder::from_random(n);
            assert_eq!(o.code().parse::<ArmOrder>(), Ok(o));
            for arm in Arm::ALL {
                assert_eq!(o.arm_at(o.position_of(arm)), Some(arm));
            }
        }
        assert!("aab".parse::<ArmOrder>().is_err());
    }

    #[test]
    fn judgments_map_positions_to_arms() {
        let order: ArmOrder = "cab".parse().unwrap();
        let e = EditStats {
            words: 3,
            ratio: 0.1,
            seconds: 40,
        };
        let j = BlindJudgment {
            best_position: 0,
            ratings: [5, 2, 3],
            edit: Some((0, e)),
        };
        let arms = j.to_arms(order).unwrap();
        let c = arms.iter().find(|(a, _)| *a == Arm::C).unwrap().1;
        assert!(c.best);
        assert_eq!(c.rating, 5);
        assert_eq!(c.edit, Some(e));
        let a = arms.iter().find(|(a, _)| *a == Arm::A).unwrap().1;
        assert_eq!((a.rating, a.best, a.edit), (2, false, None));
        let bad = BlindJudgment {
            ratings: [0, 2, 3],
            ..j.clone()
        };
        assert!(bad.to_arms(order).is_err());
        let bad = BlindJudgment {
            best_position: 3,
            ..j
        };
        assert!(bad.to_arms(order).is_err());
    }

    #[test]
    fn copying_finds_runs_and_eight_grams() {
        let example = "Nous sommes ravis de vous annoncer le lancement de notre nouvelle offre aujourd'hui";
        let draft = "Bonjour, nous sommes ravis de vous annoncer le lancement de la v2.";
        let (longest, share) = copying(draft, &[example]);
        assert_eq!(longest, 9, "nous sommes ravis de vous annoncer le lancement de");
        assert!(share > 0.0 && share < 1.0);
        assert_eq!(copying("Rien à voir du tout ici", &[example]), (0, 0.0));
        assert_eq!(copying(draft, &[]), (0, 0.0));
    }

    #[test]
    fn unsupported_tokens_flag_names_and_numbers_missing_from_brief() {
        let brief = "Annonce du poste chez Acme\nen janvier";
        let draft = "Je rejoins Acme en janvier avec Julie. Le salaire est 45k et Paris me plaît.";
        let t = unsupported_tokens(draft, brief);
        assert_eq!(t, ["45k", "Julie", "Paris"]);
        assert!(unsupported_tokens("Bonjour à tous.", brief).is_empty());
        assert!(
            unsupported_tokens("Then I left, and I'll write when I'm home.", brief).is_empty(),
            "the pronoun I is not a name"
        );
    }

    #[test]
    fn screening_separates_facts_lifted_from_examples_from_new_ones() {
        let brief = DraftBrief::new("Annonce du poste chez Acme", &[], None).unwrap();
        let example = "Hier, dîner avec Julie à Lyon.";
        let s = screen(
            "Je rejoins Acme avec Julie. Le bureau est à Paris.",
            &brief,
            &[example],
            &[],
        );
        assert_eq!((s.unsupported, s.lifted), (2, 1), "Julie is lifted, Paris is new");
        assert_eq!(s.rewrites, 0);
    }

    #[test]
    fn copied_passage_quotes_the_draft_from_a_minimum_run() {
        let example = "Nous sommes ravis de vous annoncer le lancement de notre nouvelle offre aujourd'hui";
        let draft = "Bonjour — nous sommes ravis de vous annoncer le lancement de la v2.";
        assert_eq!(
            copied_passage(draft, &[example], 9).as_deref(),
            Some("nous sommes ravis de vous annoncer le lancement de")
        );
        assert_eq!(copied_passage(draft, &[example], 10), None);
        assert_eq!(copied_passage(draft, &[], 1), None);
    }

    #[test]
    fn a_sentence_with_one_word_swapped_is_a_near_copy() {
        let example = "Remember that credit is money. If a man lets his money lie in my hands after it is due, \
                       he gives me the interest.";
        let draft = "Remember that credit is knowledge. If a man lets his learning lie in his mind after it is \
                     due, he gives up the interest.";
        // No long run survives the swaps…
        assert!(copying(draft, &[example]).0 < COPY_GUARD_RUN);
        // …but most five-word sequences do.
        assert!(near_copy_share(draft, &[example]) >= NEAR_COPY_SHARE);
        let passages = near_copied_passages(draft, &[example], 2);
        assert_eq!(passages, ["after it is due, he gives", "If a man lets his"]);
        assert!(passages.iter().all(|p| draft.contains(p.as_str())));
        // The voice without the words is not a copy.
        let own = "Time spent checking the machine's work is never lost; the careless hand pays twice.";
        assert_eq!(near_copy_share(own, &[example]), 0.0);
        assert!(near_copied_passages(own, &[example], 3).is_empty());
    }

    #[test]
    fn repeated_sentences_are_dropped_once_said() {
        let looped = "Small costs creep in unnoticed.\n\nCook at home. Small costs creep in unnoticed!\n\n\
                      Small costs creep in unnoticed.\n\nTo love oneself is a life-long romance.";
        assert_eq!(
            drop_repeated_sentences(looped),
            "Small costs creep in unnoticed.\n\nCook at home.\n\nTo love oneself is a life-long romance."
        );
        // Short repeats ("Yes. Yes.") and texts without repeats stay as written.
        assert_eq!(
            drop_repeated_sentences("Yes. Yes. Thank you."),
            "Yes. Yes. Thank you."
        );
        let clean = "First line.\n\nSecond line.";
        assert_eq!(drop_repeated_sentences(clean), clean);
    }

    #[test]
    fn excerpts_keep_the_opening_and_the_sign_off() {
        let short = "Salut !\n\nÀ demain.";
        assert_eq!(example_excerpt(short, 10), short);

        let body = "Un deux trois quatre cinq six sept. Huit neuf dix onze douze treize quatorze.";
        let text = format!("Cher Paul,\n\n{body}\n\n{body}\n\n{body}\n\nBien à toi,\n\nMarc");
        let e = example_excerpt(&text, 18);
        assert_eq!(
            e,
            format!("Cher Paul,\n\n{body}\n\n[…]\n\nBien à toi,\n\nMarc"),
            "whole paragraphs within the limit, then the closing"
        );

        // One long paragraph: cut at a sentence end.
        let long = format!("{body} {body} {body}");
        assert_eq!(example_excerpt(&long, 20), format!("{body}\n\n[…]"));
        // No sentence end within the limit: cut at the word limit.
        assert_eq!(
            example_excerpt("un deux trois quatre cinq six", 3),
            "un deux trois\n\n[…]"
        );
    }

    #[test]
    fn profile_distance_is_zero_for_the_same_style() {
        let profile = ["Salut ! On se voit demain ?", "Top ! Merci beaucoup."];
        let same = profile_distance("Salut ! On se voit demain ?", &profile[..1]).unwrap();
        assert!(same < 1e-6, "{same}");
        let long = "Nous vous informons que la réunion trimestrielle se tiendra comme prévu dans la grande salle du troisième étage.";
        let d = profile_distance(long, &profile).unwrap();
        assert!(d > 0.3, "{d}");
        assert_eq!(profile_distance("x", &[]), None);
    }

    #[test]
    fn edit_distance_counts_word_changes() {
        assert_eq!(word_edit_distance("a b c", "a b c"), 0);
        assert_eq!(word_edit_distance("a b c", "a x c"), 1);
        assert_eq!(word_edit_distance("a b c", "a c"), 1);
        assert_eq!(word_edit_distance("", "a b"), 2);
        let e = edit_stats("un deux trois quatre", "un deux", 12);
        assert_eq!((e.words, e.ratio, e.seconds), (2, 0.5, 12));
    }

    fn trial(label: StyleLabel, judged: bool, best: Arm, ratings: [u8; 3]) -> Trial {
        let t = Timestamp::new(0, 0).unwrap();
        Trial {
            id: TrialId::from_uuid(Uuid::from_u128(1)),
            sample_id: WritingSampleId::from_uuid(Uuid::from_u128(2)),
            label,
            model_id: "m".into(),
            seed: 1,
            order: ArmOrder::from_random(0),
            created_at: t,
            judged_at: judged.then_some(t),
            drafts: Arm::ALL
                .into_iter()
                .enumerate()
                .map(|(i, arm)| TrialDraft {
                    arm,
                    text: None,
                    example_ids: vec![],
                    screening: Screening {
                        profile_distance: Some(0.1 * (i as f32 + 1.0)),
                        longest_copy: i as u32,
                        copy_share: 0.0,
                        unsupported: 0,
                        ..Screening::default()
                    },
                    judgment: judged.then_some(ArmJudgment {
                        rating: ratings[i],
                        best: arm == best,
                        edit: (arm == Arm::B).then_some(EditStats {
                            words: 4,
                            ratio: 0.2,
                            seconds: 30,
                        }),
                    }),
                })
                .collect(),
        }
    }

    #[test]
    fn results_count_wins_ratings_and_edits_per_arm() {
        let social = StyleLabel::Social;
        let trials = [
            trial(social, true, Arm::B, [2, 4, 3]),
            trial(social, true, Arm::C, [1, 3, 5]),
            trial(social, false, Arm::A, [5, 5, 5]),
            trial(StyleLabel::Essays, true, Arm::A, [5, 1, 1]),
        ];
        let r = summarize(social, &trials);
        assert_eq!(r.n, 2);
        assert!(r.too_few);
        let b = &r.arms[1];
        assert_eq!(
            (b.arm, b.wins, b.win_rate, b.mean_rating, b.edits),
            (Arm::B, 1, 0.5, 3.5, 2)
        );
        assert_eq!(b.mean_edit_ratio, Some(0.2));
        let a = &r.arms[0];
        assert_eq!(
            (a.wins, a.mean_rating, a.edits, a.mean_edit_ratio),
            (0, 1.5, 0, None)
        );
        assert!((r.arms[2].mean_profile_distance.unwrap() - 0.3).abs() < 1e-6);
        let empty = summarize(StyleLabel::Other, &trials);
        assert_eq!((empty.n, empty.arms[0].win_rate), (0, 0.0));
    }

    #[test]
    fn prompt_wording_is_plain() {
        assert_eq!(
            prompt_wording(&Observed::Register { tu: 5, vous: 1 }),
            "Addresses people with \u{201c}tu\u{201d}."
        );
        assert_eq!(
            prompt_wording(&Observed::Exclamations { share: 0.25 }),
            "25% of sentences end with an exclamation mark."
        );
        assert_eq!(
            prompt_wording(&Observed::Emoji { per_100_words: 0.0 }),
            "Uses no emoji."
        );
    }

    #[test]
    fn off_brief_sentences_are_those_sharing_no_content_word_with_the_brief() {
        let brief = DraftBrief::new(
            "Why writing an essay helps you think",
            &["Writing extends memory and lets you edit ideas".into()],
            None,
        )
        .unwrap();
        let draft = "Writing an essay is a way to think clearly about a hard question. \
                     It extends your memory and lets you edit your ideas until only the good ones remain. \
                     My grandmother kept bees on a hillside farm near the coast. \
                     The summer storms there were famous across the whole valley. \
                     Short.";
        let (off, total) = off_brief_sentences(draft, &brief);
        assert_eq!(total, 4, "the one-word sentence is not counted");
        assert_eq!(off.len(), 2);
        assert!(off[0].starts_with("My grandmother"));
        assert!((off_brief_share(draft, &brief) - 0.5).abs() < 1e-6);
        assert_eq!(drifts(draft, &brief).map(|o| o.len()), Some(2));

        let on_brief = "Writing helps you think. Writing an essay extends memory, and editing improves the ideas you keep.";
        assert_eq!(drifts(on_brief, &brief), None);
        assert_eq!(off_brief_share(on_brief, &brief), 0.0);
        // Inflections still match: "thinking" ~ "think", "edited" ~ "edit".
        // French elisions do not hide a match: "l'équipe" ~ "équipe".
        let fr = DraftBrief::new("Remercier l'équipe", &[], None).unwrap();
        assert!(
            off_brief_sentences("Toute notre équipe a bien travaillé cette semaine.", &fr)
                .0
                .is_empty()
        );
        let inflected = "I was thinking about how the edited version kept the memories.";
        assert!(off_brief_sentences(inflected, &brief).0.is_empty());
    }

    #[test]
    fn the_drift_trigger_needs_two_sentences_and_a_quarter() {
        assert!(drift_trigger(2, 8));
        assert!(!drift_trigger(2, 9), "2 of 9 is under a quarter");
        assert!(!drift_trigger(1, 2), "one sentence is never enough");
        assert!(!drift_trigger(0, 0));
        assert!(is_borrowed(0.60, 0.70));
        assert!(!is_borrowed(0.60, 0.62));
    }

    #[test]
    fn one_off_brief_sentence_does_not_trigger_the_guard() {
        let brief = DraftBrief::new("Notes on reading sources", &[], None).unwrap();
        let draft = "Take notes when reading your sources carefully. Restate each source in notes of your own. \
                     The weather was lovely all week long.";
        assert_eq!(off_brief_sentences(draft, &brief).0.len(), 1);
        assert_eq!(
            drifts(draft, &brief),
            None,
            "one sentence is below the minimum of two"
        );
    }
}
