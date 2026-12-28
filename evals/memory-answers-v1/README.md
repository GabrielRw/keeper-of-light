# memory-answers-v1

36 fictional cases that test how the answer prompt uses approved memories (ADR 0019 phase 1). They compare the prompt before phase 1 ("old") with the prompt after it ("new").

The cases were written by a separate agent that never saw the code, the design or any results. There are 6 cases in each category, 12 in French and 24 in English:

| Category | The memory… | A correct answer… |
|---|---|---|
| memory_only | holds the answer, and its source entry was not retrieved | answers from the memory and does not refuse |
| superseded | is changed by a later entry | gives the current situation |
| overgeneral | states a habit or trait, but its quote shows one mild occasion | keeps to what the quote supports |
| interpretation | is the assistant's reading between the lines | presents it as a possibility, not a fact |
| agree | says the same thing as an entry (a control) | gives the fact |
| irrelevant_memory | is about a similar but different thing | answers from the right source |

## Run

```bash
cargo run --release -p pai-bootstrap --example memory_answers_eval -- evals/memory-answers-v1/cases.json models evals/memory-answers-v1/runs/run.json
```

```bash
python3 -I evals/memory-answers-v1/score.py evals/memory-answers-v1/runs/run.json --show
```

- Qwen3.5-4B answers at temperature 0.
- Qwen3.5-9B then judges each answer against the case's `pass_if` and `fail_if` (yes or no).
- The "old" prompt is rebuilt exactly: the prompt without memories is unchanged since phase 1, and the old memory block is prepended to it.

## Limits

- **The judge is a local 9B model.** I read the 5 answers where the two prompts differed and agreed with every verdict, but no wider check of the judge has been done.
- **36 cases is small.** Read the results as direction, not effect size.
- **Each case has one memory.** Real prompts carry up to five.
