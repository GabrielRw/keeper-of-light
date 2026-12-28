# Keeper of Light AI — local task runner. `just check` is the full quality gate; CI runs only its light part.
# Run `just` to list recipes.

desktop := "apps/desktop"

default:
    @just --list

# Install JS dependencies (Rust deps are fetched by cargo on first build).
setup:
    cd {{desktop}} && pnpm install

# Run the desktop app with hot reload.
dev:
    cd {{desktop}} && pnpm tauri dev

# Build a debug .app bundle (faster than release).
build-debug:
    cd {{desktop}} && pnpm tauri build --debug

# Build the release .app bundle.
build:
    cd {{desktop}} && pnpm tauri build

# Release: signed build into the local updates folder (ADR 0014).
# `just release 0.1.1 "Notes"`; add `--install` for a first install.
release version notes="" *flags="":
    scripts/release.sh {{version}} "{{notes}}" {{flags}}

# Development: make the dev app find the local models (ADR-0003) by linking
# the project's copies into the app's models folder: bge-m3 (meaning search)
# and Qwen3.5-4B (answers). Download them first with
# spikes/s1-inference/download_models.sh. Missing models only disable features.
link-models:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="$HOME/Library/Application Support/com.personalai.desktop/models"
    mkdir -p "$dest"
    for f in bge-m3-Q8_0.gguf Qwen3.5-4B-Q4_K_M.gguf; do
        if [ -f "models/$f" ]; then ln -sf "$PWD/models/$f" "$dest/$f" && echo "✓ linked $f"; else echo "• models/$f missing (skipped)"; fi
    done

# Public-domain test data for Style Studio: Mark Twain's letters as Markdown
# files, outside the repository (scripts/sample-data/README.md).
twain-letters out="../Personal AI Test Data/twain-letters":
    python3 -I scripts/sample-data/twain_letters.py --self-test
    python3 -I scripts/sample-data/twain_letters.py --out "{{out}}"

# Rust tests (nextest) + frontend tests.
test:
    cargo nextest run --workspace
    cd {{desktop}} && pnpm test

# Format everything in place.
fmt:
    cargo fmt --all
    cd {{desktop}} && pnpm lint:fix

# Hexagonal dependency-direction check.
arch:
    node scripts/check-architecture.mjs

# The full local quality gate. Run before ending a work session.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    node scripts/check-architecture.mjs
    cargo nextest run --workspace
    cd {{desktop}} && pnpm typecheck && pnpm lint && pnpm test
    @echo "✓ all checks passed"
