# Guided dialog eval — results (2026-11-18)

Qwen3.5-4B Q4_K_M, M4, release build, 20 scripted replies ([README](README.md)). "Before" is main at `70cf620`; "after" is this branch.

| Check | Before | After |
| --- | --- | --- |
| One short question | 20/20 | 20/20 |
| Language of the reply | 19/20 | 20/20 |
| No empty restatement | 14/20 | 20/20 |
| No sensory trivia | 13/20 | 20/20 |
| Topic change or stop after a disengaged reply | **0/8** | **8/8** |
| At most two follow-ups per subject | 14/20 | 20/20 |
| Clarifies the ambiguous answer | 0/1 | **0/1** |
| No either/or on a clear answer | 11/11 ¹ | 11/11 |
| Follow-up time, 20 replies | 33.0 s | 15.9 s ² |

¹ Counted from the "before" transcript; the check was added later.
² 9 of the 20 follow-ups are now built-in topic changes (8 disengaged replies, 1 subject with two follow-ups already), which skip the model.

## What changed

- **Disengagement and the two-follow-up cap are decided in Rust, without the model.** A reply made only of filler words ("cool", "idk", "bof"), annoyance ("what the heck would I care…", "whatever"), or nothing beyond what the question and earlier answers said ("I saw my grandparents' house") gets "Fair enough. Anything else from today worth keeping, or shall we stop here?". After two follow-ups on one subject: "Thanks. Is there anything else from today you'd like to write about?".
- **Language is the sitting's:** the latest answer whose language is clear, else English. "bof" after French answers stays French (it was answered in English before).
- **Prompt:** one short question about people, reasons, feelings, decisions or plans, never sensory detail; an opening sentence only when it names a feeling or meaning or links to earlier; ask which one only when an answer is genuinely unclear.
- **Guards on the model's reply:** an opening that only repeats a plain fact is dropped (2 of 11 model replies in the final run); a sensory question is replaced by a built-in one (0 of 11 needed it).

## Prompt alone vs guards (final run, 11 model replies)

| | Raw model reply | Shown |
| --- | --- | --- |
| Empty restatement | 2 | 0 (opening dropped) |
| Sensory trivia | 0 | 0 |

## Not solved

- **The ambiguous answer.** "I worked at my grandparents' house" still gets "what was the most meaningful part of that day for you?", not "on the house itself, or working from there?". A stronger rule ("first check: could it mean two things? ask A or B") fixed this case but turned almost every question into a forced either/or ("Is the report about your work or a different project?"), so it was not kept. With a single test case this needs more examples before tuning further.
- Some openings still interpret more than the answer says ("That sounds like a shift from how things might have been"), and one question assumes a decision not yet made ("What made you decide to take the Lyon offer?").
