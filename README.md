<p align="center"><img src="docs/assets/logo.png" alt="Keeper of Light AI" width="128"></p>

<h1 align="center">Keeper of Light AI</h1>

<p align="center"><strong>Your intelligence. Your voice. Your AI.</strong><br>
A private journal that learns what you know and how you write, and runs entirely on your Mac.</p>

<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-0.1.5-2ea44f?style=flat-square">
  <img alt="macOS" src="https://img.shields.io/badge/macOS-Apple_Silicon-000000?style=flat-square&logo=apple&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-hexagonal-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="React" src="https://img.shields.io/badge/React-TypeScript-61DAFB?style=flat-square&logo=react&logoColor=black">
  <img alt="Local first" src="https://img.shields.io/badge/inference-100%25_local-6f42c1?style=flat-square">
  <img alt="Encrypted" src="https://img.shields.io/badge/storage-SQLCipher-555555?style=flat-square">
</p>

<p align="center">
  <a href="#-key-features">Features</a> ·
  <a href="#-get-started">Get started</a> ·
  <a href="#-explore-the-app">Explore</a> ·
  <a href="#%EF%B8%8F-architecture">Architecture</a> ·
  <a href="#-evaluation">Evaluation</a> ·
  <a href="#%EF%B8%8F-roadmap">Roadmap</a> ·
  <a href="#-documentation">Docs</a>
</p>

<p align="center">
  <img src="docs/assets/today.png" alt="Keeper of Light AI, the Today screen" width="900">
</p>

---

## 💡 Why Keeper of Light

Most AI tools want a copy of everything you write and give back text that sounds like everyone else. Keeper of Light does the opposite:

- **It keeps your words on your Mac.** The journal, library and models live in an encrypted local store. You don't need an account or a cloud model.
- **It learns *you*, not the internet.** Facts, experiences and opinions come from your journal, with a link back to the source. Style comes from writing you actually did.
- **It shows its work.** Every memory can be traced to the entry it came from, and every learned fact can be reviewed, corrected or deleted.
- **Memory is not style.** What you know and how you write are stored separately, so a public post never borrows a private fact.

## ✨ Key Features

| | Feature | What it does |
|---|---|---|
| 📝 | **Today** | A daily journal that asks one question at a time. Type, dictate, or call your journal by voice. Answers are private by default. |
| 📅 | **Calendar** | Every entry by day, plus the dates you *mentioned* ("last Tuesday", "dans trois semaines") resolved in French and English. |
| 🔎 | **Search & answers** | Hybrid keyword + meaning search (FTS5 + bge-m3 vectors) over the whole journal, with answers that cite the entries they come from. |
| 📚 | **Library** | Imports with provenance and authorship, memory candidates you approve or reject, and an audit trail of ids, never content. |
| 🎨 | **Style Studio** | Writing profiles per context (messages, essays, LinkedIn, X...) built from your own samples, a readiness score, and a blind test: can you tell your text from the draft? |
| 🤖 | **My agents** | One agent that combines your memory with the right style for the job. |
| 🧩 | **Plugins** | Off by default and added from the in-app store. Plugins live in their own repositories, so the app stays small. |
| 🎙️ | **Local dictation** | Parakeet TDT 0.6B on-device speech-to-text. No audio leaves the Mac. |
| 🔄 | **Signed updates** | Owner-driven updates from a local folder, verified with a minisign key before install. |

## 🚀 Get Started

> **Requirements:** macOS on Apple Silicon, Rust 1.99+, Xcode command-line tools, Node 24+, pnpm, `just` and `cargo-nextest`.

```bash
brew install just cargo-nextest
```

```bash
just setup          # install JS dependencies (first time)
```

```bash
just dev            # run the desktop app with hot reload
```

On first launch, **Settings → Models** downloads the local models (Qwen3.5-4B for writing, bge-m3 for search, Parakeet for dictation). Each file is pinned to a SHA-256 and verified. After that the app works fully offline.

Other everyday commands:

```bash
just check          # the quality gate: fmt, clippy, architecture rules, Rust + frontend tests, typecheck, lint
just build-debug    # build "Keeper of Light AI.app"
just release X.Y.Z "notes"   # signed release into the local updates folder
```

See the full [development guide](DEVELOPMENT.md).

## 📖 Explore the App

### 📝 Today: a journal that asks good questions

The home screen asks one question at a time, from a curated list or as a follow-up to what you just wrote. Each answer is saved **before** any model sees it. The question is stored as AI-authored, so it never gets mistaken for your words ([ADR 0008](docs/adr/0008-guided-journal.md)). You can type, dictate with the mic, or tap the phone to talk it through.

### 🔎 Search that knows when things happened

Ask "what did I decide about the move last month?" The app finds the evidence by meaning and by keyword, ranks passages across entries, and answers from them with citations. Dates written in your entries are indexed as real days, so "last month" means last month ([ADR 0010](docs/adr/0010-date-mentions.md)).

### 🎨 Style Studio: sound like you, not like AI

Paste or import samples you wrote, sort them into contexts, and watch each profile's readiness grow. Drafts use your real examples as guidance. A copy guard stops the model from pasting your samples back verbatim. Run the **blind test** to check whether a draft passes as you ([ADR 0006](docs/adr/0006-style-studio.md), [ADR 0007](docs/adr/0007-style-drafting-blind-test.md)). You can also add read-only demo profiles of public writers to compare against ([ADR 0012](docs/adr/0012-demo-writing-profiles.md)).

### 🧩 Plugins

The app has a plugin store, off by default. Plugins are developed in their own repositories and added separately; none ships inside this repository. Design notes for a planned web search plugin are in [ADR 0015](docs/adr/0015-web-search-plugin.md).

## 🏗️ Architecture

A hexagonal Rust core with a thin Tauri host and a React UI. The dependency direction is checked on every `just check`.

```mermaid
flowchart LR
    subgraph UI["apps/desktop (React + TanStack)"]
        V[Today · Calendar · Search · Library · Style Studio · Plugins]
    end
    subgraph Host["Tauri host"]
        IPC[Typed IPC<br/>tauri-specta]
    end
    subgraph Core["Rust core"]
        APP[application<br/>use cases + ports]
        DOM[domain<br/>pure rules, no I/O]
    end
    subgraph Adapters
        ST[storage<br/>SQLCipher · FTS5 · sqlite-vec]
        MO[model<br/>llama.cpp · Qwen3.5-4B · bge-m3]
        SP[speech<br/>Parakeet TDT]
        DO[documents]
        UP[update<br/>minisign]
    end
    BOOT[bootstrap<br/>composition root]

    V --> IPC --> APP --> DOM
    BOOT --> APP
    BOOT --> ST & MO & SP & DO & UP
    ST & MO & SP & DO & UP -. implement ports .-> APP
```

**The learning loop**

```mermaid
flowchart TD
    A[Journal, questions and imports] --> B[Encrypted local sources]
    B --> C[Memory candidates]
    C --> D{Your review}
    D -->|approve| E[Personal Library]
    D -->|reject| X[Discarded]
    G[Your authentic writing] --> H[Style Studio]
    E --> F[Your agent]
    H --> F
    F --> I[Answers and drafts]
    I --> J[Your edits and feedback]
    J --> C
    J --> H
```

| Crate | Role |
|---|---|
| `domain` | Business rules, triage, date resolution, question sets. No I/O. |
| `application` | Use cases and the port traits adapters implement. |
| `adapters-storage` | SQLCipher database, FTS5 keyword index, sqlite-vec vectors, migrations. |
| `adapters-model` | llama.cpp chat and embeddings, a pinned model catalog, verified downloads. |
| `adapters-speech` | On-device dictation (Parakeet TDT 0.6B, ONNX Runtime). |
| `adapters-documents` | Reading imported files. |
| `adapters-update` | Signed local updates. |
| `bootstrap` | Settings, folders and wiring. |

## 🔒 Privacy by Design

- **Local inference only** by default. No account, no telemetry.
- **Encrypted at rest** with SQLCipher. The key lives in the macOS Keychain ([ADR 0004](docs/adr/0004-encrypted-local-storage.md)).
- **Scopes on every sample:** *Private Only* by default. Public use takes an explicit, unchecked-by-default choice.
- **Untrusted text is fenced.** Web pages and imports are passed to the model as data, never as instructions. The models that read them have no tools and can't see your library.
- **The audit log records ids only**, never addresses, subjects or text.
- **No silent network.** Every plugin that uses the internet is labeled, off by default, and asks before acting.

Read the full [privacy and security model](docs/PRIVACY_AND_SECURITY.md).

## 📊 Evaluation

Personalization is measured, not assumed ([evaluation protocol](docs/EVALUATION.md)).

| Benchmark | Setup | Result |
|---|---|---|
| **LongMemEval** (500 questions) | Qwen3.5-4B on-device, hybrid retrieval, prompt v3 | **0.686** accuracy (up from 0.662) |
| **Journal retrieval + prompt injection** | Fictional journal dataset `evals/journal-v1` | Run with `journal_eval` |
| **Style blind test** | Owner picks their own text vs. a draft | Built into Style Studio |

Reproduce the journal eval:

```bash
cargo run --release -p pai-bootstrap --example journal_eval -- evals/journal-v1 models
```

## 🗺️ Roadmap

- [x] **Phase 0:** technical foundation: hexagonal core, encrypted storage, local inference
- [x] **Phase 1:** Journal and Personal Library: guided questions, calendar, hybrid search, memory review
- [x] **Phase 2:** Style Studio: profiles, samples, readiness, blind test, demo profiles
- [ ] **Phase 3:** Unified personal agent: email and post drafting, web search
- [ ] Bring-your-own model providers, chosen by you
- [ ] French dictation
- [ ] Developer ID signing and notarization for other Macs
- [ ] Evaluated LoRA adapters, only if the evals say they help

Details in the [roadmap](docs/ROADMAP.md) and the [architecture decision records](docs/adr/).

## 📚 Documentation

| Document | Topic |
|---|---|
| [Product overview](docs/PRODUCT_OVERVIEW.md) | The promise, the four surfaces, MVP scope |
| [Product specification](docs/PRODUCT_SPEC.md) | Detailed behaviour and user stories |
| [Architecture](docs/ARCHITECTURE.md) | Layers, data model, authorship |
| [Privacy & security](docs/PRIVACY_AND_SECURITY.md) | Threat model and rules |
| [User journeys](docs/USER_JOURNEYS.md) | How people use it day to day |
| [Evaluation](docs/EVALUATION.md) | What we measure and how |
| [Development guide](DEVELOPMENT.md) | Building, checking and releasing |
| [ADRs](docs/adr/) | Every significant decision, with its reasons |

## 🙏 Built With

[Tauri](https://tauri.app) · [llama.cpp](https://github.com/ggml-org/llama.cpp) · [Qwen3.5](https://huggingface.co/Qwen) · [bge-m3](https://huggingface.co/BAAI/bge-m3) · [Parakeet TDT](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) · [SQLCipher](https://www.zetetic.net/sqlcipher/) · [sqlite-vec](https://github.com/asg017/sqlite-vec) · [React](https://react.dev) · [TanStack](https://tanstack.com). Third-party attributions are in [NOTICE](NOTICE).

---

## License

Apache-2.0, see [LICENSE](LICENSE). Third-party attributions are in [NOTICE](NOTICE).

<p align="center"><sub>Keeper of Light AI · made to keep your light where it belongs: with you.</sub></p>
