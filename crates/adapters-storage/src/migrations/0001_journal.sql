-- Library schema v1 (rewritten 2026-11-16 after the architecture review;
-- development libraries created before that date must be wiped).
-- Conceptual model: docs/ARCHITECTURE.md §9. The whole file is encrypted by
-- SQLCipher (ADR-0004), so text is stored as TEXT.
--
-- Rules:
-- - `sources.scope` is the ONLY copy of a privacy scope. Every search joins to it.
-- - `chunks.chunk_id` is the stable integer key shared by the keyword index
--   (FTS5) and the vector index (vec0). Implicit rowids are never used as keys.
-- - Deleting a source cascades to everything derived from it; the vector
--   index has no foreign keys, so the adapter deletes its rows explicitly.
-- - Value-set CHECKs exist only for scope and authorship, where a wrong
--   value would be a privacy bug. Other enums are validated by Rust on read.

CREATE TABLE sources (
    id                      TEXT PRIMARY KEY,
    kind                    TEXT NOT NULL,
    content_hash            TEXT NOT NULL CHECK (length(content_hash) = 64),
    imported_at_ms          INTEGER NOT NULL,
    imported_at_offset_min  INTEGER NOT NULL,
    author                  TEXT NOT NULL CHECK (author IN ('user', 'third_party', 'ai_generated', 'unknown')),
    processing_status       TEXT NOT NULL,
    scope                   TEXT NOT NULL CHECK (scope IN ('private_only', 'personal_agent', 'professional', 'public_content_approved'))
) STRICT;

CREATE TABLE source_segments (
    id              TEXT PRIMARY KEY,
    source_id       TEXT NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    segment_index   INTEGER NOT NULL CHECK (segment_index >= 0),
    text            TEXT NOT NULL,
    actual_author   TEXT NOT NULL CHECK (actual_author IN ('user', 'third_party', 'ai_generated', 'unknown')),
    UNIQUE (source_id, segment_index)
) STRICT;

CREATE INDEX source_segments_by_source ON source_segments (source_id);

-- Retrieval units derived from segments (domain chunker, versioned).
-- AUTOINCREMENT: an erased chunk's id is never reused, so a late vector for
-- it can never attach to someone else's text.
CREATE TABLE chunks (
    chunk_id         INTEGER PRIMARY KEY AUTOINCREMENT,
    segment_id       TEXT NOT NULL REFERENCES source_segments (id) ON DELETE CASCADE,
    chunk_index      INTEGER NOT NULL CHECK (chunk_index >= 0),
    byte_start       INTEGER NOT NULL CHECK (byte_start >= 0),
    byte_end         INTEGER NOT NULL CHECK (byte_end > byte_start),
    text             TEXT NOT NULL,
    chunker_version  INTEGER NOT NULL,
    UNIQUE (segment_id, chunk_index)
) STRICT;

CREATE TABLE journal_entries (
    id                      TEXT PRIMARY KEY,
    source_id               TEXT NOT NULL UNIQUE REFERENCES sources (id) ON DELETE CASCADE,
    created_at_ms           INTEGER NOT NULL,
    created_at_offset_min   INTEGER NOT NULL,
    local_date              TEXT NOT NULL CHECK (length(local_date) = 10),
    entry_kind              TEXT NOT NULL
) STRICT;

CREATE INDEX journal_entries_by_day ON journal_entries (local_date, created_at_ms);

CREATE TABLE journal_turns (
    id                      TEXT PRIMARY KEY,
    entry_id                TEXT NOT NULL REFERENCES journal_entries (id) ON DELETE CASCADE,
    speaker                 TEXT NOT NULL,
    created_at_ms           INTEGER NOT NULL,
    created_at_offset_min   INTEGER NOT NULL,
    source_segment_id       TEXT NOT NULL REFERENCES source_segments (id) ON DELETE CASCADE
) STRICT;

CREATE INDEX journal_turns_by_entry ON journal_turns (entry_id, created_at_ms);

-- Keyword index over chunks, kept in sync by triggers (consistent at save).
CREATE VIRTUAL TABLE chunks_fts USING fts5 (
    text,
    content = 'chunks',
    content_rowid = 'chunk_id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER chunks_fts_insert AFTER INSERT ON chunks BEGIN
    INSERT INTO chunks_fts (rowid, text) VALUES (new.chunk_id, new.text);
END;

CREATE TRIGGER chunks_fts_delete AFTER DELETE ON chunks BEGIN
    INSERT INTO chunks_fts (chunks_fts, rowid, text) VALUES ('delete', old.chunk_id, old.text);
END;

CREATE TRIGGER chunks_fts_update AFTER UPDATE ON chunks BEGIN
    INSERT INTO chunks_fts (chunks_fts, rowid, text) VALUES ('delete', old.chunk_id, old.text);
    INSERT INTO chunks_fts (rowid, text) VALUES (new.chunk_id, new.text);
END;

-- Which embedding model the vector table (created lazily, see vectors.rs) holds.
CREATE TABLE vector_index_meta (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    model_id    TEXT NOT NULL,
    dimensions  INTEGER NOT NULL CHECK (dimensions > 0)
) STRICT;

-- Ids and outcomes only. Never personal content (PRIVACY_AND_SECURITY.md §12).
CREATE TABLE audit_events (
    id          INTEGER PRIMARY KEY,
    operation   TEXT NOT NULL,
    target      TEXT NOT NULL,
    at_ms       INTEGER NOT NULL,
    outcome     TEXT NOT NULL CHECK (outcome IN ('succeeded', 'failed'))
) STRICT;
