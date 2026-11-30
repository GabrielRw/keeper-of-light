//! Spike S2: one SQLCipher-encrypted SQLite file holding normal tables,
//! an FTS5 index and a sqlite-vec `vec0` index, keyed from the macOS Keychain.
//!
//! This is throwaway spike code: small, explicit, and heavily commented so the
//! findings in REPORT.md can be traced back to it.

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

use rand::Rng;
use rusqlite::{Connection, OpenFlags, params};

/// Test-only Keychain service name. Never reuse in the real app.
pub const KEYCHAIN_SERVICE: &str = "personal-ai-spike-s2";

pub const DIM: usize = 1024;

/// Permission scopes from PRIVACY_AND_SECURITY.md §4.
pub const SCOPES: [&str; 4] = [
    "private_only",
    "personal_agent",
    "professional",
    "public_content",
];

// ---------------------------------------------------------------------------
// sqlite-vec registration
// ---------------------------------------------------------------------------

static VEC_INIT: Once = Once::new();

/// Register sqlite-vec as an auto-extension so every connection opened by the
/// (single, SQLCipher-backed) SQLite library in this process gets `vec0`.
///
/// sqlite-vec's build.rs compiles `sqlite-vec.c` with `-DSQLITE_CORE`, so it
/// does not carry its own SQLite: its `sqlite3_*` calls are resolved at link
/// time against the SQLCipher amalgamation built by `libsqlite3-sys`.
pub fn register_sqlite_vec() {
    VEC_INIT.call_once(|| unsafe {
        #[allow(clippy::missing_transmute_annotations)]
        let rc = rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
        assert_eq!(rc, rusqlite::ffi::SQLITE_OK, "sqlite3_auto_extension failed");
    });
}

// ---------------------------------------------------------------------------
// Key management (macOS Keychain through the `keyring` crate)
// ---------------------------------------------------------------------------

pub type Key = [u8; 32];

pub fn random_key() -> Key {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).expect("OS RNG");
    k
}

/// Load the DB key from the Keychain, or generate + store one on first run.
/// Returns (key, created_now).
pub fn get_or_create_key(service: &str, account: &str) -> Result<(Key, bool), keyring::Error> {
    let entry = keyring::Entry::new(service, account)?;
    match entry.get_secret() {
        Ok(bytes) => {
            let key: Key = bytes
                .as_slice()
                .try_into()
                .map_err(|_| keyring::Error::Invalid("secret".into(), "not 32 bytes".into()))?;
            Ok((key, false))
        }
        Err(keyring::Error::NoEntry) => {
            let key = random_key();
            entry.set_secret(&key)?;
            Ok((key, true))
        }
        Err(e) => Err(e),
    }
}

/// Delete the Keychain item. `Ok(false)` if it did not exist.
pub fn delete_key(service: &str, account: &str) -> Result<bool, keyring::Error> {
    let entry = keyring::Entry::new(service, account)?;
    match entry.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Opening the encrypted DB
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMode {
    /// `PRAGMA key = "x'<64 hex>'"` — raw 256-bit key, PBKDF2 is skipped.
    Raw,
    /// `PRAGMA key = '<passphrase>'` — SQLCipher runs PBKDF2-HMAC-SHA512
    /// (`kdf_iter` = 256000 by default in SQLCipher 4).
    Passphrase,
}

pub fn key_pragma_value(key: &Key, mode: KeyMode) -> String {
    match mode {
        KeyMode::Raw => format!("\"x'{}'\"", hex::encode(key)),
        // Spike only: use the hex string as a passphrase to measure the KDF cost.
        KeyMode::Passphrase => format!("'{}'", hex::encode(key)),
    }
}

#[derive(Clone, Debug)]
pub struct OpenOptions {
    pub mode: KeyMode,
    /// Allow creating the file. The app should pass `false` when opening an
    /// existing library so a missing (unplugged) volume cannot silently turn
    /// into a brand-new empty DB somewhere else.
    pub create: bool,
    pub journal: Journal,
}

/// Journal / locking configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Journal {
    /// WAL with the normal shared-memory wal-index (`-shm`, mmap'd).
    Wal,
    /// WAL + `locking_mode = EXCLUSIVE`: wal-index kept on the heap, no `-shm`
    /// file and no mmap. Only one connection can use the DB at a time.
    WalExclusive,
    /// Classic rollback journal (`journal_mode = DELETE`), no mmap.
    Delete,
}

impl std::str::FromStr for Journal {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "wal" => Ok(Journal::Wal),
            "wal-exclusive" => Ok(Journal::WalExclusive),
            "delete" => Ok(Journal::Delete),
            o => Err(format!("unknown journal mode {o}")),
        }
    }
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self { mode: KeyMode::Raw, create: true, journal: Journal::Wal }
    }
}

/// Open + key + verify. SQLCipher derives the key lazily on first page read,
/// so we force a read (`SELECT count(*) FROM sqlite_master`): a wrong key
/// fails here with SQLITE_NOTADB ("file is not a database").
pub fn open_encrypted(path: &Path, key: &Key, opts: &OpenOptions) -> rusqlite::Result<Connection> {
    register_sqlite_vec();
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    if opts.create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let conn = Connection::open_with_flags(path, flags)?;
    conn.execute_batch(&format!("PRAGMA key = {};", key_pragma_value(key, opts.mode)))?;
    // Never spill temp tables / sorter / temp indices to disk.
    conn.execute_batch("PRAGMA temp_store = MEMORY;")?;
    if opts.journal == Journal::WalExclusive {
        // Must be set BEFORE the first read: once a WAL database has been read
        // in shared mode, the wal-index is already an mmap'd -shm file.
        conn.execute_batch("PRAGMA locking_mode = EXCLUSIVE;")?;
    }
    let _: i64 = conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
    match opts.journal {
        Journal::Wal | Journal::WalExclusive => {
            let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
            assert_eq!(mode, "wal");
            conn.execute_batch("PRAGMA synchronous = NORMAL;")?;
        }
        Journal::Delete => {
            let mode: String = conn.query_row("PRAGMA journal_mode = DELETE", [], |r| r.get(0))?;
            assert_eq!(mode, "delete");
            conn.execute_batch("PRAGMA synchronous = FULL;")?;
        }
    }
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(conn)
}

pub fn pragma_string(conn: &Connection, pragma: &str) -> String {
    conn.query_row(&format!("PRAGMA {pragma}"), [], |r| {
        r.get::<_, rusqlite::types::Value>(0)
    })
    .map(|v| format!("{v:?}"))
    .unwrap_or_else(|e| format!("<err {e}>"))
}

// ---------------------------------------------------------------------------
// Schema (trimmed from ARCHITECTURE.md §9)
// ---------------------------------------------------------------------------

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS sources (
    id                       INTEGER PRIMARY KEY,
    kind                     TEXT NOT NULL,
    display_name             TEXT NOT NULL,
    content_hash             TEXT NOT NULL,
    imported_at              TEXT NOT NULL,
    default_permission_scope TEXT NOT NULL
);

-- The whole file is encrypted, so `text` is stored as plain TEXT inside it
-- (ARCHITECTURE.md calls it text_ciphertext).
CREATE TABLE IF NOT EXISTS source_segments (
    id             INTEGER PRIMARY KEY,
    source_id      INTEGER NOT NULL REFERENCES sources(id),
    segment_index  INTEGER NOT NULL,
    text           TEXT NOT NULL,
    token_count    INTEGER NOT NULL,
    sensitive_flag INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS journal_entries (
    id                INTEGER PRIMARY KEY,
    created_at        TEXT NOT NULL,
    source_id         INTEGER NOT NULL REFERENCES sources(id),
    entry_kind        TEXT NOT NULL,
    privacy_scope     TEXT NOT NULL,
    processing_status TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS journal_entries_source ON journal_entries(source_id);
CREATE INDEX IF NOT EXISTS source_segments_source ON source_segments(source_id);

-- External-content FTS5 index over source_segments.text, kept in sync by
-- triggers. remove_diacritics 2 folds é/è/ê/ë/ç/ï/ô... to their base letter.
CREATE VIRTUAL TABLE IF NOT EXISTS segments_fts USING fts5(
    text,
    content = 'source_segments',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS source_segments_ai AFTER INSERT ON source_segments BEGIN
    INSERT INTO segments_fts(rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER IF NOT EXISTS source_segments_ad AFTER DELETE ON source_segments BEGIN
    INSERT INTO segments_fts(segments_fts, rowid, text) VALUES ('delete', old.id, old.text);
END;
CREATE TRIGGER IF NOT EXISTS source_segments_au AFTER UPDATE ON source_segments BEGIN
    INSERT INTO segments_fts(segments_fts, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO segments_fts(rowid, text) VALUES (new.id, new.text);
END;

-- Approach A: vec0 with a METADATA column. Metadata columns can be used in
-- the WHERE clause of a KNN query and are applied during the scan.
CREATE VIRTUAL TABLE IF NOT EXISTS segment_vec USING vec0(
    segment_id    INTEGER PRIMARY KEY,
    embedding     float[1024] distance_metric=cosine,
    privacy_scope TEXT,
    +source_id    INTEGER
);

-- Approach B: vec0 with a PARTITION KEY. The index is sharded by scope;
-- KNN queries constrain the partition key.
CREATE VIRTUAL TABLE IF NOT EXISTS segment_vec_part USING vec0(
    segment_id    INTEGER PRIMARY KEY,
    privacy_scope TEXT PARTITION KEY,
    embedding     float[1024] distance_metric=cosine
);
"#;

pub fn create_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)
}

// ---------------------------------------------------------------------------
// Synthetic French journal data
// ---------------------------------------------------------------------------

const WORDS: &[&str] = &[
    "aujourd'hui", "j'ai", "marché", "longtemps", "dans", "la", "forêt", "près", "de",
    "l'hôpital", "avec", "ma", "sœur", "nous", "avons", "bu", "un", "café", "crème",
    "à", "côté", "du", "théâtre", "l'été", "dernier", "était", "très", "chaud", "Noël",
    "approche", "et", "le", "garçon", "naïf", "a", "déjà", "oublié", "où", "il",
    "rangé", "ses", "clés", "élève", "fenêtre", "pâtisserie", "réunion", "travail",
    "projet", "fatigué", "heureux", "inquiète", "voyage", "Montréal", "Genève",
];

pub fn random_sentence(rng: &mut impl Rng, n_words: usize) -> String {
    (0..n_words)
        .map(|_| WORDS[rng.random_range(0..WORDS.len())])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn random_unit_vector(rng: &mut impl Rng) -> Vec<f32> {
    let mut v: Vec<f32> = (0..DIM).map(|_| rng.random::<f32>() * 2.0 - 1.0).collect();
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter_mut().for_each(|x| *x /= n);
    v
}

pub fn vec_to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn cosine_distance(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    1.0 - dot / (na * nb)
}

pub struct SegmentRow {
    pub segment_id: i64,
    pub scope: &'static str,
    pub text: String,
    pub vector: Vec<f32>,
}

/// Insert `n_entries` journal entries, each with its own source and
/// `segs_per_entry` segments, all in one transaction. Scopes are assigned
/// round-robin per entry. Returns the inserted rows (for ground truth).
pub fn insert_journal(
    conn: &mut Connection,
    rng: &mut impl Rng,
    n_entries: usize,
    segs_per_entry: usize,
) -> rusqlite::Result<Vec<SegmentRow>> {
    let tx = conn.transaction()?;
    let mut rows = Vec::with_capacity(n_entries * segs_per_entry);
    {
        let start_entry: i64 =
            tx.query_row("SELECT coalesce(max(id),0) FROM journal_entries", [], |r| r.get(0))?;
        let start_seg: i64 =
            tx.query_row("SELECT coalesce(max(id),0) FROM source_segments", [], |r| r.get(0))?;
        let mut ins_src = tx.prepare(
            "INSERT INTO sources(id, kind, display_name, content_hash, imported_at, default_permission_scope)
             VALUES (?1, 'journal', ?2, ?3, datetime('now'), ?4)",
        )?;
        let mut ins_entry = tx.prepare(
            "INSERT INTO journal_entries(id, created_at, source_id, entry_kind, privacy_scope, processing_status)
             VALUES (?1, datetime('now'), ?1, 'text', ?2, 'indexed')",
        )?;
        let mut ins_seg = tx.prepare(
            "INSERT INTO source_segments(id, source_id, segment_index, text, token_count)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut ins_vec = tx.prepare(
            "INSERT INTO segment_vec(segment_id, embedding, privacy_scope, source_id) VALUES (?1, ?2, ?3, ?4)",
        )?;
        let mut ins_vec_part = tx.prepare(
            "INSERT INTO segment_vec_part(segment_id, privacy_scope, embedding) VALUES (?1, ?2, ?3)",
        )?;
        let mut seg_id = start_seg;
        for e in 0..n_entries as i64 {
            let entry_id = start_entry + e + 1;
            let scope = SCOPES[(entry_id as usize) % SCOPES.len()];
            ins_src.execute(params![entry_id, format!("Entry {entry_id}"), format!("{entry_id:016x}"), scope])?;
            ins_entry.execute(params![entry_id, scope])?;
            for s in 0..segs_per_entry {
                seg_id += 1;
                let text = random_sentence(rng, 40);
                let v = random_unit_vector(rng);
                let blob = vec_to_blob(&v);
                ins_seg.execute(params![seg_id, entry_id, s as i64, text, 40])?;
                ins_vec.execute(params![seg_id, blob, scope, entry_id])?;
                ins_vec_part.execute(params![seg_id, scope, blob])?;
                rows.push(SegmentRow { segment_id: seg_id, scope, text, vector: v });
            }
        }
    }
    tx.commit()?;
    Ok(rows)
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

/// FTS query restricted to `allowed` scopes INSIDE the SQL (join).
pub fn fts_search(
    conn: &Connection,
    query: &str,
    allowed: &[&str],
    limit: usize,
) -> rusqlite::Result<Vec<(i64, String, String)>> {
    let scopes_json = serde_like_json(allowed);
    let mut stmt = conn.prepare_cached(
        "SELECT s.id, j.privacy_scope, snippet(segments_fts, 0, '[', ']', '…', 8)
         FROM segments_fts
         JOIN source_segments s ON s.id = segments_fts.rowid
         JOIN journal_entries j ON j.source_id = s.source_id
         WHERE segments_fts MATCH ?1
           AND j.privacy_scope IN (SELECT value FROM json_each(?2))
         ORDER BY rank
         LIMIT ?3",
    )?;
    let rows = stmt
        .query_map(params![query, scopes_json, limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect();
    rows
}

/// Approach A: KNN with a metadata-column filter (`privacy_scope IN (...)`).
pub fn knn_metadata(
    conn: &Connection,
    q: &[f32],
    k: usize,
    allowed: &[&str],
) -> rusqlite::Result<Vec<(i64, String, f64)>> {
    // vec0 metadata columns accept =, !=, <, <=, >, >= and IN (sqlite3_vtab_in).
    let placeholders = (0..allowed.len()).map(|i| format!("?{}", i + 3)).collect::<Vec<_>>().join(",");
    let sql = format!(
        "SELECT segment_id, privacy_scope, distance FROM segment_vec
         WHERE embedding MATCH ?1 AND k = ?2 AND privacy_scope IN ({placeholders})
         ORDER BY distance"
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let blob = vec_to_blob(q);
    let mut p: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(blob), Box::new(k as i64)];
    for s in allowed {
        p.push(Box::new(s.to_string()));
    }
    let rows = stmt
        .query_map(rusqlite::params_from_iter(p.iter()), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect();
    rows
}

/// Approach B: KNN against the partition-key table, one scope.
pub fn knn_partition(
    conn: &Connection,
    q: &[f32],
    k: usize,
    scope: &str,
) -> rusqlite::Result<Vec<(i64, String, f64)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT segment_id, privacy_scope, distance FROM segment_vec_part
         WHERE embedding MATCH ?1 AND k = ?2 AND privacy_scope = ?3
         ORDER BY distance",
    )?;
    let rows = stmt
        .query_map(params![vec_to_blob(q), k as i64, scope], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect();
    rows
}

/// Approach C: KNN restricted by a rowid allow-list computed from the
/// relational tables in the same statement (`segment_id IN (SELECT ...)`).
pub fn knn_rowid_in(
    conn: &Connection,
    q: &[f32],
    k: usize,
    allowed: &[&str],
) -> rusqlite::Result<Vec<(i64, String, f64)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT v.segment_id, v.privacy_scope, v.distance FROM segment_vec v
         WHERE v.embedding MATCH ?1 AND v.k = ?2
           AND v.segment_id IN (
               SELECT s.id FROM source_segments s
               JOIN journal_entries j ON j.source_id = s.source_id
               WHERE j.privacy_scope IN (SELECT value FROM json_each(?3)))
         ORDER BY v.distance",
    )?;
    let rows = stmt
        .query_map(params![vec_to_blob(q), k as i64, serde_like_json(allowed)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect();
    rows
}

/// Approach D (anti-pattern): unfiltered KNN, then JOIN + filter. Never leaks
/// rows, but returns fewer than k because the filter runs after top-k.
pub fn knn_post_filter(
    conn: &Connection,
    q: &[f32],
    k: usize,
    allowed: &[&str],
) -> rusqlite::Result<Vec<(i64, String, f64)>> {
    let mut stmt = conn.prepare_cached(
        "WITH knn AS (
             SELECT segment_id, distance FROM segment_vec WHERE embedding MATCH ?1 AND k = ?2)
         SELECT knn.segment_id, j.privacy_scope, knn.distance FROM knn
         JOIN source_segments s ON s.id = knn.segment_id
         JOIN journal_entries j ON j.source_id = s.source_id
         WHERE j.privacy_scope IN (SELECT value FROM json_each(?3))
         ORDER BY knn.distance",
    )?;
    let rows = stmt
        .query_map(params![vec_to_blob(q), k as i64, serde_like_json(allowed)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect();
    rows
}

/// Exact ground truth in Rust.
pub fn brute_force_knn(rows: &[SegmentRow], q: &[f32], k: usize, allowed: &[&str]) -> Vec<i64> {
    let mut d: Vec<(f32, i64)> = rows
        .iter()
        .filter(|r| allowed.contains(&r.scope))
        .map(|r| (cosine_distance(&r.vector, q), r.segment_id))
        .collect();
    d.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    d.into_iter().take(k).map(|x| x.1).collect()
}

fn serde_like_json(items: &[&str]) -> String {
    let inner = items.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(",");
    format!("[{inner}]")
}

// ---------------------------------------------------------------------------
// File inspection helpers
// ---------------------------------------------------------------------------

pub const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";

pub fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// Paths of the DB and its sidecar files that currently exist.
pub fn db_files(db: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let p = PathBuf::from(format!("{}{}", db.display(), suffix));
        if p.exists() {
            out.push(p);
        }
    }
    out
}

/// Fresh, unique directory under `<crate>/data/` (the external SSD).
pub fn fresh_data_dir(name: &str) -> PathBuf {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = base.join(format!("{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn time<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed())
}

// ---------------------------------------------------------------------------
// Temp-file detection: list this process's open file descriptors and resolve
// their paths with fcntl(F_GETPATH). SQLite opens temp files then unlinks
// them immediately, so watching TMPDIR alone would miss them; open fds don't.
// ---------------------------------------------------------------------------

pub fn open_fd_paths() -> Vec<(i32, String)> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir("/dev/fd") else { return out };
    for e in rd.flatten() {
        let Ok(fd) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        let mut buf = vec![0u8; libc::PATH_MAX as usize];
        let rc = unsafe { libc::fcntl(fd, libc::F_GETPATH, buf.as_mut_ptr()) };
        if rc == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            out.push((fd, String::from_utf8_lossy(&buf[..end]).into_owned()));
        }
    }
    out
}

/// Read up to `max` bytes from an open fd without moving its offset.
pub fn pread_fd(fd: i32, max: usize) -> Vec<u8> {
    let mut buf = vec![0u8; max];
    let mut total = 0usize;
    while total < max {
        let n = unsafe {
            libc::pread(fd, buf[total..].as_mut_ptr().cast(), max - total, total as libc::off_t)
        };
        if n <= 0 {
            break;
        }
        total += n as usize;
    }
    buf.truncate(total);
    buf
}
