-- Style drafting arms and the blind style test (ADR 0007).
--
-- Test cases and trials hang off writing samples: deleting a sample deletes
-- them by cascade. Draft texts are kept only until the trial is judged
-- (`draft_text` is set to NULL then); the owner's edited text is never stored.

-- A held-out sample and its brief. While a row exists here, the sample is
-- excluded from example retrieval and profiles.
CREATE TABLE style_test_cases (
    sample_id               TEXT PRIMARY KEY REFERENCES writing_samples (id) ON DELETE CASCADE,
    topic                   TEXT NOT NULL,
    -- One key point per line (each point is a single line).
    key_points              TEXT NOT NULL,
    language                TEXT CHECK (language IN ('fr', 'en')),
    brief_source            TEXT NOT NULL CHECK (brief_source IN ('owner', 'model_edited')),
    created_at_ms           INTEGER NOT NULL,
    created_at_offset_min   INTEGER NOT NULL
) STRICT;

CREATE TABLE style_trials (
    id                      TEXT PRIMARY KEY,
    sample_id               TEXT NOT NULL REFERENCES writing_samples (id) ON DELETE CASCADE,
    -- The context at creation (results group by it).
    style_label             TEXT NOT NULL CHECK (style_label IN
                                ('text_messages', 'conversations', 'essays', 'professional', 'social', 'other')),
    model_id                TEXT NOT NULL,
    seed                    INTEGER NOT NULL CHECK (seed >= 0),
    -- Hidden display order, e.g. 'bca' (position -> arm).
    arm_order               TEXT NOT NULL CHECK (length(arm_order) = 3),
    created_at_ms           INTEGER NOT NULL,
    created_at_offset_min   INTEGER NOT NULL,
    judged_at_ms            INTEGER,
    judged_at_offset_min    INTEGER,
    CHECK ((judged_at_ms IS NULL) = (judged_at_offset_min IS NULL))
) STRICT;

CREATE INDEX style_trials_by_label ON style_trials (style_label, created_at_ms);
CREATE INDEX style_trials_by_sample ON style_trials (sample_id);

CREATE TABLE style_trial_drafts (
    trial_id            TEXT NOT NULL REFERENCES style_trials (id) ON DELETE CASCADE,
    arm                 TEXT NOT NULL CHECK (arm IN ('a', 'b', 'c')),
    draft_text          TEXT,
    -- Sample ids given as examples, comma-separated (empty for arm A).
    example_ids         TEXT NOT NULL,
    profile_distance    REAL,
    longest_copy        INTEGER NOT NULL,
    copy_share          REAL NOT NULL,
    unsupported         INTEGER NOT NULL,
    rating              INTEGER CHECK (rating BETWEEN 1 AND 5),
    best                INTEGER CHECK (best IN (0, 1)),
    edit_words          INTEGER,
    edit_ratio          REAL,
    edit_seconds        INTEGER,
    PRIMARY KEY (trial_id, arm)
) STRICT;
