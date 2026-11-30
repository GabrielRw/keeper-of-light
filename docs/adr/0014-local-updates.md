# ADR 0014: Updates from a local folder

- **Status:** Accepted (first implementation 2026-11-24)
- **Date:** 2026-11-24
- **Decision owners:** Product and engineering
- **Related:** [Privacy rules](../PRIVACY_AND_SECURITY.md) (no network without the owner's action), `crates/adapters-update`, `scripts/release.sh`

## Context

Version 0.1 is the first build the owner installs and uses day to day, so it needs a way to update. The repository is private, so the app cannot read GitHub Releases without a token, and a distributed build must never hold one. There is no public host yet. The app also makes no network calls without an explicit action from the owner.

## Decision

- **Source.** Updates come from a folder on this Mac, by default `~/Personal AI Updates` (the folder kept its old name when the app was renamed Keeper of Light AI, so installs from before the rename still find new releases); `PAI_UPDATES_DIR` overrides it, for testing. The folder holds the app bundle as a `.tar.gz` and a `latest.json` that names it, with its version, notes, date and signature. The app makes no network calls for updates.
- **Signature.** A release archive is signed with a minisign key: `tauri signer`, `~/.tauri/personal-ai-updates.key`, kept outside the repository. The app holds only the public half (`pai_bootstrap::updates::UPDATE_PUBLIC_KEY`) and installs only archives that verify against it. An archive that fails its signature is never unpacked.
- **Owner-driven.** Nothing is checked on its own. Settings → Updates has **Check for updates**, which reads the folder, and **Install X and restart**.
- **Install.** The archive is unpacked next to the installed bundle and the two are swapped with renames on the same volume. If the swap fails, the old bundle is put back. The app then restarts through the normal exit hook. A development build, which is not inside an `.app`, refuses to install.
- **Release.** `just release X.Y.Z "notes"` (`scripts/release.sh`) does the following:
  - sets the version in `tauri.conf.json`, `package.json` and `Cargo.toml`;
  - builds and code-signs the `.app` with the first "Apple Development" identity, or `APPLE_SIGNING_IDENTITY`;
  - packs and signs the archive and writes `latest.json` last, so a half-written release is never offered;
  - with `--install`, also copies the app to `/Applications` for a first install.
- **Code signing.** Apple Development for now. It gives a stable signature on this Mac, so the Keychain does not prompt again after each update. Other Macs need a Developer ID and notarization, which come later.

## Later

When there is a public host (open-source release), the same key and archive format work with `tauri-plugin-updater`. Only the source changes, from this folder to an HTTPS endpoint, and checks stay owner-driven.

## Consequences

- Only this Mac gets updates for now. Copying the folder to another Mac works too, because the signature is what is trusted, not where the files come from.
- The signing key is a single file. If it is lost, installed apps can no longer be updated in place, and a fresh install is needed. If it leaks, anyone with write access to the folder could ship an update. Keep it backed up and private.
