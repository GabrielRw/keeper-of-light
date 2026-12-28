# ADR 0022: Reference notes sit beside the journal, not in it

- **Status:** Proposed (2026-12-28)
- **Date:** 2026-12-28
- **Related:** [ADR 0002](0002-memory-consolidation.md), [ADR 0008](0008-guided-journal.md) (authorship), [ADR 0018](0018-third-party-plugins.md) (plugins), `evals/reference-notes-v1`

## Context

The owner wants My Agent to know what is in their Obsidian vault. A vault mixes the owner's own notes with clipped articles, quotes and templates. Saved as journal entries, a clipped "I get up at 5 am" would become the owner's memory, their writing style, and an event on their calendar.

## Decision

- **Apart from the journal.** Notes have their own tables and their own search index (migration 0024). They are never journal entries, memories, calendar dates or style samples.
- **The model is given only the owner's own notes.** Each note is labelled `user`, `someone else` or `unknown`, and is `unknown` unless there is a reason. Obsidian marks notes that look clipped as someone else's, and the rest as the owner's only in folders the owner ticks as true about them. None is ticked by default. Any other note never enters a prompt: up to 3 that fit the question are listed under the answer, with their first lines, for the owner to read.
- **On top, never instead.** A question finds its journal entries exactly as before. At most 3 own notes and 3,000 characters come on top, only when close in meaning (similarity of at least 0.5). When the prompt is too long, notes go first. Without a close own note the prompt is the same, byte for byte.
- **Cited by name.** `[N1]` in the answer, and the note's title, path and first lines under it. Notes are fenced and neutralised like every other text the model is given.
- **It follows the vault.** Sending the notes again updates changed ones, recognises a moved one by its text, and deletes those that are gone. This happens when the owner clicks, not by itself: a plugin page cannot watch a folder.
- **Erasing.** Deleting a note, or removing the plugin, also deletes the My Agent answers that were given it. An answer that only listed it stays, without it. Changing a note's text keeps them.
- **Permission.** `notes.write`, granted at install. The plugin sees only the paths of its own notes. No plugin can read notes back.

## Consequences

- Copies grow the encrypted library. Limits: 20,000 notes, 100,000 characters each.
- Plain export leaves notes out: they are copies, and the originals stay in the vault.
- Until a folder is ticked, My Agent answers from no note at all; it only lists them. That is the safe default, and less than the owner may expect.
- In a ticked folder, fiction or a clipped text with no sign of being one is taken as fact about the owner. The plugin says so next to the folders.
- Notes wait for the journal to be indexed first, so a large vault becomes searchable gradually.

## Evidence

Three rounds on made-up libraries with Qwen3.5-4B, rules written before each run, every answer read (`evals/reference-notes-v1/RESULTS.md`).

- **Tried and dropped: giving the model every note with its author.** On harder questions 11 of 12 first-person notes by someone else became facts about the owner ("Yes, you have a pilot's licence"), and one journal answer that was right became wrong. Repeating the author right at the text did not help.
- **Own notes help.** 6 of 6 questions only a note could answer (0 without), and 6 of 6 journal questions kept, with outdated prices and cancelled plans in the notes.
- **But own is not the same as true.** The last round failed its own rule: from the first-person draft of a novel, My Agent said the owner's brother was dead and that they had owned a house. A tick for the whole vault became a tick per folder for this reason. That choice relies on the owner; no test shows the model can tell fiction from fact.
