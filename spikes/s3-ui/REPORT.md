# Spike S3: Shadcn UI Kit inside Tauri + Vite

> **2026-11-30:** the kit items (`ai-chat1`, `bubble1`, `command1`, `ui/attachments.tsx`, `ui/prompt-input.tsx`, `ui/bubble.tsx`), the kit gallery page and `registry-probe/` were removed so the repository holds no Shadcn UI Kit code (ADR 0005 update). The findings below stand; the files they mention are gone.

> Date: 2026-11-15 · Machine: MacBook Air M4, macOS (Darwin 27) · Time-box: about 1 day

## Verdict

**GO.** Tauri v2 + Vite 8 + React 19 + Tailwind v4 + shadcn (radix-nova) + TanStack Router works well as the Personal AI desktop stack.

- `@shadcnuikit` registry items install through the shadcn CLI and render unchanged in Vite.
- The app runs under a strict CSP (`default-src 'self'`, no remote `connect-src`) in light and dark mode.
- The app made **no network requests** while it was running.
- tauri-specta `2.0.0-rc.29` generates working TypeScript bindings with Tauri 2.12.

Two caveats:

1. **Without a licence, the blocks we actually need are locked.** These include `sidebar-layout`, `dashboard-shell*`, `onboarding-screen*`, `welcome-card*`, `chat-ui*` and `chat-bubble*`. The free tier gives `ai-chat1`, `bubble*`, `command*` and most single components. For the locked blocks I used official shadcn blocks and primitives instead.
2. **The CSP needs `style-src 'unsafe-inline'`,** plus Tauri's `dangerousDisableAssetCspModification: ["style-src"]`. Without it, Radix and sonner fail because they inject `<style>` tags at runtime. Scripts stay at `'self'` only.

## Exact versions

| Piece | Version |
| --- | --- |
| tauri (crate) | 2.12.5 (tauri-build 2.7.4, wry 0.57.2) |
| @tauri-apps/cli | 2.12.4 |
| @tauri-apps/api | 2.12.4 |
| create-tauri-app | 4.7.5 (template `react-ts`) |
| react / react-dom | 19.3.1 |
| vite | 8.3.8 (@vitejs/plugin-react 6.3.0) |
| typescript | 6.0.3 |
| tailwindcss / @tailwindcss/vite | 4.3.5 / 4.3.5 |
| shadcn CLI | 4.23.0 (style `radix-nova`, base `radix`, radix-ui 1.8.1, cmdk 1.1.1) |
| @tanstack/react-router | 1.170.46 |
| @tanstack/router-plugin / router-cli | 1.169.0 / 1.168.0 |
| tauri-specta | **=2.0.0-rc.29** (with specta =2.0.0-rc.28, specta-typescript =0.0.15) |
| lucide-react | 0.577.0 (the kit pins `lucide-react@0`; see Gotchas) |
| Font | @fontsource-variable/geist 5.3.0 (bundled woff2) |
| Rust / Node / pnpm | 1.99.1 / 24.19.0 / 10.18.3 |

## Kit registry: what works without a token

The registry index at `https://shadcnuikit.com/r/registry.json` is **public**. It lists 1,228 items: 661 blocks and 567 components.

I fetched every `/r/<name>.json` with no `Authorization` header. Results are in `registry-probe/status.txt`, and the index is in `registry-probe/registry.json`.

| | HTTP 200 (free) | HTTP 401 (needs licence) |
| --- | --- | --- |
| Blocks (661) | **31** | **630** |
| Components (567) | **562** | **5** (`command9`, `file-upload6/7/9`, `sheet8`) |
| Total | 593 | 635 |

I saw no 403s. Locked items return `401 {"error":"Authentication error!", ...}`.

**Free blocks (all 31):**

- `ai-chat1`
- `dashboard-modal12`
- `date-picker-example1`–`4`
- `faq1`
- `hero1`
- `how-it-works9`
- `newsletter1`, `newsletter3`
- `review-card4`–`13`
- `signin-form1`
- `stat-card1`
- `tables1`–`7`
- `todo-app1`

Free component families include `bubble1–7`, `command1–8`, `empty1–8`, `avatar*`, `badge*`, `button*`, `input*`, `tabs*`, `stepper*`, `spinner*`, `code-block*`, `attachment*`, `scroll-area*`, `toast*` and others.

**Installed through the CLI and rendered in the app** (see the Kit gallery route and screenshots 06/07):

- `@shadcnuikit/ai-chat1`: a full AI chat page with history sidebar, model menu, and prompt input with attachments. It pulled in `ui/prompt-input.tsx`, `ui/attachments.tsx`, `ai@7`, `nanoid`, `sonner`.
- `@shadcnuikit/bubble1`: adds `ui/bubble.tsx`. I used it for the Today journal.
- `@shadcnuikit/command1`

**These returned 401 through the CLI** (output in `registry-probe/cli-locked-output.txt`):

- `@shadcnuikit/sidebar-layout`
- `@shadcnuikit/dashboard-shell1`
- `@shadcnuikit/onboarding-screen1`
- `@shadcnuikit/chat-ui1`

The probe also found these locked (401), all of which plan §3.3 relies on:

| Family | Locked items |
| --- | --- |
| `dashboard-shell` | all 9 |
| `onboarding-screen` | all 10 |
| `welcome-card` | all 3 |
| `chat-ui` | all 10 |
| `chat-bubble` | all 4 |
| `ai-chat` | 20 of 21 (`ai-chat1` is free) |
| `mail-app` | all 8 |
| `event-calendar` | all 4 |
| `empty-state` | all 22 |
| `form-layout` | all 22 |
| `stat-card` | 32 of 33 |
| `theme-switcher` | all 3 |
| `kanban-board` | all |
| `chart` | all 70 |

**The paid tier mainly unlocks blocks** (630 of 661); almost all components are already free.

**Substitutes used:**

| Needed | Used instead |
| --- | --- |
| Sidebar layout / dashboard shell | official `sidebar-07` (collapsible="icon") |
| Onboarding / welcome blocks | `card` + `progress` + `badge` + `button` |
| Chat UI | kit `bubble` (free) + `textarea` + `scroll-area` + `avatar` + `badge` |
| Command palette | official `command` (CommandDialog) |

### CLI gotcha with the token placeholder

With `"Authorization": "Bearer ${REGISTRY_TOKEN}"` in `components.json` and the variable **unset**, the shadcn CLI refuses **every** `@shadcnuikit/*` item before making a request, free items included. The error is: `Registry "@shadcnuikit" requires the following environment variables: REGISTRY_TOKEN`.

The server ignores a non-empty dummy bearer for free items (still 200). So the workaround is `REGISTRY_TOKEN=no-token-placeholder pnpm dlx shadcn@latest add @shadcnuikit/ai-chat1`. This is a placeholder, not a credential. Free items install; locked ones get the 401 above.

## Final CSP (`src-tauri/tauri.conf.json` → `app.security`)

**Production (`csp`):**

```
default-src 'self';
script-src 'self';
style-src 'self' 'unsafe-inline';
img-src 'self' asset: http://asset.localhost blob:;
font-src 'self';
connect-src ipc: http://ipc.localhost;
media-src 'self';
worker-src 'none';
object-src 'none';
base-uri 'none';
form-action 'none';
frame-src 'none';
frame-ancestors 'none'
```

**Dev only (`devCsp`):** the same, with two changes:

- `connect-src ipc: http://ipc.localhost ws://localhost:1420 http://localhost:1420` (Vite HMR)
- `script-src 'self' 'unsafe-inline'` (the React Refresh preamble is inline)

I tested `tauri dev` with this CSP and it renders, including IPC.

**Related settings:**

- `"dangerousDisableAssetCspModification": ["style-src"]`. Tauri normally adds hashes/nonces to `style-src`. When a hash or nonce is present, browsers ignore `'unsafe-inline'`, so the runtime `<style>` injections from react-remove-scroll (Radix dialogs) and sonner would be blocked. Script hashing stays on.
- `build.assetsInlineLimit: 0` in `vite.config.ts`, so that no `data:` URIs are needed and `img-src` stays without `data:`.
- The theme bootstrap is `public/theme-init.js`, an external file rather than an inline script, so it fits `script-src 'self'`.

**Evidence:**

- I ran the same `dist/` under a fully strict `style-src 'self'` in a browser. It logged `Applying inline style violates ... 'style-src 'self''`, which is why `'unsafe-inline'` for styles is needed.
- With the final CSP, all routes, the ⌘K palette and the theme switch work with zero CSP violations.
- `strings` on the built binary shows the CSP embedded as configured.

## Offline / network check

- **Static check:** the only absolute URLs in `dist/` are XML namespaces, React error-doc strings, and TanStack Router's `http://localhost` origin fallback (unused).
  - The one real remote URL came from the kit: `ai-chat1` used an avatar at `https://i.pravatar.cc/80?img=12`. I replaced it with a local `src/assets/avatar-you.svg`, marked with a port-fix comment.
  - Fonts are Geist woff2 files bundled from `@fontsource-variable/geist`. Icons are lucide, tree-shaken into the JS.
- **Runtime check:** I ran the built debug app (`Personal AI S3.app`) while it walked eight route/theme combinations, about 25 s.
  - I sampled `lsof -nP -i` six times on the app PID and its three WebKit helpers (WebContent, Networking, GPU). There were **0 sockets** in every sample.
  - `nettop -P -L 1` for the same PIDs showed **no flows**.
  - In the browser pane check, `performance.getEntriesByType('resource')` listed only the local origin, and `document.fonts` showed `Geist Variable` loaded.
- **Result:** no network activity at runtime.

## IPC: tauri-specta

- `#[tauri::command] #[specta::specta] fn app_info(app) -> Result<AppInfo, String>` returns name, version, Tauri version, OS/arch and `app_data_dir`.
- Bindings are written to `src/lib/ipc/bindings.ts`. The export runs at startup in debug builds, and from `cargo test --lib export_bindings` (no app launch needed).
- React calls `commands.appInfo()` on the Settings page. Screenshot 05 shows real values: `Personal AI S3 0.1.0`, Tauri `2.12.5`, `macos / aarch64`, and `~/Library/Application Support/com.personalai.s3spike`.
- **It works with Tauri v2.** Pin with `=`: `tauri-specta = "=2.0.0-rc.29"`, `specta = "=2.0.0-rc.28"`, `specta-typescript = "=0.0.15"`. It is still an RC, as it has been for a long time.
  - Fallback if it ever breaks: `taurpc`, or hand-written `invoke` wrappers checked by `ts-rs`-generated types.
- `cargo clippy` is clean, and `pnpm build` (`tsr generate && tsc && vite build`) typechecks clean.

## Next.js → Vite port checklist

Fixes I actually needed are marked ✅. The rest would be needed for kit templates.

- ✅ **`"use client"`**: deleted from 13 files (CLI-installed kit and shadcn files). It is harmless but noisy.
- ✅ **Remote images**: `ai-chat1` hot-links `i.pravatar.cc`. Replace with local assets; the CSP blocks it anyway.
- ✅ **`next-themes`**: the shadcn `sonner.tsx` imports `useTheme` from `next-themes`, which the CLI installs as a dependency. I pointed it at our own `src/lib/theme.tsx`, which writes `class="dark"` on `<html>`, persists to localStorage, and follows the OS in system mode. Then I removed `next-themes`.
- ✅ **`app/layout.tsx` providers**: the CLI prints Next-style instructions ("wrap your app with TooltipProvider in app/layout.tsx"). In this app they go in `src/routes/__root.tsx`.
- ✅ **TS target**: kit code uses `String.replaceAll` and `Array.at`, so `tsconfig` needs `lib: ES2022` (the Tauri template ships ES2020).
- **`next/link`** → TanStack `<Link to>`. The sidebar uses `SidebarMenuButton asChild` + `<Link>`. No kit item I installed used `next/link`, but templates will.
- **`next/image`** → `<img>` with an imported local asset. Keep `assetsInlineLimit: 0` if the CSP excludes `data:`.
- **`next/font`** → `@fontsource-variable/*` import in CSS. `shadcn init` already does this for Geist in Vite mode.
- **Server actions, route handlers, `fetch('/api/...')`** → Tauri commands via tauri-specta (+ TanStack Query in M1). `ai-chat1` depends on the Vercel `ai@7` package for **types only** (`FileUIPart`); none of its runtime networking is used. Kit templates that use `useChat`/`streamText` need a custom transport over Tauri IPC/events.
- **`usePathname`/`useRouter`** → `useRouterState({ select: s => s.location.pathname })` / `useNavigate()`.
- **Next metadata / `generateMetadata`** → `<title>` in `index.html`, or TanStack `head`.
- **Full-page kit blocks**: `ai-chat1` has its own `SidebarProvider` and a `position: fixed` sidebar. Inside our shell it overlays the app sidebar (screenshots 06/07). Kit blocks are "page" layouts and need to be taken apart into content pieces, not nested.

## Gotchas found

1. **shadcn 4.x `CommandDialog` no longer wraps children in `<Command>`.** The old pattern (`<CommandDialog><CommandInput/>…`) crashes with `Cannot read properties of undefined (reading 'subscribe')`. Wrap in `<Command>` yourself.
2. **`useEffect(() => el.scrollIntoView())` crashes on unmount** in current WebKit/Chromium, because `scrollIntoView` now returns a Promise and React treats it as the cleanup function (`destroy_ is not a function`). Always use a block body in effects. It only showed up in the production build.
3. **`tsc` before `vite build` fails** on a fresh checkout because `routeTree.gen.ts` doesn't exist yet. Fixed with `@tanstack/router-cli`: `"build": "tsr generate && tsc && vite build"`.
4. **TypeScript 6 deprecates `baseUrl`.** Use `paths` alone: `"@/*": ["./src/*"]`.
5. **The kit pins `lucide-react@0`.** Installing `ai-chat1` downgraded lucide from 1.73 to 0.577 and wrote `"lucide-react": "0"` into `package.json`. Pin it explicitly in the real repo, and check icon names if we move back to 1.x.
6. **Overwrite prompts.** Kit items list `registryDependencies` such as `avatar`, `command` and `sidebar`. The CLI prompts to overwrite existing `ui/*` files. Use `yes n |` or `--overwrite` deliberately. The dependencies resolve from the official registry in our style, so declining was fine.
7. **The token placeholder blocks free items** (see above).
8. **`shadcn` becomes a runtime dependency** because `index.css` imports `shadcn/tailwind.css`. This is fine; it only matters at build time.
9. **`screencapture` needs Screen Recording permission,** which the agent shell doesn't have ("could not create image from window/display"). I added a spike-only Cargo feature `snapshot` that drives routes and saves `WKWebView takeSnapshot` PNGs (`src-tauri/src/snapshot.rs`). It is off by default.
10. **Hash history** (`createHashHistory`) avoids any need for SPA fallback rewriting in the Tauri asset protocol.

## Screenshots (native Tauri WKWebView, built debug app, 1200×800 @2x)

All files are in `/Volumes/Crucial X9/Development/Personal AI/spikes/s3-ui/screenshots/`.

| File | Shows |
| --- | --- |
| `01-welcome-light.png` | Onboarding, step 1 |
| `08-welcome-dark.png` | Onboarding, dark |
| `02-today-light.png` | Today journal with Private Only / Shareable badges, composer |
| `03-today-dark.png` | Today journal, dark |
| `04-library-dark.png` | Library tabs (Sources / Memories) |
| `05-settings-app-info-light.png` | Theme switch + `app_info` from Rust via tauri-specta |

The dark strip at the bottom of each image is a snapshot artefact: the WKWebView snapshot covers the full 800-pt frame, including the area under the title bar. It is not a layout bug.

The ⌘K palette was checked interactively in the browser pane against the same build and CSP: it opens, filters, navigates and switches theme. It is not in the native snapshots.

## What's built

All code is in `app/`.

- **`src/routes/`**: TanStack file routes.
  - `__root` holds the providers.
  - `index` redirects to `/welcome` or `/today`.
  - `welcome` is a five-step onboarding.
  - `_shell` is the layout with the collapsible sidebar, header and ⌘K palette. Under it: `today`, `library`, `style-studio`, `agent`, `settings`, and `kit` (the gallery of free kit items).
- **`src/components/`**:
  - `app-sidebar.tsx`, adapted from `sidebar-07`.
  - `command-palette.tsx`: go-to, actions and theme.
  - `theme-toggle.tsx`.
  - `ui/*`: shadcn and kit primitives.
  - `ai-chat1.tsx`, `bubble1.tsx`, `command1.tsx`: kit items.
- **`src/lib/theme.tsx`**: light/dark/system theme, persisted in localStorage (`personal-ai.theme`).
- **`src/data/placeholder.ts`**: local placeholder data only.
- **`src-tauri/src/lib.rs`**: the `app_info` command and the tauri-specta builder/export.
- **`registry-probe/`**: the registry index, per-item HTTP status, and CLI outputs.

## How to run

```sh
cd "spikes/s3-ui/app"
pnpm install
pnpm tauri dev                         # dev (Vite on :1420)
pnpm build                             # typecheck + frontend build
pnpm tauri build --debug --bundles app # → src-tauri/target/debug/bundle/macos/Personal AI S3.app
(cd src-tauri && cargo test --lib export_bindings)   # regenerate src/lib/ipc/bindings.ts

# Re-take screenshots (spike-only feature):
pnpm tauri build --debug --bundles app --features snapshot
S3_SNAPSHOT_DIR="$PWD/../screenshots" "src-tauri/target/debug/bundle/macos/Personal AI S3.app/Contents/MacOS/personal-ai-s3"

# Add a free kit item (placeholder value; a real key goes in .env, which is gitignored):
REGISTRY_TOKEN=no-token-placeholder pnpm dlx shadcn@latest add @shadcnuikit/<name>
```

## Open items / blockers

- **No blocker** for the stack.
- The real kit blocks for shell, onboarding and chat could not be evaluated without a licence. Once a licence and `REGISTRY_TOKEN` exist, re-run `add @shadcnuikit/sidebar-layout dashboard-shell1 onboarding-screen1 chat-ui1` and check for remote images or fonts in those files.
- I have not yet verified how those paid blocks behave under the CSP.
