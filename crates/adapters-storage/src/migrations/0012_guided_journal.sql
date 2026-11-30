-- Guided journal (ADR 0008). Answers of one sitting share a session id;
-- plain entries have none. The question an answer responds to is stored as
-- segment 1 of the answer's source (actual_author = 'ai_generated', no
-- chunks) with an 'assistant' turn, so no schema change is needed for it.
ALTER TABLE journal_entries ADD COLUMN session_id TEXT;

CREATE INDEX journal_entries_by_session ON journal_entries (session_id, created_at_ms)
    WHERE session_id IS NOT NULL;
