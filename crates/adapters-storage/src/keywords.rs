//! `KeywordSearch` on FTS5 (`chunks_fts`, external content over `chunks`).

use pai_application::ports::{ChunkId, KeywordHit, KeywordSearch, RepoError, SnippetPart};
use pai_domain::search::{ScopeFilter, SearchQuery};
use rusqlite::params;

use crate::Library;
use crate::journal::corrupt;

/// Private-use characters mark highlights in FTS5 snippets; they cannot be
/// typed in the journal's composer, and are stripped from text just in case.
const HL_START: char = '\u{E000}';
const HL_END: char = '\u{E001}';
/// Tokens of context around matches in a snippet.
const SNIPPET_TOKENS: i64 = 24;

/// Shorter words are matched exactly; longer ones also as prefixes
/// ("panisse" finds "panisses"), which would be noise for short ones.
const PREFIX_MIN_CHARS: usize = 4;

/// Any term may match (`OR`), ranked by BM25: chunks containing more of the
/// terms, and rarer ones, come first. Requiring every word failed natural
/// questions (journal eval 2026-11-16: hit@1 0.04). Terms are letters and
/// digits only (domain parsing), so they need no other escaping.
pub(crate) fn fts_expression(query: &SearchQuery) -> String {
    query
        .terms()
        .iter()
        .map(|t| {
            let quoted = format!("\"{}\"", t.replace('"', "\"\""));
            if t.chars().count() >= PREFIX_MIN_CHARS {
                format!("{quoted}*")
            } else {
                quoted
            }
        })
        .collect::<Vec<_>>()
        .join(" OR ")
}

/// Scope codes as a JSON array for `json_each`. Codes are fixed identifiers.
pub(crate) fn scopes_json(scopes: &ScopeFilter) -> String {
    let codes: Vec<String> = scopes.scopes().map(|s| format!("\"{}\"", s.code())).collect();
    format!("[{}]", codes.join(","))
}

fn parse_snippet(raw: &str) -> Vec<SnippetPart> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut highlight = false;
    for c in raw.chars() {
        if c == HL_START || c == HL_END {
            if !current.is_empty() {
                parts.push(SnippetPart {
                    text: std::mem::take(&mut current),
                    highlight,
                });
            }
            highlight = c == HL_START;
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        parts.push(SnippetPart {
            text: current,
            highlight,
        });
    }
    parts
}

impl KeywordSearch for Library {
    fn search_keywords(
        &self,
        query: &SearchQuery,
        scopes: &ScopeFilter,
        limit: u32,
    ) -> Result<Vec<KeywordHit>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<KeywordHit>> {
            let mut stmt = conn.prepare(
                "SELECT c.chunk_id, e.id,
                        snippet(chunks_fts, 0, char(57344), char(57345), '…', ?4),
                        -chunks_fts.rank
                 FROM chunks_fts
                 JOIN chunks c ON c.chunk_id = chunks_fts.rowid
                 JOIN source_segments s ON s.id = c.segment_id
                 JOIN sources src ON src.id = s.source_id
                 JOIN journal_entries e ON e.source_id = src.id
                 WHERE chunks_fts MATCH ?1
                   AND src.scope IN (SELECT value FROM json_each(?2))
                 ORDER BY chunks_fts.rank
                 LIMIT ?3",
            )?;
            stmt.query_map(
                params![fts_expression(query), scopes_json(scopes), limit, SNIPPET_TOKENS],
                |row| {
                    Ok(KeywordHit {
                        chunk_id: ChunkId(row.get(0)?),
                        entry_id: row.get::<_, String>(1)?.parse().map_err(corrupt("entry id"))?,
                        snippet: parse_snippet(&row.get::<_, String>(2)?),
                        score: row.get(3)?,
                    })
                },
            )?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_markers_become_highlighted_parts() {
        let raw = format!("…trop de {HL_START}café{HL_END} hier soir…");
        let parts = parse_snippet(&raw);
        assert_eq!(parts.len(), 3);
        assert!(!parts[0].highlight && parts[1].highlight && !parts[2].highlight);
        assert_eq!(parts[1].text, "café");
    }

    #[test]
    fn fts_expression_ors_terms_and_prefixes_longer_ones() {
        let q = SearchQuery::parse("Réunion budget bu").unwrap();
        assert_eq!(fts_expression(&q), "\"réunion\"* OR \"budget\"* OR \"bu\"");
    }
}
