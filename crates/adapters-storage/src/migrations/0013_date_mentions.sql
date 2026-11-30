-- ADR 0010: dates mentioned inside journal entries, resolved by rules.
-- Derived data: spans into the user's segment, never a copy of the text.
-- Forgetting a source (or removing its segment) cascades to both tables.

CREATE TABLE date_mentions (
    source_id    TEXT NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    segment_id   TEXT NOT NULL REFERENCES source_segments (id) ON DELETE CASCADE,
    byte_start   INTEGER NOT NULL CHECK (byte_start >= 0),
    byte_end     INTEGER NOT NULL CHECK (byte_end > byte_start),
    date_from    TEXT NOT NULL CHECK (length(date_from) = 10),
    date_to      TEXT NOT NULL CHECK (length(date_to) = 10 AND date_to >= date_from),
    precision    TEXT NOT NULL CHECK (precision IN ('day', 'week', 'month', 'year')),
    tense        TEXT NOT NULL CHECK (tense IN ('past', 'present', 'future')),
    resolver_id  TEXT NOT NULL,
    PRIMARY KEY (segment_id, byte_start, resolver_id)
) STRICT;

CREATE INDEX date_mentions_by_day ON date_mentions (date_from, date_to);
CREATE INDEX date_mentions_by_source ON date_mentions (source_id);

-- The resumable queue: an entry is pending until it has a row for the
-- current resolver id (same shape as consolidation_jobs, ADR 0002).
CREATE TABLE date_mention_jobs (
    source_id       TEXT PRIMARY KEY REFERENCES sources (id) ON DELETE CASCADE,
    resolver_id     TEXT NOT NULL,
    resolved_at_ms  INTEGER NOT NULL
) STRICT;
