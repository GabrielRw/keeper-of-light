# Product Specification — Keeper of Light AI

> **Version:** 0.2  
> **Status:** Draft for product and engineering alignment  
> **All illustrative examples are fictional.**

## 1. Problem and positioning

Today's AI assistants can generate fluent text but often sound generic and know only the context they are given.

Journaling products preserve personal experiences. Writing assistants reproduce some aspects of tone. Neither necessarily delivers a private, portable personal agent combining long-term memory, authentic expression, and the user's own reasoning.

### Core job to be done

> When I want to express an idea, reflect on my life, or respond to someone, help me generate a useful answer grounded in my own memories and judgments, in the style I would genuinely use, without giving an external AI provider my private source library.

### Initial target audience

Independent creators, founders, consultants, educators, newsletter writers, and professionals who publish their own ideas.

Secondary audiences: reflective journalers, memoirists, and personal storytellers.

### Positioning

- **Short:** Build an AI that sounds like you. Not like AI.
- **Deep:** Your intelligence. Your voice. Your AI.
- **Trust:** Your private source library and local AI processing stay on your device.

Do not claim that the system literally thinks like a person or guarantees their choices.

## 2. Information model

### 2.1 Personal Knowledge

Source-backed memories, not indiscriminately embedded into model weights.

Types:

- Personal facts.
- Life experiences.
- Projects and expertise.
- Relationships explicitly provided.
- Opinions and preferences.
- Values and principles.
- Decisions and reasoning.
- Ideas and stories.
- Historical changes in beliefs.
- Proposed interpretations.

Every meaningful claim should retain its source, authorship, temporal context, review status, and permitted uses.

### 2.2 Writing Style

Users can maintain multiple context-specific profiles.

| Style | Example inputs | Outputs |
| --- | --- | --- |
| Text Messages | User-authored chat replies | Casual messages |
| Conversations | Dialogue and transcripts | Conversational responses |
| Essays | Essays, letters, articles | Long-form writing |
| Professional | Emails, work posts | Emails, LinkedIn |
| Social | X posts, threads | Short posts |
| Custom | Selected authentic samples | User-defined context |

Each profile contains:

- Name and purpose.
- Audience and context.
- Authentic writing examples.
- Approved stylistic observations.
- User corrections.
- Evaluation results.
- Optional trained adapter reference.

No fixed sample count guarantees an authentic style match.

### 2.3 Speaking Style

Speaking style concerns language rather than acoustic identity.

Store:

- Conversational phrasing.
- Turn-taking habits.
- Storytelling patterns.
- Humor and directness.
- Context and audience.
- Speaker attribution.

### 2.4 Voice Identity

Optional acoustic voice modeling.

Requires separate consent and is not necessary for MVP.

## 3. Main application surfaces

### 3.1 Today / Journal

**The default home screen and primary daily experience.**

Users can:

- Continue a private conversation.
- Write freely about their day.
- Capture ideas and decisions.
- Tell personal stories.
- Record voice notes.
- Attach files.
- Answer guided questions.
- Explore earlier memories when authorized.
- Review suggested insights.

The AI may ask follow-up questions based on relevant permitted memories.

New journal content defaults to **Private Only**.

The original entry is saved before any AI interpretation.

Journal entries may become privately searchable before structured consolidation completes.

### 3.2 Personal Library

The user's inspectable memory and knowledge system.

Features:

- Browse imported sources.
- Browse memories by category.
- Search original text and extracted claims.
- View evidence and timestamps.
- Edit or correct personal facts.
- Review AI interpretations.
- See contradictory or evolving opinions.
- Change permissions.
- Remove sources and derived artifacts.
- Export personal information.

Categories include:

- Experiences.
- Facts.
- Beliefs.
- Values.
- Decisions.
- Ideas.
- Stories.
- Relationships.
- External reference knowledge.

An imported article is not automatically a personal belief.

### 3.3 Style Studio

Users can:

- Create named styles.
- Import authentic writing samples.
- Review authorship.
- Assign samples to contexts.
- Inspect observed writing tendencies.
- Approve or reject suggested rules.
- Run unseen writing tests.
- Compare outputs blindly.
- Save approved corrections.
- Optionally evaluate a local LoRA adapter later.

Do not display invented "personality match" percentages.

### 3.4 My Agent

One agent powered by the same personal intelligence as Journal.

Supported modes:

- Chat.
- Reflect.
- Write.
- Create.
- Plan.

Examples:

- "Explain this idea as I would explain it."
- "Write a LinkedIn post about this experience."
- "What did I previously say about this topic?"
- "Help me decide between these options."
- "Turn this journal insight into an essay."

The agent retrieves personal knowledge and authentic style examples independently.

### 3.5 Guided Interviews

Accessible from Journal.

The interviewer helps users articulate:

- Personal history.
- Distinctive experiences.
- Strong opinions.
- Values.
- Decision-making principles.
- Trade-offs.
- Exceptions and changes of mind.

The interviewer should ask useful follow-ups rather than follow a rigid personality questionnaire.

### 3.6 Creator workflows

Initially part of My Agent.

Supported outputs:

- Emails.
- Essays.
- LinkedIn drafts.
- X posts and threads.
- Scripts.
- Personal stories.

MVP supports copying and exporting drafts.

External publishing is deferred and always requires explicit approval.

## 4. Core user stories

### Story A — Import a writing archive

**As a user**, I want to import old posts and documents so the agent can learn from my own writing.

Acceptance criteria:

- Original source and import hash retained.
- Authorship identified or reviewed.
- Third-party and AI-generated content excluded from authentic style examples by default.
- Permissions recorded.
- Import works locally.
- Source can be removed later.

### Story B — Generate a professional post

**As a user**, I want a LinkedIn draft using my real ideas and professional writing style.

Acceptance criteria:

- Only authorized sources enter retrieval.
- Professional style selected.
- Personal factual claims are grounded where possible.
- Unsupported biography is not invented.
- No external publishing without approval.

### Story C — Learn from corrections

**As a user**, I want the agent to improve when I edit a draft.

Acceptance criteria:

- Original and revised drafts preserved.
- Suggested style lesson displayed.
- User can approve, edit, or reject.
- Approved lesson is reversible.
- Approval does not automatically trigger model-weight training.

### Story D — Challenge an interpretation

**As a user**, I want suggested insights to remain tentative.

Acceptance criteria:

- Evidence and alternative explanations shown.
- User can approve, revise, or reject.
- Rejected hypotheses are not promoted as established facts.

### Story E — Delete a sensitive source

**As a user**, I want a journal entry removed from future use.

Acceptance criteria:

- Original and indexed segments removed or invalidated.
- Dependent memories and caches invalidated.
- Dependent adapters disabled until remediated.
- Backup limitations explained.
- Deletion report available.

### Story F — Work offline

**As a user**, I want the app to function without internet access.

Acceptance criteria:

- After required model installation, Journal, Library, retrieval, generation, and local transcription function offline.
- Network-dependent integrations are clearly labeled.
- No mandatory account or cloud inference.

### Story G — Consolidate my day

**As a user**, I want my conversations organized into useful memories without manually tagging everything.

Acceptance criteria:

- Journal saved immediately.
- Local consolidation runs when the device is available.
- Candidate memories retain source references.
- Duplicates and conflicts are identified.
- Historical opinion changes are preserved.
- Speculative insights require review.
- Processing is resumable and idempotent.
- No automatic model-weight training occurs.

### Story H — Import knowledge without adopting beliefs

**As a user**, I want to import reference documents without the AI assuming I agree with their authors.

Acceptance criteria:

- Source authorship retained.
- External claims separated from personal assertions.
- Saved articles are not automatically endorsed.
- Only approved user-authored samples enter style training.

### Story I — Combine memory and style

**As a user**, I want the agent to write about a real experience in my own professional style.

Acceptance criteria:

- Authorized memory retrieval.
- Independent authentic style retrieval.
- One coherent draft.
- Supporting source references.
- Editable output.
- Optional approved learning from corrections.

## 5. Personalization lifecycle

```mermaid
flowchart TD
    A[Capture and import] --> B[Store original sources]
    B --> C[Extract candidate information]
    C --> D[Consolidate and reconcile]
    D --> E[Review important claims]
    E --> F[Personal Library]
    G[Authentic writing] --> H[Style profiles]
    F --> I[Unified Agent]
    H --> I
    I --> J[Feedback and corrections]
    J --> E
    J --> H
```

### Capture

Journal entries, files, conversations, and interviews.

### Extraction

Local processing identifies candidate facts, experiences, ideas, and style examples.

### Consolidation

Compare new information with existing memories.

Preserve duplicates, contradictions, temporal changes, and uncertainty appropriately.

### Review

Users confirm consequential facts and interpretations.

### Retrieval

Select authorized knowledge and style examples for a task.

### Generation

Use one local model with appropriate context.

### Correction

Capture approved edits and feedback.

### Evaluation

Compare personalization methods on unseen tasks.

### Optional training

Train adapters only when appropriate data and evaluation justify the cost.

## 6. Privacy model

Source scopes:

- **Private Only:** intimate reflections, explicitly private contexts.
- **Personal Agent:** approved general personal conversations.
- **Professional:** work-related use, not automatically public.
- **Public-Content Approved:** eligible for externally publishable drafts.

Permissions must be enforced before retrieval.

Style-training permission is separate from permission to disclose factual content.

External publishing requires review of the final payload and destination.

## 7. Memory consolidation requirements

### Scheduling

- Run opportunistically during available idle periods.
- Allow manual triggering.
- Resume interrupted jobs.
- Respect battery, memory, and thermal constraints.
- Never assume work can continue while the computer sleeps.

### Processing

- Segment new source material.
- Extract candidate memories.
- Identify duplicate claims.
- Reconcile changes in opinions and preferences.
- Record contradictory evidence.
- Preserve source lineage.
- Propose useful connections.
- Generate optional digests.

### Review

- Important identity claims require approval.
- Speculative interpretations remain labeled.
- User can edit, dismiss, or delete candidates.
- Rejected interpretations must not silently reappear as verified facts.

### Non-goals

- Automatic nightly LoRA training.
- Silent rewriting of personal identity.
- Psychological diagnosis.
- Inventing daily insights to fill a quota.

## 8. Evaluation

Measure:

- Autobiographical factual accuracy.
- Source citation correctness.
- Judgment resemblance on unseen scenarios.
- Blind writing authenticity.
- Editing effort.
- Conversational naturalness.
- Privacy leakage.
- Local inference performance.
- Regression after training.

Compare:

1. Base model.
2. Base model plus memory.
3. Memory plus style retrieval.
4. Optional memory plus style plus LoRA.

LoRA must demonstrate a useful improvement over simpler approaches.

See [Evaluation](EVALUATION.md).

## 9. MVP success criteria

The user should be able to:

1. Install the app and a local model.
2. Start journaling immediately.
3. Import a personal document.
4. Review evidence-linked memories.
5. Create a writing-style profile.
6. Ask the agent a personal question.
7. Generate a draft in their style.
8. Correct the output.
9. Remove or export their data.
10. Complete these tasks offline after setup.

Quality should be evaluated through real user testing, not claimed from sample counts.

## 10. Open decisions

- Commercial name.
- Minimum supported hardware.
- Model and embedding choices.
- Encryption implementation.
- Initial supported import formats.
- Consolidation frequency and resource limits.
- Memory review UX.
- Minimum data quality for optional LoRA.
- Audio retention defaults.
- Future connector and sync policy.

## Related documents

- [Architecture](ARCHITECTURE.md)
- [Privacy and security](PRIVACY_AND_SECURITY.md)
- [Roadmap](ROADMAP.md)
- [User journeys](USER_JOURNEYS.md)
- [Evaluation](EVALUATION.md)
