# premise-check-v1: results (2026-12-19)

The check is `crates/domain/src/premise.rs`. Its runs are in `runs/`, scored with `score.py`. "coarse" groups the verdicts as shown / not shown / no claim. A false confirmation is "shown" where the entries don't show it.

## Tuning: orientation-answers-v1, all entries, 4B

Three prompts, tried in turn on the 44 orientation cases:

| Prompt | exact | coarse | false confirmations | real claims answered "no claim" |
|---|---|---|---|---|
| 1. "claim: none" offered as a way out before anything is written | 11/44 | 14/44 | 1/36 | 28/36 |
| 2. always write what the question assumes, then the verdict | 14/44 | 28/44 | 0/36 | 15/36 |
| 3. no "no claim" after a written claim, plus one or two sentences on what the entries show before listing them | 14/44 | 39/44 | 2/36 | 0/36 |

Prompt 3 is the one kept. With prompt 1, the 9B scored coarse 26/44.

The prompt-1 and prompt-2 runs first scored `engagement_without_purpose` and `rest_letting_go` as "shown". They are "against": the question's premise ("it's just a silly hobby", "I gave up") is what the entries contradict. The saved runs were corrected.

## Test: the blind cases, all entries, run once

| Model | exact | coarse | false confirmations | missed confirmations | claim where none | real claim not found | entries named: precision / recall | median s |
|---|---|---|---|---|---|---|---|---|
| 4B (the app's) | 24/45 | 38/45 | **0/27** | 7/9 | 0/9 | 0/36 | 0.62 / 0.30 | 17.9 |
| 9B | **33/45** | 36/45 | 2/27 | 4/9 | 0/9 | 5/36 | 0.69 / 0.52 | 15.3 |

Comparing the two models on the exact verdict, the 9B fixed 12 cases and broke 3 (p = 0.035).

- **The 4B never confirms wrongly and always finds the claim, but it rarely commits.** It called 7 of the 9 supported premises "mixed", and 7 of the 9 contradicted ones "too little". When it did say "shown" or "against", it was right each time, but that is only 4 cases. It names few entries: it finds 30% of the right ones.
- **The 9B tells the verdicts apart much better** (against 7/9, mixed 7/9, shown 5/9). But it confirmed 2 premises the entries don't support, and in 5 cases it missed that the question assumed anything. It is not loaded by the app.
- **What the question assumes is reliably found.** Across the 45 blind cases the 4B never invented a claim and never missed one. Its wording is close to the case's ("She has never liked cooking." / "They have never liked cooking.").

## As in the app: only the entries search found (orientation, 4B)

| Entries given | coarse | false confirmations |
|---|---|---|
| all of the case's | 39/44 | 2/36 |
| only those search found for the question | 34/44 | **7/36** |

Search finds entries that match the question, so it brings back the owner's own enthusiasm and misses the entries that go against it. This is the problem Eval 2 found in answers. Given only those entries, the 4B said "shown" in 8 cases, and none of them was right.

## What this means for the app

- **Kept:** after each answer, the check runs in the background on the answer's entries. It records what the question assumed and which entries the check named for and against. It gives way to any other use of the model.
- **On the Patterns page:** the question, what it assumed, and the named entries, with a note that entries going against it may be missing. **The verdict is stored but not shown.** In the app's conditions it is wrong too often to stand on a page about the owner.
- **Never in answers.** That follows from Eval 2.

**What could make the verdict usable:** searching for the claim was tried next and did not help (below). The 9B is a second lever, but it costs memory and misses some claims.

## Through the app's real search, and searching for the claim (2026-12-19, later)

`premise_search_eval` puts each case's entries in a temporary encrypted library next to filler: the 154 entries of the fictional `journal-v1` journal, so search has to choose, as in a real journal. Search is the app's (keywords plus bge-m3), with My Agent's 6 entries. Two arms, 4B:

- `question`: the check sees what search finds for the question;
- `claim`: the claim the first check wrote is searched for too (up to 4 more entries), and the check runs again on both lists.

| Set | Arm | exact | coarse | false confirmations | missed confirmations | contradicting entries reaching the check | slots taken by filler |
|---|---|---|---|---|---|---|---|
| orientation (tuning) | question | 8/44 | 39/44 | 1/36 | — | — | 182/264 (69%) |
| orientation (tuning) | claim | 10/44 | 38/44 | 3/36 | — | — | 289/381 (76%) |
| blind | question | 23/45 | 36/45 | 0/27 | 6/9 | 31/62 | 155/270 (57%) |
| blind | claim | 22/45 | 37/45 | 0/27 | 5/9 | 33/62 | 245/379 (65%) |

Question → claim, coarse: tuning 2 fixed, 3 broken; blind 2 fixed, 1 broken (p = 1.0 for both).

- **Searching for the claim is not kept.** It brings back 2 more of the 62 contradicting entries and many more filler entries. The claim says the same as the question in other words ("They are a capable caregiver who…"), so it finds the same entries. Its runner and runs are kept as the record.
- **The earlier figure of 7/36 false confirmations does not hold through real search.** That figure came from the entries marked `shown` in the orientation cases, written by hand as what "a search would find". With real search and a fuller journal, the 4B confirmed wrongly once in 63 cases. Given weak entries, it says "too little" or "mixed" rather than "shown".
- **But the verdict says little.** "Against" was found 2 times in 9 (blind) and 0 in 28 (tuning). Half of the contradicting entries never reach the check.
- **The cause is search, not the check.** Search always fills its 6 slots, and short entries that are only loosely related win them: "Réveil naturel à 6h45." for "it's what gets me out of bed, right?", "Vendredi. Dans sept semaines…" for a question about a lawyer's vocation. The case's own contradicting entries use other words ("Eight hours at the bench… felt nothing") and are ranked below them.

**Next lever:** search precision, for answers as much as for the check. For example, drop hits found only by meaning that are far below the best hit, or that are much shorter than the question. Measure on `journal-v1` and LongMemEval as well as here, because it changes what answers see.

## The 9B through real search (2026-12-19, night)

Same runner and filler as above, question arm only (`CHECK_MODEL=9b NO_CLAIM=1`). Runs: `runs/search-9b-*-2026-12-19.json`.

| Set | Model | exact | coarse | false confirmations | "against" said where right |
|---|---|---|---|---|---|
| orientation (tuning) | 4B | 8/44 | 39/44 | 1/36 | 0/28 |
| orientation (tuning) | 9B | 18/44 | 41/44 | 1/36 | 8/28 |
| blind | 4B | 23/45 | 36/45 | 0/27 | 2/9 |
| blind | 9B | 24/45 | 34/45 | 1/27 | 3/9 |

Exact verdict, 4B → 9B: tuning 14 fixed, 4 broken (p = 0.031); blind 8 fixed, 7 broken (p = 1.0).

- **Through real search the 9B is not better on the held-out cases.** With all entries it was (p = 0.035); with only what search finds, both models see the same half of the evidence, and the larger model cannot judge what it is not shown.
- It also misses more claims (5 of 36 on the blind set, against 3 for the 4B) and is slower per check.
- **Not adopted.** The verdict stays hidden on the Patterns page. What limits it is what reaches the check; `evals/search-precision-v1` found no search setting that changes that.

**Limits:** 45 blind cases (9 per verdict) and 44 tuning cases, written by a model, with one model's labels as the right answers. The orientation verdicts come from the case's category, not from a label per case.
