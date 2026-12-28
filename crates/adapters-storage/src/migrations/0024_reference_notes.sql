-- Copies of notes the owner keeps in another app, brought in by a plugin
-- (ADR 0022). Apart from sources and chunks on purpose: journal search,
-- memories, the calendar and styles read those, and notes must never change
-- what they find. Only the private agent reads notes, so there is no scope.
-- The vector table (note_vectors) is created lazily, as chunk_vectors is.

CREATE TABLE reference_notes (
    id              TEXT PRIMARY KEY,
    plugin_id       TEXT NOT NULL,
    path            TEXT NOT NULL,
    title           TEXT NOT NULL,
    text            TEXT NOT NULL,
    content_hash    TEXT NOT NULL CHECK (length(content_hash) = 64),
    author          TEXT NOT NULL CHECK (author IN ('user', 'third_party', 'ai_generated', 'unknown')),
    modified_ms     INTEGER,
    UNIQUE (plugin_id, path)
) STRICT;

CREATE TABLE note_chunks (
    chunk_id        INTEGER PRIMARY KEY AUTOINCREMENT,
    note_id         TEXT NOT NULL REFERENCES reference_notes (id) ON DELETE CASCADE,
    chunk_index     INTEGER NOT NULL CHECK (chunk_index >= 0),
    -- The note's title: found by its name, and embedded with every passage.
    title           TEXT NOT NULL,
    text            TEXT NOT NULL,
    UNIQUE (note_id, chunk_index)
) STRICT;

CREATE VIRTUAL TABLE note_chunks_fts USING fts5 (
    title,
    text,
    content = 'note_chunks',
    content_rowid = 'chunk_id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER note_chunks_fts_insert AFTER INSERT ON note_chunks BEGIN
    INSERT INTO note_chunks_fts (rowid, title, text) VALUES (new.chunk_id, new.title, new.text);
END;

CREATE TRIGGER note_chunks_fts_delete AFTER DELETE ON note_chunks BEGIN
    INSERT INTO note_chunks_fts (note_chunks_fts, rowid, title, text)
    VALUES ('delete', old.chunk_id, old.title, old.text);
END;

CREATE TABLE note_index_meta (
    only_row    INTEGER PRIMARY KEY CHECK (only_row = 1),
    model_id    TEXT NOT NULL,
    dimensions  INTEGER NOT NULL CHECK (dimensions > 0)
) STRICT;

-- The notes found for an answer. The model was given only those the owner says
-- they wrote; the others are listed under the answer. Erasing a note erases the
-- answers it was given for, which the adapter does explicitly, as for journal
-- entries (migration 0002).
CREATE TABLE agent_message_notes (
    message_id  TEXT NOT NULL REFERENCES agent_messages (id) ON DELETE CASCADE,
    number      INTEGER NOT NULL CHECK (number >= 1),
    note_id     TEXT NOT NULL,
    given       INTEGER NOT NULL CHECK (given IN (0, 1)),
    cited       INTEGER NOT NULL CHECK (cited IN (0, 1) AND cited <= given),
    PRIMARY KEY (message_id, number)
) STRICT;

CREATE INDEX agent_message_notes_by_note ON agent_message_notes (note_id);
