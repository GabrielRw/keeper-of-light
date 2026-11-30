-- Writing profiles (Style Studio): a named voice of the owner, e.g. "Me"
-- or "Work". Every writing sample belongs to exactly one profile, and each
-- profile has its own samples per context (Texting, LinkedIn, Essay, X).
--
-- Existing samples move into the default profile "Me", whose id is fixed so
-- the app can always find it. No foreign key on the new column: SQLite
-- cannot add a REFERENCES column with a non-NULL default; the repository
-- checks the profile exists before saving a sample, and profiles are never
-- deleted while they hold samples.

CREATE TABLE writing_profiles (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) BETWEEN 1 AND 60),
    created_at_ms   INTEGER NOT NULL
) STRICT;

INSERT INTO writing_profiles (id, name, created_at_ms)
VALUES ('00000000-0000-4000-8000-000000000001', 'Me', 0);

ALTER TABLE writing_samples
    ADD COLUMN profile_id TEXT NOT NULL DEFAULT '00000000-0000-4000-8000-000000000001';

CREATE INDEX writing_samples_by_profile ON writing_samples (profile_id, style_label);
