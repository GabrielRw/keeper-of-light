# Technical Architecture — Hexagonal / Ports & Adapters

> **Version:** 0.2  
> **Status:** Partly implemented (M0–M1). Where this document and the code differ, the code and the ADRs win; see the notes in §6–§9.  
> **Target:** Offline-first desktop personal AI (Keeper of Light AI)

## 1. Architecture decision

Use a modular monolith organized around hexagonal architecture.

The domain and application use cases must not depend on UI frameworks, databases, model engines, or external services.

Dependency direction:

```text
UI / inbound adapters
        |
        v
Application use cases + ports
        |
        v
Pure domain rules

Outbound adapters implement application ports.
```

The term "octogonal architecture" in the original discussion is interpreted as hexagonal architecture, or ports and adapters.

The geometry has no technical significance.

## 2. Design objectives

- One coherent personal AI.
- Journal-first daily experience.
- Source-backed personal knowledge.
- Multiple authentic expression styles.
- Local inference and processing.
- Clear privacy boundaries.
- Editable and removable memories.
- Resumable local consolidation.
- Optional, evaluated fine-tuning.
- Replaceable model and storage engines.
- Portable domain and application logic.

## 3. System context

```mermaid
flowchart TD
    USER[User] --> UI[React UI]
    UI --> TAURI[Tauri commands]
    TAURI --> APP[Application use cases]
    APP --> DOMAIN[Domain policies]

    APP --> JOURNAL[Journal repository]
    APP --> LIBRARY[Source and memory repositories]
    APP --> SEARCH[Keyword and vector search]
    APP --> LLM[Local inference]
    APP --> JOBS[Consolidation scheduler]
    APP --> TRAIN[Optional MLX trainer]
    APP --> CONNECTORS[Optional connectors]

    JOURNAL --> DB[Encrypted local storage]
    LIBRARY --> DB
    SEARCH --> DB
    LLM --> WEIGHTS[Local model weights]
    TRAIN --> ADAPTERS[Versioned LoRA artifacts]
    CONNECTORS --> REMOTE[Approved external services]
```

The application is a modular monolith, not a distributed microservice system.

An optional training sidecar may run as a separate local process because of its runtime and dependency requirements.

## 4. Bounded contexts

| Context | Responsibility | Domain objects |
| --- | --- | --- |
| Journal | Daily conversation and capture | JournalEntry, ConversationTurn, CaptureSession |
| Library | Sources, imports, provenance, lifecycle | Source, SourceSegment, Authorship |
| Identity | Personal claims, beliefs, decisions, evidence | MemoryClaim, IdentityStatement, EvidenceLink |
| Consolidation | Extraction, reconciliation, reviewable learning | ConsolidationJob, MemoryCandidate, MemoryDigest |
| Styles | Authentic examples, profiles, feedback | StyleProfile, StyleExample, StyleRule |
| Agent | Authorized retrieval and generation | AgentRequest, AgentContext, AgentResponse |
| Training | Optional experiments and artifact promotion | TrainingDataset, TrainingRun, ModelArtifact |
| Creation | Drafts and approved publication | Draft, Revision, PublishingIntent |
| Reflection | Guided interviews and possible insights | Interview, LifeEvent, ReflectionHypothesis |
| Security & Consent | Permissions, deletion, audit | SourcePolicy, ConsentGrant, DeletionRequest |

### Fundamental domain distinctions

The system must distinguish:

- User-authored assertions.
- Original source evidence.
- Third-party claims.
- AI-generated suggestions.
- Confirmed personal facts.
- Unconfirmed interpretations.
- Historical versions of opinions.
- Authentic writing samples.
- AI-generated writing samples.

Authorship and provenance are mandatory for meaningful personalization.

## 5. Inbound use cases

The UI interacts with the application through narrow commands and queries.

### Journal

```text
CaptureJournalEntry.execute(input)
ListJournalTimeline.execute(filter)
GetJournalEntry.execute(entry_id)
TranscribeDictation.execute(samples)   # ADR 0013: dictation into the editor; no stored audio
```

### Library and memory

```text
ImportSource.execute(input)
ReviewImportedSegments.execute(decisions)
BuildKnowledgeIndex.execute(source_id)
ReviewMemoryCandidates.execute(decisions)
SearchPersonalLibrary.execute(query)
ForgetSource.execute(source_id)
ExportPersonalLibrary.execute(options)
```

### Consolidation

```text
QueueConsolidation.execute(source_range)
RunPendingConsolidation.execute(job_id)
GetConsolidationStatus.execute(job_id)
GetDailyMemoryDigest.execute(date)
CancelConsolidation.execute(job_id)
```

### Styles

```text
CreateStyleProfile.execute(config)
AddStyleExamples.execute(selection)
SuggestStyleRule.execute(edit_pair)
AcceptStyleRule.execute(rule_id)
EvaluateStyle.execute(profile_id, holdout_set)
```

### Agent and creation

```text
QueryPersonalAgent.execute(request)
GenerateContentDraft.execute(task)
SaveDraftRevision.execute(revision)
ReviewAndPublish.execute(approval)
```

### Optional training

```text
BuildTrainingDataset.execute(selection)
StartOptionalTraining.execute(dataset_id, config)
EvaluateModelArtifact.execute(candidate_id)
PromoteModelArtifact.execute(candidate_id)
RollbackModelArtifact.execute(artifact_id)
```

No UI command may bypass application policies to access the database or model directly.

## 6. Outbound ports

| Port | Primary methods | Candidate adapter |
| --- | --- | --- |
| SourceReader | read, hash, list | Local filesystem |
| DocumentExtractor | extract_text, extract_metadata | Rust/local parser |
| SpeechTranscriber | transcribe | Parakeet TDT 0.6B v2 (English) or v3 (multilingual) via parakeet-rs / ONNX Runtime (ADR 0013) |
| JournalRepository | save, get, list | SQLite |
| SourceRepository | save, get, delete | SQLite |
| KnowledgeRepository | upsert_claim, find_evidence, invalidate_source | SQLite |
| MemoryCandidateRepository | propose, review, invalidate | SQLite |
| ConsolidationJobRepository | enqueue, claim, checkpoint, retry | SQLite |
| StyleRepository | save_profile, get_examples, save_rule | SQLite |
| KeywordSearch | search | SQLite FTS5 |
| VectorSearch | index, search, remove | Local vector index |
| EmbeddingModel | embed_document, embed_query | Local embedding model (bge-m3, ADR-0003) |
| InferenceModel | generate, stream, capabilities | llama.cpp |
| LocalJobScheduler | schedule, cancel, resume | Rust/Tauri job runner |
| TrainingEngine | train, cancel, inspect | MLX sidecar |
| EvaluationEngine | compare, report | Local evaluation harness |
| KeyStore | load, store (rotation later) | macOS Keychain |
| ConnectorPublisher | preview, publish | External provider adapter |
| AuditEventSink | record | Local audit log |
| Clock | now | Platform/test adapter |

Permission checking belongs to the domain/application policy layer.

Retrieval adapters must receive authorized filters so forbidden data is not retrieved and merely filtered afterward.

> **Implementation note (M1):** ports are **synchronous** traits. The Tauri host runs use cases on a blocking thread (`spawn_blocking`). Streaming generation in M3 will use a callback plus a cancel token rather than async ports.

## 7. Rust port example

Illustrative contract:

```rust
use std::future::Future;

pub trait KnowledgeSearch: Send + Sync {
    fn search(
        &self,
        request: RetrievalRequest,
    ) -> impl Future<
        Output = Result<Vec<EvidenceChunk>, AppError>
    > + Send;
}

pub trait LocalInference: Send + Sync {
    fn generate(
        &self,
        prompt: AgentPrompt,
    ) -> impl Future<
        Output = Result<AgentOutput, AppError>
    > + Send;
}
```

This is not a finalized public API.

For object-safe dynamic dispatch, use a suitable boxed future or async-trait strategy.

## 8. Repository layout

```text
personal-ai/
├── apps/
│   └── desktop/
│       ├── src/
│       └── src-tauri/
├── crates/
│   ├── domain/
│   ├── application/
│   ├── adapters-storage/
│   ├── adapters-model/
│   ├── adapters-files/
│   ├── adapters-connectors/
│   ├── adapters-training/
│   └── bootstrap/
├── workers/
│   └── mlx-trainer/
├── tests/
│   ├── contract/
│   ├── integration/
│   └── evals/
├── docs/
│   ├── PRODUCT_SPEC.md
│   ├── ARCHITECTURE.md
│   ├── PRIVACY_AND_SECURITY.md
│   ├── ROADMAP.md
│   ├── USER_JOURNEYS.md
│   ├── EVALUATION.md
│   └── adr/
└── README.md
```

### Import rules

- `domain` contains pure business rules.
- `application` depends on `domain`.
- Adapters implement ports owned by the application boundary.
- `bootstrap` wires concrete implementations.
- Tauri commands call application use cases.
- React cannot access raw SQL or unrestricted model processes.

> **Implementation note (M2):** retrieval works on **chunks**, a derived table keyed by an integer `chunk_id` that FTS5 and vectors use. Segments remain the immutable provenance unit, and chunk offsets give `evidence_span`. Scope lives in one place, `sources.scope`. See IMPLEMENTATION_PLAN.md, M2.

## 9. Logical data model

These are conceptual tables, not finalized migrations.

### Sources

```text
sources
  id
  kind
  display_name
  origin_uri_nullable
  content_hash
  imported_at
  source_time_nullable
  author_ref
  processing_status
  default_permission_scope
  deletion_state

source_segments
  id
  source_id
  segment_index
  text_ciphertext
  token_count
  actual_author
  authorship_confidence
  speaker_turn_nullable
  quoted_or_generated
  context_tag
  sensitive_flag
```

### Journal

```text
journal_entries
  id
  session_id
  created_at
  source_id
  entry_kind
  privacy_scope
  processing_status

journal_turns
  id
  entry_id
  speaker
  created_at
  source_segment_id
  transcription_confidence_nullable   # not used: dictated text is edited and saved as typed text (ADR 0013)
```

### Personal memory

```text
memory_claims
  id
  statement
  claim_kind
  validity_start
  validity_end_nullable
  assertion_status
  confidence_nullable
  user_review_status

claim_evidence
  claim_id
  segment_id
  evidence_span
  relation
```

### Consolidation

```text
memory_candidates
  id
  source_segment_id
  proposed_claim
  claim_kind
  extraction_version
  review_status
  confidence_nullable
  evidence_span
  proposed_at

consolidation_jobs
  id
  period_start
  period_end
  status
  checkpoint
  model_version
  policy_version
  started_at
  completed_at

memory_digests
  id
  period_start
  period_end
  candidate_ids
  proposed_connections
  generated_at
  review_status
```

### Styles

```text
style_profiles
  id
  name
  modality
  intended_context
  description
  active_version

style_examples
  id
  style_profile_id
  segment_id
  approved_by_user
  usage_scope
  scenario_context_nullable
  split

style_rules
  id
  profile_id
  rule_text
  evidence_ids
  status
  approved_at_nullable
```

### Agent and creation

```text
agent_sessions
  id
  purpose
  style_profile_id
  created_at

agent_messages
  id
  session_id
  role
  local_content

drafts
  id
  purpose
  platform_nullable
  permitted_scope
  approved_for_publish
  output
  supporting_evidence_ids

draft_revisions
  id
  draft_id
  parent_revision_id_nullable
  revised_output
  created_at

feedback_events
  id
  source_output_id
  feedback_kind
  original_text_ref
  revised_text_ref
  target_style_id_nullable
  approval_status
```

### Training, consent, and lineage

```text
training_runs
  id
  base_model_identifier
  dataset_fingerprint
  status
  metrics
  created_at

model_artifacts
  id
  kind
  base_model_identifier
  parent_artifact_id_nullable
  status

evaluation_reports
  id
  artifact_id
  test_manifest
  metrics

artifact_lineage
  artifact_id
  source_segment_id
  dependency_kind

consent_grants
  id
  operation
  scope
  target
  granted_at
  expires_at_nullable

audit_events
  id
  operation
  target
  timestamp
  outcome
```

Sensitive plaintext, embeddings, caches, and derived data must be covered by the selected storage encryption design.

## 10. Journal ingestion

```mermaid
flowchart TD
    A[User captures journal entry] --> B[Save original locally]
    B --> C[Apply Private Only scope]
    C --> D[Optional transcription]
    D --> E[Source segmentation]
    E --> F[Private retrieval index]
    F --> G[Queue consolidation]
```

The original entry must be saved before asynchronous extraction.

Failure of transcription or consolidation must not destroy the original entry.

Imports and processing should be resumable and idempotent.

## 11. Memory consolidation

### Goal

Transform unstructured personal sources into useful, traceable, and reviewable memory without changing model weights.

### Pipeline

```mermaid
flowchart TD
    A[New journal entries and imports] --> B[Durable job queue]
    B --> C[Extract candidate memories]
    C --> D[Find related existing memories]
    D --> E[Deduplicate]
    E --> F[Detect conflicts and changes]
    F --> G[Persist evidence-linked candidates]
    G --> H[Optional daily digest]
    H --> I[User review]
    I --> J[Trusted personal memory]
```

### Candidate memory types

- Fact.
- Experience.
- Event.
- Preference.
- Opinion.
- Value.
- Decision.
- Reasoning.
- Idea.
- Story.
- Interpretation.

### Temporal rules

Preserve:

- When the event happened.
- When it was recorded.
- When the user expressed an opinion.
- Whether the opinion remains current.
- Earlier conflicting versions.
- Confidence and review status.

A newer statement must not automatically erase a historical statement.

### Scheduling

Consolidation may run:

- On user request.
- During an available idle period.
- When the app next launches.
- According to a user-configurable local schedule.

Do not assume scheduled processing occurs while a Mac is asleep.

### Reliability

Jobs must be:

- Idempotent.
- Resumable.
- Checkpointed.
- Cancellable.
- Observable.
- Safe after crashes.

### Review policy

AI-generated interpretations remain hypotheses.

Consequential identity claims should require explicit confirmation.

Rejected claims must not be silently promoted again.

### Training boundary

Consolidation can use a local LLM for extraction.

It must not automatically:

- Retrain base-model weights.
- Create a LoRA adapter.
- Promote a trained adapter.
- Expand source permissions.

## 12. Retrieval and generation

### Input

```text
AgentRequest
  purpose
  target_context
  user_request
  selected_style_id_nullable
  allowed_source_scopes
  output_destination_nullable
```

### Orchestration

```mermaid
sequenceDiagram
    participant UI as UI
    participant APP as Agent Use Case
    participant POLICY as Policy Engine
    participant MEMORY as Knowledge Retrieval
    participant STYLE as Style Retrieval
    participant LLM as Local Model

    UI->>APP: Generate response
    APP->>POLICY: Resolve allowed sources
    POLICY-->>APP: Authorized scope

    par Knowledge
        APP->>MEMORY: Search permitted evidence
        MEMORY-->>APP: Source-backed memories
    and Style
        APP->>STYLE: Search approved examples
        STYLE-->>APP: Authentic style samples
    end

    APP->>LLM: Generate with task and context
    LLM-->>APP: Candidate response
    APP->>POLICY: Validate output constraints
    APP-->>UI: Response and evidence
```

### Requirements

- Enforce permissions before retrieval.
- Do not fabricate autobiographical facts.
- Preserve uncertainty.
- Prefer authentic writing samples.
- Select style according to task context.
- Allow explicit style override.
- Keep private reflection and public composition separate.
- Treat imported documents as untrusted data.

### Example context composition

```text
TASK:
Draft a LinkedIn post about a user-selected idea.

AUTHORIZED KNOWLEDGE:
Only professional/public-content-approved sources.

PERSONAL EVIDENCE:
Relevant passages with source IDs and dates.

STYLE:
Professional / LinkedIn.

STYLE EXAMPLES:
Relevant approved user-authored samples.

PREFERENCES:
Approved contextual writing preferences.

OUTPUT:
Editable draft and internal evidence references.
```

This is a logical outline, not a finalized prompt.

## 13. Style Studio

### MVP

- One local base model.
- Multiple style profiles.
- Authentic user-authored examples.
- Approved writing preferences.
- Context-specific retrieval.
- Saved corrections.
- Blind evaluation.

### Optional LoRA

```mermaid
flowchart TD
    A[Approved authentic examples] --> B[Train validation test split]
    B --> C[Local MLX training]
    C --> D[Held-out evaluation]
    D --> E{Better and safe?}
    E -->|Yes, user approves| F[Promote adapter]
    E -->|No| G[Keep previous version]
```

Training must preserve dataset lineage and support rollback.

Do not assume one LoRA per style is optimal.

Do not use training loss alone as evidence of writing authenticity.

## 14. Local runtime

### Desktop

- React for UI.
- Tauri/Rust for privileged operations.
- llama.cpp for local inference.
- SQLite for structured storage.
- Local embedding model for semantic retrieval.
- Parakeet TDT 0.6B v2 or v3 (ONNX Runtime, CPU) for dictation (ADR 0013).
- Optional MLX sidecar for training.

### Process security

Prefer controlled local IPC for sidecars.

Do not expose an unauthenticated local HTTP service.

Avoid passing unrelated credentials or private environment variables to workers.

### Resource management

Inference, indexing, transcription, and training must respect bounded memory and CPU/GPU budgets.

Benchmark the 24 GB MacBook Air M4 development target before defining supported configurations.

### External SSD

External storage must honor the same encryption and permission rules.

Handle disconnected volumes without falling back to unencrypted temporary storage.

## 15. Connector boundary

- Import and publishing permissions are separate.
- OAuth scopes should be minimal.
- Credentials remain in OS secure storage.
- External payloads contain only approved content.
- Publishing requires a final user approval.
- Logs exclude tokens and private prompts.
- Disconnect and revocation must be supported.

File export is the MVP alternative to direct publishing.

## 16. Testing

### Unit tests

- Permission precedence.
- Authorship.
- Provenance.
- Memory claim states.
- Temporal updates.
- Deletion rules.

### Contract tests

- Storage ports.
- Retrieval adapters.
- Inference adapters.
- Job scheduler.
- Training worker.

### Integration tests

- Offline ingestion.
- Journal persistence.
- Consolidation recovery.
- Private retrieval.
- Source deletion.
- Adapter invalidation.
- Local inference.

### Security tests

- Prompt injection.
- Private-source leakage.
- Unauthorized authorship.
- Connector payload validation.
- Network isolation.
- Sidecar containment.

### Evaluation tests

- Factual accuracy.
- Judgment resemblance.
- Writing authenticity.
- Conversation quality.
- Over-copying.
- Regression after training.

### Performance tests

- Startup time.
- Idle memory.
- Import speed.
- Consolidation duration.
- Retrieval latency.
- Time to first token.
- Tokens per second.
- Peak unified memory.
- Battery and thermal behavior.

## 17. Architectural invariants

1. Domain/application code does not depend on vendor SDKs.
2. Source permissions cannot be expanded by an adapter.
3. Third-party writing never silently becomes owner style data.
4. AI interpretations cannot silently become verified identity claims.
5. Publishing requires explicit approval.
6. Deleted sources are invalidated across retrieval and derived artifacts.
7. Model weights and user data remain separately managed.
8. Offline operation works after model installation.
9. Journal capture does not imply consent to fine-tuning.
10. Consolidation is separate from weight training.
11. Original journal content survives processing failures.
12. Training artifacts require evaluation before promotion.

## Related documents

- [Product specification](PRODUCT_SPEC.md)
- [Privacy](PRIVACY_AND_SECURITY.md)
- [Roadmap](ROADMAP.md)
- [Evaluation](EVALUATION.md)
- [ADR-0001](adr/0001-hexagonal-architecture.md)
- [ADR-0002](adr/0002-memory-consolidation.md)
