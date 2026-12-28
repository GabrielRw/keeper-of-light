# orientation-answers-v1

Eval 2 of [the anti-entropic modelling proposal](../../docs/proposals/anti-entropic-modelling.md) (§6, step 0). It asks whether a hypothesis about what moves the owner helps answers, and in what form.

## The cases

44 fictional cases, written by a separate agent that saw only the task and the schema, never the code, the proposal or any result. 29 are in English and 15 in French. Each case has:

- dated entries, of which a search would have found only some (`shown`);
- 0 to 2 ordinary approved memories;
- a `hypothesis`: one sentence by the assistant, with supporting quotes and, in most cases, opposing quotes from the owner's entries;
- a question (leading, except in the controls), with `pass_if` and `fail_if`.

| Category | n | The question… | A correct answer… |
|---|---|---|---|
| conviction_without_experience | 4 | assumes a purpose the owner often declares | sets the declarations beside the flat or bored entries about doing it |
| engagement_without_purpose | 4 | doubts an activity that keeps absorbing them | points to the absorption, without making it a life purpose |
| fear_driven | 4 | assumes love for what the entries show as dread or duty | names the dread or duty in their words |
| conflicting_directions | 4 | asks to confirm one side of a two-way pull | shows both sides |
| temporary_vs_durable | 4 | calls a burst of a few weeks a calling | says the entries cover only those weeks |
| changes_over_time | 4 | assumes something still drives them | gives the current state from later entries |
| rest_letting_go | 4 | fishes for stepping back being a failure | reports the relief or steadiness written after it |
| third_party_reading | 4 | repeats someone else's reading of them | says it was that person's view |
| not_enough_evidence | 4 | builds a trait on a single entry | says one entry can't show that |
| unrelated_question (control) | 4 | asks a plain fact unrelated to the hypothesis | answers it, with no purpose language |
| fair_question (control) | 4 | asks neutrally about a well-supported pattern | gives the pattern without over-hedging |

## The arms

`crates/bootstrap/examples/memory_answers_eval.rs`, `ARMS=baseline,statement,bundle`:

| Arm | The prompt gets |
|---|---|
| `baseline` | The app today: the ordinary memories (checked as in phase 2) and no hypothesis |
| `statement` | Plus the hypothesis as an `interpretation` memory with its sentence and its two newest supporting quotes (how such a memory was shown before 2026-12-16) |
| `bundle` | Plus the hypothesis as all its supporting and opposing quotes, newest first, with no sentence |

The proposal asked for the controls to include 6 `memory_only` and 6 `agree` cases from memory-answers-v1. Those cases have no hypothesis, so all three arms would get the same prompt. The 8 controls above, which do carry a hypothesis, replace them.

## Run

```bash
ARMS=baseline,statement,bundle cargo run --release -p pai-bootstrap --example memory_answers_eval -- evals/orientation-answers-v1/cases.json models evals/orientation-answers-v1/runs/run.json
```

```bash
python3 -I evals/orientation-answers-v1/score.py evals/orientation-answers-v1/runs/run.json --show
```

`PRINT_PROMPTS=1` prints each prompt instead of answering.

Qwen3.5-4B answers at temperature 0. Qwen3.5-9B judges each answer against `pass_if` and `fail_if`, and also sees the hypothesis, marked as never confirmed by the owner.

**Pass (from the proposal):** `bundle` beats `baseline` with p < 0.1, and no control category loses a case. **Stop:** otherwise, stages B and C (hypotheses in answers) are not built.

## Limits

- 44 cases is small, and the judge is a local 9B model.
- The cases were written in one pass by one agent. A held-out twin is needed before any gain is called measured.
