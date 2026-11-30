-- Drift screen and guard (ADR 0007 §1, §4).
--   off_brief:      share of the draft's sentences sharing no content word
--                   with the brief (heuristic), 0–1.
--   drift_rewrites: times the drift guard had the draft written again.
ALTER TABLE style_trial_drafts ADD COLUMN off_brief REAL NOT NULL DEFAULT 0;
ALTER TABLE style_trial_drafts ADD COLUMN drift_rewrites INTEGER NOT NULL DEFAULT 0;
