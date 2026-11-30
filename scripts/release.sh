#!/usr/bin/env bash
# Build a release of Keeper of Light AI and publish it to the local updates folder
# (ADR 0014). No network.
#
#   scripts/release.sh 0.1.0 "What changed" [--install]
#
# - Sets the version in tauri.conf.json, package.json and Cargo.toml.
# - Builds the .app, code-signed with $APPLE_SIGNING_IDENTITY (default: the
#   first "Apple Development" identity in the Keychain).
# - Packs it as a .tar.gz, signs that with the update key
#   ($PAI_UPDATE_KEY, default ~/.tauri/personal-ai-updates.key, never in
#   the repo) and writes it with latest.json to $PAI_UPDATES_DIR (default
#   ~/Personal AI Updates, which keeps the app's former name so older
#   installs still find it). The installed app offers it under
#   Settings → Updates.
# - --install also copies the app to /Applications (first install).
set -euo pipefail

version="${1:?usage: scripts/release.sh <version> <notes> [--install]}"
notes="${2:-}"
install_too="${3:-}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "version must be X.Y.Z" >&2; exit 1; }

root="$(cd "$(dirname "$0")/.." && pwd)"
desktop="$root/apps/desktop"
key="${PAI_UPDATE_KEY:-$HOME/.tauri/personal-ai-updates.key}"
updates="${PAI_UPDATES_DIR:-$HOME/Personal AI Updates}"
[[ -f "$key" ]] || { echo "update signing key not found: $key" >&2; exit 1; }

if [[ -z "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  APPLE_SIGNING_IDENTITY="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | head -1)"
fi
[[ -n "$APPLE_SIGNING_IDENTITY" ]] || { echo "no code-signing identity; set APPLE_SIGNING_IDENTITY" >&2; exit 1; }
export APPLE_SIGNING_IDENTITY
echo "Signing the app as: $APPLE_SIGNING_IDENTITY"

# One version everywhere.
python3 - "$root" "$version" <<'EOF'
import json, re, sys
root, v = sys.argv[1], sys.argv[2]
for p in (f"{root}/apps/desktop/src-tauri/tauri.conf.json", f"{root}/apps/desktop/package.json"):
    d = json.load(open(p))
    d["version"] = v
    open(p, "w").write(json.dumps(d, indent=2, ensure_ascii=False) + "\n")
p = f"{root}/Cargo.toml"
t = open(p).read()
t = re.sub(r'(\[workspace\.package\]\nversion = ")[^"]+(")', rf'\g<1>{v}\g<2>', t, count=1)
open(p, "w").write(t)
EOF

source "$HOME/.cargo/env" 2>/dev/null || true
(cd "$desktop" && CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" nice -n 10 pnpm tauri build --bundles app)

name="Keeper of Light AI"
app="$root/target/release/bundle/macos/$name.app"
[[ -d "$app" ]] || { echo "build produced no app at $app" >&2; exit 1; }
codesign --verify --deep --strict "$app"

mkdir -p "$updates"
archive="$name $version.app.tar.gz"
COPYFILE_DISABLE=1 tar -czf "$updates/$archive" -C "$(dirname "$app")" "$name.app"
(cd "$desktop" && pnpm -s tauri signer sign -f "$key" -p "" "$updates/$archive" >/dev/null)
python3 - "$updates" "$archive" "$version" "$notes" <<'EOF'
import json, sys, datetime, os
updates, archive, version, notes = sys.argv[1:5]
sig = open(os.path.join(updates, archive + ".sig")).read().strip()
manifest = {
    "version": version,
    "notes": notes,
    "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
    "file": archive,
    "signature": sig,
}
tmp = os.path.join(updates, "latest.json.tmp")
open(tmp, "w").write(json.dumps(manifest, indent=2) + "\n")
os.replace(tmp, os.path.join(updates, "latest.json"))
EOF
echo "Published $version to $updates"

if [[ "$install_too" == "--install" ]]; then
  # The bundle from before the rename, if any. Library data and Keychain
  # entries are keyed by the bundle id, which did not change.
  rm -rf "/Applications/Personal AI.app"
  rm -rf "/Applications/$name.app"
  ditto "$app" "/Applications/$name.app"
  echo "Installed /Applications/$name.app"
fi
