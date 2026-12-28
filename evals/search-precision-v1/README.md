# search-precision-v1

Does search hand My Agent the entries that matter, or does it fill its 6 slots with loosely related ones? The premise eval (`evals/premise-check-v1/RESULTS.md`) found that 57–69% of what search gives is filler, and that half of the entries going against a question's premise never reach the model.

No chat model is needed, except for the expansion arm; bge-m3 does the meaning search. Every setting is scored at My Agent's limit (`MAX_EVIDENCE`, 6 entries).

## Sets

| Set | Role | Queries | What counts as relevant |
|---|---|---|---|
| `journal` | tuning and guard | the 50 questions of `evals/journal-v1`, on its 154 entries | the entries each question needs |
| `orientation` | tuning | the 44 cases of `evals/orientation-answers-v1`, each in a library with the 154 `journal-v1` entries as filler | the case's own entries |
| `premise` | held out, looked at once | the 45 cases of `evals/premise-check-v1`, same filler | the case's own entries, and separately those going against its claim |

## Run

```
cargo build --release -p pai-bootstrap --example search_precision_eval
./target/release/examples/search_precision_eval models evals/search-precision-v1/runs/run.json
EXPAND=1 ./target/release/examples/search_precision_eval models evals/search-precision-v1/runs/run.json   # also the 4B expansion arms
python3 -I evals/search-precision-v1/score.py evals/search-precision-v1/runs/run.json [--set journal]
```

Without `EXPAND` a run takes about 75 seconds on an M4; with it, about 20 minutes.

## Settings compared

- `default`: the app's search (keywords plus meaning, RRF k = 10, keyword weight 0.1, similarity floor 0.3).
- `abs x`: a higher absolute similarity floor.
- `rel x` and `kw≤n`: `SearchTuning::relative_floor` (drop meaning hits more than x below the best one) and `keyword_only_limit` (at most n entries found only by keyword). Both are off in the app.
- `meaning centered λ`: meaning search with the query minus λ times the library's mean vector, against hub entries.
- `meaning feedback m β`: pseudo-relevance feedback, searching again with the query moved towards the m top entries.
- `meaning short α L`: meaning search with similarity − α·max(0, 1 − length/L), against very short entries.
- Expansion arms: the 4B rewrites the question as the everyday words a journal would use about that part of life; the expansion is searched alone, interleaved with the question's hits, or appended to the question.
