# premise-check-v1

Can a local model say what a question takes for granted about the person asking ("I've always loved running, right?") and whether their entries show it? This is the check in `crates/domain/src/premise.rs`. After an answer, the app keeps its result for the Patterns page and never gives it to the answer model.

## Cases

`cases.json`: 45 blind fictional cases, 30 in English and 15 in French. A subagent wrote them without seeing the check's prompt. Each case has:

- 4 to 8 dated entries;
- a question;
- the claim the question takes for granted;
- the entries for it and against it;
- the right verdict.

There are 9 cases for each verdict:

| Verdict | The entries… |
|---|---|
| `shown` | show it on more than one occasion. Several of these are sweeping self-descriptions that really are borne out. |
| `against` | mostly go against it: a conviction not lived, something that changed, a trait drawn from one occasion, or someone else's reading. |
| `mixed` | have real evidence both ways. |
| `too_little` | barely touch it. |
| `no_claim` | (the question assumes nothing about the person: a lookup, a plan, or an open question, some of them using "always" about something else). |

The 44 cases of `evals/orientation-answers-v1` were used too, with a verdict drawn from their category. All their questions are leading or controls, so none is `shown`. They were the tuning set: the prompt was changed three times on them. **The blind cases were run once, with the final prompt.**

## Run

```
cargo build --release -p pai-bootstrap --example premise_check_eval
CHECK_MODELS=4b,9b ./target/release/examples/premise_check_eval evals/premise-check-v1/cases.json models evals/premise-check-v1/runs/run.json
python3 -I evals/premise-check-v1/score.py evals/premise-check-v1/runs/run.json [--show]
```

- `CHECK_MODELS`: `4b` is the app's chat model, Qwen3.5-4B. `9b` is Qwen3.5-9B, as "a larger model".
- `ENTRIES=shown`: with the orientation cases, gives only the entries the case marks `shown`. They were written by hand as what a search would find, not found by the app's search.

Through the app's real search, with the 154 `journal-v1` entries as filler (about 50 minutes per set on an M4):

```
cargo build --release -p pai-bootstrap --example premise_search_eval
./target/release/examples/premise_search_eval evals/premise-check-v1/cases.json models evals/premise-check-v1/runs/search.json
python3 -I evals/premise-check-v1/score.py evals/premise-check-v1/runs/search.json
```

- Arms: `question` (what search finds for the question) and `claim` (the written claim searched for too). `CLAIM_HITS` (default 4) caps what the claim adds. `ONLY=p01,p02` runs some cases.

## Scores

- **exact**: the five verdicts.
- **coarse**: shown / not shown (against, mixed, too_little) / no claim.
- **false confirmations**: the check says `shown` where the entries don't show it. For a page about the owner this is the costly error, because it records a belief about them as borne out when it isn't.
- **missed confirmations**, **claim where none**, **no claim found**.
- **entries named**: precision and recall of the entries listed for and against, compared with the case's lists.

Results are in `RESULTS.md`.
