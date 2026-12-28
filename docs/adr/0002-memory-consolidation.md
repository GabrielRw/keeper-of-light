# ADR 0002 — Source-Backed Memory Consolidation Before Fine-Tuning

- **Status:** Accepted. First implementation in M4 (2026-11-16): every candidate is reviewed, and nothing is auto-promoted yet.
- **Date:** 2026-11-15
- **Decision owners:** Product and engineering

## Context

The product's primary daily interaction is a conversational journal.

Users also import files, stories, conversations, and recordings.

Keeper of Light AI (formerly Personal AI) should remember useful information without requiring manual organization or nightly model-weight updates.

## Decision

Adopt an **incremental, source-backed memory system** with opportunistic local consolidation.

The system will:

- Preserve original source material.
- Preserve authorship and provenance.
- Allow authorized retrieval before consolidation.
- Extract typed memory candidates locally.
- Deduplicate related claims.
- Reconcile new information with existing memories.
- Preserve temporal changes.
- Record contradictions.
- Require review for consequential identity claims.
- Generate optional evidence-linked digests.
- Keep LoRA training in a separate pipeline.

## Consolidation lifecycle

```mermaid
flowchart TD
    A[Journal and imports] --> B[Original local sources]
    B --> C[Candidate extraction]
    C --> D[Memory comparison]
    D --> E[Deduplication and reconciliation]
    E --> F[Evidence-linked candidates]
    F --> G[User review]
    G --> H[Personal Library]
```

## Scheduling

Consolidation may run:

- During available idle periods.
- When explicitly requested.
- On next launch.
- According to a configurable schedule.

It is not guaranteed to run while the device sleeps.

Jobs must be idempotent, checkpointed, and resumable.

## Memory trust model

Distinguish:

1. Original source statements.
2. User-confirmed claims.
3. Unreviewed extracted claims.
4. Third-party information.
5. AI-generated interpretations.
6. Historical versions of opinions.

A model-generated interpretation cannot become a verified memory through consolidation alone.

**Correcting or deleting a source (2026-12-16).** Editing or deleting an entry removes its evidence from every memory. A memory left with no evidence is erased, as before. A memory that another entry still supports is kept and re-dated by its remaining evidence. It is not trusted as it stands, though, because its wording was written from the removed text too. So it is marked `needs_review`, its vector is dropped, and it stays out of answers until the owner keeps it (as is or rewritten) or forgets it. Answers that were given any of these memories are erased. Before this change, a memory merged from several entries was erased with any one of them. Tests: `a_memory_with_other_support_survives_its_entry_being_forgotten` (storage), `a_memory_another_entry_supports_survives_and_waits_for_review` (application), and the `MemoryRepository` contract.

## Alternatives considered

| Approach | Decision | Reason |
| --- | --- | --- |
| Retrain weights nightly | Rejected for MVP | Expensive, difficult to reverse, uncertain benefit |
| Store only raw chat history | Insufficient alone | Weak structured recall and temporal reconciliation |
| Automatically trust every extracted claim | Rejected | Hallucination and identity-contamination risk |
| Source-backed retrieval plus reviewed consolidation | Chosen | Inspectable, reversible, locally feasible |
| Optional LoRA after evaluation | Deferred | Requires held-out evidence of improvement |

## Consequences

### Benefits

- New information becomes useful without retraining.
- Personal facts remain inspectable.
- Memory can be corrected.
- Permission changes can invalidate derived data.
- Deletion is easier to reason about.
- Training methods can evolve independently.

### Costs

- Additional storage.
- Background job orchestration.
- Duplicate and conflict detection.
- User review UX.
- Potential review fatigue.
- Ongoing retrieval quality evaluation.

## Validation

- Consolidation is idempotent.
- Interrupted jobs can resume.
- Every candidate links to its source.
- Rejected interpretations cannot become trusted facts.
- Changed beliefs retain historical context.
- Private sources remain protected.
- Deletion invalidates derived artifacts.
- The MVP works without fine-tuning.

## Future research

Investigate whether newer methods improve:

- Long-term recall.
- Temporal consistency.
- Retrieval relevance.
- Memory compression.
- Contradiction detection.
- Consolidation efficiency.
- User review burden.

Adopt changes only after testing against the source-backed baseline.

## Related documents

- [Architecture](../ARCHITECTURE.md)
- [Product specification](../PRODUCT_SPEC.md)
- [Privacy](../PRIVACY_AND_SECURITY.md)
- [Evaluation](../EVALUATION.md)
