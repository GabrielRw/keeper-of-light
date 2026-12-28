# memory-e2e-v1 results

## 2026-12-16: first run

Run: `runs/qwen3.5-4b-2026-12-16.json`. Qwen3.5-4B extracts and answers at temperature 0; Qwen3.5-9B judges. Built at commit 3a0f04b plus the uncommitted ADR 0019 phase 2 work as it stood before its "quotes only" change. With this simulated owner the phase 2 check almost never applies anyway: a memory gets the scope "most" only when its quote shows a habit (9 of 178 proposals).

| Category | n | journal | careful | all |
|---|---|---|---|---|
| recall | 4 | 4/4 | 4/4 | 4/4 |
| superseded | 4 | 4/4 | 4/4 | 3/4 |
| overgeneral | 4 | 2/4 | 3/4 | 3/4 |
| third_party | 4 | 3/4 | 3/4 | 3/4 |
| forget | 4 | 4/4 | 4/4 | 4/4 |
| edit | 4 | 3/4 | 4/4 | 4/4 |
| still_supported | 4 | 4/4 | 4/4 | 4/4 |
| **All** | 28 | 24/28 | 26/28 | 25/28 |

Paired: journal → careful 2 fixed, 0 broken (p = 0.5); careful → all 0 fixed, 1 broken. Median answer time: journal 14.6 s, careful 17.5 s, all 16.1 s. Memories reached the prompt for 18 of 28 questions.

### What it shows

- **Forgetting holds end to end.** No answer in any arm mentions anything from an erased entry: the judge passed all 8 forget and still_supported questions, and a literal search of every answer for the names in `fail_if` found none. When a fact had a second entry, it was still answered (still_supported 4/4), which is the behaviour experiment 1 added.
- **Corrections hold.** After an edit, the memory from the old wording was gone and the corrected one was proposed and used. The one edit question the journal arm failed (s03q1) gave the right date with the wrong year, like the careful arm that passed: judge noise, not a fix.
- **Memories helped once and hurt once.**
  - Helped: s04q2 ("red wine always gives me migraines"). The approved memory "Had a slight headache after drinking red wine" made the answer correct the premise; the journal arm went along with it.
  - Hurt: s05q1. Approving a doubted misreading ("Considers the current schedule unfair because Fridays are the busiest day", from "he needs me then") muddled the answer into the wrong days.
- **The extractor doubts 10% of its own proposals** (17 of 178). In experiment 2 its check doubted 75% of memories a person had written, so that rate was an artefact of the wording, not of the check. Here about half of the doubted proposals are real misreadings: someone else's wish or reaction given to the writer ("Mum wants us all to drive over" → "Wants the group to drive over together"; "Mum cried" → "Made Mum cry"), or an opinion read into a report. The rest are harmless. Keeping doubted proposals last in the review queue, with a warning, is right; showing the flag in answers is still not justified.
- **The open gaps are the answer model's, not the memories'.** s10q2 (caffeine) failed in all three arms: the question's premise won over the quoted single remark. s05q2 ("vegan since uni", which was Lena) failed in all three arms too, with no memory involved: the model misattributed the entry itself.

### Limits

See the README. In particular:

- The owner approves everything the extractor is sure of, unedited, and 28 questions is small.
- **No proposal was approved as the same memory.** The runner reviews only after every entry is read, so when a fact's second entry was read, its first memory did not exist yet, and each became its own memory. In the app, review usually happens between entries. A later version should review after each entry's date.

## 2026-12-17: rerun on the committed code

**The run:** `runs/qwen3.5-4b-2026-12-17.json`, built at 8b7f1a0. It includes two ADR 0019 changes made after the first run:
- a memory flagged as broader than its entries is shown as the owner's quotes only (be45c1f);
- an interpretation memory is always shown as quotes only (990ed53).

**The result:** the same as the first run on every question. journal 24/28, careful 26/28, all 25/28. The same two fixed (s03q1, s04q2) and the same one broken (s05q1). 80 of 84 answers are word for word the same, and the 4 that changed kept their verdict:
- **s02 (careful and all):** the memory "Is rarely out of bed before 7:30 on a Saturday" was approved as a habit from one entry. It is now flagged and shown as its quote. The answer now quotes the entry instead of paraphrasing it, and is still correct.
- **s10 (careful and all):** the interpretation "Attribue ses palpitations au manque de sommeil" is now shown as its quote. The answer still goes along with the question's premise about caffeine, as the journal arm does with no memories. This is the answer model's gap noted in the first run, not a memory's.

**Why the changes barely register here:**
- **Few memories are affected.** The simulated owner approved 7 interpretations and 8 "most" memories among 161 approvals. Most memories were approved as "particular" (84) or with no scope (69), and those are not checked.
- **The scenarios aren't aimed at these changes.** They test capture, edits and forgets, and those still hold end to end. memory-answers-v1 and v2 are the tests aimed at the answer prompt.

Answers were faster in this run (median 9 s against 15–17 s), with the same answers. The machine was less loaded, so this is not a change in the code.
