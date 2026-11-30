# Spike S1 — Local inference on the MacBook Air M4 (24 GB)

> **Date:** 2026-11-15
> **Machine:** MacBook Air M4 (10-core GPU, recommendedMaxWorkingSetSize 19.07 GB), macOS Darwin 27, Rust 1.99.1
> **Engines:**
> - `llama-cpp-2` 0.1.161 (crates.io, 2026-11-03, feature `metal`), in-process
> - Homebrew `llama.cpp` 0.8.0 (b11960, 8642541b2), for `llama-bench` and `llama-server`

> **Measurement caveat.** These numbers were taken while two other spikes ran on the same laptop and Chrome was busy. Load average was 6.5–13, and the system was already using about 23 GB, with 6.6 GB compressed. The Air is fanless and throttles under sustained load.
>
> Treat the numbers as pessimistic but realistic. Runs varied by about ±10–15 %. Re-run `run_bench.sh` on an idle machine before writing `docs/benchmarks/`.

## 1. Recommendation

| Decision | Recommendation | Confidence |
| --- | --- | --- |
| Engine | **In-process `llama-cpp-2` + Metal (confirms D11).** Built on the first try (~50 s from clean) and ran Qwen3.5 (hybrid), Gemma 4, Qwen3 and BERT embeddings on Metal. Keep a **`llama-server` sidecar on a Unix socket** as a tested fallback (§6). | High |
| Default chat model | **Qwen3.5-4B Q4_K_M** (Apache-2.0, 2.74 GB). Fastest: ~19–20 tok/s, and 2.1 s to first token on a 425-token French prompt. Tiny KV cache (256 MiB at 8k context). Good French and follows instructions closely. | Medium-high |
| Quality option | **Gemma 4 E4B-it Q4_K_M** (Apache-2.0). French as good or slightly better, but about 2× the memory (5.7 GB RSS) and verbose. **Not Qwen3.5-9B** as a default: 10–13 tok/s and 5.5 s to first token on the Air, for a small French gain. | Medium |
| Default embedder | **Qwen3-Embedding-0.6B Q8_0** (Apache-2.0, 1024-d, supports smaller MRL dimensions, accepts an instruction). **bge-m3 Q8_0** (MIT) is 2× faster with similar EN/FR behaviour. Decide with a FR/EN retrieval eval in M2, because switching later means re-indexing. | Medium |
| Memory budget | At most **8 GB for inference**. Default ≈ **5 GB** (Qwen3.5-4B at 8k ≈ 3.9 GB by llama.cpp accounting / 3.3 GB RSS, plus the embedder ≈ 1 GB). Heaviest option ≈ 7–8 GB. Load models lazily, unload the embedder when idle, embed one sequence per batch. | Medium |

## 2. Chat results

### 2.1 llama-bench

Homebrew b11960, all layers on the GPU, flash attention auto, 3 reps, 45 s cool-down between models. Values are tok/s. pp = prompt processing; tg = token generation.

| Model (Q4_K_M) | File | Params | pp512 | pp2048 | tg128 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Qwen3.5-4B | 2.74 GB | 4.21 B | 233 ± 8 (earlier run: 265) | 207 ± 27 | 19.0 ± 2.1 (earlier: 19.5) |
| Gemma 4 E4B-it | 4.98 GB | 7.52 B | 181 ± 7 (earlier: 219 / 180) | 197 ± 10 | 19.0 ± 0.3 (earlier: 17.6 / 20.3) |
| Qwen3.5-9B | 5.68 GB | 8.95 B | 114 ± 5 (earlier: 92) | 110 ± 5 | 10.3 ± 0.3 (earlier: 13.0) |

### 2.2 Rust in-process, streaming, n_ctx 8192

Four prompts are in `prompts/`. Time to first token (TTFT) is wall-clock time from submitting the tokenised prompt to the first printed token, so it includes prompt processing. Generation tok/s excludes the first token.

| Model | Warm load | TTFT, 425–450-token FR prompt | TTFT, ~80 tokens | Gen tok/s | Max RSS | Footprint | llama.cpp buffers (weights / KV at 8k / compute) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Qwen3.5-4B | 0.9–1.6 s (4.0 s on first load after download) | 2.1 s | 0.42–0.43 s | 17.1–20.2 | 3.27 GB | 0.55 GB | 2.60 GiB GPU + 0.50 GiB CPU-mapped / 256 MiB + 50 MiB recurrent / 518 MiB |
| Gemma 4 E4B | 0.6–1.8 s | 1.6 s | 0.39–0.40 s | 11.8–16.4 | 5.69 GB | 0.74 GB | 4.73 GiB GPU + 2.21 GiB CPU-mapped / 320 MiB / 522 MiB |
| Qwen3.5-9B | 0.7–1.1 s (9.7 s under memory pressure) | 5.5 s | 0.60–1.13 s | 9.7–11.8 | 6.21 GB | 0.57 GB | 5.41 GiB GPU + 0.55 GiB CPU-mapped / 256 + 50 MiB / 525 MiB |

- Context creation took 60–200 ms.
- `llama-server` reported 27 tok/s on a short 4B reply, so expect roughly 17–27 tok/s depending on load and heat.

**How memory was measured:**
- `/usr/bin/time -l` for max RSS and peak footprint, plus llama.cpp's own buffer report (`S1_LLAMA_LOGS=1`).
- Weights are memory-mapped and Metal uses them in place, so RSS ≈ file size + private buffers. Footprint excludes clean file pages.
- Neither figure is exact unified-memory usage. The llama.cpp buffer sums are the most reliable for sizing.
- System-wide check: with the 9B chat model and bge-m3 running at the same time, wired memory rose about 0.85 GB (`results/concurrent_mem.txt`).

## 3. Embedding results

| Model | File | Dim | Pooling | Max ctx | 256-token chunks/s (1 seq/batch) | 8 seqs/batch | llama-bench pp256 | Memory at batch 1 (RSS / footprint / compute) |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- |
| Qwen3-Embedding-0.6B Q8_0 | 0.64 GB | 1024 (MRL 32–1024) | last token (EOS auto) | 32k | 5.0–7.1 (1.3–1.8k tok/s) | 5.1–6.6 | 2416 tok/s | 0.99 / 0.37 GB / 305 MiB |
| bge-m3 Q8_0 | 0.63 GB | 1024 | CLS | 8k | 11.6–12.7 (3.0–3.3k tok/s) | 10.5–12.0 | 2962 tok/s | 1.08 / 0.47 GB / 18 MiB |

- Batching several sequences per call gave no speedup on Metal and increased memory: footprint reached 1.7 GB (Qwen3-Embedding) and 2.3 GB (bge-m3).
- Indexing 10k chunks takes about 15 min with bge-m3, or 25–35 min with Qwen3-Embedding.

## 4. EN/FR similarity (cosine)

| Model | "running" EN↔FR | "birthday" EN↔FR | Highest unrelated pair | Margin |
| --- | ---: | ---: | ---: | ---: |
| Qwen3-Embedding-0.6B | 0.792 | 0.822 | 0.358 | 0.43 |
| bge-m3 | 0.910 | 0.931 | 0.514 | 0.40 |

Both models rank the translation pairs far above everything else. bge-m3's scores are bunched higher overall (unrelated pairs about 0.4–0.5). Full matrices are in `results/rust_embed_*.txt`.

## 5. Memory budget (24 GB)

| Item | Qwen3.5-4B | Gemma 4 E4B | Qwen3.5-9B |
| --- | ---: | ---: | ---: |
| Weights (mmapped) | 3.1 GB | ~5.0 GB (RSS 5.7) | 6.0 GB |
| KV / state at 8k | 0.3 GB | 0.3 GB | 0.3 GB |
| Compute | 0.55 GB | 0.6 GB | 0.57 GB |
| Embedder (batch 1) | ~1.0 GB | ~1.0 GB | ~1.0 GB |
| **Total** | **≈ 5 GB** | **≈ 7 GB** | **≈ 8 GB** |

When the machine was already short on memory, the 9B load went from about 1 s to 9.7 s and prompt processing halved.

**Policy:**
- Cap inference at 8 GB.
- Run one chat model at a time.
- Unload the embedder after it has been idle.
- Size n_ctx per task. Qwen3.5 at 32k costs only about 1 GB of KV.

## 6. Fallback: `llama-server` on a Unix socket (works)

- In b11960, `--host` accepts a Unix socket path.
- `sidecar_uds_test.sh` results:
  - The socket was created in `$TMPDIR` with mode srwxr-xr-x (owner-only connect).
  - `lsof` showed no TCP listener.
  - `/health` returned ok.
  - `/v1/chat/completions` streamed SSE and honoured `chat_template_kwargs.enable_thinking=false`.
  - Generation ran at 27 tok/s.
- **Pros:** renders the GGUF's Jinja chat template, isolates crashes, frees all memory when killed.
- **Cons:** a second binary to sign and notarise, an HTTP/JSON layer, process supervision.
- Keep either option behind the `InferenceModel` port.

## 7. French quality

Outputs are in `results/<model>/chat_*.txt`. All answers were entirely in French with correct accents. Streaming buffers partial UTF-8 characters, so accents are never split.

| Prompt | Qwen3.5-4B | Gemma 4 E4B | Qwen3.5-9B |
| --- | --- | --- | --- |
| Journal summary + themes + actions (425 tokens FR) | Right structure, both actions correct. Small inaccuracies ("santé de vos parents" when only the father was mentioned; "un bout de jogging"). Switched *tu* to *vous*. | Most accurate and clean. | Accurate but vague. |
| Rewrite SMS-style text in polished French, keep *tu* | One rewrite, still slangy ("On se cale un truc"). Changed the speaker's gender ("crevé" → "Désolée… épuisée"). | Ignored the request: 3 options plus a long explanation (hit the 400-token cap), a LaTeX arrow and an emoji. Same gender switch. | One good rewrite. Same gender switch. |
| 3 decision questions, no answer | Good; one agreement error ("quelle est l'élément"). | Very good, long, heavy bold markdown. | Best-reasoned. |
| Short answer in English | Good | Good | Good |

**Fluency:** Gemma 4 E4B ≈ 9B > 4B. The 4B is the most concise and follows instructions most closely.

**All three** defaulted to *vous* and changed the speaker's grammatical gender. The system prompt must state the register (*tu*/*vous*) and the user's grammatical gender.

## 8. Rust integration and gotchas

`src/main.rs` has three modes:
- `chat`: streams tokens and reports load time, TTFT and tok/s.
- `embed`: prints an EN/FR cosine similarity matrix.
- `embed-bench`: measures embedding throughput.

**Build:**
- Clean `cargo build --release`: 49.7 s wall / 237 s CPU (65 s under heavy load). Incremental builds take 1–3 s. `target/` is 274 MB.
- The binary is 9.7 MB stripped. llama.cpp is linked statically; the only dynamic dependencies are Metal, MetalKit, Foundation, Accelerate and libc++.
- `default-features = false, features = ["metal"]` gives 9.58 MB but loses `print_memory_breakdown`.
- Minimum macOS 11.0 (`CMAKE_OSX_DEPLOYMENT_TARGET` unset). The build needs cmake and libclang.

**Gotchas:**
1. Metal shaders are embedded (`GGML_METAL_EMBED_LIBRARY=ON`), but the first run of a new binary compiles them: 4.7 s, then cached at 0.013 s. Pre-warm at app start, and expect the pause after every app update.
2. `apply_chat_template` uses llama.cpp's legacy non-Jinja template matcher. It recognised Qwen3.5 (ChatML) but not Gemma 4's `<|turn>user … <turn|>` format, and fell back silently. Render the GGUF's `tokenizer.chat_template` with minijinja instead, and fail loudly on unknown templates.
3. Qwen3.5 thinks by default. Disable it by appending `<think>\n\n</think>\n\n` after the assistant header.
4. The crate's default `openmp` feature is silently disabled because Apple clang has no OpenMP. Harmless.
5. Encoder embedders need the whole batch in one ubatch. Use one sequence per decode.
6. A token can end in the middle of a UTF-8 character. Buffer the bytes before printing.
7. ggml logs go to stderr, and `void_logs` only takes effect after init. Use `send_logs_to_tracing`.
8. The crate's source notes that creating several contexts from one model in parallel is unsound. Use a single inference actor.
9. Models are memory-mapped from the external SSD, so unplugging it causes SIGBUS. First load from the SSD takes about 4 s versus about 1 s from the page cache. Copy active models to internal storage or handle unmount.
10. Homebrew llama.cpp 0.8.0 was left as is (1.0.0 is available, but another formula depends on it). The bundled llama-cpp-sys reports build number 0 (commit unknown).

## 9. Licences

| Model | GGUF repo | Licence | Notes |
| --- | --- | --- | --- |
| Qwen3.5-4B | unsloth/Qwen3.5-4B-GGUF | Apache-2.0 (LICENSE checked) | Not gated |
| Qwen3.5-9B | unsloth/Qwen3.5-9B-GGUF | Apache-2.0 (LICENSE checked) | Not gated |
| Gemma 4 E4B-it | unsloth/gemma-4-E4B-it-GGUF | Apache-2.0. The model card links ai.google.dev/gemma/docs/gemma_4_license, labelled "Apache 2.0". | Not the Gemma Terms of Use; a human read is advised. |
| Qwen3-Embedding-0.6B | Qwen/Qwen3-Embedding-0.6B-GGUF (official) | Apache-2.0 | |
| bge-m3 | gpustack/bge-m3-GGUF (third-party conversion) | MIT | Consider converting from BAAI's original weights ourselves. |
| Ministral 3 8B/3B 2512 (not downloaded) | mistralai/…-GGUF | Apache-2.0 | French-native; skipped only to stay under the download cap. |
| EmbeddingGemma-300m (rejected) | | Gemma Terms of Use, gated | |

All downloads were checked against their SHA-256 (`results/model_sha256.txt`).

## 10. Reproduce

```sh
cd spikes/s1-inference
./download_models.sh
cargo build --release
./run_bench.sh Qwen3.5-4B-Q4_K_M.gguf; ./run_bench.sh gemma-4-E4B-it-Q4_K_M.gguf; ./run_bench.sh Qwen3.5-9B-Q4_K_M.gguf
cd ../../models && for m in Qwen3.5-4B-Q4_K_M gemma-4-E4B-it-Q4_K_M Qwen3.5-9B-Q4_K_M; do sleep 45; llama-bench -m $m.gguf -p 512,2048 -n 128 -r 3 -o md; done; cd -
./target/release/s1-inference embed ../../models/Qwen3-Embedding-0.6B-Q8_0.gguf
./target/release/s1-inference embed ../../models/bge-m3-Q8_0.gguf
for spb in 1 8 16; do ./target/release/s1-inference embed-bench ../../models/bge-m3-Q8_0.gguf 128 256 $spb; done
llama-bench -m ../../models/Qwen3-Embedding-0.6B-Q8_0.gguf -m ../../models/bge-m3-Q8_0.gguf -p 256,2048 -n 0 -ub 2048 -b 2048
S1_NCTX=8192 S1_LLAMA_LOGS=1 /usr/bin/time -l ./target/release/s1-inference chat ../../models/Qwen3.5-4B-Q4_K_M.gguf "$(cat prompts/fr_journal_summary.txt)" 400
./sidecar_uds_test.sh
```

## 11. Open questions

1. Re-benchmark on an idle machine before writing `docs/benchmarks/2026-11-inference.md`.
2. Embedder choice: run a FR/EN retrieval eval on the fictional journal. Decide the Qwen3-Embedding query instruction and an MRL dimension (e.g. 512) for sqlite-vec.
3. Qwen3.5 thinking mode for consolidation: is the quality gain worth 3–10× more tokens?
4. minijinja vs hand-written chat templates, with a test per model.
5. Where models live: internal disk vs the external SSD (SIGBUS on unplug).
6. Gemma 4 multimodal input (mmproj, `mtmd` feature) for photo or voice journaling.
7. Ministral 3 8B is untested.
8. Long-run thermal throttling on the fanless Air is unmeasured.
