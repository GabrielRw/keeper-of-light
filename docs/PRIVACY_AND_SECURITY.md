# Privacy, Ownership & Security Model

> **Version:** 0.2  
> **Status:** Draft threat model  
> This is a design requirement, not a security certification or legal compliance assessment.

## 1. Privacy promise

> Your personal source library, local inference, and optional local training remain on your device.

Optional connectors communicate with third-party services only after user authorization.

Publishing transmits the final approved content and technically necessary metadata, not the entire private library.

Do not advertise "100% offline" when optional connectors, model downloads, updates, or publishing are active.

The core app must function offline after model installation.

## 2. Protected assets

- Journal entries.
- Personal conversations.
- Original documents.
- Imported archives.
- Audio recordings.
- Transcripts.
- Structured memories.
- Embeddings.
- Personal opinions and identity statements.
- Writing samples.
- Style profiles.
- Drafts and revisions.
- Training datasets.
- LoRA adapters.
- Evaluation datasets.
- Connector credentials.
- Encryption keys.

## 3. Threat model

Potential risks include:

- Sensitive journal content leaking into a public post.
- Imported documents containing prompt-injection instructions.
- Other people's writing being mistaken for the user's style.
- Unintended network calls by a model worker.
- Malicious file parsing.
- Lost or compromised devices.
- Sensitive information in logs or temporary files.
- Deleted sources remaining in indexes or trained adapters.
- Speculative AI interpretations being presented as personal facts.
- Unauthorized voice cloning.
- Excessive connector data disclosure.

## 4. Source permissions

> **Implementation status (2026-11-16):** only `scope` (Private Only / Personal Agent / Professional / Public-Content Approved) and authorship are modelled so far. The other fields below are planned for later milestones.

Each source segment records:

```text
source_id
segment_id
actual_author
origin
allowed_uses
sensitivity
speaker_consent_status
review_status
```

Example uses:

```text
private_reflection
agent_chat
professional_draft
public_draft
style_examples
training
external_disclosure
```

### Permission scopes

**Private Only**

For sensitive personal material.

Available only in explicitly private contexts.

Never automatically eligible for public drafts.

**Personal Agent**

For approved general personal conversations.

**Professional**

For work-related use.

Does not automatically authorize public disclosure.

**Public-Content Approved**

Eligible for externally publishable content.

### Rules

1. Default deny for public generation and disclosure.
2. New journal entries default to Private Only.
3. Training permission is separate from retrieval permission.
4. Public retrieval must be filtered before model context assembly.
5. Third-party writing is excluded from owner-style training by default.
6. Style features must not be used as a route to disclose sensitive facts.
7. Permission changes invalidate dependent caches and artifacts.

## 5. Journal safeguards

- Save original entries before AI processing.
- Do not expose private content in OS notifications.
- Do not place journal text in crash reports or telemetry.
- Do not send entries to cloud models by default.
- Allow users to pause consolidation.
- Allow inspection of pending memory candidates.
- Separate AI interpretations from confirmed facts.
- Journal capture does not authorize model-weight training.
- Sensitive memories remain restricted even after consolidation.

## 6. Data storage and encryption

- Use OS secure storage for encryption keys and OAuth tokens.
- Evaluate an appropriate encrypted database strategy.
- Do not claim encryption at rest until implemented and tested.
- Protect raw imports, transcripts, indexes, drafts, and derived metadata.
- Treat embeddings as potentially sensitive.
- Support encrypted backup/export.
- Avoid plaintext temporary files.
- Redact diagnostics.
- Apply equivalent safeguards to external SSD storage.

Local processing cannot protect against a fully compromised OS or someone with access to an unlocked device.

## 7. Model and training controls

- Make model downloads visible to the user.
- Pin versions and verify model assets where possible.
- Review model and dependency licenses.
- Separate model weights from personal data.
- Track approved training input segments.
- Run optional training locally by default.
- Version training outputs.
- Require evaluation before adapter promotion.
- Disable affected adapters when training sources are withdrawn.
- Do not claim that deleting a source automatically removes it from trained weights.

Synthetic training examples must be clearly labeled.

AI-generated prose must not silently replace authentic user writing.

## 8. Memory consolidation controls

Background consolidation uses the same privacy policies as interactive generation.

Each candidate memory must retain:

- Original source reference.
- Authorship.
- Extraction version.
- Review status.
- Confidence or uncertainty.
- Permission scope.

Consolidation must not:

- Expand source permissions.
- Publish data.
- Start fine-tuning automatically.
- Treat speculative psychological interpretations as facts.
- Silently overwrite historical opinions.

Rejected interpretations must not become trusted memories through later processing.

## 9. Network boundaries

- Offline mode must not require network access after setup.
- Network operations should be explicit and auditable.
- OAuth scopes should be minimal.
- Tokens belong in OS secure storage.
- Import and publishing require separate authorization.
- Publishing requires per-item approval.
- External payloads must be narrowly scoped.
- Disconnection should revoke credentials where feasible.

Already-published material may remain on third-party platforms.

## 10. Prompt injection

Imported webpages, emails, files, and transcripts are untrusted data.

They must not be able to:

- Override system policies.
- Change permissions.
- Trigger external publishing.
- Reveal unrelated private memories.
- Execute arbitrary tools.

The model cannot authorize an action.

Application code must enforce permissions deterministically.

## 11. Personal interpretation boundaries

Reflection features must distinguish evidence from interpretation.

- Present interpretations as hypotheses.
- Show supporting and conflicting evidence.
- Allow rejection and correction.
- Avoid unsupported psychological labels.
- Avoid presenting the app as therapy.
- Use appropriate caution around serious distress.
- Do not infer a person's "true identity" as an objective fact.

## 12. Deletion and export

### Exportable data

- Original sources where retained.
- Clean extracted text.
- Memory claims and evidence.
- Style profiles and rules.
- Approved training datasets.
- Transcripts where retained.
- Eligible trained adapters.
- Model configuration.
- Machine-readable metadata.

Base-model redistribution depends on licensing.

### Deletion flow

1. Identify the source and indexed segments.
2. Remove or invalidate local copies.
3. Remove or invalidate embeddings and search entries.
4. Find dependent memories and summaries.
5. Invalidate affected caches.
6. Disable dependent trained adapters.
7. Rebuild artifacts when supported.
8. Explain backup retention limitations.
9. Produce a local deletion report.

Do not promise mathematical erasure from SSD cells or trained model weights without evidence.

## 13. Release security checklist

- [ ] Offline end-to-end test.
- [ ] No personal content in telemetry.
- [ ] Verified network boundaries.
- [ ] Verified encryption claims.
- [ ] Prompt-injection testing.
- [ ] Private-source leakage testing.
- [ ] Third-party authorship testing.
- [ ] Journal persistence after crash.
- [ ] Consolidation idempotency.
- [ ] Rejected interpretation handling.
- [ ] Safe source deletion.
- [ ] Training artifact invalidation.
- [ ] Token revocation.
- [ ] Explicit publishing approval.
- [ ] Model and dependency license review.
- [ ] Applicable privacy and consumer-law review.

## Related documents

- [Architecture](ARCHITECTURE.md)
- [Product specification](PRODUCT_SPEC.md)
- [Evaluation](EVALUATION.md)
- [ADR-0002](adr/0002-memory-consolidation.md)
