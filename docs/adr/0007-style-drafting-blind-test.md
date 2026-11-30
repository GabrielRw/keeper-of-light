# ADR 0007 — Style Drafting Arms and the Blind Style Test

- **Status:** Accepted (first implementation 2026-11-17; §1, §2 and §4 revised the same day after round 1, see "Revision after round 1")
- **Date:** 2026-11-17
- **Decision owners:** Product and engineering
- **Related:** [ADR 0006](0006-style-studio.md) (samples, profiles, example retrieval), [Evaluation §4, §7, §11, Experiment 2](../EVALUATION.md), [Roadmap Phase 2](../ROADMAP.md), [Privacy §4](../PRIVACY_AND_SECURITY.md)

## Context

Phase 2 must show whether the app writes like the owner, per context, before anything is promoted (EVALUATION §7: only blind owner judgment can promote a method). Samples, profiles and example retrieval exist (ADR 0006). This ADR decides:

- how a draft is produced in three comparable ways;
- how test material is kept out of what the model sees;
- what the owner judges;
- what is stored.

## Decision

### 1. Three drafting arms, one model, one seed

A draft request is a **context label**, a **brief** (a topic plus up to 8 key points) and an optional language (French or English; otherwise the brief's language). All arms use the same `InferenceModel` (Qwen3.5-4B in the app), the same seed, temperature and token limit.

| Arm | The prompt contains |
| --- | --- |
| **A** | The brief only. |
| **B** | A + the `k = 3` best owner-authored samples of that context from `FindStyleExamples` (ADR 0006 §7), each as an **excerpt** (below). They are given as examples of the voice only. The rule against copying their sentences or reusing their facts comes after the examples, and one line of the request repeats it. |
| **C** | B + the profile's habits, before the examples: openings and closings offered as alternatives to pick from ("pick one, or none"), common expressions to use only where they fit, and tu/vous. **Measured averages (sentence and paragraph length, emoji, exclamation and question rates) are not in the prompt** (owner decision 2026-11-17, §Round 2). Hidden observations are left out; the owner's own wording of any observation is always included. |

**Excerpts.** An example longer than 120 words is cut: its opening paragraphs up to 120 words, then `[…]`, then its short closing lines (the sign-off). Greetings and endings stay visible, and there is less text to copy.

**Copy guard.** After an arm B or C draft is written, the app looks for the longest run of words it shares with an example it was shown.

- If the run is 10 words or more (12 before 2026-11-18: an 11-word lift got through on long-form text), the model is asked to write the text again. The request quotes the copied passage. The model, seed, temperature and token limit do not change.
- A rewrite is kept only if its longest shared run is shorter. There are at most 2 rewrites per draft.
- A draft that still copies is kept. It is not hidden or removed: the copying screens (§4) show it, and the number of rewrites is stored.
- The guard is part of how arms B and C write. It is not a judgment and it promotes nothing.

**Drift guard** (2026-11-18, after the first Essays round). On long-form text, arms B and C stitched fragments of their examples into drafts that wandered off the brief, and some drafts of every arm added invented anecdotes.

- Every arm is told to cover the points of the brief and nothing else: no other topic, story or claim, not even one from the examples.
- After a draft is written (any arm, so the arms stay comparable), the app counts its sentences of 6+ words that share no content word with the brief (words of 4+ letters, function words left out, first 5 letters compared). If at least 2 sentences and at least a quarter of them are off the brief, the model is asked once to write the text again, with those sentences quoted. Same model, seed and settings. The rewrite is kept only if fewer of its sentences are off the brief.
- **Meaning check** (when the embedding model is available): each sentence is also compared, by embedding cosine (bge-m3), with the brief (its topic, each key point, the whole) and with every sentence of the examples the draft was shown. A sentence at least 0.05 closer to an example than to the brief counts as off the brief too ("borrowed"). It catches example fragments that share words with the brief, which the word check cannot see. Calibrated on the second Essays round: it flagged exactly the stitched and lifted sentences (borrowed sentences scored 0.8–1.0 against an example and about 0.6 against the brief) and none in the on-brief drafts.
- The drift guard runs before the copy guard, so copying is checked last.
- The measure is a heuristic: it also flags harmless elaboration. That is why it rewrites at most once and never removes a draft.

These are **style arms**: they differ from the memory arms in EVALUATION §2, where B adds memory retrieval. This test has no memory retrieval in any arm.

Every arm is told to write only the text, in the owner's voice (with their French grammatical gender from Settings), and not to add personal facts, names or numbers that are not in the brief. Third-party, AI and "not sure" samples are never retrieved (ADR 0006). Drafts are **never** saved as writing samples.

### 2. Held-out test samples

- The owner marks a sample as a **test sample** for its context and gives it a brief.
- While marked, a test sample is **excluded everywhere**: from example retrieval, from the profile used in arm C, and from the Profiles and Examples tabs. This way no run can see the text it is judged against (EVALUATION §4).
- Only owner-authored, labelled samples can be test samples.
- **Briefs.**
  - The owner writes the brief, or asks the model to propose one and edits it.
  - A proposal must be literal. It names the writer and the reader as the text does, without guessing a relationship. It separates what happened from jokes, exaggeration and irony, and names a joke as a joke. For a claim made by someone else (a newspaper, a rumour), it says who makes it and whether the writer says it is true. A proposal is still a draft: the owner checks it against the original before using it.
  - Proposing is the only step that shows the original text to the model.
  - The drafting prompt only ever receives the brief.
  - The stored brief records whether it was owner-written or a model proposal edited by the owner.
- Un-marking a sample returns it to retrieval and the profile. Its past results are kept.

### 3. One trial per run, judged blind

A **trial** runs the three arms on one test sample.

- The three drafts are stored in a random order fixed at creation. The screen shows the original and drafts 1–3. It never says which arm wrote which, and the arm is not sent to the UI until the trial is judged.
- The owner picks the draft **most like me**, rates each draft **1–5 "sounds like me"**, and may **edit one** draft toward what they would send.
- For the edit, the app records the seconds spent editing and the edit size: word-level Levenshtein distance, and that distance divided by the draft's word count.
- **What is stored.**
  - Before judging: the draft texts (needed for the blind screen).
  - After judging: the draft texts are erased. Only ids, ratings, the choice, edit numbers and the screening numbers below are kept. The edited text is never stored.
  - Deleting the sample deletes its test case and trials (cascade).
- **Audit:** `style.test_case.set`, `style.test_case.remove`, `style.trial.create`, `style.trial.judge`, with ids only.

### 4. Automatic screening (shown, never promotes)

Computed when the trial is created, from the drafts, the brief, the retrieved examples and the profile. They are labelled in the UI as automatic screens.

- **Profile distance:** the mean of relative differences between the draft and the profile on five measures (sentence length, paragraph length, emoji per 100 words, exclamation share, *tu* share among *tu*/*vous*). Each difference is capped at 1. A measure the profile cannot compute is skipped. 0 means identical.
- **Copying:**
  - the longest run of words shared with any retrieved example;
  - the share of the draft's 8-word sequences found in an example;
  - the number of copy-guard rewrites (§1).
- **Off brief:** the share of the draft's sentences that share no content word with the brief, and the number of drift-guard rewrites (§1). A heuristic: it also counts harmless elaboration.
- **Borrowed:** the share of the draft's sentences closer in meaning to a shown example than to the brief (§1). Not measured without the embedding model.
  
  All are 0 for arm A. Copying is measured against the excerpts the model was shown, not the whole samples.
- **Possible unsupported facts:** a heuristic. It counts capitalised words that do not start a sentence, and numbers, that appear in the draft but not in the brief. The English pronoun "I" is not counted. It is labelled "heuristic".
- **From examples:** how many of those possible facts are found in an example the draft was shown. They are facts taken from the examples, as opposed to facts the model made up.

### 5. Results per context

For each context, over judged trials:

- `n`;
- per arm: the win rate ("most like me"), mean rating, mean edit ratio with the number of edits, and the means of the screening numbers (copy-guard rewrites included).

Below 10 judged trials, the screen says the numbers are too few to conclude anything. No percentage of "authenticity" is shown (EVALUATION §12).

## Consequences

- Test samples cost the profile some data. On a thin context, marking many tests weakens arms B and C. The screen shows how many samples remain.
- A trial takes three generations, roughly a minute on the reference Mac (not measured yet). It runs off the UI thread, and the screen shows that drafts are being written. It uses the same loaded chat model as My Agent.
- Erasing drafts after judging means old trials cannot be re-read. That is the price of not keeping extra copies of private text.
- Migrations `0008_style_eval.sql` and `0009_style_copy_guard.sql` (the two screens added after round 1).
- The copy guard can add up to 2 generations to each of arms B and C, and the drift guard 1 to every arm, so a trial can take up to 10 generations instead of 3.
- Migrations `0010_style_drift_guard.sql` and `0011_style_meaning_drift.sql` store the off-brief share, the drift-guard rewrites and the borrowed share.
- The meaning check embeds every draft sentence and every sentence of the shown examples: a few dozen bge-m3 calls per draft, small next to generation.
- An excerpt hides the middle of a long example. If the owner's voice lives in long developments, arms B and C see less of it.

## Revision after round 1

Round 1 was 3 trials on public-domain letters, judged by an AI and not by the owner. It cannot promote anything (EVALUATION §7). It did show three defects, which led to these changes:

| Seen in round 1 | Change |
| --- | --- |
| Arms B and C copied runs of 31–32 words from their examples, with the facts in them. | Examples as excerpts, the rule against copying placed last, and the copy guard (§1). |
| The observations in arm C read as rules: flat sentences of even length. | New wording and position of the observations (§1). "0.0 emoji per 100 words" becomes "Uses no emoji." |
| Model-proposed briefs reported jokes and denied rumours as events, and guessed the reader. | Rules for proposals (§2). The headless runner can stop after the briefs so they can be corrected. |
| "Possible new facts" counted the pronoun "I", and mixed copied facts with made-up ones. | "I" is skipped; "from examples" is counted apart (§4). |

### Round 2 (6 trials, AI judge, same day)

Round 2 used six other letters and briefs corrected by hand. It also cannot promote anything: an AI judged it, and n is under 10.

- Copying stopped: the longest run shared with an example was 2–3 words, and the copy guard did not fire.
- Without copying, arm B no longer led arm A (3 wins each).
- Arm C was the worst (no win, mean rating 1.3). Its drafts were columns of even sentences, and several ended with three signatures at once. The new wording of the observations did not prevent this. See open question 4.
- All 6 model-proposed briefs still needed factual corrections.

### Round 3 (6 trials, AI judge, 2026-11-18)

Same 6 letters and corrected briefs as round 2; only arm C changed (no averages, openings and closings as alternatives). Judged by a different AI model than round 2, so rating levels are not comparable across rounds.

- Arm C won all 6 trials (mean rating 3.5, against 2.2 for A and 2.7 for B) and had the lowest profile distance. Its drafts carried the author's letter frame (salutation, sign-off) without the round-2 failures (even sentences, triple signatures).
- The judge may be rewarding that surface frame. Only the owner's blind judgment on their own writing can settle it.
- Brief wording leaks into drafts ("He jokes that…" became "I joke that…" in all arms). Briefs should state content, not commentary.
- Copying stayed low (longest shared run 4–5 words); the copy guard did not fire.

## Open questions for the owner

1. Should a draft you edit heavily be offered as a new **writing sample**? Today it is never saved. Saving it would make AI-assisted text look authentic (privacy §7).
2. Is `k = 3` examples right for short contexts like text messages, where more but shorter examples might help?
3. Should an independent reviewer (EVALUATION §7) be able to judge the same trials later? That would require keeping the draft texts after judging.
4. ~~Arm C's observations made drafts worse in both AI-judged rounds: drop the averages, or only check drafts with them?~~ **Decided 2026-11-17: the averages leave the prompt;** openings and closings are offered as alternatives (§1). Measured averages stay in the profile screen and the automatic screens.
5. Should a test brief have a length limit, or have to be owner-written, for its trial to count? A brief that follows the original closely helps arm A, which mostly restates the brief.
