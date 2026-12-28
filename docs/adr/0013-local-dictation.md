# ADR 0013 — Local Dictation with Parakeet TDT 0.6B

- **Status:** Accepted. Implemented 2026-11-24 (branch `dictation`).
- **Date:** 2026-11-24
- **Decision owners:** Product and engineering
- **Related:** [ADR 0001](0001-hexagonal-architecture.md), [ADR 0002](0002-memory-consolidation.md), [ADR 0003](0003-local-inference-engine.md) (memory budget, model files), [ADR 0008](0008-guided-journal.md), [Architecture §6, §10](../ARCHITECTURE.md), [Privacy §7, §9](../PRIVACY_AND_SECURITY.md), Roadmap Phase 1 ("optional local transcription")

## Context

Saying a thought is often easier than typing it, and the Today card has shown a "Dictation (coming soon)" mic since the redesign. The architecture planned a `SpeechTranscriber` port backed by whisper.cpp and a `TranscribeJournalAudio` use case over stored audio, with a `transcription_confidence_nullable` column on turns.

Constraints: fully local, no server or sidecar listening on a port, nothing sent off the Mac; English is enough for a first version; it must fit beside the 4B chat model on a 16 GB MacBook Air; and it must build cleanly on Apple Silicon from Rust.

A November 2026 search compared local engines. NVIDIA **Parakeet TDT 0.6B v2** (English, CC-BY-4.0) is at or near the top of the Open ASR leaderboard for English, adds punctuation and capitals, and runs many times faster than real time on a Mac CPU. whisper.cpp large-v3-turbo is multilingual but slower and larger for similar English accuracy, and hallucinates on silence. The owner chose Parakeet.

## Decision

### 1. Model: Parakeet TDT 0.6B v2, int8 ONNX, English only

- Files: the int8 ONNX export by istupakov (`encoder-model.int8.onnx` 652 MB, `decoder_joint-model.int8.onnx` 9 MB, `vocab.txt`), **pinned to repository revision `0bbb45a`** and to each file's SHA-256 in the model catalog (`pai-adapters-model::install`). The fp32 export (2.4 GB) buys little accuracy for 3.6× the memory.
- v2 rather than v3: v3 adds 24 European languages but is slightly weaker on English, and auto-detection can mis-pick a language on short clips. French dictation is a later decision (v3, or whisper for French only).
- Licence CC-BY-4.0: attribution in the models list (and NOTICE before release).

### 2. Binding: `parakeet-rs` on ONNX Runtime, CPU provider

| Option | What it is | Verdict |
| --- | --- | --- |
| **`parakeet-rs` 0.4.4** (ONNX Runtime via `ort` 2.0.0-rc.15) | Parakeet-specific: TDT decoding, mel features in Rust, int8 exports | **Chosen.** Builds on Apple Silicon with a prebuilt static ONNX Runtime; no `unsafe` in our code. |
| `transcribe-rs` 0.3 | Wraps several engines (whisper-rs, ONNX Parakeet, OpenAI API) behind one trait | Same ONNX path for Parakeet, plus engines and an HTTP client we do not want in the dependency tree. |
| `parakeet.cpp` (ggml, Metal) | C++ port, no Rust crate | Would need our own FFI crate (`unsafe`, CMake, a second ggml next to llama.cpp's). Revisit only if CPU speed is not enough. |

- **CPU, not CoreML or Metal.** CoreML through ONNX Runtime is reported unreliable for this model (partial graph support, multi-second compile on each load), and the burn/wgpu Metal backend runs fp32 only (2.4 GB). On CPU the int8 model transcribed a 6.8 s clip in **1.25 s** while a long eval was running on the same Mac (it would be faster on an idle machine). 4 intra-op threads.
- **Build:** `ort` downloads its prebuilt static ONNX Runtime **once at build time** (from pyke's CDN, pinned by the crate version). Nothing is downloaded at run time. That library calls `___isPlatformVersionAtLeast` from clang's runtime, which rustc does not link, so `pai-adapters-speech/build.rs` links `libclang_rt.osx.a` from the Xcode toolchain. Its objects target macOS 13.4+ (linker warnings, not errors), which the app's Macs exceed.
- `parakeet-rs` is pinned exactly (`=0.4.4`), like `llama-cpp-2`: its `ort` release candidate decides the ONNX Runtime version.

### 3. Hexagonal shape

- **Domain** (`pai_domain::speech`): 16 kHz mono; clips from 0.25 s to **5 minutes**; finite samples; `clean_transcript` collapses whitespace.
- **Port** `SpeechTranscriber` (`pai-application::ports`): `transcribe(&[f32]) -> String`. The audio is borrowed; no implementation may store or send it.
- **Use case** `TranscribeDictation` (`pai-application::dictation`): validates, transcribes, cleans. It **stores and audits nothing**: the text goes back to the editor.
- **Adapter** `ParakeetTranscriber` in a new crate `pai-adapters-speech` (architecture check: may not depend on other adapters, bootstrap or Tauri; the Tauri host may not depend on `parakeet*` or `ort*`).
- **Bootstrap** `SpeechHost`: loads the model on demand and unloads it after **5 idle minutes**, like the chat host. `Container::dictation_status / dictation_warm_up / transcribe_dictation`.
- **Tauri** commands `dictation_status`, `dictation_warm_up`, `transcribe_dictation(pcm16_base64)`.
- **Frontend:** the mic on the Today card. `getUserMedia` (echo cancellation, noise suppression) → an `AudioWorklet` (a file in `public/`, so the CSP keeps `script-src 'self'`) → 16 kHz → PCM16 → base64 over IPC. The transcript is inserted **at the cursor**, unsaved.

**Different from the planned `TranscribeJournalAudio(audio_id)`:** there is no stored audio and so no audio id, and no `transcription_confidence` column. The transcript is not a separate kind of text: the owner reads, edits and saves it like typed text (`CaptureJournalEntry` or a guided answer), so it is ordinary **owner-authored** journal text and goes through the normal memory path (ADR 0002). A stored-audio flow, if ever wanted (voice memos), would add that use case and column then.

### 4. Model files and download

- The speech model is a **folder** `<models>/parakeet-tdt-0.6b-v2-int8/` of three files. The catalog now allows a model with companion files (`CatalogModel::parts`): each file is downloaded over HTTPS, hashed while it arrives, and recorded in the manifest; the model is "verified" only when every file is. Settings → Models lists it with the others (total 661 MB); the download is the owner's explicit action, as for every model (Privacy §9).
- `models/` stays out of git. For development, copy or link the folder into the dev app's models folder.

### 5. Memory budget (16 GB Air)

| Model | Resident while loaded |
| --- | --- |
| Qwen3.5-4B Q4_K_M + 8k KV | ~3.9 GB |
| bge-m3 Q8_0 | ~1.1 GB |
| **Parakeet TDT 0.6B v2 int8** | **~1.0 GB** (measured peak 0.98 GB: load + a 6.8 s clip) |

All three together are ~6 GB, inside ADR 0003's 8 GB inference cap. Parakeet is loaded only when the mic is pressed and unloaded after 5 idle minutes. The encoder's working memory grows with clip length, which is one reason for the 5-minute cap.

**Measured end to end** (`crates/bootstrap/examples/dictation_check.rs`, container → hash-verified files → Parakeet, debug build, eval running): warm-up 2.0 s, a 3.9 s clip transcribed in 0.26 s, word for word.

**Latency:** loading took 7–10 s under load (650 MB from the external SSD plus ONNX Runtime's graph optimisation). To hide it, the editor asks for a **warm-up when recording starts**, so the model loads while the person speaks; a short first clip may still wait a few seconds. Saving the optimised graph to disk is a possible later speed-up.

### 6. Privacy

- Audio is captured only while the mic is on (a red dot and timer show it; Escape cancels), held in memory, sent over Tauri IPC to the in-process model, and dropped after the call. It is **never written to disk** by the app, never logged and never audited. No temporary file.
- Nothing leaves the Mac: no network at run time, no server, no sidecar.
- macOS asks once for microphone permission (`NSMicrophoneUsageDescription` in `src-tauri/Info.plist`). A refusal shows how to allow it in System Settings.
- The transcript is untrusted input like any text the owner pastes; it is only placed in the editor.

## Consequences

- One more statically linked native library (ONNX Runtime, roughly 20–30 MB in the binary) and a build-time download from pyke's CDN. The build needs Xcode's clang runtime (already required by llama.cpp's build).
- A model crash would take the app down, as with llama.cpp. ONNX Runtime returns errors for bad input; the domain validates clips first.
- English only. French speakers get English-shaped transcripts until a French model is added.
- Release signing with the hardened runtime will also need the `com.apple.security.device.audio-input` entitlement.

## Open questions

1. ~~French dictation: Parakeet v3 (multilingual, one model) or whisper for French only?~~ Answered in the amendment below.
2. Live (streaming) text while speaking, with Parakeet's streaming models, or keep stop-then-transcribe?
3. Should the warm-up also start when the Today page opens with dictation recently used?

## Amendment (2026-12-27): French, with Parakeet v3 as an optional model

Answers open question 1. **Parakeet TDT 0.6B v3** (25 European languages, CC-BY-4.0) joins the catalog as a second speech model: int8 ONNX export by istupakov, revision `14bad59`, three files, 660 MB. Settings → Models downloads it and chooses which one dictates (`models.activeSpeech`); **v2 stays the default**. If the chosen model is not on the Mac when another speech model finishes downloading, the new one is chosen. Same crate, port and lifecycle; only one is in memory at a time.

**Voxtral was considered and not chosen.** Voxtral Mini 4B Realtime (Apache-2.0) publishes French word errors of 5.2–6.4 % on FLEURS against 5.15 % for Parakeet v3 (English 4.9 % for both), for a download about four times larger and a runtime our engines do not support. It would be worth another look for live text while speaking, or for languages v3 lacks.

**Checked on 78 clips** spoken by macOS voices (three per language; synthetic, so cleaner than a real microphone, and too few to rank models):

| Word errors | v3 | v2 |
| --- | --- | --- |
| French sentences (18) | 2.2 % | 85.7 % |
| English sentences (18) | 0 % | 0 % |
| French with English words (6) | 1.2 % | 84.0 % |
| French, 1–3 words (18) | 14.3 % | 97.6 % |
| English, 1–3 words (18) | 2.4 % | 4.8 % |

Peak memory 0.94 GB (v2: 1.05 GB on the same clips).

**Known limit:** v3 picks the language itself and cannot be told which one. On very short clips it can pick wrong: 2 of the 18 short French clips came out as English, both from the same voice. The text is always shown for editing before it is saved.
