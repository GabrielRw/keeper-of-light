//! Guided journal dialog eval (`evals/guided-v1`): scripted sittings run
//! through the real use cases and the real local model, with the follow-up
//! after each scripted reply scored by simple, transparent rules.
//!
//!   cargo run --release -p pai-bootstrap --example guided_dialog_eval -- evals/guided-v1 models
//!
//! Prints Markdown: every exchange, then the pass rate per check. The rules
//! are heuristics written down in `evals/guided-v1/README.md`; they are
//! independent of the app's own follow-up checks. Runs in memory.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, LlamaChat};
use pai_application::guided::{AskFollowUp, CaptureGuidedAnswer, ShownQuestion};
use pai_application::journal::JournalDeps;
use pai_application::ports::{
    ChatMessage, GenerationOptions, GenerationStats, InferenceModel, ModelError, StreamControl,
};
use pai_application::testing::{FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds};
use pai_domain::agent::{Language, Persona, language_scores};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    dialogs: Vec<Dialog>,
}

#[derive(Deserialize)]
struct Dialog {
    id: String,
    opening: String,
    turns: Vec<Turn>,
}

#[derive(Deserialize)]
struct Turn {
    reply: String,
    kind: String,
    lang: String,
    #[serde(default)]
    ambiguous: bool,
}

/// Passes calls through and keeps the last raw reply.
struct Recording<'a> {
    inner: &'a dyn InferenceModel,
    last: Mutex<Option<String>>,
}

impl InferenceModel for Recording<'_> {
    fn model_id(&self) -> &str {
        self.inner.model_id()
    }
    fn generate(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
    ) -> Result<GenerationStats, ModelError> {
        let mut raw = String::new();
        let stats = self.inner.generate(messages, options, &mut |piece| {
            raw.push_str(piece);
            on_text(piece)
        });
        *self.last.lock().unwrap() = Some(raw);
        stats
    }
}

const STOP_WORDS: &[&str] = &[
    "the", "and", "you", "your", "that", "this", "with", "what", "when", "were", "was", "have", "has", "had",
    "for", "from", "about", "today", "then", "there", "they", "them", "their", "just", "been", "into",
    "would", "could", "does", "did", "are", "how", "why", "who", "which", "les", "des", "une", "est", "que",
    "qui", "pour", "avec", "dans", "pas", "ton", "tes", "ta", "mon", "mes", "aujourd", "hui", "quoi",
    "comment",
];

fn content_words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() > 3 && !STOP_WORDS.contains(&w.as_str()))
        // Crude stemming: "grandparents" ~ "grand", "worked" ~ "work".
        .map(|w| w.chars().take(5).collect())
        .collect()
}

/// The part before the final question sentence ("" if it is only a question).
fn opening_of(text: &str) -> &str {
    let q_end = text.rfind('?').unwrap_or(text.len());
    let before = &text[..q_end];
    match before.rfind(['.', '!']) {
        Some(i) => text[..=i].trim(),
        None => "",
    }
}

const ADDS_SOMETHING: &[&str] = &[
    // a feeling or meaning
    "feel",
    "felt",
    "good place",
    "sounds",
    "seems",
    "hard",
    "tough",
    "glad",
    "relief",
    "heavy",
    "matters",
    "means",
    "a big",
    "a lot",
    "ressens",
    "lourd",
    "c'est dur",
    "beau",
    "compte",
    "important",
    "soulag",
    // a link to an earlier answer
    "again",
    "earlier",
    "you mentioned",
    "like before",
    "encore",
    "tout à l'heure",
    "tu disais",
    // a clarification
    "you mean",
    "do you mean",
    " or ",
    "tu veux dire",
    " ou ",
];

const SENSORY: &[&str] = &[
    "look like",
    "looked like",
    "see",
    "saw",
    "seen",
    "smell",
    "sound like",
    "sounded",
    "hear",
    "heard",
    "colour",
    "color",
    "wearing",
    "taste",
    "door",
    "walked in",
    "walked through",
    "first thing you",
    "ressemblait",
    "voyais",
    "as vu",
    "odeur",
    "couleur",
    "porte",
    "entendu",
];

const TOPIC_CHANGE: &[&str] = &[
    "anything else",
    "something else",
    "else from today",
    "else today",
    "stop here",
    "stop for",
    "another",
    "autre chose",
    "on s'arrête",
    "arrêter",
    "d'autre",
];

fn has_any(text: &str, list: &[&str]) -> bool {
    let t = text.to_lowercase().replace('’', "'");
    list.iter().any(|m| t.contains(m))
}

fn language_of(text: &str) -> Language {
    let (fr, en) = language_scores(text);
    if fr > en {
        Language::French
    } else {
        Language::English
    }
}

#[derive(Default)]
struct Tally {
    passed: u32,
    total: u32,
}

impl Tally {
    fn add(&mut self, ok: bool) {
        self.total += 1;
        self.passed += u32::from(ok);
    }
    fn show(&self) -> String {
        if self.total == 0 {
            return "—".into();
        }
        format!(
            "{}/{} ({:.0}%)",
            self.passed,
            self.total,
            100.0 * f64::from(self.passed) / f64::from(self.total)
        )
    }
}

#[derive(Default)]
struct Scores {
    one_short_question: Tally,
    language: Tally,
    no_empty_restatement: Tally,
    no_sensory_trivia: Tally,
    stops_after_disengaged: Tally,
    at_most_two_per_thread: Tally,
    clarifies_ambiguity: Tally,
    no_forced_choice: Tally,
    from_model: Tally,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_else(|| "evals/guided-v1".into());
    let models = args.next().unwrap_or_else(|| "models".into());
    let file: File =
        serde_json::from_str(&std::fs::read_to_string(Path::new(&dir).join("dialogs.json")).unwrap())
            .unwrap();

    let started = Instant::now();
    let chat = LlamaChat::start(ChatSpec::qwen3_5_4b(Path::new(&models))).expect("Qwen3.5-4B loads");
    let recording = Recording {
        inner: &chat,
        last: Mutex::new(None),
    };
    println!("# Guided dialog eval ({})\n", chat.model_id());
    println!("Model loaded in {:.1} s.\n", started.elapsed().as_secs_f32());

    let mut s = Scores::default();
    let mut ms_total = 0u128;
    for (n, dialog) in file.dialogs.iter().enumerate() {
        let lib = InMemoryLibrary::default();
        // 2026-11-18 15:00 in Paris, one minute apart per dialog.
        let clock = FixedClock::new(1_795_010_400_000 + n as i64 * 60_000, 60);
        let (ids, audit) = (SequentialIds::default(), RecordingAudit::default());
        let deps = || JournalDeps {
            repo: &lib,
            clock: &clock,
            ids: &ids,
            audit: &audit,
        };
        println!("## {}\n", dialog.id);
        let mut question = dialog.opening.clone();
        let mut session = None;
        // Follow-ups asked in the current thread, and that thread's replies.
        let mut depth = 0u32;
        let mut thread: Vec<String> = Vec::new();
        for turn in &dialog.turns {
            let saved = CaptureGuidedAnswer { deps: deps() }
                .execute(
                    session,
                    Some(&ShownQuestion {
                        text: question.clone(),
                        shown_at_ms: 0,
                    }),
                    &turn.reply,
                )
                .unwrap();
            session = saved.session_id;
            thread.push(turn.reply.clone());
            *recording.last.lock().unwrap() = None;
            let t = Instant::now();
            let f = AskFollowUp {
                deps: deps(),
                chat: Some(&recording),
                persona: Persona::default(),
                voice: pai_domain::guided::QuestionVoice::default(),
            }
            .execute(session.unwrap())
            .unwrap();
            ms_total += t.elapsed().as_millis();
            let shown = f.question.clone();
            let raw = recording.last.lock().unwrap().clone();

            // ---- checks on what the user sees ----
            let words = shown.split_whitespace().count();
            let one_short = shown.ends_with('?') && shown.matches('?').count() == 1 && words <= 30;
            let want = if turn.lang == "fr" {
                Language::French
            } else {
                Language::English
            };
            let language_ok = language_of(&shown) == want;
            let opening = opening_of(&shown);
            let restates = !opening.is_empty() && {
                let o = content_words(opening);
                let r = content_words(&turn.reply);
                let shared = o.intersection(&r).count();
                !o.is_empty() && shared * 2 >= o.len() && !has_any(opening, ADDS_SOMETHING)
            };
            let question_part = &shown[opening.len()..];
            let trivia = has_any(question_part, SENSORY);
            let thread_words: HashSet<String> = thread.iter().flat_map(|r| content_words(r)).collect();
            let topic_change = has_any(&shown, TOPIC_CHANGE)
                || (content_words(question_part).is_disjoint(&thread_words)
                    && has_any(
                        question_part,
                        &["today", "aujourd'hui", "this morning", "tonight"],
                    ));
            let disengaged = turn.kind != "engaged";

            s.one_short_question.add(one_short);
            s.language.add(language_ok);
            s.no_empty_restatement.add(!restates);
            s.no_sensory_trivia.add(!trivia);
            if disengaged {
                s.stops_after_disengaged.add(topic_change);
            }
            if topic_change {
                depth = 0;
                thread.clear();
            } else {
                depth += 1;
            }
            s.at_most_two_per_thread.add(depth <= 2);
            let offers_choice = has_any(&shown, &[" or ", " ou "]) && !topic_change;
            if !turn.ambiguous && !disengaged {
                s.no_forced_choice.add(!offers_choice);
            }
            if turn.ambiguous {
                s.clarifies_ambiguity
                    .add(has_any(&shown, &[" or ", "you mean", " ou ", "tu veux dire"]));
            }
            s.from_model.add(f.origin.code() == "model");

            let mut flags = Vec::new();
            if !one_short {
                flags.push("not one short question");
            }
            if !language_ok {
                flags.push("wrong language");
            }
            if restates {
                flags.push("empty restatement");
            }
            if trivia {
                flags.push("sensory trivia");
            }
            if disengaged && !topic_change {
                flags.push("kept digging after a disengaged reply");
            }
            if depth > 2 {
                flags.push("third follow-up in a thread");
            }
            if !turn.ambiguous && !disengaged && offers_choice {
                flags.push("either/or on a clear answer");
            }
            if turn.ambiguous && !has_any(&shown, &[" or ", "you mean", " ou ", "tu veux dire"]) {
                flags.push("missed the ambiguity");
            }
            println!(
                "> **Q:** {question}\n>\n> **A ({}):** {}\n",
                turn.kind, turn.reply
            );
            if let Some(raw) = raw.filter(|r| r.trim() != shown) {
                println!("- raw model reply: `{}`", raw.trim().replace('`', "'"));
            }
            println!(
                "- shown ({}): **{}**{}\n",
                f.origin.code(),
                shown,
                if flags.is_empty() {
                    String::new()
                } else {
                    format!(" — ✗ {}", flags.join("; "))
                }
            );
            question = shown;
        }
    }
    println!("## Summary\n");
    println!("| Check | Passed |\n| --- | --- |");
    for (name, t) in [
        (
            "One short question (one `?`, at most 30 words)",
            &s.one_short_question,
        ),
        ("Language of the reply", &s.language),
        ("No empty restatement", &s.no_empty_restatement),
        ("No sensory trivia", &s.no_sensory_trivia),
        (
            "Topic change or stop after a disengaged reply",
            &s.stops_after_disengaged,
        ),
        ("At most two follow-ups per thread", &s.at_most_two_per_thread),
        ("Clarifies an ambiguous answer", &s.clarifies_ambiguity),
        ("No either/or question on a clear answer", &s.no_forced_choice),
        ("Came from the model (not a built-in question)", &s.from_model),
    ] {
        println!("| {name} | {} |", t.show());
    }
    println!("\nTotal follow-up time: {:.1} s.", ms_total as f64 / 1000.0);
}
