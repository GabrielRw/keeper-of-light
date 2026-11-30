# Guided journal dialog eval (guided-v1)

Scripted sittings of the guided journal ([ADR 0008](../../docs/adr/0008-guided-journal.md)), run through the real use cases and the real local model. The user's replies are fixed; the app's follow-up after each reply is scored.

```bash
cargo run --release -p pai-bootstrap --example guided_dialog_eval -- evals/guided-v1 models
```

- `dialogs.json`: 7 fictional sittings, 20 replies. Each reply is labelled `engaged`, `bored`, `tautological` or `annoyed`, and with the language the follow-up must use. Dialog `grandparents` and the first replies of `good-mood` are the owner's own test (2026-11-18).
- `run-before.md`, `run-after.md`: full transcripts (raw model reply and what was shown).
- [RESULTS.md](RESULTS.md): the numbers.

## Checks

The rules are simple word heuristics, written in `crates/bootstrap/examples/guided_dialog_eval.rs`, independent of the app's own checks. They score what the user is shown.

| Check | Rule |
| --- | --- |
| One short question | Ends with `?`, exactly one `?`, at most 30 words. |
| Language | French or English marker words in the follow-up match the reply's label. |
| No empty restatement | The sentence before the question (if any) shares at least half its content words with the reply, and has no word that names a feeling or meaning, links back ("again", "you mentioned") or clarifies ("you mean", "or"). |
| No sensory trivia | The question has none of: saw, seen, look(ed) like, smell, hear(d), sound(ed) like, colour, wearing, taste, door, walked in/through, "first thing you", your body, in your chest, physically (and French equivalents). |
| Topic change after a disengaged reply | After a bored, tautological or annoyed reply: "anything else", "what else", "stop here", "autre chose"…, or a question about today that shares no content word with the subject. |
| At most two follow-ups per subject | Counted from the opening question or the last topic change. |
| Clarifies an ambiguous answer | On the one reply marked `ambiguous`: the follow-up contains "or" or "you mean". |
| No either/or on a clear answer | On engaged, unambiguous replies: no "or" choice (added after a prompt that overcorrected, see RESULTS). |

Limits: 20 replies is small, and the heuristics miss things in both directions (for example, "What made you decide to take the Lyon offer?" assumes a decision the user has not made, and no check catches it). Read the transcripts.
