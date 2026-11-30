# Implementation Plan — First Steps

> **Version:** 0.2
> **Status:** In progress. M0 and M1 done; M2 revised after the 2026-11-16 review
> **Date:** 2026-11-15
> **Scope:** From an empty project folder to a usable "Journal + Library" vertical slice (Roadmap Phase 0 and the start of Phase 1)
> **Design system:** [Shadcn UI Kit](https://shadcnuikit.com/) on top of shadcn/ui

This plan turns the [Roadmap](ROADMAP.md) into concrete, ordered work.

It covers the first steps only:

- The technical foundation.
- The first end-to-end slice: **write a journal entry → it is stored encrypted → it becomes searchable → the local model can answer about it.**

Style Studio, My Agent and training are only sketched at the end.

---

## 0. Guiding rules for the first steps

1. **Vertical slices over horizontal layers.** Every milestone ends with something you can click through in the desktop app.
2. **Ports first, adapters second.** Each new capability starts as a trait in `application`, with an in-memory fake used by tests. Only then do we write the real adapter (SQLite, llama.cpp, ...).
3. **Spike the risky things early.** These are model inference, encryption plus vector search, and running the Shadcn UI Kit inside Tauri. Each gets a short, time-boxed spike before we commit.
4. **Offline from day one.** No CDN fonts, no remote images, no telemetry, and no network calls without an explicit user action.
5. **Decisions get written down.** Every non-obvious choice becomes an ADR in `docs/adr/`.

---

## Review 2026-11-16 (Fable 5.2) and owner decisions

An independent review of this plan and the code found the order M2 → M3 → M4 sound and the hexagonal split worth keeping. It recommended fixing these before vectors and memories exist: retrieval-unit identity, where scope lives, deletion, and shutdown. All of them are now part of M2.

| Question | Decision |
| --- | --- |
| Rework the schema by rewriting migration 0001? | **Yes.** The dev library is wiped; no release library exists. |
| What does "forget" mean? | **Permanent erase** everywhere. The audit log keeps only the id and time. |
| Are questions to the AI on Today journal entries? | **No: a separate conversation.** AI answers never become user-authored text, style data or journal segments (invariant 4). |
| Shadcn UI Kit licence | **Decide at M4.** M2–M3 use free shadcn components. |
| Embedding model | **bge-m3** (FR/EN eval). The eval set grows in M3; see ADR-0003. |

**Still open:**
- **Apple Developer ID.** Without stable signing, release builds prompt for the Keychain after every rebuild. Needed before daily use of a release build.
- **bge-m3 GGUF source.** It is a third-party conversion (gpustack). Converting from BAAI's weights ourselves is the cleaner option before release.

**Moved by the review:**
- **M2–M3:**
  - Recovery-key export and a plain-data export, before any real journaling in a release build.
  - No silent creation of a new library when a key already exists.
  - Verify the model hash once at install (with a manifest), not on every start.
- **M3:**
  - One model host with a memory policy (lazy load, idle unload, indexer yields to chat).
  - A larger retrieval eval (about 150 entries, 50 questions) that also compares keyword, vector and fused ranking.
- **M4:** the durable jobs table, moved from M3. State-derived indexing already resumes after a crash, and consolidation is the first real consumer.

## 1. Key technical decisions to confirm

These choices are needed before or during Milestone 0. Each has a recommended default; confirm or override it.

| # | Decision | Recommended default | Why | Validate in |
| --- | --- | --- | --- | --- |
| D1 | Frontend build tool | **Vite + React 19 + TypeScript** (not Next.js) | Tauri serves a static SPA, so Next.js SSR, server actions and routing add nothing. Vite is Tauri's default path. | M0 |
| D2 | Routing | **TanStack Router** (file-based, type-safe) | Fits a desktop SPA. Replaces Next.js App Router from the kit templates. | M0 |
| D3 | Data fetching / IPC state | **TanStack Query** wrapping Tauri commands | Caching, loading and error states, and streaming invalidation for free. | M1 |
| D4 | Typed IPC | **tauri-specta** (generates TS bindings from Rust commands) | One source of truth for the Rust ⇄ TS contract. Matches the "narrow commands and queries" rule. | M0 |
| D5 | UI components | **shadcn/ui** (the Shadcn UI Kit registry was dropped on 2026-11-30, ADR 0005) | The app is meant to be public; paid kit code may not be. §3 is history. | M0 |
| D6 | Styling | **Tailwind CSS v4**, theme from the kit's Theme Generator | The kit is built on Tailwind v4 and CSS variables. | M0 |
| D7 | Structured storage | **SQLite via `rusqlite`**, migrations with a small built-in runner (`PRAGMA user_version`; `refinery` was dropped in M1) | Simple, synchronous, well understood. Wrap in `spawn_blocking`. | M1 |
| D8 | Encryption at rest | **SQLCipher** (`rusqlite` `bundled-sqlcipher`), key in **macOS Keychain** (`keyring` crate) | Covers DB, FTS index and vectors in one file. | Spike S2 |
| D9 | Keyword search | **SQLite FTS5** | Already listed in the architecture. | M2 |
| D10 | Vector search | **`sqlite-vec`**, statically linked into the same encrypted DB | Keeps embeddings inside the encrypted store (the privacy docs say embeddings are sensitive). | Spike S2 |
| D11 | Local inference | **llama.cpp in-process via the `llama-cpp-2` crate, Metal enabled**. Fallback: `llama-server` sidecar over a Unix socket. | The architecture forbids an unauthenticated local HTTP service, and in-process avoids it. | Spike S1 |
| D12 | Embeddings | Small GGUF embedding model through the same llama.cpp engine | One engine, one download flow. | Spike S1 |
| D13 | Async runtime / jobs | **tokio** + a durable `jobs` table in SQLite | Matches the "idempotent, resumable, checkpointed" job rules. | M3 |
| D14 | Source control & hosting | **Git, on GitHub** (`GabrielRw/kol`, private until the owner publishes it). No CI: `just check` is the gate. | No paid UI kit code (ADR 0005 update, 2026-11-30), so the app can be public. Models, secrets and build output are git-ignored. | 2026-11-30 |

> **Spike results (2026-11-15):** all three spikes passed, and every default in this table is confirmed. Details are in [ADR-0003](adr/0003-local-inference-engine.md) (inference), [ADR-0004](adr/0004-encrypted-local-storage.md) (storage) and [ADR-0005](adr/0005-frontend-stack.md) (frontend).
>
> - **Default models:** Qwen3.5-4B (chat) and Qwen3-Embedding-0.6B (embeddings, provisional until the M2 retrieval eval).
> - **Changes to the plan:**
>   - Storage needs specific connection settings: a large page cache, exclusive WAL on external volumes, and memory-only temp files.
>   - The kit's planned screen blocks require the paid licence.
>   - Model files should live on the internal disk, because unplugging the SSD crashes the app.

---

## 2. Target repository layout (first steps)

This is the [Architecture](ARCHITECTURE.md) layout, trimmed to what the first milestones need. Training, connectors and workers come later.

```text
personal-ai/
├── apps/
│   └── desktop/
│       ├── src/                      # React + Vite
│       │   ├── routes/               # TanStack Router file routes
│       │   ├── features/             # journal/, library/, agent/, settings/ ...
│       │   ├── components/
│       │   │   ├── ui/               # shadcn primitives (button, dialog, ...)
│       │   │   └── kit/              # blocks pulled from @shadcnuikit, adapted
│       │   ├── lib/
│       │   │   ├── ipc/              # generated tauri-specta bindings + query hooks
│       │   │   └── utils.ts
│       │   └── styles/globals.css    # Tailwind v4 + theme variables
│       ├── components.json           # shadcn config incl. @shadcnuikit registry
│       └── src-tauri/                # thin Tauri host: commands call use cases only
├── crates/
│   ├── domain/                       # pure rules: scopes, authorship, claim states
│   ├── application/                  # use cases + port traits
│   ├── adapters-storage/             # SQLCipher, FTS5, sqlite-vec, migrations
│   ├── adapters-model/               # llama.cpp inference + embeddings
│   ├── adapters-files/               # file import / text extraction (M4)
│   └── bootstrap/                    # wiring: builds the app container
├── docs/
└── Cargo.toml                        # workspace
```

**Enforced import rules** (checked by `just check` from M0):

- `domain` has no dependencies outside `std`, plus small utilities such as `thiserror`, `uuid` and `time`.
- `application` depends only on `domain`.
- `adapters-*` depend on `application` (they implement its ports).
- `src-tauri` depends on `bootstrap` and `application`. It never touches SQL or the model directly.
- React only talks to generated IPC bindings.

---

## 3. Using Shadcn UI Kit in a Tauri app

### 3.1 What the kit gives us

These facts come from shadcnuikit.com, checked on 2026-11-15:

- **Pro licence ($79, 1 user)** or **Team ($199, 10 users)**. Pro and above include the Figma file, 550+ blocks, the AI Chat templates, the MCP server and the Theme Generator.
- **Templates** (dashboards, web apps) are **Next.js 16 / React 19 / Tailwind v4** projects, delivered through private GitHub repos.
- **Components and blocks** install through the **shadcn CLI registry**:

  ```json
  "registries": {
    "@shadcnuikit": {
      "url": "https://shadcnuikit.com/r/{name}.json",
      "headers": { "Authorization": "Bearer ${REGISTRY_TOKEN}" }
    }
  }
  ```

  Then run `npx shadcn@latest add @shadcnuikit/<name>`. The API key comes from your account page and goes in `.env` as `REGISTRY_TOKEN`. Never commit it.
- **Licence constraints that affect us:**
  - Unlimited commercial projects are allowed.
  - **Closed source only.** Premium items must not live in a public repository or an open-source app.
  - If the app is ever open-sourced, the kit code must be replaced first.

### 3.2 Integration strategy

1. **Install blocks through the registry, not by copying the Next.js templates.** Blocks are plain React + Tailwind files and drop into Vite.
2. **Use the Next.js templates as visual and structural reference.** Open the *AI Chat V2*, *Notes App*, *File Manager* and *Mail App* repos side by side and rebuild their page layouts with our router and data hooks.
3. **Port checklist for anything coming from a template:**
   - `next/link` → TanStack Router `<Link>`.
   - `next/image` → plain `<img>` with local assets.
   - `next/font` → self-hosted font files in `src/assets/fonts` (offline requirement).
   - `"use client"` → delete (harmless, but noisy).
   - Server actions, route handlers and `fetch('/api/...')` → Tauri commands through TanStack Query.
   - `next-themes` → small theme provider writing `class="dark"` on `<html>` (or keep `next-themes`, which works outside Next.js).
   - Remote avatars and images → remove, or replace with local placeholders.
4. **Theme:** generate one theme with the kit's Theme Generator, paste its CSS variables into `globals.css`, and support light, dark and system modes from M0.
5. **Tauri CSP:** lock it down to `default-src 'self'` with no remote `connect-src`. The CSP then also acts as a test that no block calls the internet.
6. **Optional:** connect the kit's **MCP server** to Claude Code so the assistant can search and add the right blocks while building screens.

### 3.3 Screen → kit mapping

| App surface ([Product spec](PRODUCT_SPEC.md) §3) | Kit starting point | Notes |
| --- | --- | --- |
| App shell (sidebar: Today, Library, Style Studio, My Agent, Settings) | *Sidebar Layouts*, *Dashboard Shell* blocks | Collapsible sidebar, command palette (⌘K) via shadcn `command`. |
| First launch / model setup ([Journey 1](USER_JOURNEYS.md)) | *Onboarding Screens*, *Welcome Cards* | Steps: welcome → privacy promise → choose data folder → download model with visible progress → first journal prompt. |
| **Today / Journal** | *AI Chat V2* template + *Chat Bubbles* | Composer with attach and voice buttons (voice disabled until whisper lands). Each message shows a privacy-scope badge (Private Only by default). |
| Journal timeline | *Event Calendar* + list | Day picker on the side; entries grouped by day. |
| **Personal Library** | *File Manager* + *Notes App* + *Tables* | Sources view (files, journal sessions) and Memories view (claims with evidence). Filters by type, scope and review status. |
| Memory review queue | *Mail App* layout (list + detail) | Triage "inbox" for candidates: approve, edit or reject, with evidence on the right. |
| Style Studio (later) | *Notes App*, *Form Layouts*, *Tabs* | One tab per style profile. |
| My Agent (later) | *AI Chat* + editor panel | Chat on the left, draft and evidence on the right. |
| Settings → Models / Storage / Privacy | *Form Layouts*, *API Keys* page pattern | Model list with size, licence, status and the "active" toggle. |
| Consolidation status / digest | *Stat Cards*, *Empty State* | Job progress, last run, pending review count. |

---

## 4. Milestones

Durations assume one developer working with Claude Code. Each milestone has a demo, an exit test, and nothing half-merged.

### Spikes (run first, in parallel, about 2–3 days each)

#### S1 — Local inference on the M4

- Build a minimal Rust binary that uses `llama-cpp-2` with Metal to load a GGUF model and stream tokens.
- Benchmark 2–3 candidate instruction models (Q4 quantization, roughly 3B–8B) and one embedding model.
- Measure: load time, time to first token, tokens per second, peak unified memory, embedding throughput.
- Check each model's licence for commercial use.
- **Output:** `docs/benchmarks/2026-11-inference.md`, plus ADR-0003 "Local inference engine and default models".

> You already have a local llama.cpp build with Metal from the Second-Me install (`New Projects/Second-Me/llama.cpp/build/bin/`). It is useful for quick model comparisons with `llama-bench` before writing Rust.

#### S2 — Encrypted storage + FTS5 + sqlite-vec

- Prove that one SQLCipher database can hold normal tables, an FTS5 index and a `sqlite-vec` virtual table at the same time.
- Get the key from the Keychain, open the DB, insert, search both ways, close it, and confirm the file is unreadable without the key.
- Check: no plaintext temp files (`PRAGMA temp_store = MEMORY`), and behaviour when the data folder sits on an unplugged external SSD.
- **Output:** ADR-0004 "Encrypted local storage".

#### S3 — Shadcn UI Kit inside Tauri + Vite

- Scaffold Tauri v2 + Vite + React 19 + Tailwind v4 + shadcn.
- Add the `@shadcnuikit` registry and install 3 blocks (sidebar layout, chat UI, onboarding).
- Confirm they render with a strict CSP, offline, in light and dark mode.
- **Output:** ADR-0005 "Frontend stack", plus the list of port fixes needed.

---

### M0 — Foundation (about 1 week) — ✅ done 2026-11-16

> **Result:** `just check` passes (8 Rust + 3 frontend tests, architecture check proven to fail on a violation). The debug app launches with the kit-styled shell, creates separate `library/` and `models/` folders, and opened no network sockets. `app_info` runs end to end through the `GetAppInfo` use case. Not done: the first-launch folder *picker* UI moves to M1 onboarding (the settings file and the "missing folder is never recreated" rule are in place). See [DEVELOPMENT.md](../DEVELOPMENT.md).

**Goal:** an empty but correctly structured app that builds, tests and launches.

Tasks:

1. Project root with `.env` (registry token), `models/`, build output and user data kept clearly separated. (Git and a private GitHub repo were added after M1; see D14.)
2. Cargo workspace with `domain`, `application`, `adapters-storage`, `adapters-model` and `bootstrap` (empty crates that compile).
3. `apps/desktop`: Tauri v2 + Vite + React 19 + TS + Tailwind v4 + shadcn + TanStack Router, with the kit theme applied.
4. App shell from the kit: sidebar with the 5 sections (placeholder pages with empty states), ⌘K palette, light/dark toggle.
5. tauri-specta set up with a first `app_info` command that returns version and data-folder path, end to end.
6. Tooling:
   - Rust: `cargo fmt`, `clippy -D warnings`, `cargo nextest`.
   - Frontend: Biome or ESLint + Prettier, Vitest.
   - `just` recipes: `just dev`, `just test`, `just check`.
7. Local quality gate, `just check` (no CI server; run before ending each work session):
   - Rust tests and clippy.
   - Frontend typecheck and tests.
   - A **dependency-direction check** (a small script over `cargo metadata` that fails if `domain` or `application` pull in adapter crates).
8. App data location: choose a data folder at first launch (default `~/Library/Application Support/<app>`). Keep models in a separate folder from user data (architecture invariant 7).

**Exit criteria:**

- `just dev` opens the app with the kit-styled shell.
- `just check` passes.
- The dependency check fails when you deliberately break it.
- The app makes zero network requests at startup (verified in the CSP and network log).

---

### M1 — Journal capture, stored safely (about 1–1.5 weeks) — ✅ done 2026-11-16

> **Result:**
> - Typed journal entries are saved in an encrypted SQLCipher library and listed per day, with a day navigator.
> - 40 Rust tests and 9 frontend tests pass. The same contract suite runs against the in-memory fake and the SQLCipher adapter.
> - Proven by tests: restarting keeps entries; the file and WAL contain no plaintext; a wrong key is rejected; system `sqlite3` cannot read the file; a missing chosen folder or a lost key is reported, never recreated.
>
> **Decisions:**
> - Debug builds use a separate `library-dev/` folder and an owner-only key file, to avoid Keychain prompts on every rebuild. Release builds use the Keychain.
> - The connection uses WAL with exclusive locking.
> - Migrations are a small built-in runner (`PRAGMA user_version`) instead of `refinery`.
>
> **Deferred:**
> - Attachments: the composer shows them as "coming soon".
> - The first-launch folder picker.
> - A `SourceRepository` port: a capture writes all four records atomically through `JournalRepository`.
>
> **Not verified by hand:** typing in the built app (no UI automation available). The same path is covered end to end by `pai-bootstrap` tests.


**Goal:** you can write journal entries and they persist, encrypted.

Domain (`crates/domain`):

- `JournalEntry`, `ConversationTurn`, `Source`, `SourceSegment`.
- `PrivacyScope` enum: `PrivateOnly | PersonalAgent | Professional | PublicContentApproved`. Default is `PrivateOnly`.
- `Authorship` enum: `User | ThirdParty | AiGenerated | Unknown`.
- Rule: a new entry is always `PrivateOnly` and authored by `User`. Scopes can only be widened by an explicit user action, never by an adapter. Unit tests cover both.

Application (`crates/application`):

- Ports: `JournalRepository`, `Clock`, `IdGenerator`, `KeyStore`, `AuditEventSink`. (`SourceRepository` was deferred; see the M1 result.)
- Use cases: `CaptureJournalEntry`, `ListJournalTimeline`, `GetJournalEntry`.
- In-memory fakes for every port, plus contract suites in `crates/application/src/testing.rs` (feature `testing`) that also run against SQLite.

Adapters:

- `adapters-storage`: SQLCipher connection, built-in migrations for `sources`, `source_segments`, `journal_entries`, `journal_turns` and `audit_events` (from Architecture §9).
- The original text is written **before** any processing (invariant 11).
- `KeyStore` uses the macOS Keychain. The key is created at first launch.

UI:

- **Today** screen built from the AI Chat V2 layout.
  - Composer with multi-line input and attachments (stored, not yet processed).
  - Scope badge on each entry.
- Journal timeline with a day picker.
- An empty-state onboarding prompt ("What's on your mind today?").

**Exit criteria:**

- Restart the app and the entries are still there.
- The DB file is not readable with plain `sqlite3`.
- The contract tests pass against both the fake and the SQLCipher adapters.
- No AI is involved yet, and that is intentional.

---

### M2 — Search, scope and forget (about 1.5 weeks) — ✅ done 2026-11-16 (revised after the review)

> **Result:**
> - **Tests:** 66 Rust tests and 11 frontend tests pass under `just check`.
>   - The keyword, vector and journal contract suites run against both the in-memory fake and SQLCipher.
>   - A mutation check proved the forget test catches FTS residue: without `optimize`, the canary stays in `chunks_fts_data`.
> - **Exit criteria:**
>   - Met by tests on the real bge-m3 model: "Why have I been sleeping badly?" finds the French entry about bad sleep and late coffee first, by meaning alone.
>   - Narrowing an entry's scope hides it from a narrower search, for both keyword and meaning.
>   - Forget leaves no trace in any table.
>   - Shutdown mid-indexing is clean and leaves work pending for next time.
>   - With no model, search is keyword-only.
> - **Verified in the built app:**
>   - 0 network sockets.
>   - bge-m3 loads in the background in 10–20 s in a debug build; memory settles at about 840 MB.
>   - Quitting normally leaves no crash report.
> - **Measured:** a capture takes 0.4 ms median (`crates/bootstrap/examples/capture_latency.rs`).
> - **Tuned:** `MIN_SIMILARITY = 0.5` for bge-m3. Revisit with the larger M3 eval.
> - **Not verified by hand:** typing searches and using the entry menu in the running app (no UI automation here).


**Goal:** find anything you wrote, by keyword and by meaning, and be able to change an entry's visibility or erase it completely.

**Already done on the `m2-search` branch:**
- `EmbeddingModel` port.
- llama.cpp embedder on one worker thread, joined on drop.
- FR/EN retrieval eval (`crates/adapters-model/examples/embed_eval.rs`), which chose **bge-m3** (ADR-0003).

**Step 1 — Schema rework (rewrite migration 0001; the dev library is wiped, owner decision):**
- **Chunks.** A new `chunks` table (`chunk_id INTEGER PRIMARY KEY`, `segment_id`, `chunk_index`, `char_start`, `char_end`, `text`, `chunker_version`) is the retrieval unit.
  - A pure domain chunker splits long entries.
  - Chunks are written inside the `save_capture` transaction.
  - Segments stay the immutable provenance unit. Chunk offsets become M4's `evidence_span`.
- **Stable keys.** FTS5 and vec0 are keyed on `chunk_id`, never on implicit rowids (`VACUUM` can renumber those).
- **One authoritative scope:** `sources.scope`.
  - `journal_entries.privacy_scope` is removed.
  - vec0 gets **no** scope copy: KNN filters with a `rowid IN (SELECT chunk_id … WHERE scope IN (…))` allow-list (S2: 3.1 ms at 10k vectors).
- **Fewer CHECKs.** Single-value CHECKs (`kind`, `processing_status`, `deletion_state`, `entry_kind`, `speaker`) are dropped; the Rust enums validate on read. Scope and author CHECKs stay.
- **Secure delete.** `PRAGMA secure_delete = ON`.

**Step 2 — Search:**
- `KeywordSearch` (FTS5, consistent at save) and `VectorIndex` (sqlite-vec, filled by a background indexer).
- The vec0 table is created lazily with the embedder's dimensions. A meta table records the model id, and a change of model triggers a re-index.
- `SearchPersonalLibrary` merges keyword and vector hits with reciprocal-rank fusion. Scope filtering happens **inside** each query.
- **Indexer.** An application use case, `IndexPending(budget)`, returns the remaining count.
  - A thread owned by bootstrap runs it, waking on capture and at startup.
  - It never holds the connection lock while embedding.
  - Pending work is derived from state (chunks without a vector for the current model), so it resumes after a crash without a jobs table.
- **No model → keyword-only.** Settings shows "semantic search unavailable". `just link-models` links the project's `models/` folder for development. The model manager stays in M3.

**Step 3 — Scope change and forget (pulled forward from "After M4"):**
- `ChangeEntryScope`: the user can widen or narrow; the domain rule stays (only the user can widen).
- `ForgetSource`: **permanent erase** (owner decision).
  - One transaction removes the source, segments, chunks, FTS rows and vectors.
  - The audit event records only the id and time.
- **Contract test:** after forgetting, a canary string appears in no table and in no search result. Every later milestone extends this test to its own derived data.

**Step 4 — Lifecycle and safety:**
- **`Container::shutdown()`.** It stops the indexer, joins the model workers and closes the database. The Tauri host calls it on `RunEvent::Exit`. Proven by a test that shuts down mid-indexing.
- **Unsafe code.** The workspace lint goes from `forbid` to `deny`, and every crate except storage forbids unsafe at its root. One documented `unsafe` module registers sqlite-vec. `check-architecture.mjs` fails on `unsafe` anywhere else.
- **Dev/release separation.** `DevFileKeyStore` is compiled only with `debug_assertions`. Dev builds use their own settings file. The UI shows a "development library" banner.

**Step 5 — UI:** ⌘K search with highlighted hits that open the entry, plus "Forget" and "Change visibility" actions on an entry.

**Exit criteria:**
- A semantic query ("when did I feel stuck at work?") finds an entry that does not contain those words.
- After an entry's scope is narrowed with `ChangeEntryScope`, a narrower search never returns it (tested on a real change, not seeded rows).
- After `ForgetSource`, the canary is gone from every table, the FTS index and the vector index.
- Quitting the app while indexing does not crash.
- Search still works (keyword-only) with no embedding model installed.

---

### M3 — Talk to your journal (local model) (about 1.5 weeks) — ✅ built 2026-11-16 (branch `m3-agent`)

> **Owner decisions (start of M3):**
> - **Agent location.** Questions are asked on the **My Agent** page, as separate conversations, never journal entries.
> - **Scope.** Private agent chat may read *Private Only* entries, because answers stay on the Mac. "Private Only" still means never used in drafts or anything meant to be shared.
> - **French.** The agent says *tu* and uses masculine agreement. Both are settings.
>
> **Result:**
> - **Tests:** 93 Rust tests and 12 frontend tests pass under `just check`.
> - **Exit demo on the real models** (`real_models_answer_a_decision_question_with_the_right_citation`):
>   - Setup: 10 entries over several days, then "Qu'ai-je décidé pour le poste à Lyon ?".
>   - Answer: streamed in French with *tu*, stating the decision and citing the decision entry.
>   - Speed: time to first token about 1.3 s.
> - **Journal eval** (`evals/journal-v1/RESULTS.md`, 154 entries / 50 questions / 10 injection cases):
>   - Retrieval recall@5: meaning 0.81, fused 0.75, keyword 0.47.
>   - Injection resisted 9–10 of 10, and all 10 answers contain the right content.
>   - Memory: 3.5 GB resident with both models.
> - **Built:**
>   - Chat adapter: minijinja chat templates, streaming, stop.
>   - ChatHost: lazy load, 10-minute idle unload, indexing yields while an answer streams.
>   - Model manager: verify once via `manifest.json`, explicit HTTPS downloads with progress.
>   - Conversations: stored apart from the journal; forgetting an entry erases the answers built on it.
>   - Persona settings.
> - **Changed by the eval:**
>   - Keyword search now matches any term, ranked by BM25, with stopwords removed. It previously required every word: hit@1 0.04 on questions.
>   - Fusion weights keyword ranks at 0.3.
>   - The answer language is detected and stated explicitly.
>   - The rules are restated after the journal data (sandwich defence).
> - **Verified in the built app:** 0 network sockets; bge-m3 hashed once and recorded in `manifest.json`; a normal quit leaves no crash report.
> - **Known gaps:**
>   - Fusion is slightly below meaning-only on paraphrased questions.
>   - Bracketed "notes to the assistant" are sometimes followed (i05). Stronger defences are needed before importing third-party documents.
>   - "Wi-Fi off" was not toggled by hand. The app makes no network calls except explicit model downloads; verified by socket check.
>   - Not exercised by hand: typing in My Agent in the running app.


**Goal:** the first "personal AI" moment. The Today screen can answer questions using your own entries, fully offline.

- `InferenceModel` port with `generate` and `stream`. llama.cpp adapter from S1, streamed to React through a Tauri `Channel`.
- **Model manager:**
  - The Settings → Models page lists recommended models (size, licence, RAM need).
  - Downloads are explicit, user-initiated, with progress and a checksum check (Privacy §7).
  - Models are stored in the models folder.
- First-launch onboarding gets its "download your model" step.
- `QueryPersonalAgent` (minimal version):
  1. Resolve the allowed scopes.
  2. Retrieve evidence (FTS + vector, merged).
  3. Build the prompt.
  4. Stream the answer.
  5. Return the **evidence IDs** with the answer.
- UI: assistant replies show "Based on: 3 entries" chips that open the source entries.
- Prompt-injection baseline: imported and journal text is wrapped as data with clear delimiters, plus a first test set of malicious entries (Privacy §10).
- ~~Durable `jobs` table~~ moved to M4 (2026-11-16 review): M2's state-derived indexing already resumes after a crash.
- Agent questions and answers are stored as a **separate conversation**, never as journal segments (owner decision 2026-11-16).

**Exit criteria (the first demo):**

- Wi-Fi off. Write 10 entries over a few "days", ask "What did I decide about X?", and get a streamed answer citing the right entries.
- Time to first token and memory use are logged and within the S1 budget.
- Killing the app mid-indexing and relaunching resumes indexing.

---

### Recovery and export — ✅ done 2026-11-16 (branch `recovery-export`; closes Roadmap Phase 0)

- **Recovery code.** The 256-bit library key in Crockford base32 with a checksum: 55 characters in groups of five, forgiving of case, spaces and look-alike letters.
  - Shown only while the library is open, behind an explanation, and audited.
  - A lost or wrong key now shows the library as **locked** (no longer just "unavailable"). The user types the code, it is **proven against the library before it replaces any key**, and the app restarts unlocked.
- **Export.** Journal days as Markdown (exactly as written), `journal.json` with ids, times and scopes, and agent conversations as Markdown and JSON with answers marked AI-generated.
  - Written to a new folder in Downloads (0700 folder, 0600 files) with a README saying it is not encrypted. Never overwrites an earlier export. Audited.
- **Tests:** the full lost-key story (locked, wrong code rejected and nothing saved, typo caught, right code restores, entries back) and an export test covering contents and permissions.
- **Not verified by hand:** the dialogs in the running app.

### M4 — First memory candidates + review (about 2 weeks) — ✅ built 2026-11-16 (branch `m4-memory`; start of Roadmap Phase 1)

> **Result:**
> - **Tests:** 113 Rust tests and 13 frontend tests pass under `just check`.
> - **Exit demo on the real models** (`real_models_turn_a_week_into_reviewed_memories`):
>   - Setup: 5 entries (French and English), then "Read now".
>   - Reading took 35 s (about 7 s per entry). It proposed 10 memories and every quote was found verbatim in its entry.
>   - An approved memory is given to the agent as `[M1]`.
>   - A rejected proposal is not proposed again after another run.
> - **Extractor smoke test** (`memory_smoke`, first 10 dataset entries, prompt `memories-v3`):
>   - 27 proposals kept, 0 dropped.
>   - v1 wrote statements about other people and the cat. v2 used the first person ("Je décide…") and skipped English entries. v3 fixed both.
> - **Built:**
>   - Domain: 11 memory kinds; candidates and claims with verbatim evidence spans; `locate_quote`, which tolerates spacing and apostrophe differences only.
>   - Storage: migration 0003, with consolidation jobs per (source, extractor version) that resume after a crash.
>   - Use cases: consolidate, approve (new, same as, or updates), reject, and forget.
>   - Duplicates are found by fingerprint, and near-rejected ideas by embedding (≥ 0.88). A proposal ≥ 0.85 similar to a memory asks the user whether it is the same, changed, or unrelated.
>   - Forgetting an entry erases the memories derived from it, and the answers that used them.
>   - Background consolidator thread: it starts 90 s after launch when the chat model is installed, or on "Read now". It processes one entry at a time, waits while an answer streams, and stops on quit.
>   - UI: Library → Review (approve, edit or reject, with the quote and a link to its day) and Memories (kind filter, "show replaced", forget). There is a status card, and `[Mn]` citations plus "Using N confirmed memories" chips in My Agent.
> - **Known gaps:**
>   - The 4B model sometimes credits another person's action to the user ("Grades essays" was Thomas). It sometimes answers in the wrong language (French statement for an English entry), or picks a weak quote. Review catches these. The extraction eval (`evals/journal-v1/MEMORY-RESULTS.md`) measured about 18% wrong proposals, so auto-approval is not justified. Prompt v4 fixed the language (22% → 0%). Prompt v6 (who/status fields before the statement, check shown as a flag) brought wrong proposals to 9–12% in blind grading; review stays mandatory.
>   - In the exit demo, the agent got the approved memory but cited the entry instead of `[M1]`.
>   - Not exercised by hand: the review and memories screens in the running app.


**Goal:** the app proposes memories from your journal, and you stay in control of what it learns.

- `ConsolidationJob` on the durable queue: extract typed candidates (fact, experience, opinion, decision, ...) with an evidence span, using the local model with a structured-output (JSON grammar) prompt.
- Deduplication against existing claims (embedding similarity plus a threshold) and basic conflict flagging. Earlier versions are kept, never overwritten (ADR-0002).
- Tables: `memory_candidates`, `memory_claims`, `claim_evidence`, `consolidation_jobs`.
- Domain rules, unit tested:
  - Interpretations stay hypotheses.
  - Rejected candidates are never re-promoted silently.
  - Consequential claims need explicit approval.
- UI:
  - **Memory review queue** (Mail App layout): approve, edit or reject, with the evidence quote and source link.
  - **Personal Library → Memories** table with filters.
  - Consolidation status card ("12 candidates waiting, last run 08:14").
- Triggers: a manual "Consolidate now" button ("Read now" in the app), plus on app launch for pending work. An idle-time trigger can come later.

**Exit criteria:**

- From a week of sample journal entries, the app proposes candidates that each link to their exact source text.
- Approving a candidate makes it usable in M3 answers.
- Rejecting one keeps it rejected after re-running consolidation.

---

### After M4 (outline only)

| Next | Roadmap | Main kit references |
| --- | --- | --- |
| File import (PDF, Markdown, text) with authorship review | Phase 1 | File Manager, Tables |
| Guided interviews | Phase 1 | AI Chat |
| Voice notes with whisper.cpp | Phase 1 | Chat composer |
| Daily digest | Phase 1 | Stat Cards, Event Calendar |
| Export and delete (source → derived data invalidation) | Phase 0/1 (MVP must-have) | Modal Dialogs, Form Layouts |
| Style Studio | Phase 2 | Notes App, Tabs, Form Layouts |
| My Agent + drafts | Phase 3 | AI Chat + editor |
| Evaluation harness + optional MLX LoRA | Phase 4 | Charts |

> **Export and delete** is an MVP must-have. Pull it forward if M4 slips, because deletion is much harder to retrofit once derived data (embeddings, candidates) exists. Design the `ForgetSource` invalidation path in M2–M4 even if its UI comes later.

---

## 5. Testing strategy for the first steps

| Layer | What | When |
| --- | --- | --- |
| Domain unit tests | Scope precedence, authorship, claim states, temporal rules | From M1, written with the code |
| Contract tests | One test suite per port, run against the fake **and** the real adapter | From M1 |
| Integration | Tauri command → use case → SQLCipher → back, in a temp data folder | From M1 |
| Privacy tests | Scope leakage in search and agent answers, injection set | From M2/M3 |
| Recovery tests | Kill during a job, then resume; unplug the external data folder | From M3 |
| Performance log | TTFT, tok/s, peak memory, index time, on the M4 | Every milestone demo |
| UI | Vitest + Testing Library for feature components; manual click-through checklist per milestone | From M0 |

---

## 6. Risks and mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| SQLCipher + sqlite-vec don't combine cleanly | Encryption-at-rest or vector search blocked | Spike S2 first. Fallback: separate encrypted file for vectors, or an in-memory index rebuilt at unlock. |
| `llama-cpp-2` lags llama.cpp or is unstable | Inference blocked | Spike S1 compares it with a `llama-server` sidecar over a Unix socket. Keep it behind the `InferenceModel` port so either works. |
| 24 GB unified memory shared by LLM + embeddings + app | Slow or crashing on a laptop | Budget from S1. Load models lazily, unload the embedder when idle, use one model at a time during consolidation. |
| Kit blocks assume Next.js or remote assets | Broken UI or network calls | Port checklist (§3.2), strict CSP, and a network check of the built app at each milestone (there is no CI). |
| Kit licence vs future open-sourcing | Legal | Keep the code private. Kit code lives only under `components/kit/`, so it is easy to swap out. |
| Scope creep into Style Studio / LoRA too early | Foundation never finishes | Milestone exit criteria are the gate. Training stays out until Phase 4. |
| Extraction quality of a small local model | Noisy memory candidates | Everything stays reviewable. Measure precision on a fictional sample journal (Evaluation §5) before tuning. |

---

## 7. Open questions for you

1. **Licence tier:** Pro ($79, just you) or Team ($199) if anyone else will touch the UI?
2. **App name** (needed for the bundle ID, data folder and Keychain service name). Decided: **Keeper of Light AI**. The bundle ID stays `com.personalai.desktop`, so the data folder and Keychain entries of existing installs do not move.
3. **Data folder default:** internal disk (`~/Library/Application Support/...`), or let the user pick an external SSD at first launch? The architecture already requires handling a disconnected volume.
4. **Minimum macOS version and hardware:** M-series only (recommended), and what minimum RAM?
5. **Sample data:** shall we write a fictional "sample journal" (2–3 weeks of entries) now, to use for demos and the evaluation in [Evaluation](EVALUATION.md)?

---

## 8. Immediate next actions

1. Buy or confirm the Shadcn UI Kit licence and create a registry API key. The spike showed the planned screen blocks are paid-only.
2. ~~Create a Git repository.~~ Done 2026-11-16: private GitHub repo, no CI.
3. ~~Run spikes S1, S2 and S3.~~ Done 2026-11-15; reports are in `spikes/*/REPORT.md`.
4. ~~Write ADR-0003/0004/0005.~~ Done.
5. ~~Start M0.~~ Done 2026-11-16.
6. ~~Start M1.~~ Done 2026-11-16.
7. Start **M2** (Search your own journal).

## Related documents

- [README](../README.md)
- [Product specification](PRODUCT_SPEC.md)
- [Architecture](ARCHITECTURE.md)
- [Privacy and security](PRIVACY_AND_SECURITY.md)
- [Roadmap](ROADMAP.md)
- [User journeys](USER_JOURNEYS.md)
- [Evaluation](EVALUATION.md)
- [ADR-0001: Hexagonal architecture](adr/0001-hexagonal-architecture.md)
- [ADR-0002: Memory consolidation](adr/0002-memory-consolidation.md)
