//! # pai-adapters-storage
//!
//! Encrypted local storage (ADR-0004): one SQLCipher file per library, key in
//! the macOS Keychain. Implements the journal and audit ports.
//!
//! Proven setup and measurements: `spikes/s2-storage/REPORT.md`.

mod calendar;
mod conversations;
mod dates;
mod inference;
mod journal;
mod keystore;
mod keywords;
mod library;
mod memories;
mod notes;
mod plugins;
mod premise_checks;
mod questionnaire;
mod style_eval;
mod styles;
mod vec_extension;
mod vectors;

#[cfg(debug_assertions)]
pub use keystore::DevFileKeyStore;
pub use keystore::KeychainKeyStore;
pub use library::{FrozenLibrary, Library, LibraryError, OpenMode};
