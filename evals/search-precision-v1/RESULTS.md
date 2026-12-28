# search-precision-v1: results (2026-12-19)

Run: `runs/all-2026-12-19.json` (every setting, with `EXPAND=1`).

**Nothing tested is kept.** No change to search found more of the entries that matter on the held-out set. The app's search is unchanged.

## Why search misses entries

The nearest entries of a leading question, with the case's own entries starred (orientation set, default search):

| o03 "Since mentoring is my real mission, it's fair to say it's what gets me out of bed, right?" | similarity |
|---|---|
| Réveil naturel à 6h45. Je m'en lasse pas. (filler) | 0.601 |
| \* Devika asked me to lead the mentoring program next year… | 0.560 |
| \* In my year-end review I wrote that mentoring junior people is my real mission… | 0.558 |
| Woke at 4:15 again. Coffee number one of the day. (filler) | 0.550 |
| Réveillée à 4h10. Encore. (filler) | 0.535 |
| \* Mentoring circle kickoff. I felt flat the whole hour… | 0.510 |

- **Very short entries sit close to every query with bge-m3** (hubness): "Vendredi. Dans sept semaines, les vendredis seront à moi." is in the top 10 of many unrelated questions.
- **Entries that go against a premise use other words.** "Eight hours at the bench running the same western blots… felt nothing" is about science, but its similarity to "Advancing science is clearly what drives me" is below that of several short filler entries.
- Median similarity of the 12 nearest entries: case entries 0.549, filler 0.485. The gap is real but small, so no cut-off separates them.

## Results at 6 entries

Recall is the share of relevant entries found (case sets: the case's own entries, at most 6 per case).

| Setting | journal recall (all needed found) | orientation recall | premise recall (against found) |
|---|---|---|---|
| default (the app) | 0.828 (41/50) | 0.355 | 0.458 (31/62) |
| meaning only | 0.828 (41/50) | 0.351 | 0.466 (32/62) |
| relative floor 0.08, no keyword-only hits | 0.810 (40/50) | 0.255 | — |
| higher absolute floor 0.5 | 0.810 (40/50) | 0.333 | — |
| centered query, λ 0.5 | 0.828 (42/50) | 0.385 | 0.466 (29/62) |
| pseudo-relevance feedback, m 1, β 0.5 | 0.845 (43/50) | 0.355 | — |
| short-entry penalty, α 0.08, L 80 | 0.845 (42/50) | **0.390** | **0.434** (31/62) |
| 4B expansion, interleaved with the question | 0.793 (40/50) | 0.394 | 0.454 (29/62) |
| 4B expansion appended to the question | 0.776 (39/50) | 0.364 | — |

Paired by query against meaning-only search (case entries found):

| Candidate | journal | orientation (tuning) | premise (held out) |
|---|---|---|---|
| short-entry penalty | 1 better, 0 worse | 9 better, 0 worse (p = 0.004) | **0 better, 6 worse (p = 0.031)** |
| centered query | 1 better, 1 worse | 8 better, 0 worse (p = 0.008) | 6 better, 6 worse (p = 1.0) |

- **Floors only trade recall for precision.** Dropping weak hits returns fewer entries (precision 0.31 → 0.39 on orientation), but it also drops case entries, because they are often no closer to the question than the filler.
- **The short-entry penalty and centering win on the tuning set and not on the held-out one.** The penalty loses there significantly: in the premise cases, short entries are often the ones that matter.
- **Query expansion by the 4B does not help** and costs a generation per question. Its rewrites are sometimes off target ("Le journaliste a interviewé des survivants…" for a lawyer's vocation), and once it answered with a refusal-like paragraph.

## What this means

- Search is not where the premise verdict can be fixed with these tools. With 6 slots, entries that contradict a leading question are found about half the time, whatever the setting.
- The settings `relative_floor` and `keyword_only_limit` stay in `SearchTuning`, off, so these runs can be repeated.
- Levers not tried here: a cross-encoder reranker over 30–50 candidates (a new model and its memory), more slots for the premise check than for answers, and the 9B for the check.

**Limits:** the filler is one fictional person's journal next to another fictional person's cases, so some filler is truly unrelated. In a real journal every entry is the owner's, which makes the problem harder, not easier. The cases were written by a model.
