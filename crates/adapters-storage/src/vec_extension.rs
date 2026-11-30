//! Registers the statically linked sqlite-vec extension with SQLite.
//!
//! This is the ONLY module in the workspace allowed to use `unsafe`
//! (`scripts/check-architecture.mjs` enforces that).

#![allow(unsafe_code)]

use std::sync::Once;

static REGISTER: Once = Once::new();

/// Make `vec0` available on every connection opened afterwards.
///
/// sqlite-vec is compiled with `-DSQLITE_CORE`, so its `sqlite3_*` calls link
/// against the same SQLCipher build rusqlite uses (one SQLite in the binary,
/// verified in spike S2).
pub(crate) fn register() {
    REGISTER.call_once(|| {
        // SAFETY: `sqlite3_vec_init` has the signature SQLite expects of an
        // extension entry point (`int(sqlite3*, char**, const sqlite3_api_routines*)`);
        // the crate exposes it as a bare function pointer, hence the transmute.
        // `sqlite3_auto_extension` only stores the pointer, and `Once`
        // guarantees a single registration.
        let rc = unsafe {
            #[allow(clippy::missing_transmute_annotations)]
            rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
                sqlite_vec::sqlite3_vec_init as *const (),
            )))
        };
        assert_eq!(rc, rusqlite::ffi::SQLITE_OK, "registering sqlite-vec failed");
    });
}
