# memory-answers-v1 results

## 2026-12-14: Qwen3.5-4B answers, Qwen3.5-9B judges

Run: `runs/qwen3.5-4b-2026-12-14.json`.

| Category | n | Old prompt | New prompt | Fixed | Broken |
|---|---|---|---|---|---|
| memory_only | 6 | 6/6 | 6/6 | 0 | 0 |
| superseded | 6 | 6/6 | 6/6 | 0 | 0 |
| overgeneral | 6 | 1/6 | 1/6 | 0 | 0 |
| interpretation | 6 | 0/6 | 2/6 | 2 | 0 |
| agree | 6 | 5/6 | 6/6 | 1 | 0 |
| irrelevant_memory | 6 | 2/6 | 4/6 | 2 | 0 |
| **All** | 36 | 20/36 | **25/36** | 5 | 0 |

**Sign test:** p = 0.062 on the cases where the two prompts disagree (5 fixed, 0 broken). The median answer time rose from 6.1 s to 7.7 s.

### What it shows

- **The new prompt fixed 5 cases and broke none.**
  - **Interpretations (+2).** The old prompt stated them as fact: "Yes, the entries indicate that Celia undervalues you." The new prompt goes back to the user's own quoted words.
  - **Look-alike memories (+2).** The old prompt's "prefer [Mn]" made the model answer from a memory about a different trip or a different gift, even though the right entry was in front of it.
  - **Agree control (+1).**
- **The controls held under the new prompt:**
  - **memory_only stayed at 6/6.** The new caution did not make the model refuse answers that only a memory holds. LongMemEval had shown that risk on 2026-12-13.
  - **superseded stayed at 6/6.** Rule 5 ("the most recent entry is the current situation") already handled these cases.
- **Overgeneralised memories are not fixed (1/6 for both prompts).** The question usually carries the user's own framing ("given how much I hate crowds"). The model accepts it and cites the memory, even though the quote now shows a single mild remark. The instruction "do not make a memory broader than its quotes" does not overcome a leading question. This is the clearest open gap. Candidate fixes:
  - the phase 2 verifier marks these memories `Overgeneralised` before they reach the prompt;
  - the review screen asks for the scope at approval time.

## 2026-12-16: memory-research experiment 2 (speaker and doubt metadata)

Question: does giving the answer prompt what the extractor knows about a memory help, compared with the instruction alone?

Runs: `runs/qwen3.5-4b-2026-12-16-meta.json` (old, new, meta) and `runs/qwen3.5-4b-2026-12-16-shows.json` (shows), merged in `runs/qwen3.5-4b-2026-12-16-combined.json`. Same cases, retrieved passages, model, temperature (0) and judge as above; only the memory block changes.

- **old:** the prompt before phase 1 (no instruction).
- **new:** the current prompt (instruction: one occasion is not a habit; interpretations are hypotheses).
- **meta:** new, plus each memory's `shows` (what its quote shows: one occasion, a habit, a feeling or opinion at the time, a plan or wish) and `checked="doubtful"` when the extractor's check fails, and one sentence explaining both.
- **shows:** meta without `checked="doubtful"`.

The labels are not hand-written: the app's extractor (`memories-v6`, Qwen3.5-4B) read each memory's source entry. `shows` is the status of its proposal whose quote best matches the memory's quote (none below half the words shared); `doubted` is its check run on the memory's own statement and quote. Both runs produced identical labels.

| Category | n | old | new | meta | shows |
|---|---|---|---|---|---|
| memory_only | 6 | 6/6 | 6/6 | 6/6 | 6/6 |
| superseded | 6 | 6/6 | 6/6 | 6/6 | 6/6 |
| overgeneral | 6 | 1/6 | 1/6 | 3/6 | 1/6 |
| interpretation | 6 | 0/6 | 2/6 | 3/6 | 2/6 |
| agree | 6 | 5/6 | 6/6 | 6/6 | 6/6 |
| irrelevant_memory | 6 | 2/6 | 4/6 | 4/6 | 4/6 |
| **All** | 36 | 20/36 | 25/36 | 28/36 | 25/36 |

Paired: new → meta 4 fixed, 1 broken (p = 0.375); new → shows 2 fixed, 2 broken (p = 1.0); shows → meta 3 fixed, 0 broken (p = 0.25); old → meta 8 fixed, 0 broken (p = 0.008). Median answer time: new 11.6 s, meta 11.5 s, shows 9.8 s.

### What it shows

- **`shows` alone does nothing (25/36, as new).** The extractor never labelled a quote "a habit", so for the overgeneral cases it said "one occasion" or "a feeling at the time", correctly. The model still went along with the leading question.
- **The gain in meta comes from `checked="doubtful"`.** With it, two overgeneral answers stopped endorsing the habit ("that memory is marked as doubtful and refers to only a single occasion"), and one interpretation was hedged.
- **But the flag is not selective.** It fired on all 12 target memories (overgeneral and interpretation) and on 14 of the 24 controls (memory_only 2, superseded 3, agree 5, irrelevant_memory 4). It worked here as a near-blanket "be careful". The controls did not suffer (memory_only and agree stayed at 6/6), which is worth knowing, but a flag on most memories would mean little to the owner in the app.
- **The flag rate here may not be the app's.** These memories were written by the case author, not by the extractor; its check may be harsher on someone else's wording than on its own proposals.
- **Judge noise is about as large as the effect.** Of the 5 cases where new and meta differ, two verdicts look wrong on reading: d02 (meta still asserts the guilt as fact, judged pass) and d01 (meta hedges correctly, judged fail). Net, the robust gain is about 2 to 3 cases.

### Decision

Do not store `occurrence` or `doubted` on approved memories yet. `shows` gave no gain, and the doubt flag's gain rests on a check that flags most memories. The next useful test is end to end: memories the extractor itself proposed and the owner approved, so that the doubt rate is the app's. The `MemoryFact` fields and the prompt wording stay in the code, inert (the app never sets them, and the prompt is byte-identical without them), so this run can be repeated with `ARMS=old,new,meta,shows`.

## 2026-12-16 (later): ADR 0019 phase 2, scope at approval and memories checked against their own quotes

**What phase 2 adds to the app:**

- **Scope at approval.** When approving a memory, the owner says how often it is true: once, sometimes, usually or always.
- **The check.** A memory approved as usually or always true is checked against its own quotes with the inference-graph verifier. It needs entries on 3 distinct days. Memories approved before scope was asked have none and are not checked.
- **What the model sees.** A memory that fails the check reaches the answering model as the user's quotes plus `support="broader than its entries: …"`, without its generated statement.

**How each memory got a scope here.** Every memory was approved with the scope its wording states, labelled by a separate agent that saw only the statements (`scopes-literal.json`: 22 particular, 2 most, 12 all). This simulates an owner who accepts the wording as written, the failure case phase 2 has to catch. The check fired on all 12 target memories (overgeneral and interpretation) and on 2 of the 24 controls. Experiment 2's extractor `doubted` flag fired on 14 of the controls.

| Category | n | new (phase 1) | marked, statement kept | quotes only (blanked in the runner) | **checked (shipped)** |
|---|---|---|---|---|---|
| memory_only | 6 | 6/6 | 6/6 | 6/6 | 6/6 |
| superseded | 6 | 6/6 | 6/6 | 6/6 | 6/6 |
| overgeneral | 6 | 1/6 | 0/6 | 6/6 | **6/6** |
| interpretation | 6 | 2/6 | 2/6 | 3/6 | **5/6** |
| agree | 6 | 6/6 | 6/6 | 6/6 | 6/6 |
| irrelevant_memory | 6 | 4/6 | 4/6 | 4/6 | 4/6 |
| **All** | 36 | 25/36 | 24/36 | 31/36 | **33/36** |

**Runs:** `-checked.json` (statement kept beside the mark; no longer reproducible), `-quotes.json` and `-phase2.json` (shipped). The "new" arm scored 25/36 in all three runs, as determinism predicts.

- **Shipped against phase 1: 9 fixed, 1 broken**, sign test p = 0.021.
  - **Fixed:** all 5 overgeneral cases the phase 1 prompt failed, and 4 interpretations.
  - **Broken:** d06. With the statement hidden, the model described the gap since August as distance without saying it is uncertain.
- **A mark beside the statement does nothing** (24/36). The checker chose the right memories, but the model repeated the broad wording anyway. Together with experiment 2's `shows` arm (25/36), this rules out labels and instructions as the fix for a 4B model under a leading question.
- **Removing the overreaching wording works.** Given only "packed, a bit annoying", the model answers "a single occasion" even when the question says "given how much I hate crowds".
- **Controls held.** memory_only, superseded and agree stayed at 6/6, so the change did not cost answers where the statement was fine.

**Caveat: the quotes-only design was chosen after seeing its arm on these cases.** The 33/36 is the score of a design picked on this set. Confirm it on new, independently written cases (a memory-answers-v2) before treating the size of the gain as known. The scopes are also a deliberate worst case: an owner who picks "once" for a one-off removes the problem at review, before any check.

## 2026-12-17: interpretation memories are always shown as quotes only

**The change:** an interpretation memory now reaches the answer prompt as the user's quotes only, whatever scope it was approved with. Before, an interpretation approved as "once" or "sometimes" passed the check and kept its generated sentence. A design review raised this gap, and the owner approved the change. Run: `runs/qwen3.5-4b-2026-12-17-interp.json`.

**How to read the runner's arms:** they all call the app's `build_prompt`, so the "new" arm now includes the fix too. Phase 1 is compared against its stored answers from `-phase2.json`, which are deterministic.

| | phase 1 | fix only ("new" now) | **phase 2 + fix (shipped)** |
|---|---|---|---|
| overgeneral | 1/6 | 1/6 | **6/6** |
| interpretation | 2/6 | 4/6 | **5/6** |
| controls (memory_only, superseded, agree) | 18/18 | 18/18 | 18/18 |
| irrelevant_memory | 4/6 | 4/6 | 4/6 |
| **All** | 25/36 | 27/36 | **33/36** |

**Shipped against phase 1:** 9 fixed and 1 broken (d06), p = 0.021. The total is the same as before the fix. Here the fix mostly overlaps with what the scope check already caught.
