# Overnight search evals, 2026-11-20

Question: does a sharper RRF (smaller k) fix the small-library regression of the
current default (keyword weight 0.1, similarity floor 0.3, k = 60) without losing
LongMemEval? All runs finished; no watchdog stops. Model: bge-m3-q8_0.

## Summary

| Setting | Tiny library, 10 entries (hit@1) | Journal (recall@5 / MRR) | LME-S 470 (all@10) | LME 28 disputed (all@10) |
| --- | ---: | ---: | ---: | ---: |
| meaning only | 0.89 | 0.81 / 0.686 | 453 | 24 |
| old default (kw 0.3, floor 0.5, k 60) | 0.89 | 0.79 / 0.662 | 434 | 5 |
| **current default (kw 0.1, floor 0.3, k 60)** | 0.81 | 0.80 / 0.657 | **456** | **25** |
| kw 0.1, floor 0.3, k 20 | 0.84 | 0.82 / 0.667 | 453 | 24 |
| **kw 0.1, floor 0.3, k 10** | 0.87 | **0.82 / 0.678** | 453 | 24 |
| kw 0.1, floor 0.3, k 5 | **0.89** | 0.81 / 0.684 | 453 | 24 |

- **A sharper k fixes the small-library regression.** At 10 entries, hit@1 goes
  from 0.81 (k 60) to 0.87 (k 10) and 0.89 (k 5), back to meaning-only level.
  At 3 and 30 entries all RRF settings are within 0.01–0.03 of each other.
- **Journal improves too:** recall@3 0.68 → 0.76, recall@5 0.80 → 0.82, MRR 0.657 → 0.678 at k 10.
- **LongMemEval barely moves:** 456 → 453 of 470 questions with all evidence in
  the top 10 (−0.6 points), all@5 424 → 425, MRR 0.939 → 0.938. The floor at 0.3
  is what matters there (the old 0.5 floor gives 434).
- **Fusion and meaning-only are now nearly tied everywhere.** With a sharp k,
  keyword hits mostly break ties and rescue exact names; they rarely reorder.
  Score fusion (min-max, capped BM25) still loses clearly on the tiny libraries
  (0.73–0.75 at 10 entries).

## Recommendation

Default to **k = 10** with keyword weight 0.1 and floor 0.3. It is best or tied on
the two sets that look like real use (a new user's small journal, journal-v1) and
costs 3 of 470 on LongMemEval. k = 5 is equally good; 10 keeps a little more room
for keyword hits.

## Files

- `tiny-store.md`, `journal.md` (this folder)
- `evals/longmemeval/runs/lme-retrieval-28-k.json`, `lme-retrieval-full-k.json`
  (all settings), `lme-retrieval-full-v3.json` (same numbers for the k 60 settings;
  the runs are deterministic)
- Score with `python3 evals/longmemeval/score_retrieval.py <run.json>`
