//! Opening the encrypted library and running schema migrations.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use pai_application::ports::{LibraryKey, RepoError};
use rusqlite::{Connection, ErrorCode, OpenFlags};
use thiserror::Error;

/// Ordered schema migrations. `PRAGMA user_version` = number applied.
/// Never edit a released migration; add a new one.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_journal.sql"),
    include_str!("migrations/0002_agent.sql"),
    include_str!("migrations/0003_memory.sql"),
    include_str!("migrations/0004_memory_vectors.sql"),
    include_str!("migrations/0005_candidate_doubt.sql"),
    include_str!("migrations/0006_writing_samples.sql"),
    include_str!("migrations/0007_style_profiles.sql"),
    include_str!("migrations/0008_style_eval.sql"),
    include_str!("migrations/0009_style_copy_guard.sql"),
    include_str!("migrations/0010_style_drift_guard.sql"),
    include_str!("migrations/0011_style_meaning_drift.sql"),
    include_str!("migrations/0012_guided_journal.sql"),
    include_str!("migrations/0013_date_mentions.sql"),
    include_str!("migrations/0014_writing_profiles.sql"),
    include_str!("migrations/0015_linkedin.sql"),
    include_str!("migrations/0016_demo_profiles.sql"),
    include_str!("migrations/0017_plugins.sql"),
    include_str!("migrations/0018_save_wisdom.sql"),
    include_str!("migrations/0019_inference_graph.sql"),
    include_str!("migrations/0020_memory_review.sql"),
    include_str!("migrations/0021_memory_scope.sql"),
    include_str!("migrations/0022_premise_checks.sql"),
    include_str!("migrations/0023_questionnaire.sql"),
    include_str!("migrations/0024_reference_notes.sql"),
];

/// Page cache. Decrypting a page costs a cipher + HMAC, so keep many in RAM
/// (ADR-0004 caveat 1). 128 MiB holds ~25k bge-m3 vectors (4 KiB each) plus text.
const CACHE_SIZE_KIB: i64 = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMode {
    /// First launch: create the file if it does not exist.
    CreateIfMissing,
    /// Normal launch: the file must exist. A missing file is an error, never a
    /// silent new empty library (ADR-0004 "Handling a missing volume").
    ExistingOnly,
}

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("the library file does not exist: {0}")]
    Missing(PathBuf),
    #[error("the library could not be unlocked with this key")]
    WrongKey,
    #[error("the library is not reachable: {0}")]
    Unavailable(String),
    #[error("the library schema is newer than this app (version {found}, app knows {known})")]
    TooNew { found: i64, known: i64 },
    #[error("migration {index} failed: {message}")]
    Migration { index: usize, message: String },
}

/// An open, unlocked library. One connection, used serially.
///
/// We use WAL with `locking_mode=EXCLUSIVE`: no memory-mapped `-shm` file, so
/// an unplugged external drive produces errors instead of killing the app
/// (ADR-0004 caveat 2). Exclusive mode means one connection per process.
pub struct Library {
    path: PathBuf,
    conn: Mutex<Connection>,
}

/// The library's file is checkpointed and no one can write to it while this
/// lives (see [`Library::freeze`]).
pub struct FrozenLibrary<'a> {
    conn: MutexGuard<'a, Connection>,
}

impl FrozenLibrary<'_> {
    /// Make this library read-only for the rest of the process, then release
    /// it. Called once a copy has taken over: anything still holding the
    /// library (a streaming answer, a background job) then fails to write,
    /// instead of writing to a file the app no longer uses.
    pub fn seal(self) -> Result<(), rusqlite::Error> {
        self.conn.execute_batch("PRAGMA query_only = ON;")
    }
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Library {
    pub fn open(path: &Path, key: &LibraryKey, mode: OpenMode) -> Result<Self, LibraryError> {
        if mode == OpenMode::ExistingOnly && !path.is_file() {
            return Err(LibraryError::Missing(path.to_path_buf()));
        }
        let mut flags =
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI;
        if mode == OpenMode::CreateIfMissing {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let unavailable = |e: rusqlite::Error| LibraryError::Unavailable(e.to_string());

        crate::vec_extension::register();
        let conn = Connection::open_with_flags(path, flags).map_err(unavailable)?;
        // Raw 256-bit key: skips PBKDF2 (the key is already random).
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex::encode(key.as_bytes())))
            .map_err(unavailable)?;
        conn.execute_batch("PRAGMA temp_store = MEMORY; PRAGMA locking_mode = EXCLUSIVE;")
            .map_err(unavailable)?;
        // SQLCipher derives the key lazily: the first read proves it is right.
        if let Err(e) = conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)) {
            return Err(match e.sqlite_error_code() {
                Some(ErrorCode::NotADatabase) => LibraryError::WrongKey,
                _ => unavailable(e),
            });
        }
        let journal: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .map_err(unavailable)?;
        if journal != "wal" {
            return Err(LibraryError::Unavailable(format!(
                "journal mode stayed `{journal}`"
            )));
        }
        conn.execute_batch(&format!(
            "PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;
             PRAGMA cache_size = -{CACHE_SIZE_KIB};"
        ))
        .map_err(unavailable)?;

        migrate(&conn)?;
        Ok(Self {
            path: path.to_path_buf(),
            conn: Mutex::new(conn),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Fold the WAL back into the main file (on shutdown), so nothing lingers
    /// in `library.db-wal` and the next open is fast.
    pub fn checkpoint(&self) -> Result<(), RepoError> {
        self.conn()
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| self.repo_error(e))
    }

    /// Fold the WAL into the main file and hold the only connection, so the
    /// file on disk is complete and nothing writes to it until the guard is
    /// dropped. Used to copy the library to another folder.
    pub fn freeze(&self) -> Result<FrozenLibrary<'_>, RepoError> {
        let conn = self.conn();
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| self.repo_error(e))?;
        Ok(FrozenLibrary { conn })
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock leaves SQLite itself consistent
        // (transactions roll back), so continuing is safe.
        self.conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Map a SQLite error to a port error.
    ///
    /// A vanished volume shows up as `SQLITE_CORRUPT` or I/O errors, so check
    /// the folder still exists before ever calling something corrupt.
    pub(crate) fn repo_error(&self, e: rusqlite::Error) -> RepoError {
        let folder_present = self.path.parent().is_some_and(Path::is_dir) && self.path.is_file();
        if !folder_present {
            return RepoError::Unavailable("the library's folder or drive is not reachable".into());
        }
        match e.sqlite_error_code() {
            Some(ErrorCode::ConstraintViolation) => RepoError::Conflict("record already exists".into()),
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
                RepoError::Corrupt("the library file is damaged".into())
            }
            Some(
                ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::SystemIoFailure
                | ErrorCode::CannotOpen
                | ErrorCode::DiskFull
                | ErrorCode::ReadOnly,
            ) => RepoError::Unavailable(e.to_string()),
            _ => RepoError::Corrupt(e.to_string()),
        }
    }
}

/// First line of a migration that rebuilds tables (see [`migrate`]).
const FOREIGN_KEYS_OFF: &str = "-- pai: foreign-keys-off";

fn migrate(conn: &Connection) -> Result<(), LibraryError> {
    let known = MIGRATIONS.len() as i64;
    let current: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| LibraryError::Unavailable(e.to_string()))?;
    if current > known {
        return Err(LibraryError::TooNew {
            found: current,
            known,
        });
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let version = index as i64 + 1;
        // A table rebuild (create new, copy, drop old, rename) must run with
        // foreign keys off, or dropping a parent cascades into its children.
        // The pragma has no effect inside a transaction, so it is set around
        // it, and foreign keys are checked before commit.
        let rebuild = sql.starts_with(FOREIGN_KEYS_OFF);
        let run = || -> rusqlite::Result<()> {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            if rebuild {
                let broken: i64 =
                    tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
                if broken > 0 {
                    return Err(rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
                        Some(format!("{broken} broken foreign key(s) after the rebuild")),
                    ));
                }
            }
            tx.execute_batch(&format!("PRAGMA user_version = {version};"))?;
            tx.commit()
        };
        if rebuild {
            conn.execute_batch("PRAGMA foreign_keys = OFF;")
                .map_err(|e| LibraryError::Unavailable(e.to_string()))?;
        }
        let result = run();
        if rebuild {
            conn.execute_batch("PRAGMA foreign_keys = ON;")
                .map_err(|e| LibraryError::Unavailable(e.to_string()))?;
        }
        result.map_err(|e| LibraryError::Migration {
            index: version as usize,
            message: e.to_string(),
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Migrations 0015 and 0016 rebuild `writing_samples` (0015 also
    /// `style_observation_overrides` and `style_trials`). Rows must survive,
    /// child tables must keep pointing at the rebuilt parents (cascades still
    /// work), and the new label and origins must be accepted.
    #[test]
    fn the_linkedin_rebuild_keeps_rows_and_references() {
        crate::vec_extension::register();
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        // Up to 0014: the data below predates both rebuilds.
        let before = 14;
        for (i, sql) in MIGRATIONS[..before].iter().enumerate() {
            conn.execute_batch(sql).unwrap();
            conn.execute_batch(&format!("PRAGMA user_version = {};", i + 1))
                .unwrap();
        }
        conn.execute_batch(
            "INSERT INTO sources VALUES ('s1', 'writing_sample', printf('%064d', 1), 0, 0, 'user', 'captured', 'private_only');
             INSERT INTO source_segments VALUES ('g1', 's1', 0, 'hello', 'user');
             INSERT INTO writing_samples (id, source_id, title, origin_kind, origin_path, style_label)
                 VALUES ('w1', 's1', 'Hello', 'file', 'a.md', 'social');
             INSERT INTO sample_vectors VALUES ('w1', 'm', x'00');
             INSERT INTO style_test_cases (sample_id, topic, key_points, brief_source, created_at_ms, created_at_offset_min)
                 VALUES ('w1', 'topic', '', 'owner', 0, 0);
             INSERT INTO style_trials (id, sample_id, style_label, model_id, seed, arm_order, created_at_ms, created_at_offset_min)
                 VALUES ('t1', 'w1', 'social', 'm', 1, 'abc', 0, 0);
             INSERT INTO style_trial_drafts (trial_id, arm, draft_text, example_ids, longest_copy, copy_share, unsupported)
                 VALUES ('t1', 'a', 'x', '', 0, 0, 0);
             INSERT INTO style_observation_overrides VALUES ('social', 'emoji', 'hidden', NULL, 0);",
        )
        .unwrap();

        migrate(&conn).unwrap();
        let count = |table: &str| -> i64 {
            conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        };
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        for table in [
            "writing_samples",
            "sample_vectors",
            "style_test_cases",
            "style_trials",
            "style_trial_drafts",
            "style_observation_overrides",
        ] {
            assert_eq!(count(table), 1, "{table} kept its row");
        }
        let profile: String = conn
            .query_row("SELECT profile_id FROM writing_samples", [], |r| r.get(0))
            .unwrap();
        assert_eq!(profile, "00000000-0000-4000-8000-000000000001");
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1, "foreign keys are back on");

        // The new origins are accepted; a file still needs a path.
        conn.execute_batch(
            "INSERT INTO sources VALUES ('s2', 'writing_sample', printf('%064d', 2), 0, 0, 'user', 'captured', 'private_only');
             INSERT INTO writing_samples (id, source_id, title, origin_kind, origin_path, style_label)
                 VALUES ('w2', 's2', 'Post', 'linkedin_post', NULL, 'professional');",
        )
        .unwrap();
        assert!(
            conn.execute_batch(
                "INSERT INTO writing_samples (id, source_id, title, origin_kind, style_label)
                 VALUES ('w3', 's2', 'x', 'file', 'professional');"
            )
            .is_err()
        );
        // 0016: a demo sample needs its source page; profiles get a demo key.
        assert!(
            conn.execute_batch(
                "INSERT INTO writing_samples (id, source_id, title, origin_kind, style_label)
                 VALUES ('w3', 's2', 'x', 'demo', 'social');"
            )
            .is_err()
        );
        conn.execute_batch(
            "INSERT INTO sources VALUES ('s3', 'writing_sample', printf('%064d', 3), 0, 0, 'third_party', 'captured', 'public_content_approved');
             INSERT INTO writing_profiles (id, name, created_at_ms, demo_key) VALUES ('p1', 'Ada', 0, 'ada');
             INSERT INTO writing_samples (id, source_id, title, origin_kind, origin_path, style_label, profile_id)
                 VALUES ('w4', 's3', 'Line', 'demo', 'https://example.org', 'social', 'p1');",
        )
        .unwrap();
        assert!(
            conn.execute_batch(
                "INSERT INTO writing_profiles (id, name, created_at_ms, demo_key) VALUES ('p2', 'Ada 2', 0, 'ada');"
            )
            .is_err(),
            "one profile per demo key"
        );

        // Cascades still reach every child of the rebuilt tables.
        conn.execute_batch("DELETE FROM sources WHERE id = 's1';")
            .unwrap();
        for table in [
            "sample_vectors",
            "style_test_cases",
            "style_trials",
            "style_trial_drafts",
        ] {
            assert_eq!(count(table), 0, "{table} followed the deleted sample");
        }
    }

    #[test]
    fn temp_files_are_compiled_to_memory_only() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("l.db"),
            &LibraryKey::from_bytes([3; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap();
        let conn = lib.conn();
        let opts: Vec<String> = conn
            .prepare("PRAGMA compile_options")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            opts.iter().any(|o| o == "TEMP_STORE=3"),
            "SQLITE_TEMP_STORE=3 missing (.cargo/config.toml): {opts:?}"
        );
        let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
        let locking: String = conn.query_row("PRAGMA locking_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(locking, "exclusive");
    }

    #[test]
    fn a_sealed_library_still_reads_but_refuses_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let key = LibraryKey::from_bytes([5; 32]);
        let lib = Library::open(&tmp.path().join("library.db"), &key, OpenMode::CreateIfMissing).unwrap();
        lib.conn()
            .execute_batch("CREATE TABLE moved(x TEXT); INSERT INTO moved VALUES ('kept');")
            .unwrap();
        lib.freeze().unwrap().seal().unwrap();
        let x: String = lib
            .conn()
            .query_row("SELECT x FROM moved", [], |r| r.get(0))
            .unwrap();
        assert_eq!(x, "kept");
        assert!(
            lib.conn()
                .execute_batch("INSERT INTO moved VALUES ('late');")
                .is_err(),
            "a write after the move must fail, not land in the old file"
        );
    }

    #[test]
    fn a_frozen_library_file_can_be_copied_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let key = LibraryKey::from_bytes([5; 32]);
        let path = tmp.path().join("library.db");
        let lib = Library::open(&path, &key, OpenMode::CreateIfMissing).unwrap();
        lib.conn()
            .execute_batch("CREATE TABLE moved(x TEXT); INSERT INTO moved VALUES ('kept');")
            .unwrap();
        {
            let _frozen = lib.freeze().unwrap();
            let wal = tmp.path().join("library.db-wal");
            assert!(
                !wal.exists() || std::fs::metadata(&wal).unwrap().len() == 0,
                "WAL folded in"
            );
            let copy = tmp.path().join("copy");
            std::fs::create_dir(&copy).unwrap();
            std::fs::copy(&path, copy.join("library.db")).unwrap();
            let moved = Library::open(&copy.join("library.db"), &key, OpenMode::ExistingOnly).unwrap();
            let x: String = moved
                .conn()
                .query_row("SELECT x FROM moved", [], |r| r.get(0))
                .unwrap();
            assert_eq!(x, "kept");
        }
        // Writable again once the guard is gone.
        lib.conn()
            .execute_batch("INSERT INTO moved VALUES ('after');")
            .unwrap();
    }
}
