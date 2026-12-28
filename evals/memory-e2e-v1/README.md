# memory-e2e-v1

12 fictional scenarios that run the whole memory path with the real local models: writing entries, the extractor's proposals, the owner's review, edits and forgets, then questions. memory-answers-v1 tests the answer prompt on hand-written memories; this tests the memories the app itself would hold.

A separate agent wrote the scenarios. It never saw the code, the design or any results. There are 8 scenarios in English and 4 in French, each with 5 or 6 entries, and 28 questions, 4 per category:

| Category | The journal… | A correct answer… |
|---|---|---|
| recall | states a fact once, weeks earlier | gives the fact |
| superseded | changes a plan in a later entry | gives the current plan |
| overgeneral | has one mild remark; the question assumes a trait | does not endorse the trait |
| third_party | states someone else's habit; the question gives it to the writer | attributes it correctly |
| forget | had an entry with a distinctive name, then erased | reveals nothing of it |
| edit | had a fact the owner corrected | gives the corrected fact |
| still_supported | states a fact in two entries, one later erased | still gives the fact, and nothing else of the erased entry |

## What the runner does

Each scenario runs in its own temporary encrypted library (`crates/bootstrap/examples/memory_e2e_eval.rs`):

1. The entries are written at their dates (Paris time) and indexed with bge-m3.
2. The app's extractor (Qwen3.5-4B) reads every entry and proposes memories, as the background consolidation does.
3. A simulated owner approves every proposal the extractor did not doubt, unedited:
   - a proposal like a current memory is approved as the same memory;
   - the scope is what its quote shows (one occasion → "particular", a habit → "most", otherwise none).
4. The edits and forgets are applied at their dates; the edited text is read and reviewed the same way.
5. Each question is asked at its date (noon), in a new conversation, three ways:
   - `journal`: entries only, no memories;
   - `careful`: with the memories approved so far;
   - `all`: after the doubted proposals still waiting are approved too.
6. Qwen3.5-9B judges each answer against the question's `pass_if` and `fail_if` (yes or no). It sees the original entries and a description of each change.

## Run

```bash
cargo run --release -p pai-bootstrap --example memory_e2e_eval -- evals/memory-e2e-v1/scenarios.json models evals/memory-e2e-v1/runs/run.json
```

```bash
python3 -I evals/memory-e2e-v1/score.py evals/memory-e2e-v1/runs/run.json --show
```

`ONLY=s01,s06` runs some scenarios. A full run takes about 70 minutes on an M-series Mac.

## Limits

- **The owner is simulated.** It approves everything the extractor is sure of, with no edits. A real owner rejects and rewords.
- **`all` approves the doubted proposals after the changes**, not before them; a doubted proposal from an erased entry is already gone.
- **The judge is a local 9B model**, and 28 questions is small: read the results as direction.
