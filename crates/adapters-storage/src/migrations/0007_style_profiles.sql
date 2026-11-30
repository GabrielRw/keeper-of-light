-- Style Studio slice 2 (ADR 0006 §6–§7): example vectors and the owner's
-- overrides of profile observations. Profiles themselves are computed on
-- demand from the samples, so nothing else is stored.

-- One vector per sample (the model that made it is recorded; a new model
-- re-embeds on demand). Deleting a sample deletes its vector.
CREATE TABLE sample_vectors (
    sample_id   TEXT PRIMARY KEY REFERENCES writing_samples (id) ON DELETE CASCADE,
    model_id    TEXT NOT NULL,
    vector      BLOB NOT NULL
) STRICT;

-- Hide or reword an observation of one profile. The key is a kind code, or a
-- kind code plus a hash for openings, closings and phrases: it never holds
-- sample text. `corrected_text` is the owner's own wording.
CREATE TABLE style_observation_overrides (
    style_label         TEXT NOT NULL CHECK (style_label IN
                            ('text_messages', 'conversations', 'essays', 'professional', 'social', 'other')),
    observation_key     TEXT NOT NULL,
    action              TEXT NOT NULL CHECK (action IN ('hidden', 'corrected')),
    corrected_text      TEXT,
    updated_at_ms       INTEGER NOT NULL,
    CHECK ((action = 'corrected') = (corrected_text IS NOT NULL)),
    PRIMARY KEY (style_label, observation_key)
) STRICT;
