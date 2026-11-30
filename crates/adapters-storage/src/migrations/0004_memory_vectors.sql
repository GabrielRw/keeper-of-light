-- Memory vectors are now computed from the statement and its quote (they were
-- the statement alone). Drop the old ones; they are recomputed when needed.
DELETE FROM claim_vectors;
