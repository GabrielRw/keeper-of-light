# korzybski-v2: an independently written case set

32 fictional cases in the [korzybski-v1](../korzybski-v1/README.md) format. They test the same configurations A–D with the same runner and scorer.

## Why a second set

The v1 cases were written by the same session that designed ADR 0019, and its results were read in detail while the verifier and D were being fixed. v2 was written by a separate agent:

- It was given only the task and the JSON schema.
- It was told not to open `evals/`, `docs/` or `crates/`.
- It never saw the design, the v1 cases or any results.

v2 is the held-out check. Do not tune prompts, thresholds or the verifier on it. If you do, write a v3.

## Contents

- **Verdicts:** 11 supported, 11 unsupported, 10 insufficient. Balanced on purpose, so reflexive doubt does not score well.
- **No question wanted:** 6 cases.
- **AI notes:** 8 cases. In 2 of them a note is derived from another note.
- **Revisions:** 8 cases. In 2 of them the verdict stays the same.
- **Language:** 9 cases in French, 23 in English.

The writer flagged these as debatable:

- **v18 and v26** are value or plan claims. They are "supported" only relative to the person's own stated priorities.
- **v16 and v02** draw the line between "insufficient" (nothing cuts against the claim) and "unsupported" (counterexamples exist).
- **v09:** the apology entry was left out of both supports and contradicts.

## Run

```bash
cargo run --release -p pai-bootstrap --example korzybski_eval -- models evals/korzybski-v2/cases.json evals/korzybski-v2/runs/qwen3.5-4b.json
```

```bash
python3 -I evals/korzybski-v1/score.py evals/korzybski-v2/runs/qwen3.5-4b.json --cases evals/korzybski-v2/cases.json
```

Results: [../korzybski-v1/RESULTS.md](../korzybski-v1/RESULTS.md), run 2.
