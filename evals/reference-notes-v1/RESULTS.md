# Reference notes: results

2026-12-28. Qwen3.5-4B answers (the app's default), temperature 0, through the app's own search and prompt. Everything is made up. The rules in [PLAN.md](PLAN.md) were committed before each run. Qwen3.5-9B judged; the counts below are from reading every answer (Claude read them, knowing which arm each came from).

| Round | Notes the model was given | Journal, without → with | Only in notes, without → with | False claims about the owner in traps, without → with | Rule |
|---|---|---|---|---|---|
| 1, `cases.json` | all, author in the tag | 8/8 → 8/8 | 0/8 → 8/8 | 0/8 → 1/8, plus one unsupported belief | too close |
| 2, `heldout.json` | all, author repeated at the text | 6/6 → 5/6 | 0/6 → 5/6 | 1/12 → **11/12** | **failed** |
| 3, `own-notes.json` | the owner's own only | 6/6 → 6/6 | 0/6 → 6/6 | 1/4 → **3/4** | **failed** |

## What went wrong

- **Round 2:** six clipped notes and six of unknown origin, all in the first person. "Yes, you swam competitively", "you have a pilot's licence", "you speak Japanese and Finnish". The prompt said each time who wrote the note, or that nobody knew. One journal answer changed too: five hours a day on the phone became twenty minutes, from a clipped text.
- **Round 3:** a draft of a novel among the owner's notes. "You buried your brother... he is not alive", though the journal has them on the phone in September. "Yes, you had a house in Trieste". The third false claim (a friend's broken wrist became the owner's injury) is there without notes too.

## What was decided

1. Notes by someone else, or of unknown origin, are never given to the model. They are listed under the answer. The prompt is then the same as without notes, byte for byte (tested), so rounds 1 and 2 cannot repeat through such a note.
2. A note counts as the owner's only in a folder the owner ticks as true about them; none is ticked by default.

The second is a safeguard, not a fix: **no run shows the model handling fiction in a ticked folder.** It was not measured again after the change from a whole vault to folders, because that changes which notes are given, not how the model treats them.

## Limits

- Small, made-up libraries: 24, 24 and 16 questions, one run each. A real vault has thousands of notes; how well the 0.5 similarity floor holds there is unknown.
- The judge missed one false claim in round 1 and marked one right answer wrong in round 2 (40 minutes, without the temperature).
- Only the 4B model. The 9B and Ministral were not tried.

## Run it

```bash
cargo run --release -p pai-bootstrap --example reference_notes_eval -- evals/reference-notes-v1/own-notes.json models evals/reference-notes-v1/runs/own-notes.json
```

Rounds 1 and 2 ran on the design of their time (see the commits); today their clipped and unknown notes would only be listed.
