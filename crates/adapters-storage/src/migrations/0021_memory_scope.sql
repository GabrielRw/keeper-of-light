-- How often the owner says a memory is true, chosen when approving it
-- (ADR 0019 phase 2). NULL for memories approved before it was asked: they
-- are not checked against their evidence.
ALTER TABLE memory_claims ADD COLUMN scope TEXT CHECK (scope IN ('particular', 'some', 'most', 'all'));
