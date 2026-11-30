# Keeper of Light AI — Product & Engineering Documentation

> **Version:** 0.2  
> **Status:** In development. M0 and M1 done (encrypted journal capture); M2 search in progress. See [the implementation plan](IMPLEMENTATION_PLAN.md).  
> **Name:** Keeper of Light AI (formerly the working name "Personal AI")  
> **Architecture:** Local-first desktop application, hexagonal architecture

## The promise

**Your intelligence. Your voice. Your AI.**

**Build an AI that sounds like you. Not like AI.**

Keeper of Light AI is a private, user-owned application that learns from your experiences, knowledge, opinions, decisions, conversations, and authentic writing.

It combines two capabilities:

1. **Personal intelligence:** What you know, remember, believe, value, and how you explain your reasoning.
2. **Personal expression:** How you naturally write and speak in different contexts.

The result is one coherent personal agent that can help you reflect, remember, converse, write, and create.

The application is designed to run locally without mandatory cloud inference or a user account.

It does not claim to replicate human consciousness, perfectly predict decisions, or guarantee authentic writing. Personalization quality must be measured and improved.

## Product philosophy

- **One identity, multiple styles.** The user has one AI with several context-specific expression profiles.
- **Memory is not style.** Personal facts and experiences are stored separately from writing examples.
- **Journal first.** The primary daily interaction is a natural conversation.
- **Source-backed intelligence.** Important personal claims remain traceable to their original sources.
- **Learning is inspectable.** The user can review, correct, reject, or delete learned information.
- **Local by default.** Personal data processing does not require external AI APIs.
- **Fine-tuning is optional.** We start with retrieval and real examples; LoRA is introduced only if evaluation proves useful.
- **User ownership.** Original data, memories, style profiles, and eligible model artifacts can be exported.

## The four main application surfaces

### 1. Today / Journal

The default home screen.

Users can:

- Talk naturally with their AI.
- Write daily journal entries.
- Record voice notes and stories.
- Attach files.
- Discuss ideas, decisions, and experiences.
- Receive contextual follow-up questions.
- Review what the AI has learned.

Journal content is private by default.

### 2. Personal Library

The source of truth for the user's personal intelligence.

It contains:

- Original documents and imports.
- Journal entries and transcripts.
- Experiences and life events.
- Personal facts and expertise.
- Opinions, values, and preferences.
- Decisions and their reasoning.
- Ideas and stories.
- Proposed insights and interpretations.
- Source provenance and permissions.

The Library distinguishes user-confirmed information from AI interpretations and third-party content.

### 3. Style Studio

A place to teach the AI how the user expresses themselves.

Initial style profiles:

- Text messages.
- Natural conversation.
- Essays and long-form writing.
- Professional writing and LinkedIn.
- X posts and social content.
- Custom styles.

Each profile uses authentic user-authored examples, observed tendencies, and approved corrections.

Optional fine-tuned adapters may be added later.

### 4. My Agent

One agent combining personal memory with the appropriate expression style.

Typical tasks:

- Personal conversations.
- Answering questions about past experiences.
- Drafting emails.
- Writing LinkedIn posts.
- Creating X threads.
- Writing essays and stories.
- Planning and brainstorming.
- Reflecting on decisions.

Public-facing content uses only appropriately authorized personal information.

## The main learning loop

```mermaid
flowchart TD
    A[Journal, interviews, and imports] --> B[Local source storage]
    B --> C[Memory extraction]
    C --> D[Consolidation and reconciliation]
    D --> E[Personal Library]
    E --> F[Unified Personal Agent]
    G[Authentic writing examples] --> H[Style Studio]
    H --> F
    F --> I[Conversation and creation]
    I --> J[User feedback and edits]
    J --> E
    J --> H
```

### Daily learning

During the day, users journal, talk, and import information.

When the device is available, local consolidation can:

1. Identify candidate memories.
2. Connect new information with existing memories.
3. Detect contradictions and changes in opinion.
4. Preserve source evidence and timestamps.
5. Suggest reviewable insights.
6. Produce an optional daily digest.

**Memory consolidation does not mean retraining the LLM.**

New information becomes useful through retrieval. Weight training is a separate, optional process.

A Mac that is asleep or powered off cannot be assumed to run consolidation. Unfinished jobs resume when the application is available.

## The four layers of personalization

### Personal Knowledge

Facts, experiences, preferences, beliefs, values, decisions, and reasoning.

Primarily stored as editable, source-backed memory.

### Writing Style

Vocabulary, sentence structure, rhythm, tone, formatting, and contextual writing habits.

Learned from authentic examples and user corrections.

### Speaking Style

Conversational phrasing, storytelling structure, humor, directness, and interaction habits.

Derived from attributed conversations and transcripts.

### Voice Identity

The acoustic sound of the user's voice.

Optional, separately consented, and outside the initial MVP.

## Initial target audience

Independent creators, founders, consultants, educators, newsletter writers, and professionals who want their AI to express their real ideas in their own style.

Secondary audiences include reflective journalers, memoirists, and personal storytellers.

## MVP scope

### Must have

- macOS desktop application using React and Tauri/Rust.
- Local LLM inference.
- Private daily conversational Journal.
- File import with provenance and authorship controls.
- Local keyword and semantic search.
- Personal Library with source-backed memory.
- Resumable local memory consolidation.
- Reviewable facts and interpretations.
- Multiple writing-style profiles.
- Guided interviews.
- One unified Personal Agent.
- Local generation of emails, essays, LinkedIn and X drafts.
- User feedback and approved style corrections.
- Export, deletion, and permission controls.
- Basic blind personalization evaluations.

### Later

- Evaluated local LoRA adapters.
- Advanced spoken-language modeling.
- Optional voice synthesis.
- OAuth imports and publishing connectors.
- Life Atlas and Storytelling Gym.
- Windows/Linux and mobile capture.
- Optional encrypted sync.

### Not in MVP

- Unattended public publishing.
- Mandatory cloud inference.
- Automatic nightly model-weight retraining.
- Claims of perfect personality replication.
- Psychological diagnoses.
- Training on other people's private messages without appropriate authorization.

## Technical architecture

A modular monolith using hexagonal architecture:

```mermaid
flowchart TB
    UI[React / Tauri UI] --> APP[Application use cases]
    APP --> DOMAIN[Domain rules and policies]
    APP --> STORAGE[SQLite and search adapters]
    APP --> INFERENCE[Local inference adapter]
    APP --> JOBS[Local consolidation jobs]
    APP --> TRAIN[Optional MLX training worker]
    APP --> CONNECTORS[Optional external connectors]
```

### Initial technology candidates

| Component | Candidate |
| --- | --- |
| Desktop UI | React |
| Desktop host | Tauri / Rust |
| Application core | Rust |
| Structured storage | SQLite |
| Keyword search | SQLite FTS5 |
| Semantic retrieval | Local embeddings and vector index |
| Local inference | llama.cpp with Metal |
| Speech transcription | whisper.cpp |
| Optional fine-tuning | MLX / Python sidecar |
| Credential storage | macOS Keychain |

The initial development target is a MacBook Air M4 with 24 GB unified memory.

Supported hardware requirements must be determined through benchmarks.

## How we measure success

The main question is:

**Can the user recognize their own knowledge, reasoning, and expression in the agent's output?**

We evaluate:

- Personal factual accuracy.
- Evidence attribution.
- Judgment resemblance on unseen scenarios.
- Blind writing-style authenticity.
- Editing effort.
- Conversational naturalness.
- Privacy leakage.
- Offline performance.
- Regression after personalization updates.

A model is not considered better merely because it has been fine-tuned.

## Documentation

- [Development guide (how to run and check the app)](../DEVELOPMENT.md)
- [Product specification](PRODUCT_SPEC.md)
- [Technical architecture](ARCHITECTURE.md)
- [Privacy and security](PRIVACY_AND_SECURITY.md)
- [Roadmap](ROADMAP.md)
- [Implementation plan — first steps](IMPLEMENTATION_PLAN.md)
- [User journeys](USER_JOURNEYS.md)
- [Evaluation protocol](EVALUATION.md)
- [ADR-0001: Hexagonal architecture](adr/0001-hexagonal-architecture.md)
- [ADR-0002: Memory consolidation](adr/0002-memory-consolidation.md)
- [ADR-0003: Local inference engine and default models](adr/0003-local-inference-engine.md)
- [ADR-0004: Encrypted local storage](adr/0004-encrypted-local-storage.md)
- [ADR-0005: Frontend stack and design system](adr/0005-frontend-stack.md)

## Research status

Research into Brian Roemmele's methods, personal AI systems, long-term memory, personalization, and local fine-tuning is ongoing.

Research findings should be incorporated only after reviewing primary sources, experimental results, reproducibility, and relevance to our product.

## Guiding principle

**The user's personal intelligence must remain understandable, correctable, portable, and under their control.**
