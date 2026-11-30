-- Style Studio, first slice (ADR 0006): writing samples.
--
-- A sample is a `sources` row (kind 'writing_sample') with one segment that
-- holds the exact text; this table adds what only samples need. Scope,
-- content hash and authorship stay on `sources` / `source_segments`, so the
-- source's erase (`forget_source`) also erases the sample by cascade.
--
-- Samples get no chunks here: they are not part of journal search, memory
-- consolidation or agent answers. Drafting will give them their own index.
--
-- Runs after 0005 (memory candidate doubt and occurrence).

CREATE TABLE writing_samples (
    id                      TEXT PRIMARY KEY,
    source_id               TEXT NOT NULL UNIQUE REFERENCES sources (id) ON DELETE CASCADE,
    title                   TEXT NOT NULL,
    origin_kind             TEXT NOT NULL CHECK (origin_kind IN ('pasted', 'file')),
    origin_path             TEXT,
    written_at_ms           INTEGER,
    written_at_offset_min   INTEGER,
    -- A wrong label is not a privacy bug, but labels select style examples,
    -- so keep the value set strict.
    style_label             TEXT CHECK (style_label IN
                                ('text_messages', 'conversations', 'essays', 'professional', 'social', 'other')),
    CHECK ((origin_kind = 'file') = (origin_path IS NOT NULL)),
    CHECK ((written_at_ms IS NULL) = (written_at_offset_min IS NULL))
) STRICT;

-- Duplicate detection looks samples up by their source's content hash.
CREATE INDEX sources_by_content_hash ON sources (content_hash);
