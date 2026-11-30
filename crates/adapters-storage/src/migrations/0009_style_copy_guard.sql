-- Style test, round 2 (ADR 0007 §1 and §4): two more automatic screens per draft.
--   lifted:   names and numbers not in the brief that are in a shown example.
--   rewrites: times the copy guard had the draft written again.
ALTER TABLE style_trial_drafts ADD COLUMN lifted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE style_trial_drafts ADD COLUMN rewrites INTEGER NOT NULL DEFAULT 0;
