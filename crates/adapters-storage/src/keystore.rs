//! Where the library key lives.
//!
//! - [`KeychainKeyStore`]: macOS Keychain. Used by release builds.
//! - [`DevFileKeyStore`]: an owner-only file. **Development builds only.**
//!   Unsigned dev builds change signature on every rebuild, and the Keychain
//!   then asks for permission each time (S2 report, "Keychain"). The dev store
//!   avoids that, and bootstrap gives dev builds a separate library folder so a
//!   file-keyed library never mixes with the real one.

#[cfg(debug_assertions)]
use std::io::Write;
#[cfg(debug_assertions)]
use std::path::PathBuf;

use pai_application::ports::{KeyStore, KeyStoreError, LibraryKey};

fn decode(bytes: &[u8]) -> Result<LibraryKey, KeyStoreError> {
    let arr: [u8; 32] = bytes.try_into().map_err(|_| KeyStoreError::Malformed)?;
    Ok(LibraryKey::from_bytes(arr))
}

/// Generic-password items in the login Keychain: service = app id, account = key id.
#[derive(Debug, Clone)]
pub struct KeychainKeyStore {
    service: String,
}

impl KeychainKeyStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, key_id: &str) -> Result<keyring::Entry, KeyStoreError> {
        keyring::Entry::new(&self.service, key_id).map_err(|e| KeyStoreError::Unavailable(e.to_string()))
    }
}

impl KeyStore for KeychainKeyStore {
    fn load(&self, key_id: &str) -> Result<Option<LibraryKey>, KeyStoreError> {
        match self.entry(key_id)?.get_secret() {
            Ok(bytes) => decode(&bytes).map(Some),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(KeyStoreError::Unavailable(e.to_string())),
        }
    }

    fn store(&self, key_id: &str, key: &LibraryKey) -> Result<(), KeyStoreError> {
        if self.load(key_id)?.is_some() {
            return Err(KeyStoreError::Unavailable(
                "a key already exists; it was not replaced".into(),
            ));
        }
        self.replace(key_id, key)
    }

    fn replace(&self, key_id: &str, key: &LibraryKey) -> Result<(), KeyStoreError> {
        self.entry(key_id)?
            .set_secret(key.as_bytes())
            .map_err(|e| KeyStoreError::Unavailable(e.to_string()))
    }
}

/// Hex key files with mode 0600 in a private folder. Development only:
/// compiled out of release builds (2026-11-16 review).
#[cfg(debug_assertions)]
#[derive(Debug, Clone)]
pub struct DevFileKeyStore {
    dir: PathBuf,
}

#[cfg(debug_assertions)]
impl DevFileKeyStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Create `path` (must not exist) holding the key, mode 0600.
    fn write_new(&self, path: &std::path::Path, key: &LibraryKey) -> Result<(), KeyStoreError> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let io = |e: std::io::Error| KeyStoreError::Unavailable(e.to_string());
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.dir)
            .map_err(io)?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(io)?;
        f.write_all(hex::encode(key.as_bytes()).as_bytes()).map_err(io)?;
        f.sync_all().map_err(io)
    }

    fn path(&self, key_id: &str) -> PathBuf {
        let safe: String = key_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.dir.join(format!("{safe}.key"))
    }
}

#[cfg(debug_assertions)]
impl KeyStore for DevFileKeyStore {
    fn load(&self, key_id: &str) -> Result<Option<LibraryKey>, KeyStoreError> {
        match std::fs::read_to_string(self.path(key_id)) {
            Ok(text) => decode(&hex::decode(text.trim()).map_err(|_| KeyStoreError::Malformed)?).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(KeyStoreError::Unavailable(e.to_string())),
        }
    }

    fn store(&self, key_id: &str, key: &LibraryKey) -> Result<(), KeyStoreError> {
        self.write_new(&self.path(key_id), key)
    }

    fn replace(&self, key_id: &str, key: &LibraryKey) -> Result<(), KeyStoreError> {
        // Write a fresh owner-only file, then atomically swap it in.
        let tmp = self.dir.join(format!(
            ".{}.tmp",
            self.path(key_id).file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_file(&tmp);
        let tmp_store = DevFileKeyStore {
            dir: self.dir.clone(),
        };
        tmp_store.write_new(&tmp, key)?;
        std::fs::rename(&tmp, self.path(key_id)).map_err(|e| KeyStoreError::Unavailable(e.to_string()))
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn dev_store_round_trips_with_owner_only_permissions_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let store = DevFileKeyStore::new(tmp.path().join("keys"));
        assert_eq!(store.load("library:main").unwrap(), None);

        let key = LibraryKey::from_bytes([7; 32]);
        store.store("library:main", &key).unwrap();
        assert_eq!(store.load("library:main").unwrap(), Some(key));

        let file = store.path("library:main");
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(
            store
                .store("library:main", &LibraryKey::from_bytes([9; 32]))
                .is_err(),
            "an existing key must never be replaced"
        );
    }
}
