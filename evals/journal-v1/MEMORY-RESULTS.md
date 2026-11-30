# Memory extraction eval: results (2026-11-16, updated 2026-11-17)

Measures M4's memory proposals against gold memories written by hand for 36 entries of `journal-v1` (`memories.json`: 51 core, 35 optional, plus traps for other people's actions). Run on a MacBook Air M4 (24 GB), release build, Q4_K_M models, one run per configuration (temperature 0.2, seed 7).

Reproduce:

```bash
cargo run --release -p pai-adapters-model --example memory_eval -- models evals/journal-v1 evals/journal-v1/runs/memories-v6-s7.json --gender feminine --seed 7
python3 evals/journal-v1/grade_pool.py todo evals/journal-v1/runs/memories-v6-s7.json   # grade what is new
python3 evals/journal-v1/score_memories.py evals/journal-v1/runs/memories-v6-s7.json
```

`--model file.gguf` tries another chat model. Full reports, with every proposal, are in `runs/*.md`.

## Prompt v6 and the check as a flag (2026-11-17)

v5 added a yes/no check per proposal that dropped any "no". It cut wrong proposals from 18% to 11% but also dropped 17% of correct ones. An analysis with Fable 5.2 (field order, research on constrained decoding and verifiers) led to v6:

- **Field order.** Each memory is written as `quote` → `who` (user, both, other) → `status` (did, wants_or_plans, feels_or_thinks, habit) → `statement` → `kind`. A memory about someone else ends at `who`, and `preference`/`value` are only allowed for habits, feelings and opinions. In v3–v5, `preference` proposals were wrong 30–38% of the time against 12–18% for other kinds.
- **The check flags, it no longer drops.** Doubted proposals stay in the review queue, listed last with a warning.
- **The owner's gender** from the persona settings is passed to the extractor.

Three seeds of v6 and two more seeds of v4, graded **blind**: every new (entry, statement, quote) was graded once, shuffled, without knowing the run (`runs/grades-pool.json`, `grade_pool.py`).

| Measure | v4, seeds 11 / 13 | v6, seeds 7 / 11 / 13 |
| --- | --- | --- |
| Proposals shown: wrong | 28% / 33% | **12% / 9% / 11%** |
| Proposals shown: accurate | 54% / 49% | **73% / 71% / 72%** |
| Proposals shown: trivial | 18% / 18% | 15% / 20% / 17% |
| Core memories found by an accurate statement | 78% / 76% | 78% / 84% / 78% |
| Dropped: quote not verbatim | 3% / 6% | 7% / 5% / 5% |
| Misattributed (trap fired) | 5% / 6% | 2% / 1% / 1% |
| Seconds per entry, check included | 19 / 20 | 31 / 33 / 24 |

The check, as a flag on v6: 15–16% of proposals are doubted. 29–38% of doubted proposals are wrong, against 4–8% of the others. It flags 5–11% of accurate proposals, which stay visible.

**Decision:** v6 with the check as a flag is the default. It meets the bar set before the runs (wrong ≤ 12%, core found by an accurate statement ≥ 78%, quotes dropped ≤ 10%).

**Speed (2026-11-17).** The 24–33 s per entry above were inflated by the Mac's state after a restart. Each run now records every model call (`calls` in the run JSON). A clean run of seed 7 took 20.9 s per entry: extraction 16.5 s, each check 1.4 s. The chat worker now snapshots the model's state after the shared start of a prompt and restores it on the next call that starts the same way (Qwen3.5 is a hybrid recurrent model, so its cache cannot be cut back to a prefix). Checks of one entry share the entry; extractions share the system prompt. Measured on seed 7 (`memories-v6r-s7`): each check fell from 1.4 s to 0.8 s (61% of its prompt reused), but taking the snapshot added about 1.8 s to each extraction, and the check's snapshot replaces the system prompt's, so the entry total stayed at 20.8 s. Proposals and doubted flags were identical, 104 of 104. Next: keep a second snapshot for the system prompt.

**Review order.** Doubted proposals come last. Before them: plans and decisions, then habits, then feelings and opinions, then one-off events (`did`), which were the trivial ones (27% trivial).

**Grading check (2026-11-17):** the pool reuses earlier, non-blind grades for statements seen before, so v4 seed 7 (18% wrong) was regraded blind: 95% agreement with the old grades, Cohen's kappa 0.92, 21% wrong. The grader's standard did not drift much: v4 genuinely varies between seeds (21%, 28%, 33% wrong), and statements that recur across seeds tend to be the model's better ones. One grader (Claude), who had seen these statements before; one fictional diarist.

**Anchor set:** `anchor.json` freezes 60 graded items (26 accurate, 14 trivial, 20 wrong). Every future grading batch, and a second grader, regrades them (`grade_pool.py anchor list`, `agree anchor`); a batch is comparable only if kappa is at least 0.7. `anchor-grading.md` is the sheet for the owner.

## Earlier results (v3–v4)

## Results

| Measure | 4B, prompt v3 | 9B, prompt v3 | 4B, prompt v4 |
| --- | --- | --- | --- |
| Core memories found (quote in the right passage) | 86% | 94% | 82% |
| … on the 12 long-entry core memories | 67% | 75% | 58% |
| Core memories found by an accurate statement | 86% | 92% | 80% |
| Kept proposals: accurate | 59% | 63% | 62% |
| Kept proposals: true but trivial | 21% | 18% | 20% |
| Kept proposals: wrong | 20% | 18% | 18% |
| Statement in the wrong language | 22% | 20% | **0%** |
| Dropped: quote not verbatim | 1% | 2% | 6% |
| Kind agrees with gold | 52% | 63% | 57% |
| Seconds per entry (mean / max) | 16 / 32 | 26 / 52 | 18 / 38 |

"Accurate", "trivial" and "wrong" are hand grades of every kept proposal (`runs/*.grades.json`). Claude graded them while building the eval; the owner may regrade. With 36 entries and one run each, differences of a few points are noise.

## Reading

**Quotes are reliable.** 94–99% of quotes are verbatim, and the check drops the rest. Every kept proposal points to a real passage, but its statement can still be wrong (below).

**Recall is good, except at the end of long entries.** Core memories are found 80–94% of the time. The misses are mostly key facts near the end of long entries: the 20% budget cut (e021), asking Sophie for 80% (e104), and the approved 80% schedule (e133).

**About one kept proposal in five is wrong, and the quote doesn't reveal it.** The quote points to the right passage, but the statement:
- credits someone else's action or opinion to the user: Thomas grading essays, Bastien's spacing rule, Thomas's "cette année était belle", "Accepts coffee offered by Bastien" when the user refused;
- distorts the passage: "Rode a tandem with Mateo", "Préfère marcher plutôt que courir" (the entry says the opposite), "Spent an hour in Spanish" (30 minutes);
- reads sarcasm literally: "Trouve le plafond intéressant à 4h10".

The keyword traps catch only 5–8 of these 27–30 wrong proposals. Catching them needs hand grades or a stronger check.

**About one proposal in five is trivia** (a lukewarm beer, the restaurant's menu).

**Kinds are unreliable.** The model overuses `preference`, and agrees with the gold kind only about half the time.

**The 9B model is not worth it yet.** It finds a few more core memories and is slightly more accurate, but takes 1.6 times longer per entry, and its wrong-language rate was just as high.

**Prompt v4 fixes the language and is kept.** v4 detects the entry's language in code and states it in the request ("Write every statement in English"). Wrong-language statements went from 22% to 0%. The other measures moved within noise. One side effect: English statements now sometimes guess the user's gender ("his brother").

**Memory retrieval now uses the user's own words.** v4's statements are sometimes shorter. In the real-model M4 test, the approved memory "Préfère courir avant le travail" had lost the words "me met de bonne humeur", so the question "Qu'est-ce qui me met de bonne humeur le matin ?" no longer reached it. A memory's vector is now computed from its statement and its quote. Migration 0004 clears the old vectors, and they are recomputed when needed.

## What this means

- **Review stays mandatory.** With about 18% wrong proposals, automatic approval is not justified. The review queue shows the quote, which lets the user catch these errors.
- **Candidate next steps,** each to be measured with this eval:
  1. A second check per proposal: a short yes/no prompt asking whether the quote supports the statement *as something about the user*. This targets misattribution and distortion.
  2. Pass the owner's grammatical gender (already in the persona settings) to the extractor, as for My Agent.
  3. Split long entries, or ask a second time about their second half, to recover facts near the end.
  4. Rank or cap trivial proposals.
- **Gold limits:** one fictional diarist, 36 entries, gold memories and grades written by the same grader.
