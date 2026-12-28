# Critical assessment: how Keeper of Light turns observations into conclusions

- **Date:** 2026-12-10
- **Scope:** ADR 0019 deliverable 1. Read on the `plugin-host` branch at `0b68750`. Line numbers refer to that tree.
- **Method:** Every claim below points to the code that supports it. Where the risk is prospective (the code does not do it yet but a planned feature would), the text says so.

## Summary

The current design is already more careful than most personal-AI memories:

- Originals are kept.
- Every proposed memory must quote its entry verbatim.
- Nothing becomes a memory without the user's approval.
- AI-authored questions are stored apart and never extracted (ADR 0008).
- Journal text is fenced as data in prompts.

The weaknesses are in what happens **after** a statement is approved or retrieved:

- A memory is stored and retrieved as a **conclusion without its derivation**. Its quote is kept, but it never reaches the answering model.
- There is no notion of **scope**: "once" and "always" look the same.
- **Similarity is treated as sameness** when merging.
- The prompt tells the model that confirmed memories are **facts**.

None of this distorts anything today in a single answer. Over months, the danger is a slow drift. Approved paraphrases replace the user's words as the most-cited source, and a few interpretations, confirmed in a hurry, become the frame through which new entries are read.

## Where each process happens

### 1. Observations become interpretations

| Where | What happens | Assessment |
|---|---|---|
| `crates/adapters-model/src/extractor.rs:76-83` (prompt `memories-v6`) | The local model writes a one-sentence `statement` about the user for each quote, and may add one `interpretation` per entry ("a careful reading between the lines; it stays a hypothesis"). | Good: an interpretation is labelled as one. Gap: the statement is a **paraphrase** that can change scope. The prompt forbids turning an event into a preference ("Had sushi for lunch" is not "Likes sushi"), but nothing *records* the scope, so nothing checks it later. |
| `crates/domain/src/memory.rs:284-313` (`validate`) | Keeps a candidate only if its quote is found in the entry. | It checks that the **evidence exists**, not that the **statement follows from it**. A grounded quote can carry an ungrounded statement. |
| `crates/adapters-model/src/extractor.rs:251` (`check`) | A second model call answers yes/no to "does the entry show this?"; a "no" marks the candidate `doubted`. | This is the only check that compares content with evidence. It is binary, it is not stored as a finding about *what* is wrong, and a doubted candidate can still be approved. |
| `crates/application/src/guided.rs:7` (`AskFollowUp`) | The guided journal reflects the user's answer in one sentence and asks a follow-up. | Authorship is handled well: the question is stored as `ai_generated` and never extracted (ADR 0008 §2). The subtler risk is **framing**. The reflection is an abstraction of the user, and it shapes what the user writes next. That writing is then authentically the user's, and it becomes evidence. This is Korzybski's "higher-order abstractions influence subsequent perception" in miniature. It is not measured anywhere. |

### 2. Memories are generated from conversations

- **Agent conversations never become memories.** Consolidation reads `segment_index = 0` of journal entries only (`crates/adapters-storage/src/memories.rs:184-189`). Answers live in `agent_messages`, which consolidation never reads (`crates/domain/src/agent.rs:4-6`).
- **Within a conversation, the last three answers are replayed** to the model as assistant turns (`crates/application/src/agent.rs:51`, `:344-347`). They carry no marker that they are the system's own earlier interpretations. An overgeneralisation in answer 1 can be repeated in answer 2 as context. This is bounded (3 exchanges, 1,500 characters each) but unlabelled.

### 3. Memories are compressed into summaries

- **No recursive summarisation exists today.** `grep -ri summar crates/{application,domain}/src` finds only export and style-eval helpers.
- ADR 0002 plans "optional evidence-linked digests" (`docs/adr/0002-memory-consolidation.md:30`), and `docs/ARCHITECTURE.md:377` and `:538` sketch `memory_digests` and a daily digest. This is the **highest prospective risk**. Summarising summaries is the documented path by which unsupported content accumulates: Maynez et al. 2020 for single summaries, and by analogy Shumailov et al. 2024 for recursive model-generated data. ADR 0019 asks that no digest be built without the inference graph's provenance rules.

### 4. Conclusions are derived about the user

| Where | What happens | Assessment |
|---|---|---|
| `crates/domain/src/memory.rs:212-222` (`Claim`) | An approved memory has a statement, a kind, an `as_of` date, its evidence spans, and `superseded_by`. | No scope, no premises, no record of the step from quote to statement, no counterevidence. A `Claim` is a node with leaves, not a derivation. |
| `crates/application/src/memory.rs:242` | `as_of` is the **first** evidence's date. | **Dating gap.** When more evidence is merged later (`SameAs`), `as_of` does not move (`crates/adapters-storage/src/memories.rs:370-390` inserts evidence only). A pattern seen in 2024 and again in 2026 reads as "as of 2024". |
| `crates/application/src/memory.rs:253-260` (`Relation::SameAs`) and `:26` (`SIMILAR_TO_MEMORY = 0.85`) | A candidate above 0.85 cosine to an existing memory is shown as a possible duplicate. If the user agrees, its quote is added to that memory. | **Indexing gap.** Two occurrences on two days, described in similar words, become one statement with two quotes. The quotes keep their dates in storage, but the prompt shows one statement and one date. **Semantic similarity is offered as experiential sameness.** The user decides, but the UI frames it as a duplicate. |
| `crates/application/src/memory.rs:29`, `:163` (`SAME_AS_REJECTED = 0.88`) | A new proposal close to a rejected one from the same entry is dropped. | Good: rejections stick. |

### 5. Previous conclusions are retrieved without their foundations

This is the central finding.

- `crates/application/src/memory.rs:344-365` (`relevant_memories`) picks memories by cosine similarity to the question alone. The vector covers the statement and the first quote (`:339`), but the result is the claim.
- `crates/application/src/agent.rs:284-291` copies **only** `kind`, `statement` and `as_of` into the prompt's `MemoryFact`. `crates/domain/src/agent.rs:146` defines `MemoryFact` with no evidence field.
- `crates/domain/src/agent.rs:412-421` renders each memory as `<memory m="M1" kind="…" as_of="…">statement</memory>`. The user's own words, the number of occurrences, and any counterevidence never reach the answering model.
- `crates/domain/src/agent.rs:390` tells the model "Memories are facts the user confirmed". `:481` tells it to "prefer [Mn] when a memory states the fact". So the model is told to **cite the paraphrase over the original**.

Over time, the most-cited representation of the user becomes the system's own wording, approved once, possibly in a review batch.

### 6. Assumptions are introduced without being recorded

- `crates/domain/src/agent.rs:401-404` (rule 7): when asked for advice, "Always give advice … advise from what you know of the user and say so". This licenses generalising from whatever was retrieved, and the assumptions behind the advice are never recorded.
- `crates/domain/src/agent.rs:396` (rule 5): "the most recent entry is the current situation". This is a sensible default for facts like prices. As a rule about the user, it is an unrecorded assumption that the latest statement supersedes earlier ones, even when the earlier ones were more considered.
- Extraction records no implicit premises. A statement like "Trouve les longues réunions pénibles" (from sarcasm, `crates/adapters-model/src/extractor.rs:89-90`) encodes a reading of tone. That reading is not stored as such.

### 7. User-reported information and AI interpretations are confused

- **At the text level this is handled well.**
  - `Authorship` has four values (`crates/domain/src/privacy.rs:93-98`).
  - Segment authorship is enforced by a SQL CHECK (`crates/adapters-storage/src/migrations/0001_journal.sql`).
  - Guided questions are AI-authored segments.
  - Memory candidates must quote the user's text.
- **At the claim level it is blurred.**
  - An approved `Interpretation` is stored in the same table, rendered with the same tag, and told to the model as a "confirmed" memory. It is only labelled `kind="interpretation"`, and the prompt says such memories "are only hypotheses" (`agent.rs:390`).
  - An approved non-interpretation statement is **AI-written text** (the paraphrase) shown as a user fact. The user approved it; they did not write it.
  - `Claim` keeps no authorship of its statement. An edited approval (`validate_edit`, `memory.rs:316`) and an unedited one look the same afterwards.

### 8. Earlier conclusions are reinforced by recursive summarisation

- **Not today**, for the reasons in §3. Two milder loops exist:
  - (a) Answers replayed within a conversation (§2).
  - (b) Consolidation proposes candidates and flags `similar_to` an existing memory (`crates/application/src/memory.rs:168-176`). A memory that already exists attracts merges, and each merge adds a quote. So the evidence count grows with **how often similar words recur**, not with how many independent situations support the claim. An entry that repeats a belief ("I'm useless at this, as always") adds support for "is useless at this" without adding an observation.

## How this could distort the user's representation over months or years

1. **Paraphrase drift.** Each approved statement is the model's wording. Cited in preference to entries (`agent.rs:481`), it becomes the canonical description. Later extractions are compared against it (`similar_to`), so new entries are read through it.
2. **Scope creep.** With no scope field, "felt awful on one run" and "dislikes running" are both `kind=opinion/experience` statements. The prompt and the reviewer must catch the difference each time, and nothing catches it later.
3. **Frozen dates.** `as_of` = first evidence, and the memory is still "current" until it is explicitly superseded (`memory.rs:360`). A 2024 trait stays live in 2027 unless the user goes looking.
4. **Repetition counted as evidence.** Merges count recurring phrasing, not independent occurrences (§8).
5. **Self-confirming retrieval.** A question phrased in the user's current frame ("why does nobody respect me?") retrieves the memories most similar to that frame, and only those. There is no step that looks for counterexamples.
6. **Review fatigue.** ADR 0002 lists "potential review fatigue" as a cost. Once approved, a statement is a "fact the user confirmed" for good. The approval tells us nothing about how carefully it was given.

None of this is a bug in the current milestone. It is what the next features (digests, user model, proactive insights) would amplify if they were built on `Claim` as it stands.

## What to keep

- Verbatim-quote validation (`memory.rs:237-313`). It is the foundation of everything in ADR 0019.
- User approval as the only promotion path (ADR 0002).
- Segment-level authorship (ADR 0008).
- Fenced, neutralised journal text in prompts (`crates/domain/src/agent.rs:237-239`).
- The citation-repair grammar, which can only cite given sources (`crates/domain/src/agent.rs:500-555`).
