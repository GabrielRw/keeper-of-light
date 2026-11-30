# Research review: LoRA and steering papers (November 2026)

> **Date:** 2026-11-16
> **Scope:** Ten arXiv papers from November 2026, from a list someone shared, checked against Phase 4 of the [Roadmap](../ROADMAP.md) (research-gated personalization).
> **Method:** Every abstract page was read. Full papers were **not** read, so the findings below are only as reliable as the abstracts.

## Summary

All ten arXiv IDs are real, but **none of the titles in the shared list was exact**, and one was only loosely right. Cite the real titles below, not the list.

Two papers should change our plan now. Three are worth keeping for the Phase 4 experiments. Five are low priority.

The most useful finding came from our own code, not the papers. **Our inference engine can already load LoRA adapters**, and **llama.cpp supports steering vectors, but our Rust wrapper does not expose them yet.** This decides how expensive each Phase 4 option is.

## What to change

### 1. Style LoRA: train on responses only, with one adapter

**Paper:** Ashkboos, Desai, Ghita, *Reasoning Supervision and Capability Retention in LoRA Domain Adaptation* ([2611.17072](https://arxiv.org/abs/2611.17072)). Model: Qwen3-8B.

They compared three ways to train a LoRA:

- **Loss on the answer only.** This improved the target domain and kept general skills close to the base model.
- **Adding reasoning traces to the training data.** This did worse in the target domain.
- **Two adapters trained together.** This gave no extra gain.

**For us:**

- Compute the training loss on the user-authored text only, and mask the prompt and instructions.
- Don't add reasoning or "explain the style" traces to the training data.
- Prefer one shared adapter, conditioned on style tags, over stacks of adapters. This supports the shared-vs-per-style experiment already in the roadmap.

### 2. Steering: measure quality loss on free-form writing, with a budget

**Paper:** Raj, *How Far Can You Steer? Behavior-Capability Frontiers in Contrastive Activation Addition* ([2611.06001](https://arxiv.org/abs/2611.06001)).

- Steering strength chosen on a validation set held up on new data (correlation 0.945).
- Allowing about **3% capability loss** kept 72.7% of the steering settings viable. 1% kept only 37.5%, and 5% added little over 3%.
- Steering that passed the protected benchmarks could still **hurt untested skills or free-form generation**.

This agrees with Wu and Henriksson ([2604.07102](https://arxiv.org/abs/2604.07102)), already cited in the roadmap: steering hurts open-ended writing most.

**For us:**

- Give the Phase 4 steering experiment an explicit capability-loss budget, for example 3%.
- Sweep layer and strength on a validation split.
- Judge results on **free-form drafts** (emails, posts), not on benchmarks.
- Add French/English answer-language and *tu/vous* adherence as protected checks. These are capabilities we already know break easily (see [ADR 0003](../adr/0003-local-inference-engine.md)).

## What our runtime already supports

I checked `llama-cpp-2 = 0.1.161`, the pinned version, and the llama.cpp it bundles:

| Capability | llama.cpp C API | `llama-cpp-2` Rust wrapper | What it means |
| --- | --- | --- | --- |
| Load a LoRA adapter (GGUF) | yes | **yes**: `lora_adapter_init`, `lora_adapter_set` (with scale), `lora_adapter_remove` | A trained adapter can be switched on per context with no new process. Training stays in MLX; the adapter has to be converted to GGUF for llama.cpp, and that path needs a spike. |
| Steering / control vectors | yes: `llama_set_adapter_cvec` | **no** | Steering needs an unsafe FFI call through `llama-cpp-sys-2`, or a small upstream patch. llama.cpp also ships a tool that generates control vectors (`cvector-generator`). |
| Per-token gated steering | no | no | The gated methods in the papers would need a custom hook. They are out of reach without forking. |

**For us:** steering is cheaper than it looked. Vectors can be built offline and applied inside the existing engine, with no Python at runtime. Add "wrap `llama_set_adapter_cvec`" and "MLX LoRA to GGUF conversion" to the Phase 4 spike list.

## Worth keeping for Phase 4

### Effective LoRA rank is far below the configured rank

**Paper:** Sawada, Goyal, *Maximizing Capacity Utilization of LoRA Adapters for Mitigating the Learning-Forgetting Trade-off* ([2611.17191](https://arxiv.org/abs/2611.17191)). Code is public: [lora-capacity-utilization](https://github.com/tomohiro-sawada/lora-capacity-utilization).

Standard LoRA uses much less rank than it is given, especially at high ranks. A cheap regularizer (λ = 0.01) reduced forgetting at every rank of 16 or more, with almost no cost to training fit.

**For us:**

- Start style adapters at a low rank (8–16). Measure effective rank before increasing it.
- The regularizer is a candidate if adapters cause forgetting, which for us would look like French register drift or weaker instruction following. It is PyTorch code, so it would need porting to MLX.

### Merging adapters and the forgetting trade-off

**Paper:** Xu et al., *A Margin Perspective on LoRA: Robustness to Catastrophic Forgetting and Adapter Merging (MaLoRA)* ([2611.14397](https://arxiv.org/abs/2611.14397)).

This is a theory paper on classification. Regularization strength sets the trade-off between keeping old skills and learning the new task. It also proposes a training-free way to merge adapters.

**For us:** this is relevant only if we end up with one adapter per style and want to combine them. Treat it as a pointer, not a method to adopt. It was evaluated on classification, not generation.

### Steering only where it helps

**Paper:** Eshraghi et al., *Right Token, Right Time: From Per-Token Gating to Trajectory-Aware Activation Steering* ([2611.18274](https://arxiv.org/abs/2611.18274)).

Steering every token erodes quality. Applying steering to fewer, chosen tokens gives the same behavior shift with better fluency.

**For us:** this explains why steering damages long-form writing. Our runtime cannot gate per token, so the practical takeaway is to keep steering strength low and limit it to a few layers.

### Experiment design: random control, plain-LoRA baseline, layer selection

**Paper:** Nikas, Subramani, Mueller, *Improving Confidence Estimation in Language Models with Linear Representations of Ambiguity* ([2611.11838](https://arxiv.org/abs/2611.11838)). Posted 9 Nov 2026. This paper was read in full (HTML version), unlike the others. Code is not released yet.

The paper is about confidence calibration on question answering, not style. It compares steering, plain LoRA and a regularized LoRA (DART) on several models, including Qwen3.5-4B. Its main table is for Llama-3.3-70B on AmbigQA, and the Qwen3.5-4B results are in an appendix that was not read.

| Method | Exact match | Calibration error (lower is better) |
| --- | --- | --- |
| Baseline | 0.426 | 0.543 |
| Steering | 0.370 | 0.458 |
| Plain LoRA | 0.519 | 0.127 |
| Random-direction DART | 0.503 | 0.136 |
| DART | 0.485 | 0.090 |

**For us:**

- **Random-direction control.** Training against a random subspace helped almost as much as the real direction. Without a matched random control, a style gain cannot be credited to the style direction. Add one to both the steering and LoRA experiments.
- **Plain-LoRA baseline.** Plain LoRA had the best accuracy. Any regularized variant (effective-rank, DART-like) must beat plain LoRA, not just the base model.
- **Steering cost.** Steering cut exact match by about 13% relative for modest gains. This is more evidence to keep the capability-loss budget strict.
- **Layer and strength recipe.** Choose the layer on held-out pairs by selectivity: the shift on the target contrast minus the shift on a matched neutral contrast. Express strength as a fraction of the layer's mean activation norm, so settings compare across models. It is untested for style; treat it as a procedure to try.
- **Do not port DART's weighting.** It weights the regularizer by the model's probability of the gold answer. Style examples have no single gold answer.

## Low priority

| Paper | Why it's not a priority now |
| --- | --- |
| Akar, *Creating Steering Vectors via Input Optimisation* ([2611.17481](https://arxiv.org/abs/2611.17481)), ETH bachelor's thesis | Turns a steering vector into a text suffix that reproduced the target behavior almost perfectly in one case (answering in German). This is an interesting fallback, since it would act like a learned prompt, but it's early work and the optimization is expensive. |
| Liu et al., *Spectral and Subspace Dynamics of LoRA in SFT and RL* ([2611.08414](https://arxiv.org/abs/2611.08414)) | It matters only if "learning from approved corrections" becomes reinforcement learning or preference training. Revisit then. |
| Xue et al., *Rethinking Dynamic Rank in LoRA* (GEAR) ([2611.07349](https://arxiv.org/abs/2611.07349)) | Better accuracy with fewer parameters on LLaMA3-8B (86.61 → 88.45, 42.0M → 14.4M parameters). It is too complex for a first adapter, and no code is linked. |
| Chen et al., *MAST: Medoid-Anchored Subspace Steering* ([2611.15168](https://arxiv.org/abs/2611.15168)) | Multimodal. One idea transfers: averaging many examples into one vector blurs distinct styles together, and routing each request to the nearest cluster works better. Keep it in mind if a single style vector turns out generic. |
| Wang et al., *Viscot-steer* ([2611.11209](https://arxiv.org/abs/2611.11209)) | Vision-language chain-of-thought transfer. Not relevant. |

## Changes to make in the roadmap

1. Phase 4 LoRA: loss on user-authored text only, no reasoning traces, start at rank 8–16, one shared adapter as the first candidate.
2. Phase 4 steering: a capability-loss budget of about 3%, strength and layer chosen on a validation split, judged on free-form drafts, with language and *tu/vous* as protected checks.
3. Phase 4 spikes:
   - Wrap `llama_set_adapter_cvec` in the model adapter.
   - Prove the conversion path from an MLX LoRA to a GGUF adapter that `lora_adapter_set` can load.
4. Hardware: the reference machine is a **fanless MacBook Air**. Training benchmarks must report sustained throttled speed, not the first minute.
5. Experiment design (from 2611.11838): a random-direction control in both experiments, a plain-LoRA baseline for any regularized variant, and selectivity-based layer choice with norm-relative strength for steering.

## Caveats

- Only abstracts were read, except for 2611.11838, which was read in full. None of these papers is peer-reviewed yet, and all are less than two weeks old.
- None of them tests writing style on a small model with a few hundred examples, which is our exact case. Their findings are signals to test, not results to rely on.
