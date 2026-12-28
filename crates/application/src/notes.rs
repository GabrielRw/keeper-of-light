//! Reference notes (ADR 0022): keeping copies of notes from another app, and
//! finding the few that help with a question.
//!
//! Notes have their own store and index. A question gets its journal entries
//! exactly as before; notes come on top, and only when close in meaning. The
//! model is given only the notes the owner says they wrote. The others are
//! listed under the answer for the owner to read.

use std::collections::HashMap;

use pai_domain::DomainError;
use pai_domain::chunk::chunk_text;
use pai_domain::ids::NoteId;
use pai_domain::note::{MAX_NOTES, NoteChanges, NoteInput, ReferenceNote};
use pai_domain::privacy::Authorship;
use pai_domain::search::SearchQuery;
use pai_domain::source::ContentHash;

use crate::AppError;
use crate::agent::pack_evidence;
use crate::ports::{EmbeddingModel, IdGenerator, NewNote, NoteRepository};
use crate::search::{IndexProgress, KEYWORD_WEIGHT, RRF_K};

/// Notes given to the model per question.
pub const MAX_NOTES_GIVEN: usize = 3;
/// Notes by others, or by nobody knows whom, listed under an answer.
pub const MAX_NOTES_LISTED: usize = 3;
/// Characters of note text given per question, on top of the journal's.
pub const NOTE_CHARS: usize = 3_000;
/// Notes further than this from the question are not given. Higher than the
/// journal's floor: a loosely related note is noise, not a missed memory.
pub const NOTE_MIN_SIMILARITY: f32 = 0.5;
/// Passages fetched per list.
const PASSAGES: u32 = 40;

/// A note given to the model, with the passages it was shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteView {
    pub number: u32,
    pub note: ReferenceNote,
    pub shown: String,
}

/// The notes that fit a question.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelevantNotes {
    /// Written by the owner: given to the model.
    pub given: Vec<NoteView>,
    /// By someone else or unknown: never given to the model, only listed.
    pub listed: Vec<ReferenceNote>,
}

pub struct SaveNotes<'a> {
    pub notes: &'a dyn NoteRepository,
    pub ids: &'a dyn IdGenerator,
}

impl SaveNotes<'_> {
    /// Add or replace a plugin's notes. `missing` are paths that are gone: a
    /// new note with the same text as one of them is that note, moved.
    pub fn execute(
        &self,
        plugin: &str,
        notes: &[NoteInput],
        missing: &[String],
    ) -> Result<NoteChanges, AppError> {
        let there = self.notes.note_paths(plugin)?;
        let new_paths = || {
            notes
                .iter()
                .filter(|n| there.binary_search(&n.path).is_err())
                .count()
        };
        if there.len() + notes.len() > MAX_NOTES && there.len() + new_paths() > MAX_NOTES {
            return Err(AppError::InvalidInput(DomainError::TooManyNotes {
                max: MAX_NOTES,
            }));
        }
        let new: Vec<NewNote> = notes
            .iter()
            .map(|n| NewNote {
                id: NoteId::from_uuid(self.ids.new_id()),
                hash: ContentHash::of_text(&n.text),
                chunks: chunk_text(&n.text).into_iter().map(|c| c.text).collect(),
                input: n.clone(),
            })
            .collect();
        Ok(self.notes.save_notes(plugin, &new, missing)?)
    }
}

pub struct IndexPendingNotes<'a> {
    pub notes: &'a dyn NoteRepository,
    pub embedder: &'a dyn EmbeddingModel,
}

impl IndexPendingNotes<'_> {
    /// Embed up to `budget` note passages that have no vector yet.
    pub fn execute(&self, budget: u32) -> Result<IndexProgress, AppError> {
        self.notes
            .use_note_model(self.embedder.model_id(), self.embedder.dimensions())?;
        let mut vectors = Vec::new();
        for chunk in self.notes.pending_note_chunks(budget)? {
            let v = self
                .embedder
                .embed_document(&chunk.text)
                .map_err(|e| AppError::ModelUnavailable(e.to_string()))?;
            vectors.push((chunk.chunk_id, v));
        }
        let stored = self.notes.store_note_vectors(&vectors)?;
        Ok(IndexProgress {
            stored,
            remaining: self.notes.pending_note_count()?,
        })
    }
}

/// The notes that help with `question`, best first. By meaning, with exact
/// words as a tie-breaker; by words alone when there is no meaning search.
pub fn relevant_notes(
    repo: &dyn NoteRepository,
    question: &str,
    query_vector: Option<&[f32]>,
) -> Result<RelevantNotes, AppError> {
    let query = SearchQuery::parse(question).ok();
    let mut scores: HashMap<NoteId, f64> = HashMap::new();
    let mut similarity: HashMap<String, f32> = HashMap::new();
    if let Some(v) = query_vector {
        for hit in repo.nearest_notes(v, PASSAGES)? {
            if hit.similarity < NOTE_MIN_SIMILARITY {
                continue;
            }
            similarity.entry(hit.text).or_insert(hit.similarity);
            let rank = scores.len() as f64 + 1.0;
            scores.entry(hit.note_id).or_insert(1.0 / (RRF_K + rank));
        }
    }
    if let Some(q) = &query {
        let mut rank = 0.0;
        let mut seen = Vec::new();
        for id in repo.search_note_words(q, PASSAGES)? {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            rank += 1.0;
            let bonus = KEYWORD_WEIGHT / (RRF_K + rank);
            match scores.get_mut(&id) {
                Some(s) => *s += bonus,
                None if query_vector.is_none() => {
                    scores.insert(id, bonus);
                }
                None => {}
            }
        }
    }
    let mut best: Vec<(NoteId, f64)> = scores.into_iter().collect();
    best.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let (mut notes, mut listed) = (Vec::new(), Vec::new());
    for (id, _) in best {
        if notes.len() == MAX_NOTES_GIVEN && listed.len() == MAX_NOTES_LISTED {
            break;
        }
        match repo.get_note(id)? {
            Some(n) if n.author == Authorship::User => notes.push(n),
            Some(n) => listed.push(n),
            None => {}
        }
    }
    notes.truncate(MAX_NOTES_GIVEN);
    listed.truncate(MAX_NOTES_LISTED);
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    let terms = query.map(|q| q.terms().to_vec()).unwrap_or_default();
    let shown = pack_evidence(&texts, &similarity, &terms, NOTE_CHARS, false);
    let given = notes
        .into_iter()
        .zip(shown)
        .filter(|(_, shown)| !shown.is_empty())
        .enumerate()
        .map(|(i, (note, shown))| NoteView {
            number: i as u32 + 1,
            note,
            shown,
        })
        .collect();
    Ok(RelevantNotes { given, listed })
}
