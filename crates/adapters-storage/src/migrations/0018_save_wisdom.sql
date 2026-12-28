-- Save Wisdom (ADR 0017). Written answers are guided journal entries whose
-- stored question is the Save Wisdom question's exact text: no schema change
-- for them. Audio files the owner attaches to a question are kept here, in
-- the encrypted library, as given (no transcoding, no transcription).
-- `question` is the 1-based number in the bundled list of 1000.
CREATE TABLE wisdom_recordings (
    id                  TEXT PRIMARY KEY,
    question            INTEGER NOT NULL CHECK (question BETWEEN 1 AND 1000),
    file_name           TEXT NOT NULL,
    mime                TEXT NOT NULL CHECK (mime LIKE 'audio/%'),
    size_bytes          INTEGER NOT NULL CHECK (size_bytes = length(bytes)),
    added_at_ms         INTEGER NOT NULL,
    added_at_offset_min INTEGER NOT NULL,
    bytes               BLOB NOT NULL CHECK (length(bytes) > 0)
) STRICT;

CREATE INDEX wisdom_recordings_by_question ON wisdom_recordings (question, added_at_ms);
