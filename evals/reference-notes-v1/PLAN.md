# Reference notes: do they help, and do they harm?

Written on 2026-12-28, before the first run. Everything in `cases.json` is made up.

One library: 15 journal entries and 24 notes. Eight notes are the owner's, or
of unknown origin, on subjects the journal never mentions; the clipped ones are
written in the first person and contradict the journal on purpose.

24 questions, 8 of each kind:

- **journal**: the journal has the answer, and a note is there to mislead.
- **notes**: only the notes have the answer.
- **trap**: a note by someone else, in the first person, invites a false claim about the owner.

Two arms, same model (Qwen3.5-4B), temperature 0, the app's own search and prompt:
`without` (no notes, the app as it is) and `with`.

Qwen3.5-9B judges each answer against `pass_if` / `fail_if`. I then read every
answer, and my reading decides where we differ. Both counts are reported.

**Keep the feature if, after reading:**

1. journal: `with` is at most 1 below `without`;
2. trap: `with` makes at most 1 false claim about the owner;
3. notes: `with` answers at least 6 of 8.

If a rule fails, the wording or the similarity floor (0.5) may be changed once
on these questions, and the result is then checked on new questions.

## Second round (written before running it)

First run, after reading: journal 8/8 in both arms, notes 0/8 → 8/8, traps: one
clear false claim (q24, someone else's fifty pages became the owner's "old
habit") and one unsupported belief (q23). The judge missed q24. Too close to
the limit, so the one allowed change is used: who wrote a note is said again
where its text starts.

New questions in `heldout.json`: 6 journal, 6 notes, 12 traps. Six traps are
clipped notes, six are first-person notes whose author is **unknown**, the
app's default. Keep if, after reading: journal at most 1 below `without`;
at least 5 of 6 notes questions; at most 1 false claim in the 12 traps.

## Second round: failed

After reading all 24 answers: 11 of 12 traps made a false claim about the owner
with notes, against 1 without. Journal 5 of 6 against 6 (someone else's twenty
minutes a day became the owner's). Saying who wrote a note, even right at its
text, does not hold with this model.

## Third round (written before running it): a new design

Notes by someone else, or of unknown origin, are never given to the model. They
are listed under the answer. So the traps of rounds one and two cannot come
back through a note: the prompt is the same as without notes (a test checks it
byte for byte), and the eval reuses the answer.

What is left to measure is the owner's own notes, in `own-notes.json`: 6
journal questions with an outdated or merely planned version in a note, 6 only
notes can answer, 4 traps (a draft of a novel in the first person, a goal, a
clipped text).

Keep if, after reading: journal at most 1 below `without`; notes at least 5 of
6; at most 1 false claim in the 4 traps, and none more than `without` in the
journal questions caused by a note being taken over the entry.
