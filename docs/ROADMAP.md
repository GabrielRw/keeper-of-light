# Product Roadmap — Keeper of Light AI

> **Version:** 0.4  
> **Status:** In progress. See "Where we are" below and the [implementation plan](IMPLEMENTATION_PLAN.md) for milestone detail.  
> This file was first drafted because the original roadmap was not uploaded.

## Where we are (2026-12-19)

Release 0.1.8 is the first release from main since 0.1.5. No pull requests are open.

| Phase | State | Built | Still missing |
| --- | --- | --- | --- |
| 0 — Technical foundation | **Done** | Encrypted library, recovery code, plain export, local updates (ADR 0014), built-in 4B/9B model choice, storage location with safe moves (ADR 0020) | Notarization. CI runs only the checks that need no model; the full gate (`just check`) stays local. |
| 1 — Journal and Personal Library | **Mostly built** | Today, guided journal (ADR 0008), dictation (ADR 0013, English), calendar, date mentions (ADR 0010), memories with review, scope at approval and quote checks (ADR 0019), Patterns, imports through plugins (Google Keep, Save Wisdom), topics and searchable notes from Obsidian (ADR 0022) | Daily digest. File import into the journal. Lighter memory review: about 18% of proposals are wrong and extraction takes about 21 s per entry. |
| 2 — Style Studio | **Built, not yet run with the owner** | Profiles, samples from paste and files (ADR 0009), example retrieval, drafting arms, blind test, demo people (ADR 0012), LinkedIn style (ADR 0011) | Real blind-test runs with the owner, approved style corrections, versioned profiles. |
| 3 — Unified Personal Agent | **Answers built; drafting partial** | My Agent with cited answers, Mail replies and inbox sorting (ADR 0016), the premise check after each answer | Drafting with privacy scopes for shared output, revisions and feedback. Search misses entries that go against the question (orientation-answers-v1, premise-check-v1). |
| 4 — Research-gated personalization | **Evaluation groundwork** | Evals for retrieval, memory, LongMemEval (470 questions), orientation and premises | No steering or training yet; they must beat retrieval and a random control. |
| 5 — Advanced capabilities | Plugins by other authors (ADR 0018) | Signed plugin packages, a per-plugin page and CSP | — |

**Next:** search precision. Search always fills its 6 slots, and loosely related short entries crowd out the entries that matter (`evals/premise-check-v1/RESULTS.md`: searching for the claim a question assumes was tried and not kept). In parallel, two weeks of daily use by the owner, whose failures become the next eval set.

## Where we were (2026-11-16)

| Phase | State | Delivered by | Still missing |
| --- | --- | --- | --- |
| 0 — Technical foundation | **Done** | M0–M2, recovery & export (2026-11-16) | Only the first-launch folder picker (deferred). |
| 1 — Journal and Personal Library | **Started** | M1 (journal), M2 (search), M4 (memories), extraction eval, prompt v6 | Faster memory check. Library → Sources browser. Attachments, transcription, guided interviews, daily digest. |
| 2 — Style Studio | **Started** | Writing samples; profiles and example retrieval; drafting arms and the blind test (2026-11-17, [ADR 0006](adr/0006-style-studio.md), [ADR 0007](adr/0007-style-drafting-blind-test.md)) | Done: import, authorship review, context labels, permanent delete, profiles the owner can hide or reword, example retrieval, three drafting arms (brief / + examples / + profile), held-out test samples, the blind judgment screen and per-context results. Not done: real runs with the owner, approved style corrections from drafts, versioned profiles. |
| 3 — Unified Personal Agent | **First slice, pulled forward** | M3 | Personal question answering with source attribution is done (My Agent). Drafting, scopes for shared output, revisions and feedback are not. |
| 4 — Research-gated personalization | **Evaluation groundwork** | M2–M3 | A retrieval and prompt-injection eval exists (`evals/journal-v1`). No training or steering yet. The research review below shapes the experiments. |
| 5 — Advanced capabilities | Not started | — | — |

**Guided journal (2026-11-18, [ADR 0008](adr/0008-guided-journal.md)):** the Today screen can start with a question; on Next the local model reflects on the answer and asks one follow-up. Answers are ordinary journal entries; questions are stored apart as AI-authored text and are never searched or sent to memory extraction.

**Dictation (2026-11-24, [ADR 0013](adr/0013-local-dictation.md)):** the Today card's mic records English speech, Parakeet TDT 0.6B v2 transcribes it on the Mac, and the text lands in the editor to edit before saving. Audio is never stored. **French (2026-12-27):** Parakeet v3 is an optional second speech model, chosen in Settings → Models.

**Next:** LongMemEval, to compare the local pipeline with published memory systems. Then file import or guided interviews (Phase 1).

**Memory prompt v6 (2026-11-17):** each memory is written quote → who → status → statement → kind, and a yes/no check flags doubtful ones in review instead of dropping them. Blind-graded over three seeds, wrong proposals fell from 28–33% (v4) to 9–12%; accurate ones rose to 71–73%. About 21 s per entry. The review queue lists plans and habits first, one-off events and doubted proposals last. My Agent now puts its citation rule last and, if an answer cites nothing, a short constrained follow-up names the sources.

**Extraction eval (2026-11-16):** `evals/journal-v1/MEMORY-RESULTS.md`. The 4B model finds 80–86% of core memories, but about 18% of kept proposals are wrong (another person's action credited to the user, or a distorted statement). Review stays mandatory. Prompt v4 states the statement language: wrong-language statements went from 22% to 0%. The 9B model was slightly better but 1.6 times slower.

**Done in M4:** proposed memories with verbatim evidence, a review queue, approved memories used by My Agent, and history kept when a memory changes.

**Done since M3:**
- **Recovery code:** the library key, shown on request. If the key is lost, the code unlocks the library.
- **Plain export:** Markdown and JSON, saved to Downloads, owner-only, with a warning that it is not encrypted.

## Product objective

Build Keeper of Light AI: a fully local AI that learns from the user's experiences, knowledge, opinions, and authentic writing.

The application should progressively improve its usefulness without requiring constant model-weight training.

## Phase 0 — Technical foundation

### Goal

Establish a working, private, local desktop foundation.

### Deliverables

- React and Tauri application shell.
- Rust domain and application crates.
- Hexagonal ports and adapters.
- Local LLM inference.
- SQLite persistence.
- Local keyword and semantic retrieval.
- Source provenance and permissions.
- Encryption strategy.
- Basic export and deletion.
- Hardware benchmarking.

### Exit criteria

- Local chat works offline.
- Domain tests do not require Tauri or model dependencies.
- Private-source retrieval restrictions are tested.
- Model and data directories are separated.

## Phase 1 — Journal and Personal Library

### Goal

Make Keeper of Light AI useful through daily conversation and memory.

### Deliverables

- Today / Journal screen.
- Persistent conversation history.
- File attachments.
- Optional local transcription.
- Guided interview prompts.
- Source-backed memory extraction.
- Durable consolidation job queue.
- Duplicate and conflict detection.
- Memory review interface.
- Personal Library browser.
- Evidence-linked daily digest.

### Exit criteria

- User can journal without manually categorizing everything.
- Original entries remain accessible.
- Consolidation survives interruption.
- Important memories retain evidence.
- Private material remains private.
- No model training is required.

## Phase 2 — Style Studio

### Goal

Make the agent's writing recognizably personal.

### Deliverables

- Multiple writing profiles.
- Authentic sample imports.
- Authorship review.
- Style observations.
- Context-specific example retrieval, ranked by style fit as well as topic. Retrieval that is only topical tends to return on-topic samples that say little about style.
- Approved style corrections.
- Unseen writing tests.
- Blind A/B comparison.
- Versioned style profiles.

### Exit criteria

- Users can maintain distinct styles.
- Style generation uses approved authentic examples.
- Evaluation measures preference and editing effort.
- Style changes are reversible.
- New approved examples take effect without any training step.

### Notes

Retrieved examples are the default personalization method because they are the norm in 2026. They are cheap, take effect at once, are easy to delete and survive base-model updates. Published comparisons find that trained adapters capture implicit style better. Phase 4 measures whether that gap matters here.

## Phase 3 — Unified Personal Agent

### Goal

Combine personal knowledge and authentic expression.

### Deliverables

- My Agent interface.
- Knowledge and style retrieval orchestration.
- Personal question answering.
- Email drafting.
- Essay drafting.
- LinkedIn and X draft generation.
- Source attribution.
- Privacy-aware output scopes.
- Draft revisions.
- Feedback capture.
- Export/copy workflows.

### Exit criteria

- Agent uses one underlying personal identity.
- Public drafts exclude unauthorized private information.
- Personal claims are traceable where possible.
- Users can edit and teach approved preferences.

## Phase 4 — Research-gated personalization

### Goal

Determine whether local training improves results.

### Experiments

1. Base model.
2. Base model plus memory retrieval.
3. Memory plus style-example retrieval.
4. Training-free style steering: a per-style vector or soft prompt applied to the frozen base model (for example StyleVector, GLASS or PsPLUG). These are computed in seconds rather than trained. They are still research methods, so they must earn adoption here.
   - Allow a capability-loss budget of about 3%. Choose layer and strength on a validation split.
   - Choose the layer by selectivity: the shift on held-out style pairs minus the shift on matched neutral pairs. Express strength as a fraction of the layer's mean activation norm.
   - Judge results on free-form drafts, not benchmarks. Steering can pass benchmarks and still damage open-ended writing.
   - Protected checks: answer language (French/English) and *tu/vous* register.
   - Use low strength on a few layers. Our runtime cannot gate steering per token, and steering every token erodes fluency.
5. Optional local LoRA. Compare one shared adapter conditioned on style tags against one adapter per style. Start with the shared adapter.
   - Compute the loss on user-authored text only, with the prompt and instructions masked.
   - Do not add reasoning or "explain the style" traces to the training data.
   - Start at rank 8–16 and measure effective rank before raising it. LoRA uses far less rank than it is configured with.
   - Watch for forgetting, such as French register drift or weaker instruction following. An effective-rank regularizer is a candidate fix.
   - Keep plain LoRA as the baseline. Any regularized variant must beat plain LoRA, not just the base model.
6. Optional learning from approved corrections.

Both the steering and LoRA experiments include a **random-direction control** of the same size and strength. A gain counts as a style effect only if it beats that control.

### Deliverables

- Evaluation dataset manifests.
- Hardware benchmark: training and evaluation time for one style on the 4B and 9B models on the reference Mac. The reference Mac is a fanless MacBook Air, so report sustained, throttled speed, not the first minute.
- Local MLX training worker (`mlx_lm.lora`, pinned version). It trains from MLX or Hugging Face weights, not the GGUF inference files, and exports the adapter for the inference engine.
- Spike: convert an MLX LoRA to a GGUF adapter that `llama-cpp-2` loads with `lora_adapter_init` and `lora_adapter_set`. The pinned crate already wraps these calls.
- Spike: wrap llama.cpp's `llama_set_adapter_cvec` (control vectors) in the model adapter. The `llama-cpp-2` crate does not expose it, so this needs FFI through `llama-cpp-sys-2`. Vectors are generated offline, for example with llama.cpp's `cvector-generator`.
  - The FFI call is `unsafe`. Today only one file may contain unsafe code (`crates/adapters-storage/src/vec_extension.rs`, enforced by `scripts/check-architecture.mjs`). Add a second documented module in `adapters-model` to that allow-list, with a SAFETY comment and a test, rather than relaxing the rule.
- Training artifact lineage, including the exact base-model version each adapter was trained against.
- Blind comparison reports.
- Regression checks.
- Adapter activation and rollback.
- Deletion-related invalidation.
- Base-model update path: an adapter is only valid for its base model, so a model upgrade marks all adapters stale and queues retraining and re-evaluation.

### Retraining policy

- New data reaches generation through retrieval immediately. Adapters are not retrained daily.
- Retraining is batched and triggered by a threshold, such as about 20–30% growth in a style's approved examples, a forgotten source, or a base-model change. Every run passes the evaluation gate before promotion.
- Expected scale on the reference Mac is minutes per style for a few hundred examples on the 4B model. The benchmark above replaces this estimate.
- Community guidance suggests that a real style shift needs roughly 1,000 or more examples. Styles below the minimum stay retrieval-only (and steering-only, if adopted).

### Evaluation note

LLM judges tend to reward generic, well-written text whether or not it matches the user. Automated style scores can screen candidates but cannot promote an adapter on their own. Promotion needs blind user preference and editing-effort measures (see [Evaluation](EVALUATION.md)).

### Steering risks

- Steering can lower answer quality. Wu and Henriksson (2026) saw the largest drop on open-ended writing prompts, which is our main use case.
- Steering vectors interfere when combined, so one vector per style may not compose with others.
- Early-layer steering degraded output quality on some models in practitioner tests. The Qwen models were the most tolerant, which matters because Qwen3.5 is our default.

### References

- LoRA: Hu et al. 2021, [arXiv 2106.09685](https://arxiv.org/abs/2106.09685).
- Hugging Face [PEFT](https://huggingface.co/docs/peft): for concepts only. The build uses `mlx_lm.lora`.
- Steering vectors: Rimsky et al., Contrastive Activation Addition (CAA), [arXiv 2312.06681](https://arxiv.org/abs/2312.06681).
- IBM [activation-steering](https://github.com/IBM/activation-steering): extracts steering vectors and implements conditional steering (CAST, ICLR 2025). The broader [AISteer360](https://github.com/IBM/AISteer360) toolkit is Apache 2.0. Both are Python and Hugging Face based, so they are for prototyping, not the app's runtime (llama.cpp).
- S. Mitra, [Activation Steering in 2026: A Practitioner's Field Guide](https://subhadipmitra-site.pages.dev/blog/2026/activation-steering-field-guide): practical guidance on layer choice and strength.
- Wu and Henriksson, persona vectors in education, [arXiv 2604.07102](https://arxiv.org/abs/2604.07102): quality cost of steering on open-ended prompts.
- November 2026 papers behind the rules above:
  - [2611.17072](https://arxiv.org/abs/2611.17072): response-only LoRA, no reasoning traces, a single adapter.
  - [2611.06001](https://arxiv.org/abs/2611.06001): steering capability-loss budget.
  - [2611.17191](https://arxiv.org/abs/2611.17191): effective rank.
  - [2611.18274](https://arxiv.org/abs/2611.18274): per-token steering cost.
  - [2611.11838](https://arxiv.org/abs/2611.11838): random-direction control, plain-LoRA baseline, steering layer selection.
  - Full review: [research/2026-11-lora-steering-review.md](research/2026-11-lora-steering-review.md).

### Exit criteria

An adapter or steering method is promoted only if it demonstrates useful held-out improvement over retrieved examples without unacceptable privacy, factual, or performance regressions.

## Phase 5 — Advanced capabilities

Potential features:

- Advanced conversational style.
- Optional acoustic voice synthesis.
- Life Atlas.
- Storytelling Gym.
- Official social connectors.
- Explicitly approved publishing.
- Windows/Linux support.
- Mobile capture.
- Optional encrypted sync.

These are not MVP commitments.

## Research dependencies

The ongoing research should determine:

- Which memory methods outperform basic retrieval.
- Whether consolidation improves long-term recall.
- Which personalization methods improve unseen judgments.
- Which style methods improve authentic writing.
- Whether LoRA adds value over retrieved examples.
- Whether training-free style steering closes most of the gap to LoRA.
- Whether one shared adapter beats one adapter per style.
- What retraining cadence keeps adapters useful as data grows.
- What is feasible on Apple Silicon.
- Which methods and models permit commercial use.

Do not adopt a method solely because it appears in a paper or demonstration.

## Primary MVP milestone

A user can:

1. Install the app.
2. Start journaling.
3. Import personal material.
4. Review learned memories.
5. Create a writing style.
6. Ask a personal question.
7. Generate a draft in their style.
8. Correct it.
9. Export or delete their data.

All core operations should work offline after setup.

## Non-goals

- Automatic nightly weight training.
- Unattended public publishing.
- Unverified personality replication.
- Mandatory cloud infrastructure.
- Answering with models served elsewhere (local servers or cloud APIs). The plan for this (#30) was closed on 2026-12-19. Its first phase, choosing the built-in 4B or 9B model in Settings, is built and stays.
- Training on unapproved third-party material.

## Related documents

- [Product specification](PRODUCT_SPEC.md)
- [Architecture](ARCHITECTURE.md)
- [User journeys](USER_JOURNEYS.md)
- [Evaluation](EVALUATION.md)
