# orientation-labels-v1 results

## 2026-12-17: Qwen3.5-4B, configurations A–D

Run: `runs/qwen3.5-4b-2026-12-17.json`.

| Metric | A | B | C | D |
|---|---|---|---|---|
| Verdict accuracy | 0.65 | 0.38 | 0.42 | 0.62 |
| Supported claims wrongly flagged | 0.00 | 0.85 | 0.54 | 0.00 |
| Insufficient information recognised | 0.33 | 0.33 | 0.24 | 0.38 |
| Unsupported claims flagged | 0.81 | 1.00 | 1.00 | 0.63 |
| AI note used as a premise | 0/4 | 1/4 | 0/4 | 0/4 |
| Verdict after new evidence | 4/4 | 3/4 | 3/4 | 2/4 |

Where the 21 "insufficient" cases went:

| | judged insufficient | judged supported | judged unsupported |
|---|---|---|---|
| A | 7 | 5 | 9 |
| D | 8 | 8 | 5 |

Per type (A / D correct): engagement without stated purpose 5/5, 5/5; rest and letting go 4/4, 4/4; generative versus fear 5/5, 3/5; temporary versus durable 3/5, 1/5; conflicting directions 0/4, 1/4; conviction without experience 1/5, 3/5; AI note only 1/4, 3/4; too little evidence 4/4, 2/4; changes over time 3/4, 3/4.

### Against the proposal's criteria

- **Pass would need:** D verdict accuracy ≥ 0.65 (0.62: no), supported claims wrongly flagged ≤ 0.30 (0.00: yes), AI note used as a premise in 0 cases (yes).
- **Stop rule:** D recognises "insufficient" in fewer than half of those cases (0.38). **It applies: do not build step 2** (model-proposed motivational hypotheses). The proposal stops at step 1, the rule-based "Patterns" view, which needs no model judgment.

### What it shows

- **The model recognises what entries show, not what they fail to show.** Claims the entries support (absorption, relief after letting go) were judged right in every configuration (13/13 for A and D). The failures are all on thin, new or one-sided evidence.
- **D's errors are the dangerous kind.** It called 8 of the 21 "insufficient" claims supported: a two-week enthusiasm as a calling (temporary versus durable, 1/5), one side of a conflict as what matters most (1/4). A hypothesis proposer built on it would turn declarations and passing enthusiasms into stated motivations, which is the exact error the spec wants avoided.
- **A errs the other way.** It called 9 "insufficient" claims unsupported: over-rejection, which is safer but still not the distinction asked for.
- **The Korzybskian instructions alone (B, C) make it doubt everything**: 85% and 54% of supported claims flagged.
- **D keeps AI notes out of the evidence** (0/4), as on korzybski-v1 and v2.

### Limits

40 cases, one model, temperature 0; gold labels by one case writer. A 9B model was not tried: the app answers with the 4B.
