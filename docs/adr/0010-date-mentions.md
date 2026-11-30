# ADR 0010 — Dates Mentioned in Text, and Date-Aware Answers

- **Status:** Proposed (implemented on branch `date-mentions`, 2026-11-22)
- **Date:** 2026-11-22
- **Decision owners:** Product and engineering
- **Related:** [ADR 0002](0002-memory-consolidation.md) (resumable jobs), [ADR 0004](0004-encrypted-local-storage.md), [Architecture §11](../ARCHITECTURE.md) (temporal rules), [Privacy §12](../PRIVACY_AND_SECURITY.md) (audit log), LongMemEval answers report (`evals/longmemeval/ANSWERS-2026-11-21.md`)

## Context

The read-only Calendar (branch `calendar-view`) places everything on the day it was *written*. Journal text, though, is full of other days: "dentiste jeudi", "samedi dernier", "il y a deux semaines". Those days are invisible today: the calendar cannot show "dentist" on that Thursday, and the agent cannot find "what did I do last Saturday?" unless the words happen to match.

The LongMemEval temporal subset shows the local Qwen3.5-4B is weak at relative dates and date arithmetic. Branch `answer-prompt` already gives each entry its weekday and its distance from today. That is not enough: the model must still turn "last Saturday" (in the question) and "two weeks ago" (inside an entry) into days, and it gets that wrong.

## Decision

### 1. A pure, rule-based resolver in the domain

`pai_domain::dates::resolve_dates(text, anchor, language)` finds date expressions in French and English and returns, for each, a **byte span**, a **range of local days** (`from`–`to`), a **precision** (day, week, month, year) and a **tense** (past, present, future, relative to the anchor). `resolve_dates_any` runs both languages and keeps the longer expression where they overlap (entries often mix languages).

- **Anchor, never "now".** An entry's mentions resolve against the entry's own `local_date`; a question's against today (`clock.now()`, the user's current offset). Re-indexing an old entry gives the same days forever.
- **Covered:** hier/yesterday, avant-hier, demain/tomorrow, après-demain, aujourd'hui/today; weekdays alone or with dernier/passé/prochain/ce and last/next/this/this past/this coming; il y a N / dans N / N ago / in N / N from now (days, weeks, months, years; digits or number words); la semaine/le mois/l'an(née) dernier·ère/prochain·e, cette semaine/ce week-end/ce mois-ci, last/next/this week/weekend/month/year; explicit dates (12 mars 2026, March 12, 2026, 12th of March, 1er mai, 2026-03-12, 12/03/2026 day-first in French and month-first in English); en mars / in March / en 2025; a day of the month alone ("le 12", "on the 3rd"), and a weekday with a day ("samedi 14").
- **Ambiguity rules** (documented in the module): a bare weekday is the nearest one unless a verb cue in the sentence says past ("j'ai", "was", "-ed") or future ("vais", "will", "appointment"); "next Saturday" is the first Saturday *after* the anchor; a day or month without a year leans to the past unless the future one is less than a third as far. "Two weeks ago" is ± 3 days (precision week); "two months ago" is that calendar month.
- **Skipped on purpose:** "a few days ago", "début mars", "la veille". No date is better than a wrong one.
- No regex engine and no model: plain token rules, in the domain crate, with no new dependency. `RESOLVER_ID` (`date-rules/1`) versions the rules.

### 2. A derived `date_mentions` table (migration 0013)

```sql
date_mentions (source_id  REFERENCES sources ON DELETE CASCADE,
               segment_id REFERENCES source_segments ON DELETE CASCADE,
               byte_start, byte_end,          -- a span, never a copy of the text
               date_from, date_to,            -- local days, YYYY-MM-DD
               precision, tense, resolver_id)
date_mention_jobs (source_id PRIMARY KEY REFERENCES sources ON DELETE CASCADE,
                   resolver_id, resolved_at_ms)
```

- **No copied text.** A mention is a span into the user's segment; labels are cut from the segment when read. Forgetting the source removes the segment and the mentions in the same cascade.
- **Only the user's words.** Segment 0 of journal entries; never the AI-authored guided question (ADR 0008).
- **Same-day mentions are not stored** ("today", "ce soir" on the day it was written): the entry is already on that day.
- **Forget** cascades through both tables; the `forget_leaves_no_trace_in_any_table_or_index` canary now also checks that no `date_mentions` or `date_mention_jobs` row survives. The audit log stays ids and counts only (`dates.index`, `N entries, M mentions`).

### 3. Indexing: at save, plus a resumable backfill

Modelled on `consolidation_jobs` (ADR 0002): pending work is "journal entries without a job row for the current `resolver_id`", so a crash loses nothing and a new resolver version re-runs everything. `IndexDateMentions` (application) processes a batch: resolve, then replace the source's mentions and write its job row in one transaction.

- **At save:** after a journal entry or guided answer is captured, one small batch runs inline (the rules take microseconds).
- **Backfill:** a background thread (`pai-dates`) drains the queue in batches of 200 when the library opens, and stops promptly at shutdown.

### 4. Calendar sources

Two new read-only sources, from the index, for **day-precision** mentions only (a week or a month would smear one entry over many cells):

- **Mentioned dates**: past mentions, on the day they name ("Samedi dernier on est allés au cinéma" appears on that Saturday).
- **Upcoming**: future mentions ("dentiste jeudi" appears on that Thursday).

Each links to the entry that mentions it. The label is the sentence around the mention, cut from the segment at read time.

### 5. Answering with resolved dates

`QueryPersonalAgent` resolves the question against today. For each range it finds:

- **Guaranteed evidence:** entries written in the range, or mentioning a date inside it (mentions at least as precise as the range), up to 3, ranked by search rank, then mentions, then closeness. They are added next to the bge-m3/FTS hits (at most 8 entries in all).
- **Prompt:** a `<question_dates>` block states each resolved expression ("last Saturday" = 2026-11-14 (Saturday), 8 days before today) and a small per-day calendar of the range (up to 14 days) listing which entries were written on or mention each day.
- **Inside each entry**, a `<resolved_dates>` line gives the entry's own relative dates already worked out against *its* date, with the distance from today.

All day counts are computed in Rust (`LocalDate::days_until`); the system prompt tells the model to use them as given. This builds on `answer-prompt` (weekday and `days_before_today` per entry), which this branch merges.

## Consequences

- The calendar shows plans and recollections where they belong, with no model in the loop.
- Temporal questions get the right entries even when the words differ, and the model reads dates instead of computing them.
- Rules miss things and sometimes guess the wrong week for a bare weekday. The span is kept so the UI can always show *which words* produced a date, and a new resolver id re-indexes everything.
- One more derived table to keep in step with forget; covered by the canary test.

## Alternatives considered

- **Ask the model to extract dates** (the memory extractor's `when` quote): slow on the 4B model, non-deterministic, and only runs during consolidation. It can feed this table later as another `resolver_id`.
- **A date library (chrono-english, dateparser):** English only or Python; none handles French relative expressions anchored on an arbitrary day.
- **Store resolved text** (e.g. "jeudi → 2026-11-26"): duplicates the user's words outside the segment; spans are enough.

## Measuring

LongMemEval temporal subset, paired with the previous run:

```bash
cargo run --release -p pai-bootstrap --example longmemeval_answers -- \
  evals/longmemeval/data/longmemeval_s_cleaned.json models \
  evals/longmemeval/runs/lme-answers-4b-dates.json --type temporal-reasoning
```

`--no-dates` runs the same questions without the date evidence (the prompt keeps the resolved dates) for an A/B.
