-- Meaning-level drift check (ADR 0007 §1, §4).
--   borrowed: share of the draft's sentences closer in meaning (embedding
--             cosine) to a shown example than to the brief; NULL when no
--             embedding model was available.
ALTER TABLE style_trial_drafts ADD COLUMN borrowed REAL;
