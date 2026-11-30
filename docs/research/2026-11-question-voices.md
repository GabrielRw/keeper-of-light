# Question voices: prompt styles or trained models?

> **Date:** 2026-11-23
> **Scope:** The guided journal's follow-up questions ([ADR 0008](../adr/0008-guided-journal.md)). The owner wants to choose the voice the app uses when it asks, and later perhaps a specialised model per voice.
> **Status:** Assessment. Nothing here changes ADR 0002 or the roadmap.

## How a voice would reach the question today

- Follow-ups are built by `pai_domain::guided::follow_up_prompt(persona, exchanges)`. It returns a system prompt (rules + three examples, English or French by the sitting's language) and a user message with the last four exchanges fenced as data.
- `pai_application::guided::AskFollowUp { deps, chat, persona }` sends it to the local model (thinking off, temperature 0.7, 120 tokens, stop at the first `?`). Then `check_follow_up` enforces length, one `?`, the `BANNED` list (advice, "what could you do", therapy talk), no sensory questions and the *tu* register. A failure falls back to a built-in question.
- The system prompt is the cached prefix (`LlamaChat` reuses state up to the last message, and `warm_up` pre-reads it). A voice must therefore live in the **system prompt**, and warm-up must use the chosen voice.
- The opening question and "+" use built-in lists with no model. They stay voice-neutral in a first version.
- Preferences such as "Questions on" are remembered in browser storage (ADR 0008 §7). A voice is the same kind of per-Mac convenience, so it can be passed as a command argument, like the agent's voice picker (`pai.agent.voice`).

## Option A: prompt-only voices (recommended now)

A voice is a short block added to the system prompt: what to lean towards (feelings, reasons, values, people, plans), one or two example questions per language, and nothing else. All of ADR 0008 §5 stays.

- **Data needed:** none. Each voice needs an English and a French text (French in *tu*, neutral agreement) and a few eval dialogs.
- **Cost on the Mac:** nothing to train. Switching voice changes the cached prefix, so the first follow-up after a switch reads the instructions again (about one second on the 4B model; the warm-up hides it).
- **Risk:** a 4B model follows tone instructions only loosely, so voices will feel close to each other. That is measurable with `evals/guided-v1` per voice.
- **Fit with the ADRs:** full. It is the roadmap's default personalisation (prompts and retrieval, Roadmap l.121).
- **Hard limit:** the "no advice, never ask what they could do" rules (ADR 0008 §5, enforced in Rust). A *coach* or *decision* voice that suggests actions would fail the check and fall back. Voices must explore reasons, values, trade-offs and feelings, not prescribe. Relaxing this per voice needs an ADR 0008 amendment.

## Option B: a fine-tuned or LoRA model per voice

- **Data needed:** a voice is the *app's* writing, not the owner's. Training it needs a few hundred to ~1,000 good question examples per voice (Roadmap Phase 4, community guidance). We have none: questions are AI-authored and, by ADR 0008, never treated as owner data. They would come from a larger model or be hand-written, both outside "fully local, owner's data".
- **Cost on the Mac:** minutes per voice for a few hundred examples on the 4B model with MLX (Roadmap estimate, unbenchmarked; the reference Mac is a fanless Air, so sustained speed is lower). Plus the MLX to GGUF conversion spike, adapter storage, base-model upgrade invalidation, and an evaluation gate per voice. Runtime switching is cheap: `llama-cpp-2` already wraps `lora_adapter_set`.
- **Fit with the ADRs:** ADR 0002 ("Source-backed memory consolidation **before** fine-tuning": the MVP works without it, LoRA deferred until held-out evidence) and the Roadmap non-goal "Automatic nightly weight training". Phase 4 allows research-gated, batched training only if it beats prompts and retrieval with a random-direction control. **The owner's memory note mentions nightly fine-tuning on facts: that conflicts with ADR 0002 and the roadmap non-goal, and this assessment does not override it.** A per-voice adapter trained once and evaluated would be a Phase 4 experiment, not nightly training.
- **Cheaper middle ground:** steering vectors (Phase 4, item 4), computed in seconds from contrastive question pairs. These still need the `llama_set_adapter_cvec` FFI spike and a 3% capability-loss budget.

**Verdict:** ship voices as prompts. Revisit adapters only if the per-voice eval shows voices collapsing into one, and then through Phase 4.

## Helping the person while gathering useful data

- **The voice is a lens, not a data source.** It changes what the question explores (reasons, values, energy, people) so the owner writes more and more varied material. The answer stays the only owner-authored text; questions stay `ai_generated`, unchunked and never extracted (ADR 0008 §1–2).
- **Record which voice asked.** If each question's turn later stores its voice id (it already stores an origin code such as `model` or `fallback:*`), a future training set can be split by voice, and the eval can compare answer length and engagement per voice. That needs a small migration and is left out of the MVP.
- **Voices that target known gaps.** A "decisions" voice asks about reasons and trade-offs, which feed the Product Spec §3.5 interview targets (decision principles, values). A "people" voice fills in relationships. Each answer is ordinary journal text and goes through the normal reviewed memory path.
- **No hidden steering.** The voice is chosen by the owner and shown on screen. It never makes the app quietly collect a topic the owner did not choose.

## Specialised models (later)

The popup keeps a "Models" section as a placeholder. Two possible meanings, both later:

1. **Routing** a task to another installed model (the BYO providers plan, branch `claude/byo-llm-plan-3edd25`, `ModelTask::GuidedQuestions`). That plan also changes `follow_up_prompt`'s signature; expect a merge.
2. **Per-voice adapters** (Option B), only after Phase 4 evidence.
