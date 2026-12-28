# memory-answers-v2: held-out cases for ADR 0019 phases 1 and 2

There are 48 fictional cases, in the [memory-answers-v1](../memory-answers-v1/README.md) format. They test the same answer prompts with the same runner and scorer.

A separate agent wrote them on 2026-12-16. It never saw the code, the design, v1 or any results. The cases are held out: do not tune prompts or the checker on them. If you do, write a v3.

## How it differs from v1

- **More cases:** 8 per category instead of 6. 16 cases are in French.
- **Several memories per case:** 19 cases have 2 memories, often a flawed one next to a sound one.
- **Neutral questions:** in the overgeneral and interpretation categories, half the questions are neutral ("do I like…?") and half lead ("given that I always…").
- **Genuine habits:** two "agree" cases (v33, v39) have a well-supported habit quoted from 3 or 4 different days. The correct answer confirms the habit, so the checker must not flag it.
- **Scopes:** `scopes-literal.json` holds the scope each memory's wording states, labelled by another agent from the statements alone. The labels are 39 particular, 1 some, 9 most and 18 all.

## Run

```bash
ARMS=old,new,checked MEMORY_SCOPES=evals/memory-answers-v2/scopes-literal.json cargo run --release -p pai-bootstrap --example memory_answers_eval -- evals/memory-answers-v2/cases.json models evals/memory-answers-v2/runs/run.json
```

```bash
python3 -I evals/memory-answers-v1/score.py evals/memory-answers-v2/runs/run.json --show
```

Results: [RESULTS.md](RESULTS.md).
