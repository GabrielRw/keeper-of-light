//! Style drafting arms and the blind style test (ADR 0007).
//!
//! - [`SetTestCase`], [`RemoveTestCase`], [`ListTestCases`]: held-out samples.
//! - [`ProposeBrief`]: the model suggests a brief from a test sample, for the
//!   owner to edit. The only step that shows the original to the model.
//! - [`DraftInStyle`]: one draft per arm (A brief, B + examples, C + profile).
//! - [`CreateTrial`], [`GetBlindTrial`], [`JudgeTrial`]: the blind test.
//! - [`StyleTestResults`]: per-context results.
//!
//! Drafts are never saved as writing samples. Audit events hold ids only.

use pai_domain::DomainError;
use pai_domain::agent::GrammaticalGender;
use pai_domain::ids::{TrialId, WritingProfileId, WritingSampleId};
use pai_domain::search::ScopeFilter;
use pai_domain::style::StyleLabel;
use pai_domain::style_eval::{
    Arm, ArmOrder, BlindJudgment, BriefSource, COPY_GUARD_RUN, ContextResults, DraftBrief, DraftLanguage,
    EXAMPLE_EXCERPT_WORDS, EXAMPLES_PER_DRAFT, EditStats, MAX_COPY_REWRITES, MAX_DRIFT_REWRITES,
    NEAR_COPY_SHARE, Screening, TestCase, Trial, TrialDraft, copied_passage, copying, drift_sentences,
    drift_trigger, drop_repeated_sentences, edit_stats, example_excerpt, near_copied_passages,
    near_copy_share, off_brief_sentences, prompt_wording, screen, summarize,
};
use pai_domain::style_profile::{ObservationOverride, Observed};

use crate::AppError;
use crate::memory::cosine;
use crate::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, ChatMessage, Clock, EmbeddingModel, GenerationOptions,
    IdGenerator, InferenceModel, StreamControl, StyleEvalRepository, StyleRepository,
};
use crate::style::{GetWritingSample, WritingSampleView};
use crate::style_profile::{FindStyleExamples, GetStyleProfiles, MAX_TOPIC_CHARS as MAX_QUERY_CHARS};

/// Generation settings shared by the three arms (only the seed varies per trial).
const DRAFT_MAX_TOKENS: u32 = 700;
const DRAFT_TEMPERATURE: f32 = 0.7;

/// The ports the drafting and test use cases need.
#[derive(Clone, Copy)]
pub struct StyleEvalDeps<'a> {
    pub samples: &'a dyn StyleRepository,
    pub eval: &'a dyn StyleEvalRepository,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdGenerator,
    pub audit: &'a dyn AuditEventSink,
}

impl StyleEvalDeps<'_> {
    fn audit(&self, operation: &'static str, target: String, ok: bool) {
        let _ = self.audit.record(AuditEvent {
            operation,
            target,
            at: self.clock.now(),
            outcome: if ok {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
    }
}

fn model_err(e: crate::ports::ModelError) -> AppError {
    AppError::ModelUnavailable(e.to_string())
}

/// Run the model to completion and return its text, without any reasoning block.
fn generate(
    chat: &dyn InferenceModel,
    messages: &[ChatMessage],
    options: &GenerationOptions,
) -> Result<String, AppError> {
    let mut out = String::new();
    chat.generate(messages, options, &mut |piece| {
        out.push_str(piece);
        StreamControl::Continue
    })
    .map_err(model_err)?;
    Ok(strip_reasoning(&out).trim().to_owned())
}

/// Whether a short phrase holds a name: a capitalised word after the first
/// one, other than "I".
fn names_someone(text: &str) -> bool {
    text.split_whitespace().skip(1).any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        w != "I" && w.chars().next().is_some_and(char::is_uppercase)
    })
}

/// Whether a phrase names someone where the samples write it: observed
/// phrases are lower-cased ("as poor richard says"), so the capitals are
/// looked up in the sample text.
fn names_someone_in(phrase: &str, texts: &[String]) -> bool {
    let word = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let wanted: Vec<String> = phrase.split_whitespace().map(word).collect();
    if wanted.is_empty() {
        return false;
    }
    texts.iter().any(|t| {
        let words: Vec<&str> = t.split_whitespace().collect();
        // A capital after a sentence's end is not a name.
        let starts_sentence = |j: usize| {
            j == 0
                || words[j - 1]
                    .trim_end_matches(['"', '\'', '\u{201d}', ')'])
                    .ends_with(['.', '!', '?', ':'])
        };
        (0..words.len().saturating_sub(wanted.len() - 1)).any(|i| {
            (0..wanted.len()).all(|k| word(words[i + k]) == wanted[k])
                && (i..i + wanted.len()).any(|j| {
                    let w = words[j].trim_matches(|c: char| !c.is_alphanumeric());
                    !starts_sentence(j) && w != "I" && w.chars().next().is_some_and(char::is_uppercase)
                })
        })
    })
}

fn strip_reasoning(text: &str) -> &str {
    match text.find("</think>") {
        Some(end) => &text[end + "</think>".len()..],
        None => text,
    }
}

// ---------- test cases ----------

#[derive(Debug, Clone, PartialEq)]
pub struct TestCaseView {
    pub case: TestCase,
    pub sample: WritingSampleView,
    /// Trials run on it (judged or not).
    pub trials: u32,
    /// A trial created but not judged yet.
    pub pending_trial: Option<TrialId>,
}

pub struct SetTestCase<'a> {
    pub deps: StyleEvalDeps<'a>,
}

impl SetTestCase<'_> {
    /// Mark a sample as held out with its brief (or replace the brief).
    /// Only labelled samples the owner wrote can be test samples.
    pub fn execute(
        &self,
        sample: WritingSampleId,
        brief: DraftBrief,
        source: BriefSource,
    ) -> Result<TestCase, AppError> {
        let record = self.deps.samples.get_sample(sample)?.ok_or(AppError::NotFound)?;
        if record.sample.is_demo() {
            return Err(DomainError::DemoReadOnly.into());
        }
        if !record.sample.is_style_eligible() || record.sample.label.is_none() {
            return Err(
                DomainError::InvalidBrief("only labelled samples you wrote can be test samples").into(),
            );
        }
        let case = TestCase {
            sample_id: sample,
            brief,
            source,
            created_at: self
                .deps
                .eval
                .get_test_case(sample)?
                .map_or_else(|| self.deps.clock.now(), |c| c.created_at),
        };
        let saved = self.deps.eval.set_test_case(&case)?;
        self.deps.audit("style.test_case.set", sample.to_string(), saved);
        if saved { Ok(case) } else { Err(AppError::NotFound) }
    }
}

pub struct RemoveTestCase<'a> {
    pub deps: StyleEvalDeps<'a>,
}

impl RemoveTestCase<'_> {
    /// Return a test sample to retrieval and profiles. Its results are kept.
    pub fn execute(&self, sample: WritingSampleId) -> Result<(), AppError> {
        let removed = self.deps.eval.remove_test_case(sample)?;
        if removed {
            self.deps
                .audit("style.test_case.remove", sample.to_string(), true);
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }
}

pub struct ListTestCases<'a> {
    pub samples: &'a dyn StyleRepository,
    pub eval: &'a dyn StyleEvalRepository,
}

impl ListTestCases<'_> {
    pub fn execute(&self, label: StyleLabel) -> Result<Vec<TestCaseView>, AppError> {
        let trials = self.eval.list_trials(label)?;
        let mut out = Vec::new();
        for case in self.eval.list_test_cases(label)? {
            let Ok(detail) = GetWritingSample::new(self.samples).execute(case.sample_id) else {
                continue;
            };
            let mine: Vec<&Trial> = trials.iter().filter(|t| t.sample_id == case.sample_id).collect();
            out.push(TestCaseView {
                trials: mine.len() as u32,
                pending_trial: mine.iter().find(|t| t.judged_at.is_none()).map(|t| t.id),
                sample: detail.sample,
                case,
            });
        }
        Ok(out)
    }
}

/// The model proposes a brief from a test sample, for the owner to edit.
/// Nothing is saved.
pub struct ProposeBrief<'a> {
    pub samples: &'a dyn StyleRepository,
    pub chat: &'a dyn InferenceModel,
}

impl ProposeBrief<'_> {
    pub fn execute(
        &self,
        sample: WritingSampleId,
        language: Option<DraftLanguage>,
    ) -> Result<DraftBrief, AppError> {
        let record = self.samples.get_sample(sample)?.ok_or(AppError::NotFound)?;
        let lang = match language {
            Some(DraftLanguage::French) => "Write the brief in French.",
            Some(DraftLanguage::English) => "Write the brief in English.",
            None => "Write the brief in the language of the text.",
        };
        let messages = [
            ChatMessage::system(format!(
                "You turn a text into a short writing brief. Someone will write a new text from the brief \
                 alone, so describe what it says, not how. Do not quote it. {lang}\n\
                 Rules:\n\
                 - Be literal. Say who writes to whom, using the greeting and the signature as written; \
                 do not guess a relationship, a gender or a full name that the text does not give. Then \
                 say what the writer reports, asks for and wants.\n\
                 - Separate what happened from jokes. When the writer jokes, exaggerates or is ironic, \
                 say what really happened and name the joke as a joke (for example: \"jokes that the \
                 guest was as dull as a corpse\"). Never report a joke or a figure of speech as an event.\n\
                 - When the writer repeats what someone else claims (a newspaper, a rumour), say who \
                 claims it and whether the writer says it is true or false.\n\
                 - Add nothing that is not in the text.\n\
                 Answer with exactly one line `Topic: …` and then at most 6 lines starting with `- ` \
                 (key points). Nothing else."
            )),
            ChatMessage::user(format!("<text>\n{}\n</text>", record.text)),
        ];
        let options = GenerationOptions {
            max_tokens: 300,
            temperature: 0.2,
            ..GenerationOptions::default()
        };
        let reply = generate(self.chat, &messages, &options)?;
        Ok(DraftBrief::parse_proposal(&reply, language)?)
    }
}

// ---------- meaning-level drift ----------

/// How close one draft sentence is, in meaning, to the brief and to the
/// examples the draft was shown.
#[derive(Debug, Clone, PartialEq)]
pub struct SentenceMeaning {
    pub sentence: String,
    /// Best cosine to the brief (its topic, a key point, or the whole brief).
    pub to_brief: f32,
    /// Best cosine to a sentence of a shown example (0 without examples).
    pub to_example: f32,
}

impl SentenceMeaning {
    pub fn borrowed(&self) -> bool {
        pai_domain::style_eval::is_borrowed(self.to_brief, self.to_example)
    }
}

/// Score every sentence (6+ words) of a draft against the brief and the
/// shown examples with the embedding model. A sentence closer to an example
/// than to the brief is likely stitched in from the example, even when it
/// shares words with the brief (which the word-overlap screen cannot see).
pub fn sentence_meaning(
    embedder: &dyn EmbeddingModel,
    draft: &str,
    brief: &DraftBrief,
    examples: &[&str],
) -> Result<Vec<SentenceMeaning>, AppError> {
    let embed = |t: &str| embedder.embed_document(t).map_err(model_err);
    let mut brief_parts = vec![brief.full_text(), brief.topic().to_owned()];
    brief_parts.extend(brief.key_points().iter().cloned());
    let brief_vecs = brief_parts
        .iter()
        .map(|t| embed(t))
        .collect::<Result<Vec<_>, _>>()?;
    let mut example_vecs = Vec::new();
    for e in examples {
        for s in drift_sentences(e) {
            example_vecs.push(embed(&s)?);
        }
    }
    let best = |v: &[f32], set: &[Vec<f32>]| set.iter().map(|u| cosine(v, u)).fold(0.0f32, f32::max);
    drift_sentences(draft)
        .into_iter()
        .map(|sentence| {
            let v = embed(&sentence)?;
            Ok(SentenceMeaning {
                to_brief: best(&v, &brief_vecs),
                to_example: best(&v, &example_vecs),
                sentence,
            })
        })
        .collect()
}

// ---------- drafting ----------

/// One draft and what it was given.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub arm: Arm,
    pub text: String,
    /// Owner samples given as examples (B, C), with the excerpt the model
    /// was shown (what copying is screened against).
    pub examples: Vec<(WritingSampleId, String)>,
    /// Times the copy guard had the draft written again.
    pub rewrites: u32,
    /// Times the drift guard had the draft written again.
    pub drift_rewrites: u32,
    /// Share of sentences closer to an example than to the brief, in meaning;
    /// `None` without an embedding model.
    pub borrowed: Option<f32>,
}

/// Write one draft per arm with the same model and seed (ADR 0007 §1).
#[derive(Clone, Copy)]
pub struct DraftInStyle<'a> {
    pub samples: &'a dyn StyleRepository,
    pub embedder: Option<&'a dyn EmbeddingModel>,
    pub chat: &'a dyn InferenceModel,
    /// The owner's grammatical gender, for French agreement.
    pub gender: GrammaticalGender,
    /// Whose samples give the examples and observations.
    pub profile: WritingProfileId,
}

/// What the draft is for, beyond its context label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftFormat {
    /// Whatever the context label describes.
    Any,
    /// A LinkedIn post: plain text under 3,000 characters.
    LinkedInPost,
}

impl DraftInStyle<'_> {
    pub fn draft(
        &self,
        arm: Arm,
        label: StyleLabel,
        brief: &DraftBrief,
        seed: u32,
    ) -> Result<Draft, AppError> {
        self.draft_scoped(arm, label, brief, seed, &ScopeFilter::all(), DraftFormat::Any)
    }

    /// [`Self::draft`] with examples and habits taken only from samples whose
    /// scope `scopes` allows (public posts: Public-Content Approved only), and
    /// written for `format`.
    pub fn draft_scoped(
        &self,
        arm: Arm,
        label: StyleLabel,
        brief: &DraftBrief,
        seed: u32,
        scopes: &ScopeFilter,
        format: DraftFormat,
    ) -> Result<Draft, AppError> {
        let examples = if arm.uses_examples() {
            self.examples(label, brief, scopes)?
        } else {
            Vec::new()
        };
        let observations = if arm == Arm::C {
            self.observations(label, scopes)?
        } else {
            Vec::new()
        };
        let options = GenerationOptions {
            max_tokens: DRAFT_MAX_TOKENS,
            temperature: DRAFT_TEMPERATURE,
            seed,
            grammar: None,
        };
        let mut examples = examples;
        let (mut text, mut drift_rewrites, mut rewrites) = (String::new(), 0, 0);
        // A draft that still follows an example after the copy guard is
        // written once more without that example (2026-11-24: Franklin's
        // "Advice to a Young Tradesman" pulled every rewrite back to it).
        for attempt in 0..2 {
            let messages = self.messages(arm, label, format, brief, &examples, &observations);
            let first = generate(self.chat, &messages, &options)?;
            // Drift first, then copying: the copy guard has the last word.
            let shown: Vec<&str> = examples.iter().map(|(_, t)| t.as_str()).collect();
            let (drafted, drifts) = self.guard_against_drift(first, &messages, &options, brief, &shown)?;
            let (drafted, copies) = self.guard_against_copying(drafted, &messages, &options, &examples)?;
            text = drafted;
            drift_rewrites += drifts;
            rewrites += copies;
            let still_copied = near_copy_share(&text, &shown) >= NEAR_COPY_SHARE
                || copying(&text, &shown).0 >= COPY_GUARD_RUN;
            if attempt == 1 || !still_copied || examples.len() <= 1 {
                break;
            }
            let worst = examples
                .iter()
                .enumerate()
                .map(|(i, (_, e))| (i, near_copy_share(&text, &[e.as_str()])))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i);
            if let Some(i) = worst {
                examples.remove(i);
                rewrites += 1;
            }
        }
        let text = drop_repeated_sentences(&text);
        let shown: Vec<&str> = examples.iter().map(|(_, t)| t.as_str()).collect();
        let borrowed = match self.embedder {
            Some(model) => {
                let scores = sentence_meaning(model, &text, brief, &shown)?;
                let n = scores.iter().filter(|s| s.borrowed()).count();
                Some(if scores.is_empty() {
                    0.0
                } else {
                    n as f32 / scores.len() as f32
                })
            }
            None => None,
        };
        Ok(Draft {
            arm,
            text,
            examples,
            rewrites,
            drift_rewrites,
            borrowed,
        })
    }

    /// Sentences off the brief: those sharing no content word with it, and
    /// (with an embedding model) those closer in meaning to a shown example
    /// than to the brief. Returns them and the number of sentences counted.
    fn drifting_sentences(
        &self,
        text: &str,
        brief: &DraftBrief,
        shown: &[&str],
    ) -> Result<(Vec<String>, u32), AppError> {
        let (mut off, total) = off_brief_sentences(text, brief);
        if let Some(model) = self.embedder
            && !shown.is_empty()
        {
            for s in sentence_meaning(model, text, brief, shown)? {
                if s.borrowed() && !off.contains(&s.sentence) {
                    off.push(s.sentence);
                }
            }
        }
        Ok((off, total))
    }

    /// The drift guard (ADR 0007 §1), the same for every arm: when a quarter
    /// or more of the draft's sentences (and at least two) are off the brief
    /// (no shared content word, or closer in meaning to an example than to
    /// the brief), ask the model once to write it again, quoting
    /// those sentences. Same model, seed and settings. The rewrite is kept
    /// only if it drifts less.
    fn guard_against_drift(
        &self,
        mut text: String,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        brief: &DraftBrief,
        shown: &[&str],
    ) -> Result<(String, u32), AppError> {
        let share = |(off, total): &(Vec<String>, u32)| {
            if *total == 0 {
                0.0
            } else {
                off.len() as f32 / *total as f32
            }
        };
        let mut rewrites = 0;
        while rewrites < MAX_DRIFT_REWRITES {
            let current = self.drifting_sentences(&text, brief, shown)?;
            if !drift_trigger(current.0.len(), current.1) {
                break;
            }
            let listed: String = current
                .0
                .iter()
                .map(|s| format!("\n- \u{201c}{s}\u{201d}"))
                .collect();
            let mut again = messages.to_vec();
            again.push(ChatMessage::assistant(text.clone()));
            again.push(ChatMessage::user(format!(
                "These sentences are not about the brief, or come from the examples:{listed}\n\
                 Write the whole text again. Cover the points of the brief, and nothing else: no other \
                 topic, story or claim, and nothing taken from the examples. Keep the voice. Write only \
                 the text itself."
            )));
            let next = generate(self.chat, &again, options)?;
            rewrites += 1;
            if next.is_empty() || share(&self.drifting_sentences(&next, brief, shown)?) >= share(&current) {
                break;
            }
            text = next;
        }
        Ok((text, rewrites))
    }

    /// The copy guard (ADR 0007 §1): while the draft shares a run of
    /// [`COPY_GUARD_RUN`] words or more with an example, ask the model to
    /// write it again, quoting the copied passage. Same model, seed and
    /// settings. A rewrite is kept only if it copies less; a draft that
    /// still copies is kept and stays flagged by the screens.
    fn guard_against_copying(
        &self,
        mut text: String,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        examples: &[(WritingSampleId, String)],
    ) -> Result<(String, u32), AppError> {
        let shown: Vec<&str> = examples.iter().map(|(_, t)| t.as_str()).collect();
        // Long shared runs, then near-copies (an example's sentences with a
        // word swapped): both are written again.
        let score = |t: &str| (near_copy_share(t, &shown), copying(t, &shown).0);
        let copied = |t: &str| {
            let (share, run) = score(t);
            run >= COPY_GUARD_RUN || share >= NEAR_COPY_SHARE
        };
        let mut rewrites = 0;
        while rewrites < MAX_COPY_REWRITES && copied(&text) {
            let mut passages = near_copied_passages(&text, &shown, 3);
            if let Some(run) = copied_passage(&text, &shown, COPY_GUARD_RUN)
                && !passages.iter().any(|p| p.contains(run.as_str()))
            {
                passages.insert(0, run);
            }
            let quoted: Vec<String> = passages.iter().map(|p| format!("\u{201c}{p}\u{201d}")).collect();
            let mut again = messages.to_vec();
            again.push(ChatMessage::assistant(text.clone()));
            again.push(ChatMessage::user(format!(
                "Your text follows the examples too closely, for instance:\n{}\n\
                 Write the whole text again from the brief. Keep the voice, but say everything in new \
                 sentences of your own: no sentence of an example, even with a word changed, and no \
                 saying or proverb from them. Use no fact from the examples. Write only the text itself.",
                quoted.join("\n")
            )));
            let next = generate(self.chat, &again, options)?;
            rewrites += 1;
            if next.is_empty() || score(&next) >= score(&text) {
                // The same request would give the same text again.
                break;
            }
            text = next;
        }
        Ok((text, rewrites))
    }

    fn examples(
        &self,
        label: StyleLabel,
        brief: &DraftBrief,
        scopes: &ScopeFilter,
    ) -> Result<Vec<(WritingSampleId, String)>, AppError> {
        // A full brief can be longer than an example query may be: the topic
        // and the first key points are enough to find examples.
        let query: String = brief.full_text().chars().take(MAX_QUERY_CHARS).collect();
        let found = FindStyleExamples {
            repo: self.samples,
            embedder: self.embedder,
            profile: self.profile,
        }
        .execute(&query, label, EXAMPLES_PER_DRAFT, scopes)?;
        let mut out = Vec::new();
        for e in found.examples {
            if let Some(r) = self.samples.get_sample(e.sample.id)? {
                out.push((r.sample.id, example_excerpt(&r.text, EXAMPLE_EXCERPT_WORDS)));
            }
        }
        Ok(out)
    }

    /// What arm C is told about the profile (owner decision 2026-11-17).
    ///
    /// Measured averages (sentence and paragraph length, emoji, exclamation
    /// and question rates) are not given to the model: in round 2 it read
    /// them as rules and wrote columns of even sentences. Openings and
    /// closings are offered as alternatives to pick from, phrases and tu/vous
    /// as habits. Hidden observations are left out. The owner's own wording
    /// is always kept, whatever the observation was.
    fn observations(&self, label: StyleLabel, scopes: &ScopeFilter) -> Result<Vec<String>, AppError> {
        let Some(profile) = GetStyleProfiles::new(self.samples, self.profile).one_in(label, scopes)? else {
            return Ok(Vec::new());
        };
        let quote = |t: &str| format!("\u{201c}{t}\u{201d}");
        let (mut lines, mut openings, mut closings, mut phrases) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let texts: Vec<String> = self
            .samples
            .eligible_samples(self.profile, label, scopes)?
            .into_iter()
            .map(|r| r.text)
            .collect();
        let names = |t: &str| names_someone(t) || names_someone_in(t, &texts);
        for o in &profile.observations {
            match &o.owner_override {
                Some(ObservationOverride::Hidden) => continue,
                Some(ObservationOverride::Corrected(text)) => {
                    lines.push(text.clone());
                    continue;
                }
                None => {}
            }
            match &o.observed {
                // A phrase or greeting that names someone ("as Poor Richard
                // says", "Hi Julie") is about a person, not a habit of style:
                // offered, it makes the model write as or to them.
                Observed::Opening { text, .. } | Observed::Phrase { text, .. } if names(text) => {}
                Observed::Opening { text, .. } => openings.push(quote(text)),
                Observed::Closing { text, .. } => closings.push(quote(text)),
                Observed::Phrase { text, .. } => phrases.push(quote(text)),
                Observed::Register { .. } => lines.push(prompt_wording(&o.observed)),
                // Measured averages: never in the prompt.
                Observed::SentenceLength { .. }
                | Observed::ParagraphLength { .. }
                | Observed::Emoji { .. }
                | Observed::Exclamations { .. }
                | Observed::Questions { .. } => {}
            }
        }
        if !openings.is_empty() {
            lines.push(format!(
                "Ways they often open (pick one, or none): {}.",
                openings.join(", ")
            ));
        }
        if !closings.is_empty() {
            lines.push(format!(
                "Ways they often sign off (pick one, or none): {}.",
                closings.join(", ")
            ));
        }
        if !phrases.is_empty() {
            lines.push(format!(
                "Expressions they often use, only where one fits naturally: {}.",
                phrases.join(", ")
            ));
        }
        Ok(lines)
    }

    fn messages(
        &self,
        arm: Arm,
        label: StyleLabel,
        format: DraftFormat,
        brief: &DraftBrief,
        examples: &[(WritingSampleId, String)],
        observations: &[String],
    ) -> Vec<ChatMessage> {
        let context = match label {
            StyleLabel::TextMessages => "a text message",
            StyleLabel::Conversations => "a conversational reply",
            StyleLabel::Essays => "an essay or a letter",
            StyleLabel::Professional => "a professional text (an email or a work post)",
            StyleLabel::Social => "a social media post",
            StyleLabel::Other => "a text",
        };
        let context = match format {
            DraftFormat::Any => context,
            DraftFormat::LinkedInPost => "a LinkedIn post",
        };
        let language = match brief.language() {
            Some(DraftLanguage::French) => "Write in French.",
            Some(DraftLanguage::English) => "Write in English.",
            None => "Write in the language of the brief.",
        };
        let gender = match self.gender {
            GrammaticalGender::Masculine => " In French, the writer uses masculine agreement for themself.",
            GrammaticalGender::Feminine => " In French, the writer uses feminine agreement for themself.",
            GrammaticalGender::Neutral => "",
        };
        let mut system = format!(
            "You write {context} in the first person, as the person who asked, from their brief. \
             {language}{gender} Write only the text itself: no title, no preface, no comment. \
             Cover the points of the brief and nothing else: add no other topic, story or claim. \
             Do not invent personal facts, names, numbers or events that are not in the brief."
        );
        if format == DraftFormat::LinkedInPost {
            // LinkedIn shows Markdown literally and caps posts.
            system.push_str(
                " Write plain text: no Markdown, no asterisks or # headings. Use short paragraphs. \
                 Stay under 3,000 characters. Use hashtags only if this person's examples do.",
            );
        }
        // Observations come before the examples, so the examples and the
        // rule against copying are the last thing the model reads.
        if arm == Arm::C && !observations.is_empty() {
            system.push_str(
                "\n\nHabits this person shows in this context, taken from their own writing. \
                 Use them only where they fit; they are not rules.",
            );
            for o in observations {
                system.push_str(&format!("\n- {o}"));
            }
        }
        let with_examples = arm.uses_examples() && !examples.is_empty();
        if with_examples {
            system.push_str(
                "\n\nBelow are excerpts of texts this person wrote in the same context (`[…]` marks a \
                 cut). They show the voice only: length, tone, punctuation, greetings and sign-offs.",
            );
            for (_, text) in examples {
                system.push_str(&format!("\n<example>\n{}\n</example>", text.trim()));
            }
            system.push_str(
                "\n\nThe examples are about other occasions. Their people, places, dates, amounts and \
                 events are not part of this text: use none of them. Write every sentence new. Never \
                 repeat a sentence, or more than a few words in a row, from an example, even with a word \
                 changed, and do not reuse their sayings. The writer is the person who asked: never \
                 name, quote or speak as anyone in the examples, such as a narrator or a pen name.",
            );
        }
        let mut user = format!("Topic: {}", brief.topic());
        if !brief.key_points().is_empty() {
            user.push_str("\nKey points:");
            for p in brief.key_points() {
                user.push_str(&format!("\n- {p}"));
            }
        }
        if with_examples {
            user.push_str(
                "\n\nSay only this, in new sentences: take the voice of the examples, not their topics, words or facts.",
            );
        }
        vec![ChatMessage::system(system), ChatMessage::user(user)]
    }
}

// ---------- blind trials ----------

pub struct CreateTrial<'a> {
    pub deps: StyleEvalDeps<'a>,
    pub drafting: DraftInStyle<'a>,
}

impl CreateTrial<'_> {
    /// Write the three drafts for a test sample, screen them and store them
    /// in a hidden random order.
    pub fn execute(&self, sample: WritingSampleId) -> Result<TrialId, AppError> {
        let case = self.deps.eval.get_test_case(sample)?.ok_or(AppError::NotFound)?;
        let record = self.deps.samples.get_sample(sample)?.ok_or(AppError::NotFound)?;
        let label = record
            .sample
            .label
            .ok_or(DomainError::InvalidBrief("the test sample has no context label"))?;
        let random = self.deps.ids.new_id().as_u128();
        let id = TrialId::from_uuid(self.deps.ids.new_id());
        let seed = (random >> 64) as u32;
        // The profile and examples exclude every test sample (repository rule).
        // Drafted in the test sample's own profile.
        let voice = record.sample.profile;
        let drafting = DraftInStyle {
            profile: voice,
            ..self.drafting
        };
        let profile = self
            .deps
            .samples
            .eligible_samples(voice, label, &ScopeFilter::all())?;
        let profile_texts: Vec<&str> = profile.iter().map(|r| r.text.as_str()).collect();

        let mut drafts = Vec::new();
        for arm in Arm::ALL {
            let d = drafting.draft(arm, label, &case.brief, seed)?;
            let example_texts: Vec<&str> = d.examples.iter().map(|(_, t)| t.as_str()).collect();
            drafts.push(TrialDraft {
                arm,
                screening: Screening {
                    rewrites: d.rewrites,
                    drift_rewrites: d.drift_rewrites,
                    borrowed: d.borrowed,
                    ..screen(&d.text, &case.brief, &example_texts, &profile_texts)
                },
                example_ids: d.examples.iter().map(|(id, _)| *id).collect(),
                text: Some(d.text),
                judgment: None,
            });
        }
        let trial = Trial {
            id,
            sample_id: sample,
            label,
            model_id: self.drafting.chat.model_id().to_owned(),
            seed,
            order: ArmOrder::from_random(random),
            created_at: self.deps.clock.now(),
            judged_at: None,
            drafts,
        };
        let saved = self.deps.eval.save_trial(&trial);
        self.deps
            .audit("style.trial.create", id.to_string(), saved.is_ok());
        saved?;
        Ok(id)
    }
}

/// What the blind screen shows: no arm anywhere.
#[derive(Debug, Clone, PartialEq)]
pub struct BlindTrialView {
    pub id: TrialId,
    pub sample: WritingSampleView,
    pub original: String,
    pub brief: Option<DraftBrief>,
    /// Draft texts by position; empty once judged (they are erased).
    pub drafts: Vec<String>,
    pub judged: bool,
}

pub struct GetBlindTrial<'a> {
    pub samples: &'a dyn StyleRepository,
    pub eval: &'a dyn StyleEvalRepository,
}

impl GetBlindTrial<'_> {
    pub fn execute(&self, id: TrialId) -> Result<BlindTrialView, AppError> {
        let trial = self.eval.get_trial(id)?.ok_or(AppError::NotFound)?;
        let detail = GetWritingSample::new(self.samples).execute(trial.sample_id)?;
        let drafts = if trial.judged_at.is_some() {
            Vec::new()
        } else {
            (0..3)
                .map(|pos| {
                    let arm = trial.order.arm_at(pos).expect("three positions");
                    trial
                        .drafts
                        .iter()
                        .find(|d| d.arm == arm)
                        .and_then(|d| d.text.clone())
                        .unwrap_or_default()
                })
                .collect()
        };
        Ok(BlindTrialView {
            id,
            sample: detail.sample,
            original: detail.text,
            brief: self.eval.get_test_case(trial.sample_id)?.map(|c| c.brief),
            drafts,
            judged: trial.judged_at.is_some(),
        })
    }
}

/// The owner's judgment as entered on the blind screen.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgmentInput {
    pub best_position: usize,
    pub ratings: [u8; 3],
    /// Position, edited text (never stored) and seconds spent editing.
    pub edit: Option<(usize, String, u32)>,
}

pub struct JudgeTrial<'a> {
    pub deps: StyleEvalDeps<'a>,
}

impl JudgeTrial<'_> {
    /// Record the judgment. Draft texts are erased; the edited text is only
    /// used to measure the edit.
    pub fn execute(&self, id: TrialId, input: &JudgmentInput) -> Result<(), AppError> {
        let trial = self.deps.eval.get_trial(id)?.ok_or(AppError::NotFound)?;
        if trial.judged_at.is_some() {
            return Err(DomainError::InvalidJudgment("this trial was already judged").into());
        }
        let edit: Option<(usize, EditStats)> = match &input.edit {
            None => None,
            Some((pos, edited, seconds)) => {
                let arm = trial
                    .order
                    .arm_at(*pos)
                    .ok_or(DomainError::InvalidJudgment("the edited draft does not exist"))?;
                let draft = trial
                    .drafts
                    .iter()
                    .find(|d| d.arm == arm)
                    .and_then(|d| d.text.as_deref())
                    .unwrap_or_default();
                Some((*pos, edit_stats(draft, edited, *seconds)))
            }
        };
        let judgment = BlindJudgment {
            best_position: input.best_position,
            ratings: input.ratings,
            edit,
        };
        let arms = judgment.to_arms(trial.order)?;
        let recorded = self.deps.eval.record_judgment(id, &arms, self.deps.clock.now())?;
        self.deps.audit("style.trial.judge", id.to_string(), recorded);
        if recorded { Ok(()) } else { Err(AppError::NotFound) }
    }
}

pub struct StyleTestResults<'a> {
    pub eval: &'a dyn StyleEvalRepository,
}

impl StyleTestResults<'_> {
    /// Results of every context that has at least one trial.
    pub fn execute(&self) -> Result<Vec<ContextResults>, AppError> {
        let mut out = Vec::new();
        for label in StyleLabel::ALL {
            let trials = self.eval.list_trials(label)?;
            if !trials.is_empty() {
                out.push(summarize(label, &trials));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::privacy::Authorship;
    use pai_domain::style::SampleOrigin;

    use super::*;
    use crate::ports::{ChatRole, StyleEvalRepository};
    use crate::style::{ImportWritingSamples, SampleUpload, StyleDeps};
    use crate::testing::{
        FakeChat, FakeEmbedder, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds,
    };

    struct World {
        repo: InMemoryLibrary,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
    }

    impl World {
        fn new() -> Self {
            Self {
                repo: InMemoryLibrary::default(),
                clock: FixedClock::new(1_794_909_600_000, 60),
                ids: SequentialIds::default(),
                audit: RecordingAudit::default(),
            }
        }

        fn deps(&self) -> StyleEvalDeps<'_> {
            StyleEvalDeps {
                samples: &self.repo,
                eval: &self.repo,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            }
        }

        fn import(
            &self,
            texts: &[&str],
            authorship: Authorship,
            label: Option<StyleLabel>,
        ) -> Vec<WritingSampleId> {
            let uploads: Vec<_> = texts
                .iter()
                .map(|t| SampleUpload {
                    origin: SampleOrigin::Pasted,
                    title: None,
                    text: (*t).into(),
                    written_at: None,
                })
                .collect();
            ImportWritingSamples::new(StyleDeps {
                repo: &self.repo,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            })
            .execute(WritingProfileId::DEFAULT, &uploads, authorship, label)
            .unwrap()
            .imported
            .into_iter()
            .map(|v| v.id)
            .collect()
        }

        fn mark_test(&self, sample: WritingSampleId, topic: &str) {
            SetTestCase { deps: self.deps() }
                .execute(
                    sample,
                    DraftBrief::new(topic, &["un point".into()], Some(DraftLanguage::French)).unwrap(),
                    BriefSource::Owner,
                )
                .unwrap();
        }
    }

    const SOCIAL: Option<StyleLabel> = Some(StyleLabel::Social);
    const HELD_OUT: &str = "SECRET-ORIGINAL Salut ! Lancement réussi, merci à tous !";

    fn social_world() -> (World, WritingSampleId) {
        let w = World::new();
        let ids = w.import(
            &[
                HELD_OUT,
                "Salut ! Le lancement de la v1 était fou. Merci !",
                "Salut ! Petite pause café avec l'équipe.",
            ],
            Authorship::User,
            SOCIAL,
        );
        w.import(
            &["THIRD-PARTY lancement chez un concurrent"],
            Authorship::ThirdParty,
            SOCIAL,
        );
        w.mark_test(ids[0], "Annoncer le lancement de la v2");
        (w, ids[0])
    }

    fn prompts_text(m: &[ChatMessage]) -> String {
        m.iter()
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn arms_differ_only_in_examples_and_observations_and_never_leak_the_test_sample() {
        let (w, _) = social_world();
        let chat = FakeChat::replying("Salut ! La v2 est en ligne !");
        let drafting = DraftInStyle {
            samples: &w.repo,
            embedder: None,
            chat: &chat,
            gender: GrammaticalGender::Masculine,
            profile: WritingProfileId::DEFAULT,
        };
        let brief =
            DraftBrief::new("Annoncer le lancement de la v2", &[], Some(DraftLanguage::French)).unwrap();

        let a = drafting.draft(Arm::A, StyleLabel::Social, &brief, 7).unwrap();
        let pa = prompts_text(&chat.last_prompt());
        assert!(a.examples.is_empty());
        assert!(!pa.contains("<example>") && !pa.contains("Habits this person shows"));
        assert!(pa.contains("Topic: Annoncer le lancement de la v2"));
        assert!(pa.contains("masculine"));

        let b = drafting.draft(Arm::B, StyleLabel::Social, &brief, 7).unwrap();
        let pb = prompts_text(&chat.last_prompt());
        assert_eq!(b.examples.len(), 2, "the two non-test owner samples");
        assert!(pb.contains("<example>") && !pb.contains("Habits this person shows"));

        drafting.draft(Arm::C, StyleLabel::Social, &brief, 7).unwrap();
        let pc = prompts_text(&chat.last_prompt());
        assert!(pc.contains("<example>") && pc.contains("Habits this person shows"));
        assert!(pc.contains("Ways they often open (pick one, or none): \u{201c}salut\u{201d}"));
        assert!(!pc.contains("average"), "no measured averages in arm C");
        assert!(
            pc.find("Habits this person shows").unwrap() < pc.find("<example>").unwrap(),
            "the examples and the rule against copying come last"
        );
        assert!(pc.contains("they are not rules"));
        for p in [&pb, &pc] {
            assert!(p.contains("Write every sentence new") && p.contains("not their topics, words or facts"));
        }
        assert!(!pa.contains("examples"), "arm A hears nothing about examples");
        for p in [&pa, &pb, &pc] {
            assert!(
                p.contains("Cover the points of the brief and nothing else"),
                "every arm"
            );
        }

        for p in [&pa, &pb, &pc] {
            assert!(
                !p.contains("SECRET-ORIGINAL"),
                "the test sample never reaches a drafting prompt"
            );
            assert!(
                !p.contains("THIRD-PARTY"),
                "third-party writing is never an example"
            );
        }
        assert_eq!(chat.last_prompt()[0].role, ChatRole::System);
    }

    const LONG_SAMPLE: &str = "Salut ! Hier nous avons enfin terminé la grande migration de la base \
        après trois semaines de travail acharné avec toute l'équipe. Merci !";

    fn long_world() -> World {
        let w = World::new();
        w.import(&[LONG_SAMPLE], Authorship::User, SOCIAL);
        w
    }

    fn drafting<'a>(w: &'a World, chat: &'a FakeChat) -> DraftInStyle<'a> {
        DraftInStyle {
            samples: &w.repo,
            embedder: None,
            chat,
            gender: GrammaticalGender::Neutral,
            profile: WritingProfileId::DEFAULT,
        }
    }

    #[test]
    fn the_meaning_check_catches_example_sentences_that_share_words_with_the_brief() {
        let w = World::new();
        w.import(
            &[
                "Ma grand-mère gardait des abeilles dans une ferme sur la côte. Les abeilles de la ferme \
               donnaient du miel chaque été, et toute la côte venait en acheter.",
            ],
            Authorship::User,
            SOCIAL,
        );
        let brief = DraftBrief::new(
            "Lancement de la version deux de l'application",
            &["Remercier l'équipe pour le lancement".into()],
            None,
        )
        .unwrap();
        let model = FakeEmbedder::with_synonyms(&[
            &[
                "lancement",
                "version",
                "application",
                "equipe",
                "remercier",
                "merci",
            ],
            &["abeille", "ferme", "cote", "miel", "grand"],
        ]);
        // Both borrowed sentences contain a brief word ("équipe"), so the
        // word-overlap check alone sees nothing off the brief.
        let stitched = "La version deux de l'application est lancée ce matin. \
                        Comme les abeilles de la ferme sur la côte, notre équipe a fait du miel. \
                        Les abeilles et la ferme de la côte inspirent toute l'équipe chaque été.";
        let clean = "La version deux de l'application est lancée ce matin. Merci à toute l'équipe pour ce lancement réussi.";
        assert!(
            off_brief_sentences(stitched, &brief).0.is_empty(),
            "invisible to the word check"
        );

        let chat = FakeChat::replying_in_turn(&[stitched, clean]);
        let d = DraftInStyle {
            samples: &w.repo,
            embedder: Some(&model),
            chat: &chat,
            gender: GrammaticalGender::Neutral,
            profile: WritingProfileId::DEFAULT,
        }
        .draft(Arm::B, StyleLabel::Social, &brief, 7)
        .unwrap();
        assert_eq!((d.text.as_str(), d.drift_rewrites), (clean, 1));
        assert_eq!(d.borrowed, Some(0.0));
        let prompt = chat.last_prompt();
        assert!(prompt[3].content.contains("come from the examples"));
        assert!(prompt[3].content.contains("Comme les abeilles de la ferme"));

        let scores = sentence_meaning(&model, stitched, &brief, &[d.examples[0].1.as_str()]).unwrap();
        let flags: Vec<bool> = scores.iter().map(SentenceMeaning::borrowed).collect();
        assert_eq!(flags, [false, true, true]);

        // Without an embedding model the draft is kept, and nothing is measured.
        let chat = FakeChat::replying(stitched);
        let d = drafting(&w, &chat)
            .draft(Arm::B, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!((d.drift_rewrites, d.borrowed), (0, None));
    }

    #[test]
    fn the_drift_guard_has_a_drifting_draft_written_again_in_every_arm() {
        let w = long_world();
        let brief = DraftBrief::new(
            "Launch of version two of the app",
            &["Thank the team for the launch".into()],
            None,
        )
        .unwrap();
        let drifting = "Version two of the app launched this morning. \
                        My grandmother kept bees on a hillside farm near the coast. \
                        The summer storms there were famous across the whole valley.";
        let on_brief =
            "Version two of the app launched this morning. Thank you to the whole team for this launch.";
        for arm in [Arm::A, Arm::C] {
            let chat = FakeChat::replying_in_turn(&[drifting, on_brief]);
            let d = drafting(&w, &chat)
                .draft(arm, StyleLabel::Social, &brief, 7)
                .unwrap();
            assert_eq!((d.text.as_str(), d.drift_rewrites), (on_brief, 1), "{arm:?}");
            let prompt = chat.last_prompt();
            assert_eq!(prompt[2].content, drifting);
            assert!(prompt[3].content.contains("not about the brief"));
            assert!(
                prompt[3].content.contains("My grandmother kept bees"),
                "off sentences are quoted"
            );
            assert!(
                !prompt[3].content.contains("launched this morning"),
                "on-brief ones are not"
            );
        }

        // A rewrite that drifts as much is not kept, and there is only one try.
        let chat = FakeChat::replying_in_turn(&[drifting, drifting, on_brief]);
        let d = drafting(&w, &chat)
            .draft(Arm::A, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!((d.text.as_str(), d.drift_rewrites), (drifting, 1));

        // An on-brief draft is left alone.
        let chat = FakeChat::replying(on_brief);
        let d = drafting(&w, &chat)
            .draft(Arm::A, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!(d.drift_rewrites, 0);
        assert_eq!(chat.last_prompt().len(), 2);
    }

    #[test]
    fn the_copy_guard_has_a_copying_draft_written_again() {
        let w = long_world();
        let brief = DraftBrief::new("Annoncer la v2", &[], None).unwrap();
        let copied = "Coucou. Hier nous avons enfin terminé la grande migration de la base après trois \
                      semaines de travail acharné, et voici la v2.";
        let chat = FakeChat::replying_in_turn(&[copied, "Coucou ! La v2 est sortie ce matin."]);
        let d = drafting(&w, &chat)
            .draft(Arm::B, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!(d.text, "Coucou ! La v2 est sortie ce matin.");
        assert_eq!(d.rewrites, 1);
        let prompt = chat.last_prompt();
        assert_eq!(
            prompt.iter().map(|m| m.role).collect::<Vec<_>>(),
            [
                ChatRole::System,
                ChatRole::User,
                ChatRole::Assistant,
                ChatRole::User
            ]
        );
        assert_eq!(prompt[2].content, copied);
        assert!(
            prompt[3]
                .content
                .contains("Hier nous avons enfin terminé la grande migration"),
            "the copied passage is quoted back"
        );

        // Arm A has no examples: nothing to guard.
        let chat = FakeChat::replying(copied);
        let a = drafting(&w, &chat)
            .draft(Arm::A, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!((a.text.as_str(), a.rewrites), (copied, 0));
        assert_eq!(chat.last_prompt().len(), 2);
    }

    #[test]
    fn the_copy_guard_keeps_the_least_copied_draft_and_stops() {
        let w = long_world();
        let brief = DraftBrief::new("Annoncer la v2", &[], None).unwrap();
        let run_18 = "Hier nous avons enfin terminé la grande migration de la base après trois semaines \
                      de travail acharné avec";
        let run_14 =
            "Hier nous avons enfin terminé la grande migration de la base après trois semaines, ouf.";
        let run_12 = "Bref, nous avons enfin terminé la grande migration de la base après trois, voilà.";

        // A rewrite that copies as much is dropped, and the guard stops.
        let chat = FakeChat::replying_in_turn(&[run_14, run_18, "jamais demandé"]);
        let d = drafting(&w, &chat)
            .draft(Arm::C, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!((d.text.as_str(), d.rewrites), (run_14, 1));

        // Each rewrite copies less but still too much: two rewrites at most,
        // and the draft is kept (the screens flag it).
        let chat = FakeChat::replying_in_turn(&[run_18, run_14, run_12, "jamais demandé"]);
        let d = drafting(&w, &chat)
            .draft(Arm::B, StyleLabel::Social, &brief, 7)
            .unwrap();
        assert_eq!((d.text.as_str(), d.rewrites), (run_12, 2));
    }

    #[test]
    fn examples_reach_the_prompt_as_excerpts_and_copying_is_screened_against_them() {
        let w = World::new();
        let body = "Nous avons beaucoup travaillé cette semaine sur le projet. ".repeat(30);
        let long = format!("Salut à tous !\n\n{body}\n\nMOT-DU-MILIEU {body}\n\nÀ bientôt,\n\nMarc");
        w.import(&[&long], Authorship::User, SOCIAL);
        let chat = FakeChat::replying("ok");
        let brief = DraftBrief::new("Le projet", &[], None).unwrap();
        let d = drafting(&w, &chat)
            .draft(Arm::B, StyleLabel::Social, &brief, 1)
            .unwrap();
        let p = prompts_text(&chat.last_prompt());
        assert!(p.contains("Salut à tous !") && p.contains("[…]") && p.contains("À bientôt,"));
        assert!(
            !p.contains("MOT-DU-MILIEU"),
            "the middle of a long example is cut"
        );
        assert!(!d.examples[0].1.contains("MOT-DU-MILIEU"));
        assert!(d.examples[0].1.split_whitespace().count() <= EXAMPLE_EXCERPT_WORDS + 10);
    }

    #[test]
    fn a_brief_longer_than_an_example_query_still_gets_examples() {
        let w = long_world();
        let points = vec!["é".repeat(300); 8];
        let brief = DraftBrief::new("Annoncer la v2", &points, None).unwrap();
        let chat = FakeChat::replying("ok");
        let d = drafting(&w, &chat)
            .draft(Arm::B, StyleLabel::Social, &brief, 1)
            .unwrap();
        assert_eq!(d.examples.len(), 1);
    }

    #[test]
    fn a_draft_that_keeps_copying_is_written_again_without_that_example() {
        let w = World::new();
        let copied = "Hier nous avons enfin terminé la grande migration de la base après trois semaines.";
        w.import(
            &[copied, "Salut ! Petite pause café avec l'équipe."],
            Authorship::User,
            SOCIAL,
        );
        // The first draft copies; the guard's rewrite is no better; the
        // draft without the copied example is new.
        let chat = FakeChat::replying_in_turn(&[copied, copied, "La migration de la base est finie, enfin."]);
        let brief = DraftBrief::new("La grande migration de la base", &[], None).unwrap();
        let d = drafting(&w, &chat)
            .draft(Arm::B, StyleLabel::Social, &brief, 1)
            .unwrap();
        assert_eq!(d.text, "La migration de la base est finie, enfin.");
        assert_eq!(d.examples.len(), 1);
        assert!(!d.examples[0].1.contains("migration"));
        assert!(!prompts_text(&chat.last_prompt()).contains("trois semaines"));
        assert_eq!(d.rewrites, 2, "one guard rewrite, one redraft");
    }

    #[test]
    fn habits_that_name_someone_are_not_offered() {
        assert!(names_someone("as Poor Richard says"));
        assert!(names_someone("Hi Julie,"));
        assert!(!names_someone("Hello everyone,"));
        assert!(!names_someone("as I said"));
        assert!(!names_someone("Salut à tous !"));
        let texts = ["Lost time is never found again, as Poor Richard says.".to_owned()];
        assert!(names_someone_in("as poor richard says", &texts));
        assert!(names_someone_in("Poor Richard", &texts));
        assert!(!names_someone_in("lost time is", &texts));
        assert!(!names_someone_in("so it is", &["Rain. So it is.".to_owned()]));
        assert!(!names_someone_in(
            "as poor richard says",
            &["as poor richard says".to_owned()]
        ));
    }

    #[test]
    fn a_trial_records_copy_guard_rewrites() {
        let w = long_world();
        let held = w.import(&["Salut ! La v2 arrive. Merci !"], Authorship::User, SOCIAL)[0];
        w.mark_test(held, "Annoncer la v2");
        let copied = "Hier nous avons enfin terminé la grande migration de la base après trois semaines.";
        // A, then B (copies, rewritten once), then C.
        let chat = FakeChat::replying_in_turn(&["Texte A.", copied, "Texte B neuf.", "Texte C."]);
        let id = CreateTrial {
            deps: w.deps(),
            drafting: drafting(&w, &chat),
        }
        .execute(held)
        .unwrap();
        let trial = w.repo.get_trial(id).unwrap().unwrap();
        let rewrites: Vec<u32> = trial.drafts.iter().map(|d| d.screening.rewrites).collect();
        assert_eq!(rewrites, [0, 1, 0]);
        assert_eq!(trial.drafts[1].text.as_deref(), Some("Texte B neuf."));
        assert_eq!(trial.drafts[1].screening.longest_copy, 0);
    }

    #[test]
    fn arm_c_skips_hidden_observations_and_uses_corrections() {
        let (w, _) = social_world();
        let profile = GetStyleProfiles::new(&w.repo, WritingProfileId::DEFAULT)
            .one(StyleLabel::Social)
            .unwrap()
            .unwrap();
        let opening = profile
            .observations
            .iter()
            .find(|o| matches!(o.observed, pai_domain::style_profile::Observed::Opening { .. }))
            .unwrap()
            .key
            .clone();
        let sentence = profile.observations[0].key.clone();
        let set = |key, value| {
            crate::style_profile::SetObservationOverride {
                repo: &w.repo,
                clock: &w.clock,
                audit: &w.audit,
            }
            .execute(StyleLabel::Social, key, Some(value))
            .unwrap();
        };
        set(&opening, ObservationOverride::Hidden);
        set(
            &sentence,
            ObservationOverride::Corrected("Phrases très courtes.".into()),
        );
        let chat = FakeChat::replying("ok");
        let drafting = DraftInStyle {
            samples: &w.repo,
            embedder: None,
            chat: &chat,
            gender: GrammaticalGender::Neutral,
            profile: WritingProfileId::DEFAULT,
        };
        let brief = DraftBrief::new("x", &[], None).unwrap();
        drafting.draft(Arm::C, StyleLabel::Social, &brief, 1).unwrap();
        let p = prompts_text(&chat.last_prompt());
        assert!(p.contains("- Phrases très courtes."));
        assert!(!p.contains("Ways they often open"), "hidden");
        assert!(!p.contains("Sentences average"));
    }

    #[test]
    fn a_trial_is_blind_screened_judged_and_then_forgotten() {
        let (w, sample) = social_world();
        let chat = FakeChat::replying_in_turn(&[
            "<think>hmm</think>Draft A plain.",
            // One short copied run in a long draft: under the copy guard's
            // thresholds, so it is kept and the screening flags it.
            "Salut ! Le lancement de la v1 était fou. Merci à Julie ! Aujourd'hui nous annonçons la v2, \
             plus rapide, plus simple et pensée pour vos retours de ces derniers mois. La v2 revoit chaque \
             écran et chaque bouton testé avec vous pendant le lancement. Avec la v2, la synchronisation \
             tient enfin ses promesses sur tous vos appareils. Essayez la v2 dès ce soir et dites-nous ce \
             que vous pensez de ce lancement.",
            "Salut ! La v2 est là. Merci !",
        ]);
        let trial_id = CreateTrial {
            deps: w.deps(),
            drafting: DraftInStyle {
                samples: &w.repo,
                embedder: None,
                chat: &chat,
                gender: GrammaticalGender::Masculine,
                profile: WritingProfileId::DEFAULT,
            },
        }
        .execute(sample)
        .unwrap();

        let trial = w.repo.get_trial(trial_id).unwrap().unwrap();
        let by_arm = |arm| trial.drafts.iter().find(|d| d.arm == arm).unwrap();
        assert_eq!(
            by_arm(Arm::A).text.as_deref(),
            Some("Draft A plain."),
            "reasoning stripped"
        );
        assert!(by_arm(Arm::A).example_ids.is_empty());
        assert_eq!(by_arm(Arm::B).example_ids.len(), 2);
        assert!(by_arm(Arm::B).screening.longest_copy >= 8, "B copied an example");
        assert!(
            by_arm(Arm::B).screening.unsupported >= 1,
            "Julie is not in the brief"
        );
        assert!(by_arm(Arm::A).screening.profile_distance.is_some());

        let view = GetBlindTrial {
            samples: &w.repo,
            eval: &w.repo,
        }
        .execute(trial_id)
        .unwrap();
        assert!(view.original.starts_with("SECRET-ORIGINAL"));
        assert_eq!(view.drafts.len(), 3);
        let pos_c = trial.order.position_of(Arm::C);
        assert_eq!(view.drafts[pos_c], "Salut ! La v2 est là. Merci !");

        let cases = ListTestCases {
            samples: &w.repo,
            eval: &w.repo,
        }
        .execute(StyleLabel::Social)
        .unwrap();
        assert_eq!((cases[0].trials, cases[0].pending_trial), (1, Some(trial_id)));

        let mut ratings = [2, 2, 2];
        ratings[pos_c] = 5;
        JudgeTrial { deps: w.deps() }
            .execute(
                trial_id,
                &JudgmentInput {
                    best_position: pos_c,
                    ratings,
                    edit: Some((pos_c, "Salut ! La v2 est enfin là. Merci !".into(), 20)),
                },
            )
            .unwrap();
        let judged = w.repo.get_trial(trial_id).unwrap().unwrap();
        assert!(judged.drafts.iter().all(|d| d.text.is_none()));
        let c = judged
            .drafts
            .iter()
            .find(|d| d.arm == Arm::C)
            .unwrap()
            .judgment
            .unwrap();
        assert!(c.best);
        assert_eq!(c.rating, 5);
        assert_eq!(c.edit.map(|e| (e.words, e.seconds)), Some((1, 20)));

        assert!(matches!(
            JudgeTrial { deps: w.deps() }.execute(
                trial_id,
                &JudgmentInput {
                    best_position: 0,
                    ratings: [1, 1, 1],
                    edit: None
                }
            ),
            Err(AppError::InvalidInput(_))
        ));

        let results = StyleTestResults { eval: &w.repo }.execute().unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].n, 1);
        assert!(results[0].too_few);
        assert_eq!(results[0].arms[2].wins, 1);

        let ops: Vec<_> = w.audit.events().iter().map(|e| e.operation).collect();
        assert!(ops.contains(&"style.trial.create") && ops.contains(&"style.trial.judge"));
        assert!(
            w.audit
                .events()
                .iter()
                .all(|e| !e.target.contains("Salut") && !e.target.contains("lancement"))
        );
    }

    #[test]
    fn only_labelled_owner_samples_can_be_test_samples() {
        let w = World::new();
        let theirs = w.import(&["pas à moi"], Authorship::ThirdParty, SOCIAL)[0];
        let unlabelled = w.import(&["à moi sans label"], Authorship::User, None)[0];
        let brief = DraftBrief::new("x", &[], None).unwrap();
        for id in [theirs, unlabelled] {
            assert!(matches!(
                SetTestCase { deps: w.deps() }.execute(id, brief.clone(), BriefSource::Owner),
                Err(AppError::InvalidInput(_))
            ));
        }
        let mine = w.import(&["à moi"], Authorship::User, SOCIAL)[0];
        SetTestCase { deps: w.deps() }
            .execute(mine, brief, BriefSource::Owner)
            .unwrap();
        RemoveTestCase { deps: w.deps() }.execute(mine).unwrap();
        assert_eq!(
            RemoveTestCase { deps: w.deps() }.execute(mine),
            Err(AppError::NotFound)
        );
    }

    #[test]
    fn propose_brief_reads_the_original_and_parses_the_reply() {
        let (w, sample) = social_world();
        let chat = FakeChat::replying("Topic: Annoncer un lancement\n- remercier l'équipe");
        let brief = ProposeBrief {
            samples: &w.repo,
            chat: &chat,
        }
        .execute(sample, Some(DraftLanguage::French))
        .unwrap();
        assert_eq!(brief.topic(), "Annoncer un lancement");
        assert_eq!(brief.key_points(), ["remercier l'équipe"]);
        let prompt = prompts_text(&chat.last_prompt());
        assert!(prompt.contains("SECRET-ORIGINAL"));
        assert!(
            prompt.contains("name the joke as a joke")
                && prompt.contains("whether the writer says it is true"),
            "the proposal separates what happened from jokes and reported claims"
        );
        assert!(
            w.repo.get_test_case(sample).unwrap().is_some(),
            "proposing does not change the saved brief"
        );
    }

    #[test]
    fn the_in_memory_fake_honours_the_style_eval_contract() {
        crate::testing::contract::style_eval_repository(InMemoryLibrary::default);
    }
}
