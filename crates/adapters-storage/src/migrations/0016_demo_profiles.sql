-- pai: foreign-keys-off
-- Demo profiles (ADR 0012): bundled, read-only writing profiles of
-- public-domain authors that the owner can add or remove.
--
-- - `writing_profiles.demo_key` marks a demo profile with the stable key of
--   its person in the bundled seed (e.g. `franklin`). NULL for the owner's
--   own profiles. SQLite cannot add a UNIQUE column, so a partial unique
--   index enforces one profile per demo person.
-- - A new sample origin `demo` (origin_path = the public source it was taken
--   from). Only the app's seeder creates it; IPC can only send `pasted` or
--   `file`. writing_samples is rebuilt to widen its CHECK, as in 0015: the
--   runner turns foreign keys off for this migration (marker above) so the
--   drop does not cascade to vectors, test cases and trials, and runs
--   `PRAGMA foreign_key_check` before commit.
--
-- Numbered 0016: 0015 is LinkedIn (on the linkedin-style branch).

ALTER TABLE writing_profiles ADD COLUMN demo_key TEXT;
CREATE UNIQUE INDEX writing_profiles_by_demo_key ON writing_profiles (demo_key) WHERE demo_key IS NOT NULL;

CREATE TABLE writing_samples_new (
    id                      TEXT PRIMARY KEY,
    source_id               TEXT NOT NULL UNIQUE REFERENCES sources (id) ON DELETE CASCADE,
    title                   TEXT NOT NULL,
    origin_kind             TEXT NOT NULL CHECK (origin_kind IN
                                ('pasted', 'file', 'linkedin_post', 'linkedin_comment', 'demo')),
    origin_path             TEXT,
    written_at_ms           INTEGER,
    written_at_offset_min   INTEGER,
    style_label             TEXT CHECK (style_label IN
                                ('text_messages', 'conversations', 'essays', 'professional', 'social', 'other')),
    profile_id              TEXT NOT NULL DEFAULT '00000000-0000-4000-8000-000000000001',
    CHECK (origin_kind NOT IN ('file', 'demo') OR origin_path IS NOT NULL),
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
