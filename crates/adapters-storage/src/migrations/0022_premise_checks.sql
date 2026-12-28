-- What a question took for granted about the owner, and which of the entries
-- given with the answer show it or go against it (premise check,
-- evals/premise-check-v1). Kept for the Patterns page, never given to the
-- answer model. Keyed on the answer: deleting the conversation, or
-- forgetting a source the answer was given (which deletes the answer),
-- deletes the check too, since the check only sees the answer's entries.
-- Questions that take nothing for granted are not stored.

CREATE TABLE premise_checks (
    answer_id               TEXT PRIMARY KEY REFERENCES agent_messages (id) ON DELETE CASCADE,
    claim                   TEXT NOT NULL,
    verdict                 TEXT NOT NULL CHECK (verdict IN ('shown', 'against', 'mixed', 'too_little')),
    model_id                TEXT NOT NULL,
    checked_at_ms           INTEGER NOT NULL,
    checked_at_offset_min   INTEGER NOT NULL
) STRICT;

CREATE TABLE premise_check_entries (
    answer_id   TEXT NOT NULL REFERENCES premise_checks (answer_id) ON DELETE CASCADE,
    side        TEXT NOT NULL CHECK (side IN ('for', 'against')),
    entry_id    TEXT NOT NULL,
    source_id   TEXT NOT NULL,
    PRIMARY KEY (answer_id, side, entry_id)
) STRICT;
