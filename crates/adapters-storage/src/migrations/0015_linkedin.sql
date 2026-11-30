-- pai: foreign-keys-off
-- LinkedIn (ADR 0011): two sample origins, `linkedin_post` and
-- `linkedin_comment` (reference = the post's link, if any). LinkedIn samples
-- use the existing `professional` context, so no label changes.
--
-- SQLite cannot change a CHECK constraint in place, so writing_samples is
-- rebuilt (create new, copy, drop old, rename). The runner turns foreign keys
-- off for this migration (the marker on the first line): with them on,
-- dropping writing_samples would cascade-delete its vectors, test cases and
-- trials. It runs `PRAGMA foreign_key_check` before commit.
--
-- Numbered 0015: 0013 is date mentions on main and 0014 writing profiles once
-- that branch is renumbered after it.

CREATE TABLE writing_samples_new (
    id                      TEXT PRIMARY KEY,
    source_id               TEXT NOT NULL UNIQUE REFERENCES sources (id) ON DELETE CASCADE,
    title                   TEXT NOT NULL,
    origin_kind             TEXT NOT NULL CHECK (origin_kind IN
                                ('pasted', 'file', 'linkedin_post', 'linkedin_comment')),
    origin_path             TEXT,
    written_at_ms           INTEGER,
    written_at_offset_min   INTEGER,
    style_label             TEXT CHECK (style_label IN
                                ('text_messages', 'conversations', 'essays', 'professional', 'social', 'other')),
    profile_id              TEXT NOT NULL DEFAULT '00000000-0000-4000-8000-000000000001',
    CHECK (origin_kind <> 'file' OR origin_path IS NOT NULL),
    CHECK (origin_kind <> 'pasted' OR origin_path IS NULL),
    CHECK ((written_at_ms IS NULL) = (written_at_offset_min IS NULL))
) STRICT;

INSERT INTO writing_samples_new
    (id, source_id, title, origin_kind, origin_path, written_at_ms, written_at_offset_min, style_label, profile_id)
SELECT id, source_id, title, origin_kind, origin_path, written_at_ms, written_at_offset_min, style_label, profile_id
FROM writing_samples;

DROP TABLE writing_samples;
ALTER TABLE writing_samples_new RENAME TO writing_samples;
CREATE INDEX writing_samples_by_profile ON writing_samples (profile_id, style_label);
