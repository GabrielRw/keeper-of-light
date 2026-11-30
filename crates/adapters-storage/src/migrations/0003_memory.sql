-- M4: memory consolidation (ADR-0002). Candidates are proposals; claims are
-- what the user approved. Nothing moves from one to the other without review.

-- Per-entry consolidation state: the durable job queue. Pending work is
-- "entries without a done row for the current extractor", so a crash loses at
-- most the entry in progress.
CREATE TABLE consolidation_jobs (
    source_id                   TEXT NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    extractor_id                TEXT NOT NULL,
    done                        INTEGER NOT NULL CHECK (done IN (0, 1)),
    attempts                    INTEGER NOT NULL,
    last_error                  TEXT,
    last_attempt_ms             INTEGER NOT NULL,
    last_attempt_offset_min     INTEGER NOT NULL,
    PRIMARY KEY (source_id, extractor_id)
) STRICT;

CREATE TABLE memory_candidates (
    id                      TEXT PRIMARY KEY,
    kind                    TEXT NOT NULL,
    statement               TEXT NOT NULL,
    source_id               TEXT NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    segment_id              TEXT NOT NULL,
    byte_start              INTEGER NOT NULL,
    byte_end                INTEGER NOT NULL,
    quote                   TEXT NOT NULL,
    written_at_ms           INTEGER NOT NULL,
    written_at_offset_min   INTEGER NOT NULL,
    proposed_at_ms          INTEGER NOT NULL,
    proposed_at_offset_min  INTEGER NOT NULL,
    extractor_id            TEXT NOT NULL,
    status                  TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'rejected')),
    similar_to              TEXT,
    -- The memory it became (approved) or was merged into.
    claim_id                TEXT,
    reviewed_at_ms          INTEGER
) STRICT;

CREATE INDEX memory_candidates_by_status ON memory_candidates (status, proposed_at_ms);
CREATE INDEX memory_candidates_by_source ON memory_candidates (source_id);
CREATE INDEX memory_candidates_by_claim ON memory_candidates (claim_id);

CREATE TABLE memory_claims (
    id                      TEXT PRIMARY KEY,
    kind                    TEXT NOT NULL,
    statement               TEXT NOT NULL,
    as_of_ms                INTEGER NOT NULL,
    as_of_offset_min        INTEGER NOT NULL,
    approved_at_ms          INTEGER NOT NULL,
    approved_at_offset_min  INTEGER NOT NULL,
    -- Set when a newer memory replaced this one (kept as history).
    superseded_by           TEXT
) STRICT;

-- Where each memory comes from. Not a foreign key to sources: forgetting a
-- source deletes the *memories* derived from it, done by `forget_source`.
CREATE TABLE claim_evidence (
    claim_id                TEXT NOT NULL REFERENCES memory_claims (id) ON DELETE CASCADE,
    seq                     INTEGER NOT NULL,
    source_id               TEXT NOT NULL,
    segment_id              TEXT NOT NULL,
    byte_start              INTEGER NOT NULL,
    byte_end                INTEGER NOT NULL,
    quote                   TEXT NOT NULL,
    written_at_ms           INTEGER NOT NULL,
    written_at_offset_min   INTEGER NOT NULL,
    PRIMARY KEY (claim_id, seq)
) STRICT;

CREATE INDEX claim_evidence_by_source ON claim_evidence (source_id);

CREATE TABLE claim_vectors (
    claim_id    TEXT PRIMARY KEY REFERENCES memory_claims (id) ON DELETE CASCADE,
    model_id    TEXT NOT NULL,
    vector      BLOB NOT NULL
) STRICT;

-- Which memories an agent answer was given; forgetting one erases the answer.
CREATE TABLE agent_message_memories (
    message_id  TEXT NOT NULL REFERENCES agent_messages (id) ON DELETE CASCADE,
    number      INTEGER NOT NULL CHECK (number >= 1),
    claim_id    TEXT NOT NULL,
    cited       INTEGER NOT NULL CHECK (cited IN (0, 1)),
    PRIMARY KEY (message_id, number)
) STRICT;

CREATE INDEX agent_message_memories_by_claim ON agent_message_memories (claim_id);
