# ADR 0020: Choosing where the app keeps its files

- **Status:** Accepted (first implementation 2026-11-28)
- **Date:** 2026-11-28
- **Related:** [ADR 0004](0004-encrypted-local-storage.md) (missing volume), [ADR 0003](0003-local-inference-engine.md) (models folder, rule 6), `crates/bootstrap/src/storage_move.rs`

## Context

`Settings` already had `data_dir` and `models_dir`, but nothing in the app could set them, and nothing moved existing files. The owner wants to choose where everything lives, including an external drive, both in onboarding and later in Settings.

What the app writes:

- the **library** (`library.db` and its `-wal`): journal, memories, writing samples, training data, and audio recordings (stored as BLOBs inside the library);
- the **models** folder: catalog model files and `manifest.json`;
- settings (`settings.json` / `settings-dev.json`) in the OS config folder, and dev keys in the app data folder. These stay where they are: they say *where* the rest is.

## Decision

- **Choice.** Settings → Storage and onboarding step 3 open the same chooser: *one folder for everything* or *separate folders* for the library and the models, or the default app data folder. Folders come from the macOS folder picker (`tauri-plugin-dialog`, called from Rust; no JS permission is granted).
- **The app's own sub-folder.** A picked folder gets `Keeper of Light AI/library` (`library-dev` for development builds, so a dev build never opens the real library) and `Keeper of Light AI/models`. A picked folder that already holds a `library.db` (or a models `manifest.json`) is used as it is.
- **Plan first.** `plan_storage` says what will happen (stay, copy N bytes, or switch to the library already there) and whether the target is on an external drive. Nothing changes until the owner confirms.
- **Copy, verify, switch.** `move_storage`:
  1. stops writes to the library (`Library::freeze`: WAL checkpointed into the main file, the only connection held) and refuses while a model download runs;
  2. copies each file to `<name>.moving`, hashing it on the way, reads the copy back and compares SHA-256, keeps the modification time (the models manifest trusts size + time), then renames it;
  3. opens the copied library with the key;
  4. saves the new folders in the settings, then the app restarts.
  Any failure removes the copies made so far; the source is never touched.
- **The source is deleted later, or never.** The settings record the old copies (`pendingCleanup`). At the next start, once the library has opened from its new folder, they are deleted (a model only if its copy still has the same size). With *Keep the old copy*, nothing is recorded. If the new library does not open, nothing is deleted and the entries wait.
- **Only the app's files move.** The library files, the catalog model files and the manifest. Anything else in a folder is not ours and is left alone. A symlinked model (development) moves as a link.
- **Missing drive.** A picked folder must exist; a missing one is refused, never created. At start, a chosen library folder that is missing, or present but without its library while a key exists, shows the existing "Your library isn't available" state. Only the default folder may get a brand-new library. A chosen models folder that is missing is reported in Settings, and downloads into it are refused.
- **Switching to an existing library** copies nothing and keeps the current library where it is; the two are not merged. The key must open it, or the recovery code does (ADR 0004).

## Consequences

- A move needs room for a full second copy; there is no free-space check before it starts (it would need `unsafe` `statvfs`). A full disk fails the copy, and the partial copy is removed.
- Copying reads every file twice (copy and verify). Large models take a while; the dialog shows progress.
- Models on an external drive work, but unplugging it while a model is mapped closes the app (ADR 0003 rule 6). The chooser warns about it.
- Between a move and the restart, the library answers "being moved". Background work done in that window (indexing, consolidation) is lost with the old copy and is simply redone.
