-- M3: private agent conversations, stored apart from the journal
-- (owner decision 2026-11-16: agent questions and answers are never journal
-- entries; answers are AI-generated text, never the user's own writing).

CREATE TABLE agent_conversations (
    id                      TEXT PRIMARY KEY,
    title                   TEXT NOT NULL,
    created_at_ms           INTEGER NOT NULL,
    created_at_offset_min   INTEGER NOT NULL
) STRICT;

CREATE TABLE agent_messages (
    id                      TEXT PRIMARY KEY,
    conversation_id         TEXT NOT NULL REFERENCES agent_conversations (id) ON DELETE CASCADE,
    seq                     INTEGER NOT NULL,
    role                    TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
    content                 TEXT NOT NULL,
    created_at_ms           INTEGER NOT NULL,
    created_at_offset_min   INTEGER NOT NULL,
    -- Assistant messages only: which model, and how the generation went.
    model_id                TEXT,
    prompt_tokens           INTEGER,
    generated_tokens        INTEGER,
    ttft_ms                 INTEGER,
    total_ms                INTEGER,
    stopped                 INTEGER,
    UNIQUE (conversation_id, seq)
) STRICT;

-- Which journal entries an answer was given. Not a foreign key to sources on
-- purpose: forgetting a source deletes the *answers* (they may paraphrase it),
-- which `forget_source` does explicitly.
CREATE TABLE agent_message_evidence (
    message_id  TEXT NOT NULL REFERENCES agent_messages (id) ON DELETE CASCADE,
    number      INTEGER NOT NULL CHECK (number >= 1),
    entry_id    TEXT NOT NULL,
    source_id   TEXT NOT NULL,
    cited       INTEGER NOT NULL CHECK (cited IN (0, 1)),
    PRIMARY KEY (message_id, number)
) STRICT;

CREATE INDEX agent_message_evidence_by_source ON agent_message_evidence (source_id);
