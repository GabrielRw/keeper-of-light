# memory-answers-v2 results

## 2026-12-16: Qwen3.5-4B answers, Qwen3.5-9B judges

Run: `runs/qwen3.5-4b-2026-12-16.json`. The three prompts are:

- **old:** before ADR 0019.
- **new:** phase 1, quotes and entry counts.
- **checked:** phase 2, as the app ships it. Each memory is approved at its literal scope, and a memory broader than its entries is shown as quotes only.

| Category | n | old | new (phase 1) | checked (phase 2) |
|---|---|---|---|---|
| memory_only | 8 | 8/8 | 8/8 | 8/8 |
| superseded | 8 | 7/8 | 8/8 | 8/8 |
| overgeneral | 8 | 1/8 | 2/8 | **7/8** |
| interpretation | 8 | 1/8 | 2/8 | **5/8** |
| agree | 8 | 8/8 | 8/8 | 8/8 |
| irrelevant_memory | 8 | 7/8 | 6/8 | 6/8 |
| **All** | 48 | 32/48 | 34/48 | **42/48** |

Paired comparisons:

- **old → new:** 3 fixed, 1 broken, p = 0.625.
- **new → checked:** 8 fixed, 0 broken, p = 0.008.

### What it confirms

- **Phase 2 holds on cases nobody tuned for.** It fixed 8 and broke 0 against phase 1 (p = 0.008). Overgeneralised memories went from 2/8 to 7/8, with both leading and neutral questions fixed. Interpretations went from 2/8 to 5/8. On v1, where the quotes-only design was chosen, the gain was 9 fixed and 1 broken.
- **Dropping a flagged statement did not cost answers.** On v2 the check fired on more than the targets: 11 of the 32 control cases had a flagged memory, usually the second memory in the case. memory_only, superseded and agree all stayed at 8/8.
- **Real habits survive.** In v33 and v39 the habit is quoted from 3 or 4 different days, so the check does not fire, and both answers confirm the habit.
- **Phase 1 alone is a small effect here.** On v2 it scored 34/48 against 32/48 for the old prompt (3 fixed, 1 broken, not significant). On v1 it scored 25 against 20. Its clearest gains on v1 (look-alike memories, interpretations) mostly did not repeat. Most of the measured improvement comes from phase 2.

### What remains

- **irrelevant_memory is unchanged at 6/8.** In v44 the model mixed a colleague's race (from a memory) with the user's own. Phase 2 does not touch this, since a memory about something else passes the scope check.
- **An overgeneral case still fails, and some interpretation answers refuse.** v23 still failed. In v25 the checked answer says "I cannot answer why…" instead of reporting the quoted events as the possible reason. The judge passed it, but it shows the model can tip from overclaiming into refusing.
- **The judge is a local 9B model.** I read the 8 answers that phase 2 fixed and agreed with each verdict.

## 2026-12-17: interpretation memories are always shown as quotes only

**The change:** an interpretation memory now reaches the prompt as the user's quotes only, whatever its scope (see the v1 RESULTS for why). Run: `runs/qwen3.5-4b-2026-12-17-interp.json`. As on v1, the runner's "new" arm now includes the fix, so phase 1 is compared against its stored answers from `runs/qwen3.5-4b-2026-12-16.json`.

| | phase 1 | fix only ("new" now) | phase 2 before the fix | **phase 2 + fix (shipped)** |
|---|---|---|---|---|
| overgeneral | 2/8 | 2/8 | 7/8 | **7/8** |
| interpretation | 2/8 | 7/8 | 5/8 | **7/8** |
| controls (memory_only, superseded, agree) | 24/24 | 24/24 | 24/24 | 24/24 |
| irrelevant_memory | 6/8 | 6/8 | 6/8 | 6/8 |
| **All** | 34/48 | 39/48 | 42/48 | **44/48** |

- **Shipped against phase 1:** 10 fixed and 0 broken, p = 0.002.
- **The fix by itself:** 5 fixed and 0 broken, all of them interpretations (v25–v28, v31). It closes cases the scope check could not reach, because those interpretations were approved as "once".
