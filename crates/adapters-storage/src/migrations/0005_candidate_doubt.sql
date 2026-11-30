-- Prompt v6. The extractor's own check can doubt a proposal: doubted ones
-- are still shown, last and with a warning, instead of being dropped.
-- `occurrence` is the model's status label (did, wants_or_plans,
-- feels_or_thinks, habit), used to review plans before one-off events.
ALTER TABLE memory_candidates ADD COLUMN doubted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE memory_candidates ADD COLUMN occurrence TEXT;
