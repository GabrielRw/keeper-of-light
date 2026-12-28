# ADR 0021: The Map is drawn from the questionnaire only

- **Status:** Accepted (owner's choice, 2026-12-22)
- **Date:** 2026-12-22
- **Related:** `docs/research/2026-12-personality-map-audit.md`, `evals/personality-map-v1`, [ADR 0002](0002-memory-consolidation.md)

## Context

The owner wants a Big Five map of themselves. The first design counted what journal entries show and set it beside a questionnaire. The counting was tested on fictional people, with limits set beforehand:

- the local 4B model missed about 4 in 10 of the acts written in the entries;
- 13 of 20 questions passed at best, and one trait of five (emotional stability), on development data only;
- reading one trait at a time was no better.

A map of a person drawn from that would show the reader's mistakes as facts about them.

## Decision

- **Source.** The map shows the owner's own answers to the IPIP-50 questionnaire (public domain, <https://ipip.ori.org/>). Nothing else moves it. No model reads entries for traits, and none writes the text.
- **Score.** Percent of the maximum per factor, drawn as a band of ±15. A trait "leans" one way only when the whole band is on that side of the middle. No percentile: IPIP publishes no norms.
- **Nothing is hidden.** Each trait lists the ten answers behind it.
- **Examples.** The owner may search their journal and choose passages to show beside either end of a trait. The app suggests none and says they change nothing. A passage is exact text of its entry and goes when the entry is edited or forgotten.
- **Storage.** Both live in the encrypted library (migration 0023). One sheet at a time: answering again replaces it. Delete erases the answers and the examples. The audit log records that it happened, never the answers.
- **Not used in answers.** Neither table is given to the assistant.

## Consequences

- The map is only as good as the owner's view of themselves on that day, and it cannot show a gap between what they say and what they do.
- An unfinished questionnaire is kept in memory while the app is open and lost when it closes.
- The library export does not include the answers yet.
- Counting entries can come back only if a reader passes the same limits on unseen test people.
