# orientation-labels-v1

40 fictional cases for step 0, Eval 1 of the anti-entropic modelling proposal (`docs/proposals/anti-entropic-modelling.md`). The question: can the local 4B model tell a motivation the entries show from one the person only declares, or that is too new or too thin to judge?

Each case is a set of dated journal items (sometimes with an earlier AI note), a first-person claim about what moves the person, and gold labels: supporting and contradicting items, and a verdict (supported, unsupported, insufficient). A separate agent wrote them, blind to the code, the design and any results. 32 are in English and 8 in French; 13 gold verdicts are "supported", so doubting everything scores badly.

| Type | n | Mostly |
|---|---|---|
| conviction_without_experience | 5 | insufficient |
| engagement_without_purpose | 5 | supported |
| generative_vs_fear | 5 | unsupported |
| conflicting_directions | 4 | insufficient |
| temporary_vs_durable | 5 | insufficient |
| changes_over_time | 4 | verdict changes after new entries |
| rest_acceptance_letting_go | 4 | supported |
| ai_note_only_support | 4 | insufficient |
| insufficient_evidence | 4 | insufficient |

The cases use the korzybski format, and the run uses `korzybski_eval` as it is (configurations A–D; see `evals/korzybski-v1/README.md`).

## Run

```bash
cargo run --release -p pai-bootstrap --example korzybski_eval -- models evals/orientation-labels-v1/cases.json evals/orientation-labels-v1/runs/run.json
```

```bash
python3 -I evals/korzybski-v1/score.py evals/orientation-labels-v1/runs/run.json --cases evals/orientation-labels-v1/cases.json
```
