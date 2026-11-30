//! Unlocking the personal library: which key store, and when a new library
//! may be created.

use std::path::Path;

#[cfg(debug_assertions)]
use pai_adapters_storage::DevFileKeyStore;
use pai_adapters_storage::{KeychainKeyStore, Library, LibraryError, OpenMode};
use pai_application::ports::{KeyStore, KeyStoreError, LibraryKey};
use rand::RngCore;
use thiserror::Error;

use crate::HostContext;

/// One library per installation for now. Independent of the folder path, so
/// moving the library folder keeps working.
pub(crate) const KEY_ID: &str = "library-main";
const FILE_NAME: &str = "library.db";

#[derive(Debug, Error)]
pub(crate) enum OpenLibraryError {
    #[error("the library exists but its key is missing; the library was left untouched")]
    KeyMissing,
    #[error("{0}")]
    KeyStore(#[from] KeyStoreError),
    #[error("{0}")]
    Library(#[from] LibraryError),
}

/// The file-based dev key store only exists in debug builds; a release build
/// always uses the Keychain, whatever the host says.
pub(crate) fn key_store(host: &HostContext, dev_mode: bool) -> Box<dyn KeyStore> {
    #[cfg(debug_assertions)]
    if dev_mode {
        return Box::new(DevFileKeyStore::new(host.default_app_data_dir.join("dev-keys")));
    }
    let _ = dev_mode;
    Box::new(KeychainKeyStore::new(host.app_id.clone()))
}

impl OpenLibraryError {
    /// The library file is fine but its key is missing or wrong: a recovery
    /// code can unlock it.
    pub(crate) fn is_locked(&self) -> bool {
        matches!(self, Self::KeyMissing | Self::Library(LibraryError::WrongKey))
    }
}

/// Unlock an existing library with a recovery code and save that key.
///
/// The code is first proven against the library file (opened read-write in
/// existing-only mode, then closed), so a wrong code can never replace a key.
pub(crate) fn restore(data_dir: &Path, keys: &dyn KeyStore, code: &str) -> Result<(), String> {
    let bytes = pai_domain::recovery::decode(code).map_err(|e| e.to_string())?;
    let key = LibraryKey::from_bytes(bytes);
    let path = data_dir.join(FILE_NAME);
    match Library::open(&path, &key, OpenMode::ExistingOnly) {
        Ok(library) => drop(library),
        Err(LibraryError::WrongKey) => return Err("this recovery code does not unlock this library".into()),
        Err(e) => return Err(e.to_string()),
    }
    keys.replace(KEY_ID, &key).map_err(|e| e.to_string())
}

/// Open the library in `data_dir`, creating it (and its key) only on a true
/// first launch: no library file *and* no key yet.
pub(crate) fn open(data_dir: &Path, keys: &dyn KeyStore) -> Result<Library, OpenLibraryError> {
    let path = data_dir.join(FILE_NAME);
    let existing_key = keys.load(KEY_ID)?;

    if path.is_file() {
        let key = existing_key.ok_or(OpenLibraryError::KeyMissing)?;
        return Ok(Library::open(&path, &key, OpenMode::ExistingOnly)?);
    }

    let key = match existing_key {
        Some(key) => key,
        None => {
            let mut bytes = [0u8; 32];
            rand::rng().fill_bytes(&mut bytes);
            let key = LibraryKey::from_bytes(bytes);
            keys.store(KEY_ID, &key)?;
            key
        }
    };
    Ok(Library::open(&path, &key, OpenMode::CreateIfMissing)?)
}
