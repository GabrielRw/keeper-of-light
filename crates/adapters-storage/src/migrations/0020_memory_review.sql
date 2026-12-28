-- A memory whose entry was edited or deleted while another entry still
-- supports it is kept, but its wording may echo the removed text: it stays out
-- of answers until the owner checks it (memory-research experiment 1).
ALTER TABLE memory_claims ADD COLUMN needs_review INTEGER NOT NULL DEFAULT 0 CHECK (needs_review IN (0, 1));
