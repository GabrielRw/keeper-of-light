# ADR 0001 — Use Hexagonal Architecture for Keeper of Light AI (formerly Personal AI)

- **Status:** Accepted (implemented in M0; enforced by `scripts/check-architecture.mjs`)
- **Date:** 2026-11-15
- **Decision owners:** Product and engineering

## Context

We are designing a private, local-first desktop application with distinct personal knowledge, writing-style, speaking-style, and optional voice-synthesis capabilities.

The software must:

- Switch between model engines.
- Support different storage technologies.
- Import many source types.
- Isolate private content from publishing workflows.
- Remain testable without AI inference.
- Support daily journaling and local memory consolidation.
- Allow optional local model training.

"Octogonal architecture" in the initial discussion is interpreted as **hexagonal architecture**, or **ports and adapters**.

The pattern is named metaphorically; it does not require six or eight literal sides.

## Decision

Adopt a **modular monolith organized by domain and application use cases with explicit inbound and outbound ports**, implemented by adapters.

- Domain logic holds knowledge/style entities, identity assertions, source provenance, permission policies, and state transitions.
- Application use cases orchestrate domain behavior through interfaces.
- Tauri commands and React are inbound adapters.
- SQLite, file parsing, local inference, transcription, scheduling, training workers, and OAuth connectors are outbound adapters.
- Composition occurs in a bootstrap layer.
- Optional MLX/Python training runs as a controlled local sidecar.
- Journal and Consolidation are additional domain/application modules.

## Why

1. Strong and testable privacy boundaries.
2. Flexible LLM and storage backends.
3. Faster MVP iteration than microservices.
4. Reusable Rust domain/application code.
5. Easier offline and contract testing.
6. Independent evolution of memory and training methods.
7. Clear ownership of background jobs and permissions.

## Alternatives considered

| Option | Decision | Reason |
| --- | --- | --- |
| Python monolith | Not chosen | Fast prototype, but less aligned with the intended desktop/runtime boundaries |
| Full Rust training stack | Not chosen | Low initial benefit compared with mature MLX/Python tooling |
| Microservices | Not chosen | Unnecessary deployment and security complexity |
| Tauri + Rust + optional local workers | Chosen | Balances local distribution, privacy, and ML flexibility |

## Consequences

### Positive

- Separation of business rules and infrastructure.
- Model and storage flexibility.
- Isolated testing.
- Explicit privacy enforcement.
- Controlled background processing.
- Easier replacement of experimental algorithms.

### Costs

- More interfaces and mapping code.
- Additional process packaging.
- Rust/Python IPC complexity.
- Need to prevent vendor-specific types from entering application APIs.

## Non-negotiable validation

- Domain/application crates compile without Tauri, SQLite, MLX, or model SDK dependencies.
- Private sources cannot enter unauthorized public retrieval contexts.
- Inference adapters can be substituted.
- Training cannot bypass consent.
- Publishing cannot bypass approval.
- Consolidation respects the same policies as interactive generation.
- Background jobs can be tested without running a real model.

## Related decisions

Memory consolidation is addressed separately in:

[ADR 0002 — Source-backed memory consolidation](0002-memory-consolidation.md)

## Related documents

- [Architecture](../ARCHITECTURE.md)
- [Privacy](../PRIVACY_AND_SECURITY.md)
- [Roadmap](../ROADMAP.md)
