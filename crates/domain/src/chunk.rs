//! Chunking: splitting a segment's text into retrieval units.
//!
//! Segments stay the immutable record of what was written; chunks are derived,
//! searchable pieces that point back into them by byte offsets (these become
//! the `evidence_span` of memories in M4). The chunker is deterministic and
//! versioned, so stored chunks can be recognised and rebuilt if it changes.

/// Bump when the splitting rules change; stored with every chunk.
pub const CHUNKER_VERSION: u32 = 1;

/// Target chunk length in characters (~250–400 tokens for FR/EN prose).
pub const TARGET_CHARS: usize = 1_200;
/// Hard upper bound; a chunk is cut here even without a good boundary.
pub const MAX_CHARS: usize = 1_600;

/// A piece of a segment. Offsets are UTF-8 byte offsets into the segment text
/// (`start` inclusive, `end` exclusive) and always fall on char boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub index: u32,
    pub byte_start: usize,
    pub byte_end: usize,
    pub text: String,
}

/// Split `text` into chunks of about [`TARGET_CHARS`] characters, preferring
/// paragraph, then sentence, then word boundaries. Short texts give exactly
/// one chunk with the full text. Whitespace-only stretches between chunks are
/// skipped, so every chunk has visible content.
pub fn chunk_text(text: &str) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let mut start = skip_whitespace(text, 0);
    while start < text.len() {
        let rest = &text[start..];
        let end = if rest.chars().count() <= MAX_CHARS {
            text.len()
        } else {
            start + split_point(rest)
        };
        let piece = text[start..end].trim_end();
        if !piece.is_empty() {
            chunks.push(Chunk {
                index: chunks.len() as u32,
                byte_start: start,
                byte_end: start + piece.len(),
                text: piece.to_owned(),
            });
        }
        start = skip_whitespace(text, end);
    }
    chunks
}

fn skip_whitespace(text: &str, from: usize) -> usize {
    text[from..]
        .char_indices()
        .find(|(_, c)| !c.is_whitespace())
        .map_or(text.len(), |(i, _)| from + i)
}

/// Byte offset (within `rest`) where the first chunk should end.
/// `rest` is known to be longer than `MAX_CHARS` characters.
fn split_point(rest: &str) -> usize {
    let byte_at = |chars: usize| rest.char_indices().nth(chars).map_or(rest.len(), |(i, _)| i);
    let min = byte_at(TARGET_CHARS / 2);
    let max = byte_at(MAX_CHARS);
    let window = &rest[..max];

    // Prefer the last boundary of each kind inside [min, max].
    let last_after_min = |pattern: &str| {
        window
            .match_indices(pattern)
            .map(|(i, m)| i + m.len())
            .filter(|&i| i >= min)
            .last()
    };
    if let Some(i) = last_after_min("\n\n") {
        return i;
    }
    for sentence_end in [". ", "! ", "? ", "… ", ".\n", "!\n", "?\n", "\n"] {
        if let Some(i) = last_after_min(sentence_end) {
            return i;
        }
    }
    if let Some(i) = last_after_min(" ") {
        return i;
    }
    max
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rebuilt_matches(text: &str, chunks: &[Chunk]) {
        for c in chunks {
            assert_eq!(
                &text[c.byte_start..c.byte_end],
                c.text,
                "offsets point at the chunk text"
            );
            assert!(!c.text.trim().is_empty());
            assert!(c.text.chars().count() <= MAX_CHARS);
        }
        for (i, c) in chunks.iter().enumerate() {
            assert_eq!(c.index as usize, i);
        }
    }

    #[test]
    fn short_text_is_one_chunk() {
        let chunks = chunk_text("  Mal dormi, trop de café.\n");
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].text, "Mal dormi, trop de café.");
        assert_eq!(chunks[0].byte_start, 2);
    }

    #[test]
    fn long_text_splits_on_paragraphs_and_covers_everything() {
        let para = "Phrase avec des accents éèà et un peu de contenu. ".repeat(20);
        let text = format!("{para}\n\n{para}\n\n{para}");
        let chunks = chunk_text(&text);
        assert!(chunks.len() >= 3, "got {}", chunks.len());
        rebuilt_matches(&text, &chunks);
        // No visible text is lost.
        let visible: String = text.split_whitespace().collect();
        let covered: String = chunks.iter().flat_map(|c| c.text.split_whitespace()).collect();
        assert_eq!(visible, covered);
    }

    #[test]
    fn text_without_boundaries_is_cut_at_the_hard_limit() {
        let text = "é".repeat(MAX_CHARS * 2 + 10);
        let chunks = chunk_text(&text);
        assert_eq!(chunks.len(), 3);
        rebuilt_matches(&text, &chunks);
    }

    #[test]
    fn whitespace_only_gives_no_chunks() {
        assert!(chunk_text(" \n\t ").is_empty());
    }

    #[test]
    fn chunking_is_deterministic() {
        let text = "Une idée. ".repeat(500);
        assert_eq!(chunk_text(&text), chunk_text(&text));
    }
}
