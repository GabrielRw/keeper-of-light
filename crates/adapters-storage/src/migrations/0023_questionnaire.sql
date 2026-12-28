-- The owner's answers to the IPIP-50 questionnaire, and passages of their
-- journal they chose to show beside a trait (ADR 0021). The map is drawn
-- from the answers only; no model reads or writes either table, and neither
-- is given to the answer model. One sheet at a time: answering again
-- replaces it. A passage goes with its entry when that is edited or forgotten.

CREATE TABLE questionnaire_sheet (
    only_row                INTEGER PRIMARY KEY CHECK (only_row = 1),
    answers                 TEXT NOT NULL CHECK (length(answers) = 50 AND answers NOT GLOB '*[^1-5]*'),
    answered_at_ms          INTEGER NOT NULL,
    answered_at_offset_min  INTEGER NOT NULL
) STRICT;

CREATE TABLE trait_examples (
    entry_id    TEXT NOT NULL REFERENCES journal_entries (id) ON DELETE CASCADE,
    factor      TEXT NOT NULL CHECK (factor IN
                    ('extraversion', 'agreeableness', 'conscientiousness', 'stability', 'intellect')),
    high        INTEGER NOT NULL CHECK (high IN (0, 1)),
    quote       TEXT NOT NULL CHECK (length(quote) > 0),
    PRIMARY KEY (entry_id, factor, quote)
) STRICT;
