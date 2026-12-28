# ADR 0018: Third-party plugins, one repository each

- **Status:** Accepted (owner answers 2026-11-29). Host implemented 2026-11-29 (see the last section).
- **Date:** 2026-11-29
- **Decision owners:** Product and engineering
- **Related:** [ADR 0001](0001-hexagonal-architecture.md) (ports), ADR 0011 (plugin store), [ADR 0014](0014-local-updates.md) (signed archives), [ADR 0015](0015-web-search-plugin.md) and ADR 0016 (network and untrusted text), [Privacy](../PRIVACY_AND_SECURITY.md)

## Context

The owner wants other people to write plugins, each in its own repository and downloaded on its own.

Today a "plugin" is compiled into the app: its Rust adapter is a crate in this workspace, its screen is a React feature, and the store (`features/plugins/catalog.ts`) only shows or hides a page that already ships. Nobody outside this repository can add one, and every plugin has the full power of the app: the library, the model, the disk and the network.

Third-party code next to a private journal is the main risk of this change. A plugin that can read entries and also reach the network can leak them, whatever its author intends.

## Decision

### 1. A plugin is a signed package, not code in the app

A plugin is a `.kolplugin` archive (zip) built from its own repository and published as a release asset:

```
plugin.json        manifest: id, name, version, author, api version, permissions, entry points
ui/                a web bundle (HTML, JS, CSS) for its page
logic.wasm         optional: background logic compiled to WebAssembly
data/              optional: static files (question sets, prompts)
icon.svg
```

- **No native code.** No dylibs, no executables, no Node. UI runs in a sandboxed iframe; logic runs in WebAssembly (the wasmi interpreter) with no WASI filesystem or sockets.
- **Signed** with the author's minisign key, as our own updates are (ADR 0014). The app pins the key on first install and refuses an update signed with another key.

### 2. Everything goes through a versioned host API, gated by permissions

The plugin reaches the app only through `window.keeper` (UI) and host imports (WASM), both generated from one schema (`keeper-plugin-api`, versioned, `api: 1`). Each call is checked against the permissions in the manifest, which the owner approved at install:

| Permission | Grants |
|---|---|
| `storage` | The plugin's own key-value store and files, encrypted in the library, deleted with the plugin. |
| `journal.write` | Save entries (with `actual_author` set correctly, ADR 0008), attach audio. |
| `notes.write` | Keep copies of notes from another app, which My Agent can search ([ADR 0022](0022-reference-notes.md)). The plugin can list and delete its own copies' paths, never read anything back. |
| `journal.read` | Search and read entries, **Private Only excluded unless the owner grants it separately**. |
| `samples.read` | Style samples whose scope allows it. |
| `model.chat`, `model.embed` | The local model, with the plugin's text fenced as untrusted data. |
| `network:<host>` | `fetch` to the listed hosts only, proxied by the app, logged (ids and host, never content). |
| `ui.sidebar` | A page under Plugins in the sidebar. |

**Rule: a plugin that can read private data cannot use the network.** `journal.read` or `samples.read` (with Private Only) and any `network:` in the same manifest is refused at install. A plugin that needs both splits into two, and data moves between them only through an owner action (copy, approve). This is the rule ADR 0015 and 0016 already follow.

Powerful native capabilities (driving Chrome, OAuth with a client secret, the microphone outside the composer) are **not** in API 1. They stay with first-party plugins until a later ADR.

### 3. One repository per plugin, a registry for the store

- **`keeper-plugin-sdk`**: the API types, a `create-keeper-plugin` template, a UI kit that follows the app's tokens (our own components, no Shadcn UI Kit premium code, whose licence forbids publishing it), a WASM guest crate, and a local dev server that runs a plugin against a mock host.
- **One repository per plugin**, built by CI into a signed `.kolplugin` on each release.
- **`keeper-plugins` registry**: a repository with an `index.json` (id, repo, latest version, archive URL, SHA-256, author key, permissions). The in-app store reads it **only when the owner opens the store**. Adding a plugin to the registry is a pull request that we review.
- **Install** from the store, from a GitHub repository URL, or from a local `.kolplugin` file. Updates are offered, never applied silently.

### 4. Our plugins move out in order of risk

1. **Save Wisdom**: questions plus `journal.write`. It fits API 1 as it is and becomes the reference plugin.
2. **Web search**: `network:<searxng host>` plus `model.chat`, no journal read (the owner pastes or approves evidence).
3. **LinkedIn**: needs OAuth; moves when the API has an owner-driven OAuth flow.
4. **Mail**: needs the Chrome driver; stays first-party (in the app) under API 1.

The core app keeps the host, the permission prompts, the sandbox and the store.

### 5. Audit

`plugin.install`, `plugin.update`, `plugin.remove`, `plugin.permission.grant`, and one `plugin.call` record per gated call with the plugin id and permission, never the content.

## Consequences

- Authors can build and ship plugins without our code or our licence-bound UI kit.
- The app gains a WebAssembly interpreter (wasmi, pure Rust, small) and an iframe host; the cost is paid only when a plugin runs.
- First-party plugins that need native powers keep living in this repository until the API grows.
- The "cannot read private data and use the network" rule will annoy some plugin ideas. That is the point.

## Owner's answers (2026-11-29)

1. **API 1 has both** the page (iframe) and background logic (WebAssembly). Both go through the same permission-checked host API.
2. **Anyone can be listed after review:** an author opens a pull request on the public registry, and we check the permissions and the code before listing.
3. **Repositories live under the owner's GitHub account** (`GabrielRw`), public: `keeper-plugin-sdk`, `keeper-plugins` (the registry) and one repository per plugin. This app's repository stays private.

## Plan

1. **Host, in this repository:** a `pai-adapters-plugins` crate (package reading, signature check, wasmtime runtime, permission gate behind an application port), the iframe host and `window.keeper` bridge in the desktop app, install / update / remove in the store, and the audit records.
2. **`keeper-plugin-sdk`:** API schema and TypeScript types, the WASM guest crate, the UI kit, the template and the mock host.
3. **Save Wisdom** moves to `keeper-plugin-save-wisdom`, built only with the SDK, as the reference plugin.
4. **`keeper-plugins`:** the registry, with its review checklist, and the store reading it.
5. Web search next. LinkedIn and Mail later, as §4 says.

## Implementation (2026-11-29): the host

- **Domain** (`pai_domain::plugin`): the manifest rules, permissions, the "private data or network, not both" rule, and `HostCall` with its size limits.
- **Application** (`pai_application::plugins`): `PluginDesk` (preview, install, update, remove, page files) and `PluginGate`, the only door into the app. An update must be signed with the pinned key and cannot go back a version. Install takes the SHA-256 the owner reviewed, so a different file cannot slip in. Logic cannot call logic.
- **`pai-adapters-plugins`**: `PluginFolder` reads `.kolplugin` archives. The format is a zip with the files, `SHA256SUMS` and `SHA256SUMS.minisig`; the signature is checked against the key in `plugin.json` before anything in the listing is trusted, and the listing must match the files exactly. It also enforces size limits and refuses links and paths that leave the folder. `WasmSandbox` runs logic in wasmi on its own thread, with a fuel budget, a 64 MB memory cap, at most 10,000 host calls per run, and no import except `keeper.call`. `codec` holds the JSON form of the API. The crate has no network dependency, and the architecture check enforces that.
- **Storage:** migration 0017 adds `plugins` (version, pinned key, granted permissions) and `plugin_data` (each plugin's key-value data, deleted with it).
- **Desktop:** plugin pages load from `kolplugin://<id>/…`, under a per-plugin CSP: only its own files, no network, frames or forms. They run in an `<iframe sandbox="allow-scripts">`, so they get an opaque origin. `/__keeper.js` provides `window.keeper`, and its calls travel by `postMessage` to the app. The app relays them with the id of the frame it opened, never an id the message names. The store installs from a `.kolplugin` file after showing the permissions, and installed plugins with a page appear under Plugins.
- **Example and tooling:** `crates/adapters-plugins/examples/hello-notes` (storage, journal, word count in WebAssembly) and the `pack_plugin` example (`keygen`, `pack`). Both move to `keeper-plugin-sdk`.
- **Dated writes (2026-12-01):** `journal.write` takes an optional `written_at` (Unix ms, UTC) for notes written elsewhere. The entry goes on that day, with today's UTC offset; a date in the future or before 1970 is refused, and the same text already on that day is not saved again (the call returns the existing entry's id). A dated write cannot carry a question. `plugins/google-keep-import` uses it to bring in a Google Takeout Keep export; its permissions are `journal.write` and `ui.sidebar` only.
- **Obsidian topics (2026-12-28):** `plugins/obsidian` reads a vault folder and lists the topics it comes back to, from tags, links and folders. The owner keeps, renames or rejects each one; only the kept ones are written, as one dated entry of plain sentences. Its permissions are `storage` (choices and excluded folders), `journal.write` and `ui.sidebar`. Two things tried with Qwen3.5-4B and dropped: model-written topic names (one of twelve was better, three were wrong), and note counts in the entry (the app then remembered "maintains notes on sourdough" instead of the interest).
- **Reference notes (2026-12-28):** `keeper.notes.save(notes, missing)`, `list()` and `delete(paths)`, behind `notes.write`. At most 100 notes per call and 100,000 characters per note. Obsidian 0.2.0 uses them. See [ADR 0022](0022-reference-notes.md).
- **Theme (2026-12-28):** a page opens with the app's light or dark theme, not the Mac's: `__keeper.js` sets `color-scheme` and `data-theme` on `<html>` from the page's address (`#theme=`), then follows changes sent as messages. A page that uses the CSS colours `Canvas` and `CanvasText` needs nothing else, but must load `__keeper.js` in `<head>`.
- **Audit fixes (2026-12-08):** `model.chat` sends the app's own system rules first, with the plugin's instructions and request fenced (`<plugin_instructions>`, `<plugin_request>`) and neutralised so they cannot close a fence (`pai_domain::plugin::plugin_chat_prompt`). One logic run may make at most 20 `model.chat` calls. A package whose paths differ only by case is refused, because a case-insensitive disk would write both to one file. A plugin frame that navigates away from its first page loses `window.keeper` until the owner reopens it: the frame keeps its window across navigations and a sandboxed page has no origin to check, so it could otherwise load another plugin's page under its own id.
- **Not yet:** `journal.read`, `samples.read`, `model.embed` and `network:` can be declared and granted but have no calls; a plugin's own icon is not shown; the registry and the SDK repositories don't exist yet; and `journal.write` stores the text as the owner's words, because the host can't tell whether the owner typed it.
