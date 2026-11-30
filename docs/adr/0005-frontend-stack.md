# ADR 0005 — Frontend Stack and Design System Integration

- **Status:** Accepted; the Shadcn UI Kit part is superseded (2026-11-30, see the update at the end)
- **Date:** 2026-11-15
- **Evidence:** [Spike S3 report](../../spikes/s3-ui/REPORT.md)

## Context

The desktop UI runs inside Tauri, offline, under a strict CSP.

The chosen design system is [Shadcn UI Kit](https://shadcnuikit.com/). Its full templates are Next.js projects, while its components and blocks are delivered through a shadcn CLI registry.

## Decision

### Stack (versions as tested)

| Layer | Choice |
| --- | --- |
| Desktop host | Tauri 2.12 (`tauri` 2.12.5, `@tauri-apps/cli` 2.12.4) |
| Build | Vite 8 + TypeScript 6 (not Next.js) |
| UI | React 19.3 |
| Styling | Tailwind CSS 4.3 (`@tailwindcss/vite`), theme as CSS variables |
| Components | shadcn CLI 4.x + the `@shadcnuikit` registry |
| Routing | TanStack Router (file-based routes, plugin + `tsr generate`) |
| Typed IPC | tauri-specta `=2.0.0-rc.29` / specta `=2.0.0-rc.28` / specta-typescript `=0.0.15`, pinned exactly because these are RCs. Fallback: `taurpc`, or `ts-rs` with hand-written invoke wrappers. |
| Icons / font | lucide-react, bundled; Geist via `@fontsource-variable/geist`, bundled |

### Using the kit

- **Install components and blocks through the registry** (`@shadcnuikit/<name>`). Do not copy the Next.js templates; use them only as visual reference.
- Kit code lives in `src/components/kit/`, separate from the shadcn primitives in `components/ui/`. This keeps it easy to replace if licensing ever requires it.
- **Licence finding:**
  - Without a token, 562 of 567 kit *components* are free, but only 31 of 661 *blocks* are.
  - The blocks this plan relies on are all paid: dashboard shell, onboarding, chat UI, mail app, event calendar, empty state and form layout.
  - **A Pro licence is needed for the planned screens.** Until then, official shadcn blocks (e.g. `sidebar-07`) stand in.
- The shadcn CLI refuses even free `@shadcnuikit` items when `REGISTRY_TOKEN` is unset. Always define it (the real key in `.env`, never committed).
- After every kit install:
  - Check for remote assets (one free block shipped an `i.pravatar.cc` avatar).
  - Remove `"use client"` and any `next-themes` imports.
  - Watch for the CLI downgrading `lucide-react` or overwriting `ui/*` files.

### Content Security Policy (production)

```text
default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline';
img-src 'self' asset: http://asset.localhost blob:; font-src 'self';
connect-src ipc: http://ipc.localhost; media-src 'self'; worker-src 'none';
object-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none';
frame-ancestors 'none'
```

- `style-src 'unsafe-inline'` is required because Radix and sonner inject `<style>` tags. It also needs `dangerousDisableAssetCspModification: ["style-src"]`; otherwise Tauri adds hashes and browsers then ignore `'unsafe-inline'`.
- Scripts stay `'self'` only. The theme bootstrap is an external file, not an inline script.
- The dev CSP (`devCsp`) additionally allows the Vite dev server: `ws://localhost:1420` and `http://localhost:1420`.
- **Verified:** the built app made **zero network connections** at runtime.

## Consequences

- No SSR, server actions or Next routing. Every data access goes through Tauri commands wrapped in TanStack Query, as the architecture requires.
- Next.js template pages need porting:
  - `next/link` → TanStack `<Link>`; `next/image` → `<img>`; `next/font` → a bundled font package.
  - `usePathname`/`useRouter` → TanStack equivalents.
  - Server actions and `fetch('/api')` → Tauri commands.
  - Full-page kit blocks that bring their own sidebar must be split into content pieces.
- Known pitfalls to remember:
  - shadcn 4.x `CommandDialog` needs an explicit `<Command>` wrapper.
  - Effects must not implicitly return `scrollIntoView()`, which now returns a Promise; use a block body.
  - The build runs `tsr generate` before `tsc`.
- The paid blocks still need a CSP and offline check once the licence and token exist.

## Update (2026-11-30): no Shadcn UI Kit code

The owner wants the app's source public. The kit's licence forbids publishing paid items in public repositories, and is silent on free items in public source. An audit found no paid kit code in the app or its history: no registry token was ever set, and every paid item returned 401. The only kit code was free: `ui/bubble.tsx` (unused) in the app, and the S3 spike's kit gallery and registry probe.

Decision:
- That code is removed and the `@shadcnuikit` registry is gone from `components.json`.
- The app uses the official shadcn/ui registry (MIT) and its own components only. The kit is no longer the design system; the visual direction stays.
- The "Using the kit" rules above are kept as history only.
