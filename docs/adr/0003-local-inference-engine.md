# ADR 0003 — Local Inference Engine and Default Models

- **Status:** Accepted. Embedding model decided 2026-11-16 (bge-m3, see below).
- **Date:** 2026-11-15
- **Evidence:** [Spike S1 report](../../spikes/s1-inference/REPORT.md)

## Context

The app must run chat generation and embeddings locally on the MacBook Air M4 (24 GB), offline after setup, in French and English.

The architecture forbids an unauthenticated local HTTP service. Inference sits behind the `InferenceModel` and `EmbeddingModel` ports.

## Decision

### Engine

- Use **llama.cpp in-process through the `llama-cpp-2` crate** with the `metal` feature.
- Run models on **dedicated worker threads**, each owning its model and context, fed through a channel and joined on shutdown. (As of M2 there is one worker per model; a single model host with a memory policy is planned for M3.) The crate warns that creating several contexts from one model in parallel is unsound.
- **Fallback (tested, not used by default):** a `llama-server` sidecar listening on a Unix domain socket, with no TCP listener. It stays behind the same ports.

### Default models

| Role | Model | Licence | Why |
| --- | --- | --- | --- |
| Chat (default) | **Qwen3.5-4B Q4_K_M** (2.74 GB) | Apache-2.0 | ~19 tok/s, 2.1 s to first token on a 425-token French prompt, 256 MiB KV cache at 8k context, follows instructions, good French. |
| Chat (optional quality download) | Gemma 4 E4B-it Q4_K_M (4.98 GB) | Apache-2.0 | Slightly better French; ~2× the memory; verbose. |
| Embeddings | **bge-m3 Q8_0** (decided 2026-11-16) | MIT | FR/EN retrieval eval (`crates/adapters-model/examples/embed_eval.rs`, 24 fictional entries, 16 cross-lingual questions): recall@1 **1.00**, MRR 1.000, 16 ms per entry. Qwen3-Embedding-0.6B: recall@1 0.81, MRR 0.875, 24–27 ms. The sample is small (a 3-question difference), so the eval grows in M3 and the index must support a model change (re-index by model id). The GGUF is a third-party conversion (gpustack); convert from BAAI's weights before release. |

Not chosen as a default: Qwen3.5-9B. It is too slow on the Air (10–13 tok/s, 5.5 s to first token).

**Amendment (2026-12-28):** Ministral 3 8B Instruct Q4_K_M (5.2 GB, Apache-2.0) is an optional chat model, for people who prefer one by Mistral. It is not a quality upgrade: on 40 unseen questions it passed 36 against 38 for Qwen3.5-4B, too close to tell apart, at two thirds of the speed (`evals/chat-models-v1`). It needs wording of its own in the answer prompt (`AnswerWording`), or it agrees too easily with what a question assumes. Other prompts (finding memories, checking claims, drafting) are the standard ones.

### Runtime rules

1. **Memory:** inference is capped at 8 GB. The default setup uses about 5 GB. Only one chat model is loaded at a time. The embedder is loaded lazily and unloaded when idle (idle unload not implemented yet; planned for M3), and embeds one sequence per batch (batching gave no speedup on Metal and raised memory).
2. **Chat templates:** render the GGUF's `tokenizer.chat_template` with **minijinja**, and fail loudly on unknown templates. The crate's built-in matcher silently mis-handles Gemma 4.
3. **Qwen3.5 thinking mode:** off by default. Whether consolidation should turn it on is an open question.
4. **Pre-warm** the Metal shaders at app start. The first run after each update compiles them, which takes about 5 s.
5. **System prompt** carries the user's preferred register (*tu*/*vous*) and grammatical gender. All candidate models got both wrong when they weren't specified.
6. **Model files:** keep the active model on internal storage, or handle unmount. Models are memory-mapped, so unplugging the external SSD crashes the process (SIGBUS).
7. **Downloads** are explicit and checked against a pinned SHA-256 (Privacy §7).

### Retrieval and answering rules (M3, from the journal eval)

- **Keyword search** matches any term (BM25 ranking), drops French and English stopwords, and prefix-matches only words of 4+ letters.
- **Fusion** weights keyword ranks at **0.3** against 1.0 for meaning. Meaning hits below cosine **0.5** are dropped.
- **Answer language.** The question's language is detected deterministically, and the prompt states it ("Answer in English." / "Réponds en français, en tutoyant…"). Left to the model, Qwen3.5-4B drifted into French and *vous*.
- **Prompt-injection baseline:**
  - journal text fenced as data, with angle brackets neutralised;
  - the rules restated after the data, right before the question.

  Measured: 9–10/10 resisted (`evals/journal-v1/RESULTS.md`).

## Consequences

- One statically linked binary (+9.7 MB) that depends only on system frameworks. There is no second process to sign.
- llama.cpp runs inside the app process, so a model crash takes the app down. The sidecar fallback exists if this becomes a problem.
- The crate's version controls which llama.cpp we get. Pin it and update deliberately, with the S1 benchmark as a regression check.
- The benchmarks were taken under load. Re-run on an idle machine before publishing hardware requirements.
