//! App updates from a folder on this Mac (ADR 0014). No network.
//!
//! A release (`scripts/release.sh`) puts two files in the updates folder:
//! the app bundle as a `.tar.gz` and `latest.json`, which names it with its
//! version, notes and minisign signature (the format of `tauri signer sign`).
//!
//! [`find`] reads `latest.json` and says whether it is newer than the
//! running version. [`install`] checks the archive against the public key
//! built into the app, unpacks it next to the installed bundle and swaps the
//! two. The caller then restarts the app. An archive that fails its
//! signature is never unpacked.

#![forbid(unsafe_code)]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::read::GzDecoder;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use thiserror::Error;

/// The manifest a release writes next to its archive.
pub const MANIFEST: &str = "latest.json";

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("the update folder could not be read: {0}")]
    Unreadable(String),
    #[error("latest.json is not valid: {0}")]
    BadManifest(String),
    #[error("the update is not signed by this app's release key; it was not installed")]
    BadSignature,
    #[error("the update could not be installed: {0}")]
    Install(String),
}

#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    date: Option<String>,
    /// Archive file name, in the same folder.
    file: String,
    /// The `.sig` file's content (base64 minisign signature).
    signature: String,
}

/// A newer version waiting in the updates folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalUpdate {
    pub version: String,
    pub notes: String,
    pub date: Option<String>,
    pub archive: PathBuf,
    signature: String,
}

/// The update in `dir`, if its version is newer than `current`. A missing
/// folder or manifest means no update.
pub fn find(dir: &Path, current: &str) -> Result<Option<LocalUpdate>, UpdateError> {
    let bytes = match fs::read(dir.join(MANIFEST)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(UpdateError::Unreadable(e.to_string())),
    };
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    let offered =
        semver::Version::parse(&m.version).map_err(|e| UpdateError::BadManifest(format!("version: {e}")))?;
    let running = semver::Version::parse(current)
        .map_err(|e| UpdateError::BadManifest(format!("running version: {e}")))?;
    if offered <= running {
        return Ok(None);
    }
    // Only a plain file name: the archive must sit in the updates folder.
    if m.file.contains('/') || m.file.contains('\\') || m.file.starts_with('.') {
        return Err(UpdateError::BadManifest(
            "file must be a name in the same folder".into(),
        ));
    }
    Ok(Some(LocalUpdate {
        version: m.version,
        notes: m.notes,
        date: m.date,
        archive: dir.join(m.file),
        signature: m.signature,
    }))
}

/// Check `bytes` against the signature and the public key (both base64, as
/// `tauri signer` writes them).
pub fn verify(bytes: &[u8], signature_b64: &str, public_key_b64: &str) -> Result<(), UpdateError> {
    let decode = |s: &str| {
        STANDARD
            .decode(s.trim())
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .ok_or(UpdateError::BadSignature)
    };
    let key = PublicKey::decode(&decode(public_key_b64)?).map_err(|_| UpdateError::BadSignature)?;
    let sig = Signature::decode(&decode(signature_b64)?).map_err(|_| UpdateError::BadSignature)?;
    key.verify(bytes, &sig, false)
        .map_err(|_| UpdateError::BadSignature)
}

/// The `.app` bundle the running executable belongs to
/// (`X.app/Contents/MacOS/exe`), or `None` when not run from a bundle.
pub fn running_bundle(exe: &Path) -> Option<PathBuf> {
    let bundle = exe.parent()?.parent()?.parent()?;
    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// Verify the update and replace `bundle` with it. The old bundle is kept
/// until the new one is in place, and put back if the swap fails. The new
/// app takes the old bundle's path, whatever the archive's `.app` is called.
pub fn install(update: &LocalUpdate, public_key_b64: &str, bundle: &Path) -> Result<(), UpdateError> {
    let install = |what: &str, e: &dyn std::fmt::Display| UpdateError::Install(format!("{what}: {e}"));
    let mut bytes = Vec::new();
    fs::File::open(&update.archive)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(|e| UpdateError::Unreadable(format!("{}: {e}", update.archive.display())))?;
    verify(&bytes, &update.signature, public_key_b64)?;

    // Unpack next to the bundle, so the swap is a rename on one volume.
    let parent = bundle
        .parent()
        .ok_or_else(|| UpdateError::Install("the app has no parent folder".into()))?;
    let staging = tempfile::Builder::new()
        .prefix(".personal-ai-update")
        .tempdir_in(parent)
        .map_err(|e| install("cannot unpack next to the app", &e))?;
    let mut archive = tar::Archive::new(GzDecoder::new(bytes.as_slice()));
    archive.set_preserve_permissions(true);
    archive
        .unpack(staging.path())
        .map_err(|e| install("cannot unpack the archive", &e))?;
    let new_app = only_app(staging.path())?;

    let backup = staging.path().join("previous.app");
    fs::rename(bundle, &backup).map_err(|e| install("cannot move the current app aside", &e))?;
    if let Err(e) = fs::rename(&new_app, bundle) {
        let _ = fs::rename(&backup, bundle);
        return Err(install("cannot move the new app into place", &e));
    }
    // `staging` (with the previous app) is deleted on drop.
    Ok(())
}

/// The one `.app` at the top of the unpacked archive.
fn only_app(dir: &Path) -> Result<PathBuf, UpdateError> {
    let apps: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| UpdateError::Install(e.to_string()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "app") && p.is_dir())
        .collect();
    match apps.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(UpdateError::Install(format!(
            "the archive must hold exactly one .app, found {}",
            apps.len()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with `tauri signer` and a throwaway key (whose private half was
    // deleted); see tests/fixtures/README.md.
    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

    fn fixture(name: &str) -> PathBuf {
        Path::new(FIXTURES).join(name)
    }

    fn public_key() -> String {
        fs::read_to_string(fixture("test.key.pub")).unwrap()
    }

    fn signature() -> String {
        fs::read_to_string(fixture("Test.app.tar.gz.sig")).unwrap()
    }

    fn folder_with(version: &str, file: &str, signature: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::copy(fixture("Test.app.tar.gz"), dir.path().join("Test.app.tar.gz")).unwrap();
        let manifest = serde_json::json!({
            "version": version, "notes": "Fixes", "file": file, "signature": signature,
        });
        fs::write(dir.path().join(MANIFEST), manifest.to_string()).unwrap();
        dir
    }

    #[test]
    fn no_manifest_means_no_update() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find(dir.path(), "0.1.0").unwrap(), None);
        assert_eq!(find(&dir.path().join("missing"), "0.1.0").unwrap(), None);
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        let dir = folder_with("0.2.0", "Test.app.tar.gz", &signature());
        let u = find(dir.path(), "0.1.0").unwrap().unwrap();
        assert_eq!((u.version.as_str(), u.notes.as_str()), ("0.2.0", "Fixes"));
        assert_eq!(find(dir.path(), "0.2.0").unwrap(), None);
        assert_eq!(find(dir.path(), "0.10.0").unwrap(), None);
    }

    #[test]
    fn the_archive_must_be_in_the_same_folder() {
        let dir = folder_with("0.2.0", "../elsewhere.tar.gz", &signature());
        assert!(matches!(
            find(dir.path(), "0.1.0"),
            Err(UpdateError::BadManifest(_))
        ));
    }

    #[test]
    fn a_signed_archive_verifies_and_a_changed_one_does_not() {
        let bytes = fs::read(fixture("Test.app.tar.gz")).unwrap();
        verify(&bytes, &signature(), &public_key()).unwrap();
        let mut changed = bytes.clone();
        let last = changed.len() - 1;
        changed[last] ^= 1;
        assert!(matches!(
            verify(&changed, &signature(), &public_key()),
            Err(UpdateError::BadSignature)
        ));
        assert!(matches!(
            verify(&bytes, "not base64!", &public_key()),
            Err(UpdateError::BadSignature)
        ));
    }

    #[test]
    fn install_swaps_the_bundle() {
        let dir = folder_with("0.2.0", "Test.app.tar.gz", &signature());
        let apps = tempfile::tempdir().unwrap();
        let bundle = apps.path().join("Keeper of Light AI.app");
        fs::create_dir_all(bundle.join("Contents")).unwrap();
        fs::write(bundle.join("Contents/old"), "old").unwrap();

        let u = find(dir.path(), "0.1.0").unwrap().unwrap();
        install(&u, &public_key(), &bundle).unwrap();
        assert_eq!(
            fs::read_to_string(bundle.join("Contents/Info.txt"))
                .unwrap()
                .trim(),
            "test app 0.2.0"
        );
        assert!(!bundle.join("Contents/old").exists());
        // Nothing left beside it but the bundle.
        let left: Vec<_> = fs::read_dir(apps.path()).unwrap().collect();
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn a_bad_signature_leaves_the_app_alone() {
        let other = fs::read_to_string(fixture("other.sig")).unwrap();
        let dir = folder_with("0.2.0", "Test.app.tar.gz", &other);
        let apps = tempfile::tempdir().unwrap();
        let bundle = apps.path().join("Keeper of Light AI.app");
        fs::create_dir_all(&bundle).unwrap();
        fs::write(bundle.join("old"), "old").unwrap();

        let u = find(dir.path(), "0.1.0").unwrap().unwrap();
        assert!(matches!(
            install(&u, &public_key(), &bundle),
            Err(UpdateError::BadSignature)
        ));
        assert!(bundle.join("old").exists());
        assert_eq!(fs::read_dir(apps.path()).unwrap().count(), 1);
    }

    #[test]
    fn the_bundle_is_found_from_the_executable() {
        let exe = Path::new("/Applications/Keeper of Light AI.app/Contents/MacOS/personal-ai-desktop");
        assert_eq!(
            running_bundle(exe),
            Some(PathBuf::from("/Applications/Keeper of Light AI.app"))
        );
        assert_eq!(
            running_bundle(Path::new("/x/target/release/personal-ai-desktop")),
            None
        );
    }
}
