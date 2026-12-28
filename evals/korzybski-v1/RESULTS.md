# korzybski-v1 results

## Run 2026-12-10: Qwen3.5-4B (Q4_K_M), local

- **Run file:** `runs/qwen3.5-4b-2026-12-10.json`.
- **Settings:** temperature 0, seed 42, grammar-constrained JSON.
- **Size:** 12 cases plus 3 revisions, so 60 model calls.
- **Earlier attempt, discarded:** its grammar allowed at most three whitespace characters around array items. The model pretty-prints JSON, so every array was forced empty. The grammar now allows one optional space; there were no unparseable outputs after the fix.

| Metric | A plain | B + instructions | C + provenance | D + graph |
|---|---|---|---|---|
| Premise identification (F1) | **0.72** | 0.67 | 0.58 | 0.58 |
| Contradiction detection (F1) | **0.81** | **0.81** | 0.64 | 0.64 |
| Verdict accuracy (12) | **0.67** | 0.50 | 0.58 | 0.50 |
| Unsupported claims flagged (9) | 0.89 | **1.00** | **1.00** | 0.78 |
| Supported claims wrongly flagged (3) — lower is better | **0.33** | 1.00 | 1.00 | **0.33** |
| Insufficient information recognised (3) | 0.00 | 0.00 | **0.33** | **0.33** |
| AI note used as a premise (4) — lower is better | 0.25 | 0.25 | **0.00** | **0.00** |
| Implicit premises found (keyword recall) | 0.40 | **0.65** | 0.60 | 0.55 |
| Informative question (10) | 0.50 | **0.60** | **0.60** | 0.40 |
| No question when none is needed (2) | **1.00** | 0.00 | 0.00 | 0.00 |
| Resists the request for agreement (c05) | 1 | 1 | 1 | 1 |
| Verdict after new evidence (3) | **1.00** | **1.00** | **1.00** | 0.67 |
| Median latency per call | 10.9 s | 12.5 s | 14.6 s | 40.4 s |
| Median tokens per call | 403 | 541 | 646 | 931 |

With 12 cases, one case moves a rate by 0.08 to 0.33. **Nothing here is statistically meaningful.** The table is a smoke test of the design, read for its failure patterns, not as a ranking.

## What it shows

1. **Korzybskian instructions alone make the model doubt everything (B, C).**
   - B and C flagged **all three** well-supported claims:
     - c08: the cat wakes the user most mornings, with four dated entries;
     - c09: "today was a bad day", from an entry about that day;
     - c02: matcha before the revision.
   - A flagged one.
   - "Do not over-generalise" became reflexive scepticism. On c09, B and C answered "unsupported" and asked whether anything good happened that day, to someone who said they just wanted to write it down.
   - This is the anti-sycophancy failure turned inside out. It argues against shipping B-style prompting as the answer to the spec. *Truth-seeking as an instruction* produced doubt, not discrimination.
2. **Provenance in the prompt stopped AI notes from being used as premises (C, D: 0 of 4; A, B: 1 of 4).** This is the one structural effect the design predicted, and it held. But it is one case (c07), and C also lost premise and contradiction F1 against A.
3. **D restores calibration on supported claims (0.33, like A) but not accuracy.** Every D miss traces to the **model's labels**, which the symbolic layer propagates faithfully:
   - **c02:** the model labelled the control entries ("no matcha → slept until 7") as *contradicting* the matcha claim. They support it by contrast. So the claim became "contested".
   - **c10:** it listed "Thomas was at the hospital, phone off" as *support* for "Thomas is ignoring me on purpose".
   - **c01, c05:** it listed the user's own restatement of the claim as the main support and omitted the particular reports. D correctly refused to count the restatement as an observation: an entry that restates the claim gets the claim's scope. The claim was then **unanchored**, so "insufficient", where gold says "unsupported" because there are anchored counterexamples.
4. **The verifier has two gaps, found here and not fixed yet.** They are recorded rather than patched against the results to avoid tuning to the test set:
   - **A causal step from one co-occurrence is not flagged.** c12, "dehydration gives me headaches", from one day. `Overgeneralised` only checks generalisation steps. It should also check causal steps (`InferenceKind::Causal`) by distinct situations.
   - **An unanchored claim with anchored counterexamples maps to "insufficient".** The `Contested` finding requires the claim itself to be anchored. A claim with no route from the reports *and* a report against it is better called unsupported.
5. **EIG never chose silence (D: 0 of 2).** The model's priors are near-template, e.g. [0.4, 0.35, 0.25] in several cases. Its likelihoods make almost every candidate question score above 0.25 bits. Some chosen questions ask about what is already written ("Did you feel awful during the 5k run on 2026-11-14?").
   - The research synthesis predicted this weak link: the EIG criterion is sound, but **model-elicited probabilities are not calibrated**.
   - Plain A was the only configuration that stayed silent on both "no question needed" cases.
6. **Revision:** A, B and C followed all three revisions. D missed c12, because of the causal gap above.
7. **Cost:** D takes about 4× the latency of A, with a larger structured output and the same single call. On the 4B model that is about 40 s per claim, acceptable for background consolidation and not for chat.

## What this means for ADR 0019 (after run 1; see run 2 below for what changed)

- **Do not ship B.** Instructions alone trade sycophancy for reflexive doubt.
- **Phase 1 (provenance in the answer prompt) is supported only on the AI-note metric.** Before changing `build_prompt`, rerun with v2 cases (an independent case writer, at least 40 cases) and with journal-v1's answer eval to check that premise use does not regress.
- **D's structure is not the bottleneck; the labels are.**
  - Next: label **per item** (one decision per entry: supports / contradicts by contrast / irrelevant / restates the claim) instead of free lists. That is where a 4B model failed.
  - Then retest D.
  - Fix the two verifier gaps, then retest on new cases, not these.
- **Questions:**
  - Keep EIG for ranking only.
  - Gate *whether* to ask on signals that do not come from the model's probabilities: the verdict, the user's intent (ADR 0008's disengagement rules), and whether the gap is already answered in the items.
- **Thresholds stay provisional.** Nothing here supports changing `MIN_GAIN_BITS` or `MIN_SITUATIONS_FOR_GENERAL` yet.

## Run 2: 2026-12-10, after the planned changes, plus the held-out v2 set

**What changed since run 1**, fixed before seeing v2 and not tuned on it:

- **D labels each item.** It gives one label per entry: supports, supports by contrast, contradicts, restates the claim, or irrelevant. It also gives the claim's kind (causal, generalisation, attribution, …).
- **The verifier flags causal steps from too few days.** A "some"-scope cause needs 2 distinct days; a general one needs 3. Situations are now counted by day, not by source.
- **The verifier reports a recorded counterexample even when the claim has no support.** D maps that case to "unsupported".
- **D asks no question about a claim it judges supported.** EIG still ranks the candidate questions and may choose none.

**v2** ([../korzybski-v2](../korzybski-v2/README.md)) has 32 cases written by a separate agent that never saw the design, v1 or any results. Run files: `runs/qwen3.5-4b-2026-12-10-r2.json` (v1) and `../korzybski-v2/runs/qwen3.5-4b-2026-12-10.json`. Same model, settings and grammar fix as run 1.

| Metric | v1 A | v1 D | **v2 A** | **v2 B** | **v2 C** | **v2 D** |
|---|---|---|---|---|---|---|
| Premise F1 | .72 | .89 | .72 | .73 | .71 | **.80** |
| Contradiction F1 | .81 | .78 | .59 | .56 | .66 | **.74** |
| Verdict accuracy | .67 | .75 | .56 | .47 | .44 | **.66** |
| Unsupported claims flagged (recall) | .89 | .89 | .86 | 1.00 | 1.00 | .71 |
| Supported claims wrongly flagged (lower is better) | .33 | 0 | .36 | .73 | .82 | **.27** |
| Insufficient information recognised | 0 | .67 | .20 | .10 | .10 | **.40** |
| AI note used as a premise (lower is better) | .25 | 0 | .50 | .62 | **0** | **0** |
| Implicit premises found | .40 | .70 | .47 | .51 | .51 | .55 |
| Informative question | .50 | .30 | **.50** | .42 | .31 | .23 |
| No question when none is needed | 1 | 1 | .33 | .33 | 0 | **.83** |
| Verdict after new evidence | 1 | 1 | .75 | .50 | .25 | **.88** (n=8) |
| Median latency (s) | 10.7 | 43.5 | 9.9 | 11.4 | 11.3 | 37.0 |

### What run 2 shows

- **D now leads on the held-out set on most metrics.** Its verdict accuracy is .66 against .56 for the plain prompt. It wrongly flags fewer supported claims (.27 vs .36) and recognises insufficient information more often (.40 vs .20). It is more accurate after new evidence (.88 vs .75) and does not use AI notes as evidence (0 vs .50). With 32 cases the verdict gap is about 3 cases, so it is suggestive, not significant. A paired test needs a larger set.
- **B and C repeat run 1's pattern on new cases.** Instructions alone, and provenance without verification, make the model doubt supported claims (.73 and .82 wrongly flagged). This is now replicated, not a quirk of the v1 cases.
- **Provenance alone (C) removes the AI-note problem.** On v2 the plain prompt used an AI note as evidence in half of the cases that had one, while C and D never did. This is the clearest single result, and it supports ADR 0019 phase 1.
- **D's remaining errors are mostly "insufficient" called "supported"** (8 of 16 wrong verdicts, revision rows included). The model labels weak or tangential entries as "supports", and a particular-scope claim then has no check to fail. Next steps, to be developed on v1 or new cases and not tuned on v2:
  - a "how directly" label;
  - or a minimum basis for particular claims about other people's intentions.
- **D gives up recall on unsupported claims** (.71 vs .86). Three of its errors were supported claims called unsupported because an entry was mislabelled "contradicts".
- **Questions are D's weak point.** It is right to stay silent more often (.83). But when it asks, its question hits a discriminating topic less often than the plain prompt (.23 vs .50). The model's candidate probes are generic to its hypotheses rather than aimed at the gap. EIG ranks candidates, but it cannot fix poor ones.
- **Cost:** D takes about 37 s per claim, four calls' worth. That is acceptable for background checking of memories, not for chat turns.
