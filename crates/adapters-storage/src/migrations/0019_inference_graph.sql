-- ADR 0019 (experimental): the inference graph. Propositions, the steps
-- that derive them, conflicts between them, and their revision history.
-- Nothing in the app writes here yet; the tables exist so the design can be
-- tested on a real library (adapter tests and the korzybski-v1 eval).
--
-- Rules:
-- - `origin` says where the words come from: 'recorded' (a verbatim quote,
--   with the quoted text's real authorship) or 'generated' (written by the
--   system, always 'ai_generated'). The CHECKs make a generated statement
--   posing as the user's impossible to store.
-- - Steps are 'recorded' (the author's own stated reasoning, quoted) or
--   'reconstructed' (one possible route the system proposed).
-- - Forgetting a source erases every proposition quoted from it, every step
--   quoting it, and everything derived from those (their text was produced
--   from it): see the trigger at the end.

CREATE TABLE inference_propositions (
    id                      TEXT PRIMARY KEY,
    text                    TEXT NOT NULL,
    origin                  TEXT NOT NULL CHECK (origin IN ('recorded', 'generated')),
    author                  TEXT NOT NULL CHECK (author IN ('user', 'third_party', 'ai_generated', 'unknown')),
    generated_by            TEXT,
    source_id               TEXT REFERENCES sources (id) ON DELETE CASCADE,
    segment_id              TEXT,
    byte_start              INTEGER,
    byte_end                INTEGER,
    quote                   TEXT,
    written_at_ms           INTEGER,
    written_at_offset_min   INTEGER,
    as_of_ms                INTEGER NOT NULL,
    as_of_offset_min        INTEGER NOT NULL,
    scope                   TEXT NOT NULL CHECK (scope IN ('particular', 'some', 'most', 'all')),
    review                  TEXT NOT NULL CHECK (review IN ('unreviewed', 'confirmed', 'rejected')),
    retracted               INTEGER NOT NULL CHECK (retracted IN (0, 1)),
    -- One limit per line (non-allness notes).
    limits                  TEXT NOT NULL DEFAULT '',
    CHECK (
        (origin = 'generated' AND author = 'ai_generated' AND generated_by IS NOT NULL AND source_id IS NULL)
        OR (origin = 'recorded' AND generated_by IS NULL AND source_id IS NOT NULL AND quote IS NOT NULL
            AND segment_id IS NOT NULL AND byte_start IS NOT NULL AND byte_end > byte_start
            AND written_at_ms IS NOT NULL AND written_at_offset_min IS NOT NULL)
    )
) STRICT;

CREATE INDEX inference_propositions_by_source ON inference_propositions (source_id);

CREATE TABLE inference_steps (
    id                      TEXT PRIMARY KEY,
    conclusion_id           TEXT NOT NULL REFERENCES inference_propositions (id) ON DELETE CASCADE,
    kind                    TEXT NOT NULL,
    derivation              TEXT NOT NULL CHECK (derivation IN ('recorded', 'reconstructed')),
    reconstructed_by        TEXT,
    source_id               TEXT REFERENCES sources (id) ON DELETE CASCADE,
    segment_id              TEXT,
    byte_start              INTEGER,
    byte_end                INTEGER,
    quote                   TEXT,
    written_at_ms           INTEGER,
    written_at_offset_min   INTEGER,
    retracted               INTEGER NOT NULL CHECK (retracted IN (0, 1)),
    CHECK (
        (derivation = 'reconstructed' AND reconstructed_by IS NOT NULL AND source_id IS NULL)
        OR (derivation = 'recorded' AND reconstructed_by IS NULL AND source_id IS NOT NULL AND quote IS NOT NULL
            AND segment_id IS NOT NULL AND byte_end > byte_start AND written_at_ms IS NOT NULL)
    )
) STRICT;

CREATE INDEX inference_steps_by_conclusion ON inference_steps (conclusion_id);

CREATE TABLE inference_premises (
    step_id                 TEXT NOT NULL REFERENCES inference_steps (id) ON DELETE CASCADE,
    seq                     INTEGER NOT NULL CHECK (seq >= 0),
    proposition_id          TEXT NOT NULL REFERENCES inference_propositions (id) ON DELETE CASCADE,
    explicit                INTEGER NOT NULL CHECK (explicit IN (0, 1)),
    PRIMARY KEY (step_id, seq),
    UNIQUE (step_id, proposition_id)
) STRICT;

CREATE INDEX inference_premises_by_proposition ON inference_premises (proposition_id);

-- A step that lost a premise would look better supported than it is: drop it.
CREATE TRIGGER inference_premise_gone AFTER DELETE ON inference_premises
BEGIN
    DELETE FROM inference_steps WHERE id = OLD.step_id;
END;

CREATE TABLE inference_conflicts (
    a   TEXT NOT NULL REFERENCES inference_propositions (id) ON DELETE CASCADE,
    b   TEXT NOT NULL REFERENCES inference_propositions (id) ON DELETE CASCADE,
    CHECK (a < b),
    PRIMARY KEY (a, b)
) STRICT;

CREATE TABLE inference_revisions (
    seq                     INTEGER PRIMARY KEY AUTOINCREMENT,
    proposition_id          TEXT NOT NULL REFERENCES inference_propositions (id) ON DELETE CASCADE,
    at_ms                   INTEGER NOT NULL,
    at_offset_min           INTEGER NOT NULL,
    review                  TEXT NOT NULL CHECK (review IN ('unreviewed', 'confirmed', 'rejected')),
    retracted               INTEGER NOT NULL CHECK (retracted IN (0, 1))
) STRICT;

CREATE INDEX inference_revisions_by_proposition ON inference_revisions (proposition_id, seq);

-- Forgetting a source: erase what was quoted from it and everything derived
-- downstream, before the cascades run.
CREATE TRIGGER inference_forget_source BEFORE DELETE ON sources
BEGIN
    DELETE FROM inference_propositions WHERE id IN (
        WITH RECURSIVE down(id) AS (
            SELECT id FROM inference_propositions WHERE source_id = OLD.id
            UNION
            SELECT conclusion_id FROM inference_steps WHERE source_id = OLD.id
            UNION
            SELECT s.conclusion_id
            FROM inference_premises p
            JOIN inference_steps s ON s.id = p.step_id
            JOIN down ON down.id = p.proposition_id
        )
        SELECT id FROM down
    );
END;
