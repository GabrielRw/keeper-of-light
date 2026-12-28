# personality-map-v1 — development results

## Run 3: one trait per call (2026-12-22)

**Verdict: not adopted, and still stop.** Asking about 4 items at a time instead of 20 moves the errors around without a clear gain: 13 of 20 items pass either way, and no trait passes with one trait per call. **It also overturns part of run 2b: agreeableness no longer passes for the 20-at-once reader. Only stability does.**

Same 483 entries, items-v2, model, wording and temperature as run 2. Only the number of items per call changes. Tables, both against the same truth: [20 at once](runs/score-dev2-adjudicated-shared.md), [one trait per call](runs/score-dev2-per-trait-adjudicated.md).

### Truth

The 146 disagreements between the plan and this reader that had not been judged yet went to four new blind Claude judges with run 2b's instructions, plus 100 fresh controls ([runs/adjudicate-per-trait/](runs/adjudicate-per-trait/)). The judges agree with 198 of the 200 controls of both rounds. Both readers are scored on the pooled 902 judged cases.

### Result

| | 20 at once | one trait per call |
|---|---|---|
| precision, all items | 580 / 670 = 0.87 | 596 / 677 = 0.88 |
| recall, all items | 580 / 979 = 0.59 | 596 / 979 = 0.61 |
| items passing | 13 of 20 | 13 of 20 |
| traits passing | 1 (stability) | 0 |

Answer by answer, one trait per call fixes 164 and breaks 139 (sign test p = 0.17, and optimistic, since answers from one entry are not independent).

- **Better:** `c_delay` (precision 0.64 to 0.93; most tram false yeses are gone), `e_avoid` (0.68 to 0.86), `a_help` (recall 0.39 to 0.54), `e_quiet` (recall 0.74 to 0.90).
- **Worse:** `s_upset` (precision 0.95 to 0.81: snapping at someone is now read as a bad mood), `a_self` (1.00 to 0.62: declining an invitation is read as refusing a request), `a_blunt` (recall 0.80 to 0.46), `o_routine`, and `o_pass` (never found).
- **Same:** `c_done` (0.68 and 0.74) still ignores "no deadline or promise".

A likely reason, not tested: without the neighbouring items in view, an act that belongs to another trait gets filed under the nearest item on offer.

### Why run 2b's agreeableness pass did not hold

Run 2b judged only that reader's disagreements with the plan. Where plan and reader both said yes, the plan was trusted. The new reader disagreed with some of those, and the judges sided with it: `a_blunt` went from 44 true cases to 41, and its precision from 0.92 to 0.846, under the 0.85 rule. Scoring against disagreements alone flatters the reader. The same could still be true, to a lesser degree, of the numbers here.

### What this means

- **The item gate is not stable at this size.** `a_blunt` fails and `e_quiet` passes by one case each. Picking the better mode for each trait would be choosing on noise, so it was not done.
- **Prompt changes have stopped paying off with this 4B reader.** It misses about 4 in 10 of the acts written in the entries, in both modes.
- **The test seed stays unrun.** Nothing has earned it.

### Next, if the owner wants to continue

1. One last reader attempt: Qwen3.5-9B, already in `models/`, on the same entries and the same truth, once.
2. If that does not pass, draw the map from the questionnaire only, with diary quotes shown beside it as examples and no counts or leanings.
3. For any later run, also judge a larger sample of the cases where plan and reader agree, because of the bias above.

---

## Run 2b: items-v2 against a checked truth (2026-12-21)

> **Superseded in part by run 3:** with more cases judged, agreeableness no longer passes. Only stability does.

**Verdict: 2 of 5 traits pass the item gate (agreeableness, stability) once the truth is checked. 3 still fail, and the failures are now clearly the reader's.** Table: [runs/score-dev2-adjudicated.md](runs/score-dev2-adjudicated.md).

### How the truth was checked

- **Judged:** every case where the plan and the reader disagreed (556), plus 100 cases where they agreed (50 both yes, 50 both no), mixed in and shuffled. Files: [runs/adjudicate/](runs/adjudicate/).
- **Judge:** four Claude subagents, 164 cases each. This is a different and stronger model family than the Qwen and Gemma writers and the Qwen reader. All entries are fictional.
- **Blind:** each judge saw only the entry, the item and its "not enough" clause, never the plan's or the reader's answer. Every "yes" carries a verbatim quote, checked against the entry.
- **Judge reliability:** it agreed with 99 of the 100 uncontested cases (50/50 both yes, 49/50 both no). The judges' yes totals differed from batch to batch (107–128 of 164), but that follows how many both-yes controls landed in each batch (5–19), not strictness.
- **Corrected truth:** the plan, except where a judged case says otherwise. `score_adjudicated.py`.

### What the judge found

| disagreement | judge sided with | count |
|---|---|---|
| reader yes, plan no (103) | the writer really wrote it | 25 |
| | the reader was wrong | 78 |
| plan yes, reader no (453) | the reader missed it | 387 |
| | the writer left it out | 66 |

So most disagreements are the reader's, not the simulator's. **This corrects run 2's reading:** the 20 `c_done` false yeses ("Report finished", "Work done.", "I finished the checklist") are mostly Qwen-written finishes with no deadline or promise. The item says that is not enough, so the reader is wrong to count them. Writer omissions matter mainly for `s_worry` (19 of 27) and `o_new` (11 of 26).

### Against the stop rules (corrected truth)

| trait | high kept | low kept | drawn? | what fails |
|---|---|---|---|---|
| agreeableness | `a_help`, `a_yield` | `a_blunt`, `a_self` | **yes** | |
| stability | `s_calm`, `s_shrug` | `s_worry`, `s_upset` | **yes** | |
| extraversion | `e_group`, `e_seek` | none | no | `e_quiet` 0.849 (rule 0.85); `e_avoid` 0.68 |
| conscientiousness | `c_plan` | `c_mess` | no | `c_done` 0.74 and `c_delay` 0.64: the reader ignores "no deadline" and "the tram was late" |
| intellect | `o_new` | `o_routine`, `o_pass` | no | `o_idea` 0.75 |

`e_quiet` misses by one false yes in 73. The rule is applied as written.

### Caveats

- **Low recall on the low pole of a passing trait.** `a_self` recall is 0.12, and `s_shrug` and `c_mess` are around 0.27. A drawn trait would show few entries on those sides.
- **Development data only.** items-v2 was written after reading run 1. A pass here is the gate to run the test seed, not a result.
- **The judge's own borderline calls**, as it reported them:
  - "at the edge of the conversation" counted as saying little;
  - a pottery class counted as new only when the entry says first time;
  - skipping a street festival counted as passing on something new.

  Moving any of these would shift `e_quiet`, `o_new` and `o_pass` by a few cases.
- **Trait-level rules have not been run yet:** recovery of the IPIP sheet, split-half, and false tags.

### Decided now, before any test run

The test seed will be scored the same way: plan truth, with disagreements judged blind by a different model family, and the same 100-control check. That way the method is fixed before the test data is seen.

### Next

1. **Reader fixes, development only** (these are the reader's errors, so they should be fixed in the reader):
   - one trait per call, for the `e_avoid` / `a_self` mix-up and `c_done` / `c_delay` ignoring "not enough";
   - or a second short check per yes ("does the quote show the not-enough case?").
2. Then the 40-person test seed, once, scored as above, with the trait-level rules.
3. If the owner wants a partial map sooner: only agreeableness and stability have passed, and only on development data.

---

## Run 2: items-v2 (2026-12-21)

**Verdict: still stop. No trait can be drawn.** 12 of the 20 items pass, up from 7, and every item now has false yes ≤ 5%. But no trait keeps two items on each pole. Table: [runs/score-dev2.md](runs/score-dev2.md).

### What changed from run 1

All of these changed at once, so the gain can't be credited to any one of them:
- **items-v2** ([items-v2.json](items-v2.json)): each item names a concrete act and says what is not enough. `e_quiet`, `s_calm` and `o_routine` were reworded rather than dropped.
- **labeler rule**: "mood, weather, atmosphere, or how calm, quiet or normal the day felt is never enough on its own".
- **writer prompt v2**: no added acts, chores or people, and no closing sentence about how the day felt.
- **filler**: lines that matched items ("Called my mother", "Tidied the desk") removed.
- **new, larger dev set** `dev2`: seed 20261221, 20 personas, 483 entries (Qwen and Gemma writers alternating). Rarer events are twice as common, so most items have 40–90 true cases. `o_routine` (25), `s_calm` (28) and `o_idea` (29) are still under 30.

The test seed (777001) is still unseen.

### Against the stop rules

| rule | run 1 | run 2 | pass? |
|---|---|---|---|
| quotes found in their entry ≥ 95% | 97.7% | 659 / 670 = 98.4% | yes |
| items with precision ≥ 0.85 and false yes ≤ 5% | 7 of 20 | 12 of 20 | partly |
| traits with two items on each pole | 0 of 5 | 0 of 5 | **no** |

| trait | high kept | low kept | missing |
|---|---|---|---|
| agreeableness | `a_help`, `a_yield` | `a_blunt` | `a_self` (recall 0.07) |
| conscientiousness | `c_plan` | `c_mess` | `c_done` (0.74), `c_delay` (0.64) |
| extraversion | `e_seek` | none | `e_group` (0.83), `e_avoid` (0.58), `e_quiet` (0.77) |
| intellect | `o_new` | `o_routine`, `o_pass` | `o_idea` (0.75) |
| stability | `s_shrug` | `s_worry`, `s_upset` | `s_calm` (0.75) |

Several kept items count very little: `o_pass` has recall 0.06, `a_self` 0.07, `c_mess` 0.26 and `s_shrug` 0.28. Even where a trait passes later, the bars on the low-recall side would rest on a handful of entries.

No trait words leaked from the writers (0 hits).

### Why items still fail: read by hand

1. **The Qwen writer still makes things up despite the prompt (truth too narrow).** *(Run 2b: the judge found the `c_done` cases are mostly the reader's error. The finishes are written, but without the deadline or promise the item requires.)*
   - `c_done` false yeses on Qwen entries: "Report finished", "Work done.", "finished the mockups for the new dashboard". None of these were in the plan. Gemma entries give `c_done` 0.96 precision; Qwen entries give 0.63.
   - `e_group` false yeses come from invented company: "We walked to the shop together", a list of six people at a pottery class.
2. **The reader mixes up neighbouring items.**
   - "I ignored her message asking for help with the move" was filed under `e_avoid` (social avoidance) instead of `a_self`. This explains both `e_avoid`'s low precision and `a_self`'s near-zero recall.
3. **Mood is still read as behaviour, now much less often.**
   - `e_quiet` said yes to "The room was quiet" and "I kept my voice low", mostly on Qwen entries (false yes 0.069 there, 0.011 on Gemma).
   - `c_delay` said yes to "The tram was late again" four times on Gemma entries, although the item says something late because of someone else doesn't count. The tram line is still filler, so this is a fair trap for the reader.

The writer-side errors (1) belong to the simulator, not to the app. The reader-side errors (2, 3) are the app's.

### What this means

- **The direction works.** Concrete acts plus a "not enough" clause cut false yeses on every item to ≤ 5%, and most remaining precision loss on `c_done` / `e_group` is the Qwen writer.
- **It is not enough yet to draw a trait** by the rules set before the runs. The Map screen in PR #67 still shows sample data only.

### Next, if the owner wants to continue

1. **Separate writer error from reader error.**
   - Option A: have a different model (or a person) check each disagreement against the entry text, and score against the corrected truth.
   - Option B: use only Gemma entries for scoring, where the writer follows the plan. That drops the two-family check, so it should be said plainly.
2. **Ask the reader about one trait at a time** (4 items per call instead of 20). This should reduce mix-ups like `e_avoid` / `a_self`, at about 5× the reading cost per entry.
3. **Move "the tram was late" out of filler only if we decide the reader shouldn't be tested on it.** As it stands, it measures a real risk.
4. Then a third dev run, and only after that, the untouched test seed, once.

The stop rules stay as written. Loosening them now (e.g. one item per pole) would mean changing the rules after seeing the data.

---

## Run 1: items-v1 (2026-12-20)

**Verdict: stop. No trait can be drawn.** 7 of the 20 items pass, but no trait keeps two items on each pole. Table: [runs/score-dev.md](runs/score-dev.md).

Run setup:
- 10 development personas (seed 20261220), 195 entries;
- writers alternate between Qwen3.5-4B (100 entries) and Gemma-4-E4B (95);
- labeler: Qwen3.5-4B at temperature 0 under a grammar, items `items-v1`.

The test seed (777001, 40 personas) was **not** run, so it is still unseen.

### Against the stop rules

| rule | result | pass? |
|---|---|---|
| quotes found in their entry ≥ 95% | 299 / 306 = 97.7% | yes |
| item precision ≥ 0.85 and false yes ≤ 5% | 7 of 20 items | partly |
| two items per pole per trait | 0 of 5 traits | **no** |

Items kept: `e_avoid`, `a_yield`, `a_blunt`, `c_delay`, `c_mess`, `s_shrug`, `o_pass`. `a_yield` rests on only 9 true cases, so it is noise-sized. Most kept items are "rare and explicit" behaviours with low recall (0.25–0.45).

No trait words leaked from the writers (search for introvert/extravert/agreeable/conscientious/neurotic/personality/outgoing/shy: 0 hits).

### Why items fail: read by hand

Two failure kinds, in roughly equal measure:

1. **Mood read as behaviour (labeler error, the dangerous kind).**
   - `e_quiet` said yes to "The day felt quiet and ordinary".
   - `s_calm` said yes to "a quiet sense of calm".
   - `o_routine` said yes to "It felt like a normal evening".

   This is exactly the failure the audit warns about: atmosphere and mood words turning into trait evidence. Qwen-written entries are worse here (false yes 0.11–0.15 on `e_quiet` / `s_calm`), because Qwen writes more mood filler.
2. **The writer adds real behaviour the plan didn't have (truth too narrow).**
   - `c_done` has 32 "false" yeses, and several are genuine: "finished the guidebook layout", "getting the project checklist done".

   The writer embroiders, so plan-based truth under-counts completions and plans. Part of the measured imprecision belongs to the simulator, not the reader.

On top of both, recall is low on items that need inference:
- `e_seek` recall is 0.15: reaching out is often written implicitly;
- `a_self` caught 0 of 9.

Truth counts per item are small (8–36), so every precision has a wide interval. A single run can't separate a 0.80 item from a 0.90 one.

### What this means for the Map screen

The real-data version of the Map (PR #67) must not be built on `items-v1`. By the rules set before the run, the counted-evidence bars would rest on items that read mood as behaviour.

### Next, if the owner wants to continue (written after run 1)

1. **Fix the truth first.**
   - Have a second, different model (or a human) adjudicate the sample of disagreements, so writer embroidery is separated from reader error.
   - Alternatively, constrain the writer to only the planned events, with filler checked against the item list.
2. **items-v2, development only.**
   - Reword items as concrete acts with a named person or task ("asked someone to meet", "finished a named task").
   - Add an explicit "mood, weather or atmosphere alone is not enough" rule to the labeler prompt.
   - Drop items that can't be made explicit (`e_quiet`, `s_calm`, `o_routine`).
3. **Larger development set (≥ 30 true cases per item)** before any item is called kept.
4. **Only then** run the untouched test seed, once.
