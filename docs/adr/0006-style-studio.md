# ADR 0006 — Style Studio: Writing Samples First

- **Status:** Accepted. Slice 1 (writing samples) and slice 2 (profiles, observations, example retrieval, §6–§7) are implemented. Drafting comes in Phase 3.
- **Date:** 2026-11-17 (slice 2 added the same day)
- **Decision owners:** Product and engineering
- **Related:** [Product spec §2.2, §3.3, Stories A and I](../PRODUCT_SPEC.md), [Roadmap Phase 2 and 4](../ROADMAP.md), [Privacy §4, §7, §12](../PRIVACY_AND_SECURITY.md), [ADR 0002](0002-memory-consolidation.md), [ADR 0004](0004-encrypted-local-storage.md), [LoRA and steering review](../research/2026-11-lora-steering-review.md)

## Context

Phase 2 makes the agent's writing sound like the owner. Everything in it depends on one input: **authentic writing samples whose author is known**. Profiles, observations, example retrieval, blind tests and any Phase 4 training are all built on that input.

The rules that constrain it already exist:

- Third-party and AI-generated text never silently becomes owner style data (architecture invariant 3, privacy rule 5).
- Training permission is separate from retrieval permission (privacy rule 3).
- A source must keep its original, an import hash and its authorship (Story A).
- Forgetting is a permanent erase; the audit log keeps ids only (owner decision, 2026-11-16).
- Permission changes and deletions invalidate derived artifacts (privacy rule 7, Story E).

## Decision

### 1. A writing sample is a source

Each sample is stored as a normal library **source** (`kind = writing_sample`) with one segment holding the exact text. A `writing_samples` row adds what only samples need.

This reuses what sources already guarantee:

- the content hash;
- one authoritative privacy scope (`sources.scope`);
- authorship on the source and on the segment;
- cascading erase.

Samples are **not chunked or indexed** in this slice. They do not appear in journal search, memory consolidation or My Agent answers. Those features read journal entries only.

| Field | Meaning |
| --- | --- |
| `id` | Sample id. |
| `source_id` | The source (unique). Deleting the source deletes the sample. |
| `title` | From the file name or the first line, at most 120 characters. The owner can rename it later. |
| `origin` | `pasted`, or `file` with the relative path the owner picked (e.g. `posts/2024/launch.md`). The path never leaves the library. |
| `written_at` | Optional. The file's modification time; unknown for pasted text. |
| `imported_at` | On the source. |
| `content_hash` | On the source: SHA-256 of the exact text. A sample with the same hash is skipped as a duplicate. |
| `authorship` | `user`, `third_party`, `ai_generated` or `unknown` (the existing `Authorship`). |
| `style_label` | Optional context: `text_messages`, `conversations`, `essays`, `professional`, `social` or `other` (PRODUCT_SPEC §2.2). |
| `scope` | On the source. Imports start **Private Only**, like journal entries. |

### 2. Authorship is always the owner's statement

- The import dialog asks **who wrote these** for the batch. There is no preselected answer. "Not sure" stores `unknown`.
- The owner can change authorship per sample at any time.
- Only `user` samples are **style-eligible**. `unknown`, `third_party` and `ai_generated` samples are kept, but no style feature may read them as the owner's voice.
- No automatic authorship detection in this slice. A future detector may *propose* authorship; it never sets `user` on its own (the same rule as memory review in ADR 0002).

### 3. Labels describe context, not profiles

A style label says where a sample comes from (a text message, an essay). It is not yet a style profile. Profiles (§2.2: name, purpose, audience, examples, rules, evaluations, adapter reference) arrive in a later slice. A profile will then select samples, by label first. A sample can be unlabelled.

### 4. How samples feed drafting later

1. **Retrieval of examples first** (Phase 2 and 3). A draft request picks a profile; the use case retrieves a few style-eligible samples, ranked by style fit as well as topic (Roadmap Phase 2), and puts them in the prompt as examples. New samples take effect immediately, with no training step. Deleting a sample removes it from the next draft.
2. **Retrieval runs on its own index.** When drafting is built, samples get their own chunks and vectors, filtered by scope **and** `authorship = user` inside the query (ADR 0004: never filter after the KNN). They do not join the journal index, so journal search keeps returning journal entries only.
3. **Steering vectors and LoRA stay research-gated** (Roadmap Phase 4). They need a separate **training consent** per sample or label. That flag is not stored in this slice: retrieval consent never implies training consent. When it exists, every trained artifact records its sample ids (`artifact_lineage`), and deleting or re-labelling a sample disables the artifacts that used it.

### 5. Privacy and deletion

- Samples are inside the encrypted library (ADR 0004). File contents are read by the UI from files the owner picks and sent to the app over IPC. Nothing is written to a temporary file.
- **Delete = permanent erase**, using the same source erase as forgetting a journal entry:
  - The source, segment and sample rows are deleted in one transaction.
  - The freed pages are overwritten (`secure_delete`), and the WAL is checkpointed.
  - The audit log records `source.forget` with the source id only.
- Style changes are audited with ids and codes only: `style.import`, `style.set_authorship`, `style.set_label`. Text, titles and file names are never audited.
- Changing a sample's authorship away from `user`, or deleting it, must invalidate anything derived from it. Nothing is derived yet; the rule binds the future example cache and artifacts.
- Export does not include samples yet (open question 5).

### 6. Profiles and observations (slice 2)

- **One profile per context label.** It is computed on demand from the samples with that label whose authorship is `user`. `unknown`, `third_party` and `ai_generated` samples never count, and neither do unlabelled samples. Nothing is stored except the owner's overrides (below), so a deleted or re-attributed sample leaves the profile at the next read.
- **Observations are model-free and transparent:** plain counts computed in Rust (`pai_domain::style_profile`). Each one states what it measured and on how many samples.

  | Observation | Measure |
  | --- | --- |
  | Sentence length | Mean words per sentence. |
  | Paragraph length | Mean sentences per paragraph (paragraphs are separated by a blank line). |
  | Emoji | Emoji per 100 words. |
  | Exclamations | Share of sentences ending with `!`. |
  | Questions | Share of sentences ending with `?`. |
  | Tu / vous | Counts of French second-person forms (`tu`, `te`, `t'`, `toi`, `ton`, `ta`, `tes` against `vous`, `votre`, `vos`). Shown only when one of them appears. |
  | Openings | The first two words of a sample, when at least two samples share them. |
  | Closings | The last line, when it is short (at most five words) and at least two samples share it. |
  | Common phrases | Two- and three-word phrases found in at least two samples. Phrases made only of common words (*the, de, and, je*…) are skipped. |

- **Hide or correct.** The owner can hide an observation, or replace its wording with their own. The override is stored per label under a key:
  - a kind code for measured observations (`sentence_length`);
  - a kind code plus a short **hash** of the text for openings, closings and phrases (`phrase:3f9a…`).

  The text itself is never part of the key, so an override never keeps words from a deleted sample. A corrected wording is the owner's own text. Resetting removes the override. A hidden observation is still listed (greyed out) so it can be shown again.
- **No fixed minimum sample count** (PRODUCT_SPEC §2.2). Below five samples the screen says the profile is thin. It never shows a "match" percentage.

### 7. Example retrieval (slice 2)

`FindStyleExamples(topic, label, k)` returns the `k` owner-authored samples of that label that best fit the topic. This is what a draft request will call in Phase 3.

- **Eligibility is filtered inside the query:** authorship `user`, the requested label, an allowed scope list, and not a held-out test sample ([ADR 0007](0007-style-drafting-blind-test.md) §2). The UI preview passes every scope; drafting will pass the scopes the draft's destination allows.
- **Vectors.** Samples are embedded with the same `EmbeddingModel` port as the journal (bge-m3), in a separate `sample_vectors` table (one vector per sample and model, the first 4,000 characters). They are not added to the journal's vector index.
  - A sample without a vector for the current model is embedded when a retrieval first needs it. A model change makes every sample pending again.
  - Deleting a sample deletes its vector by cascade.
  - There are at most a few thousand samples, so similarity is a brute-force cosine in Rust, like memory claims.
- **Ranking.** `score = 0.8 × topic + 0.2 × style fit`.
  - `topic` is the cosine similarity to the topic.
  - `style fit` is how close the sample's mean sentence length is to the profile's: `1 / (1 + |s − p| / p)`.
  - Both parts are returned, so the ranking is explainable. Plain topical retrieval tends to return on-topic samples that say little about style (Roadmap Phase 2).
- **Without an embedding model**, ranking falls back to shared words (accent-insensitive), and the result says so.

## Consequences

- One more source kind. Code that assumes "every source is a journal entry" must keep going through `journal_entries`. Today it does.
- Samples are usable as soon as drafting exists, with no migration of their data.
- The owner has to state authorship. That is extra work on large imports, but Story A requires it.
- **Migration numbering.** This slice adds `0006_writing_samples.sql`, after `0005_candidate_doubt.sql` (memory prompt v6). Development libraries opened on the style-studio branch before the two were merged must be recreated.

## Open questions for the owner

1. **Default authorship for files you pick yourself.** Keep "no default, always ask" (current), or default to "Me"?
2. **Default scope for samples.** Private Only (current) means a future public draft cannot use them as examples until you widen them. Should samples default to Professional, or should style examples follow their own rule (style features may be used even when the facts may not, privacy rule 6)?
3. **Mixed authorship inside one file.** For example, a chat export with your replies and other people's messages. Split it by speaker at import (a later importer), or skip such files for now?
4. **AI-assisted writing.** If you wrote a text with AI help and then edited it, is it "Me" or "AI-generated"?
5. **Export.** Should the plain export include samples (Markdown files per label)?
6. **Training consent.** Ask for it per label (e.g. "use Professional samples for training") or per sample?
7. **Formats.** Plain text and Markdown only for now. Which come next: email archives, X/LinkedIn exports, Word documents? *(PDF text, paste with several samples, and drag and drop were added in [ADR 0009](0009-sample-paste-and-files.md).)*
8. **Unlabelled samples** (slice 2). They belong to no profile today. Should they count toward an "All my writing" profile?
9. **Ranking weights** (slice 2). 0.8 topic / 0.2 style fit is a starting guess. Tune it once blind comparisons exist?
