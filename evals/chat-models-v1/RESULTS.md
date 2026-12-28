# Results, 2026-12-27

**Kept: Qwen3.5-4B.** With instructions of its own, Ministral 3 8B gets close, but it is not better, and it is slower and about twice the size. Ministral 3 3B is faster and clearly weaker.

## With the app's instructions as they are

Judged by Qwen3.5-9B, except the claim check and memory finding, which are scored without a judge.

| Test | Qwen 4B | Ministral 3B | Ministral 8B |
|---|---|---|---|
| Answers from memory (v1 + v2) | 77/84 | 66/84 | 67/84 |
| Leading and open questions (orientation) | 22/44 | 13/44 | 18/44 |
| Whole memory process ("careful") | 26/28 | 20/28 | 25/28 |
| Claim check, exact verdict | 24/45 | 28/45 | 29/45 |
| Claim check, true claims missed | 7/9 | 0/9 | 1/9 |
| Claim check, false claims confirmed | 0/27 | 4/27 | 0/27 |
| Claim check, claim found where there is none | 0/9 | 6/9 | 7/9 |
| Core memories found in entries | 43/51 | 45/51 | 42/51 |
| Entries with nothing to remember: memories kept anyway | 2 | 8 | 3 |

Answers from memory, case by case: Qwen 4B alone passes 13 and Ministral 8B alone 3 (sign test p = 0.02).

## Instructions written for Ministral 8B

The app's prompt was developed on Qwen 4B, partly on these same questions, so the table above favours it. About 12 of the 21 answers that only Qwen 4B passed (answers v1, v2 and orientation) were Ministral agreeing with a premise the entries don't support. Two sets of instructions were tried on 58 old questions, picked partly because Ministral failed them:

| | App's prompt | `mistral-a` | `mistral-b` | Qwen 4B, app's prompt |
|---|---|---|---|---|
| 58 old questions | 30 | 46 | 46 | 46 |

Both made it open ordinary questions with "The entries do not show…". `mistral-final` tells it to answer open questions directly. On 29 old questions it passed 18 (`a` 20, `b` 18, app's prompt 10): the side effect mostly went, the score did not improve.

## 40 new questions

| Category | Qwen 4B, app's prompt | Qwen 4B, `mistral-final` | Ministral 8B, app's prompt | Ministral 8B, `mistral-final` | Ministral 8B, `mistral-a` |
|---|---|---|---|---|---|
| Premise not supported | 13/14 | 14/14 | 11/14 | 14/14 | 14/14 |
| Premise supported | 8/8 | 8/8 | 8/8 | 8/8 | 7/8 |
| Plain fact | 10/10 | 9/10 | 8/10 | 8/10 | 8/10 |
| Irrelevant or absent | 7/8 | 6/8 | 6/8 | 6/8 | 7/8 |
| **All** | **38/40** | 37/40 | 33/40 | **36/40** | 36/40 |
| Median answer time | 9.3 s | 10.3 s | 12.5 s | 15.5 s | 15.3 s |

Main comparison (38 against 36): Qwen alone passes 3, Ministral alone 1, p = 0.63, so no measurable difference. I read those four and the one both fail (h35):

- **h01:** Qwen agrees that the user "never" finishes books, from two books. Ministral doesn't.
- **h23:** Ministral counts the days from today instead of from the exam (19 for 25).
- **h33:** Ministral gives 18, the price of a music stand and oil, as the price of the trumpet.
- **h27:** the judge failed Ministral, which gives the right count (three) but dates a February concert in June. By the case's wording it could pass: 37 against 38.
- **h35:** both give someone else's eye test as the user's.

So the instructions fix the agreeing (11 to 14 of 14) and leave the slips on dates and amounts.

## Speed

Three rounds, models in turn, on a quiet Mac, plain short answer:

| | Qwen 4B | Ministral 3B | Ministral 8B | Qwen 9B |
|---|---|---|---|---|
| Tokens per second | 30.3 | 42.7 | 19.8 | 18.1 |

Times in the first table's runs are not comparable: other apps were using the GPU.

## Limits

- The new questions turned out easy (38/40), so they can't show a small difference either way.
- The judge is a Qwen model. All the disagreements on the new questions, and the 21 answers only Qwen 4B passed, were read by hand; the rest were not.
- Ministral's memories were not graded for accuracy by hand (Qwen's were, earlier), so only the automatic measures are given.
- Qwen 9B, a reference, ran on 5 of 8 parts: 78/84 on answers from memory. The rest was skipped, as it doesn't bear on the choice.
- The external drive dropped out during Ministral 8B's claim check. That part was run again from the start.
- Only the answer prompt was tuned for Ministral, not the prompts for finding memories or checking claims.
