//! Claim 5: with `PRAGMA temp_store = MEMORY`, big sorts / index builds /
//! FTS rebuild / VACUUM create no temp files. Control run with
//! `temp_store = FILE` shows the detector works and whether SQLCipher temp
//! files would be plaintext.
//!
//! Detection: SQLite creates temp files ("etilqs_*") and unlinks them right
//! away, so a directory watch misses them. A watcher thread instead polls this
//! process's open fds (fcntl F_GETPATH) every ~0.5 ms and pread()s any new
//! file to look for a plaintext canary.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rand::SeedableRng;
use rand::rngs::StdRng;
use s2_storage::*;

const CANARY: &str = "TMPCANARY-plaintext-zqxj";

#[derive(Debug, Default)]
struct Seen {
    /// path -> (max bytes seen, canary seen in plaintext)
    files: BTreeMap<String, (usize, bool)>,
}

fn run_heavy_workload(temp_store: &str) -> (Seen, Vec<String>) {
    let dir = fresh_data_dir(&format!("temp-{}", temp_store.to_lowercase()));
    let db = dir.join("temp.db");
    let mut conn = open_encrypted(&db, &random_key(), &OpenOptions::default()).unwrap();
    create_schema(&conn).unwrap();
    conn.execute_batch(&format!(
        "PRAGMA temp_store = {temp_store}; PRAGMA cache_size = -256;" // 256 KiB cache -> sorter must spill
    ))
    .unwrap();

    // ~60 MB of text that will be sorted / indexed / FTS-rebuilt.
    {
        let tx = conn.transaction().unwrap();
        tx.execute_batch("CREATE TABLE big(id INTEGER PRIMARY KEY, text TEXT);").unwrap();
        tx.execute_batch(
            "INSERT INTO sources VALUES (1,'journal','bulk','h',datetime('now'),'private_only');",
        )
        .unwrap();
        let mut rng = StdRng::seed_from_u64(1);
        let mut ins = tx.prepare("INSERT INTO big(text) VALUES (?1)").unwrap();
        let mut ins_seg = tx
            .prepare("INSERT INTO source_segments(source_id, segment_index, text, token_count) VALUES (1, ?1, ?2, 60)")
            .unwrap();
        for i in 0..100_000i64 {
            let t = format!("{CANARY} {i} {}", random_sentence(&mut rng, 60));
            ins.execute([&t]).unwrap();
            if i < 30_000 {
                ins_seg.execute(rusqlite::params![i, t]).unwrap();
            }
        }
        drop(ins);
        drop(ins_seg);
        tx.commit().unwrap();
    }

    let tmpdir = std::env::temp_dir();
    let tmp_before: HashSet<_> = std::fs::read_dir(&tmpdir).unwrap().flatten().map(|e| e.path()).collect();
    let baseline: HashSet<String> = open_fd_paths().into_iter().map(|x| x.1).collect();

    let stop = Arc::new(AtomicBool::new(false));
    let seen = Arc::new(Mutex::new(Seen::default()));
    let watcher = {
        let stop = stop.clone();
        let seen = seen.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                for (fd, path) in open_fd_paths() {
                    if baseline.contains(&path) {
                        continue;
                    }
                    let bytes = pread_fd(fd, 8 << 20);
                    let canary = contains(&bytes, CANARY.as_bytes());
                    let mut s = seen.lock().unwrap();
                    let e = s.files.entry(path).or_insert((0, false));
                    e.0 = e.0.max(bytes.len());
                    e.1 |= canary;
                }
                std::thread::sleep(std::time::Duration::from_micros(500));
            }
        })
    };

    // Workload: big external sort, index build, FTS rebuild, VACUUM.
    let mut n = 0usize;
    {
        let mut st = conn.prepare("SELECT text FROM big ORDER BY random()").unwrap();
        let mut rows = st.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let t: String = r.get(0).unwrap();
            n += t.len();
        }
    }
    conn.execute_batch("CREATE INDEX big_text ON big(text);").unwrap();
    conn.execute_batch("INSERT INTO segments_fts(segments_fts) VALUES ('rebuild');").unwrap();
    conn.execute_batch("SELECT count(*) FROM (SELECT DISTINCT text FROM big);").unwrap();
    conn.execute_batch("VACUUM;").unwrap();
    assert!(n > 10_000_000);

    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    let tmp_after: Vec<String> = std::fs::read_dir(&tmpdir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| !tmp_before.contains(p))
        .map(|p| p.display().to_string())
        .collect();
    drop(conn);

    // Files present in the DB dir after close.
    let dir_files: Vec<String> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    eprintln!("[{temp_store}] db dir after close: {dir_files:?}");
    std::fs::remove_dir_all(&dir).unwrap();
    let seen = Arc::try_unwrap(seen).unwrap().into_inner().unwrap();
    (seen, tmp_after)
}

#[test]
fn temp_store_memory_creates_no_temp_files_and_file_mode_would_leak() {
    let (mem, mem_tmp) = run_heavy_workload("MEMORY");
    eprintln!("[MEMORY] new fds during workload: {:#?}", mem.files);
    eprintln!("[MEMORY] new TMPDIR entries: {mem_tmp:?}");
    let unexpected: Vec<_> = mem
        .files
        .keys()
        .filter(|p| !p.ends_with("temp.db") && !p.ends_with("temp.db-wal") && !p.ends_with("temp.db-shm"))
        .collect();
    assert!(unexpected.is_empty(), "temp files opened with temp_store=MEMORY: {unexpected:?}");
    assert!(mem.files.values().all(|(_, canary)| !canary), "plaintext in DB/WAL with MEMORY");

    // Control: temp_store = FILE.
    let (file, file_tmp) = run_heavy_workload("FILE");
    eprintln!("[FILE] new fds during workload: {:#?}", file.files);
    eprintln!("[FILE] new TMPDIR entries: {file_tmp:?}");
    let temp_files: Vec<_> = file.files.iter().filter(|(p, _)| p.contains("etilqs")).collect();
    // Built with LIBSQLITE3_FLAGS="-DSQLITE_TEMP_STORE=3", the pragma is ignored
    // and temp data never touches disk; otherwise the control must see files.
    let c = rusqlite::Connection::open_in_memory().unwrap();
    let ts3: bool = c
        .query_row("SELECT sqlite_compileoption_used('TEMP_STORE=3')", [], |r| r.get(0))
        .unwrap();
    if ts3 {
        assert!(temp_files.is_empty(), "TEMP_STORE=3 build must never open temp files");
        eprintln!("[FILE] TEMP_STORE=3 build: temp_store=FILE ignored, no temp files");
        return;
    }
    assert!(!temp_files.is_empty(), "control run should have opened etilqs_* temp files");
    let plaintext_temp = temp_files.iter().any(|(_, (_, c))| *c);
    eprintln!("[FILE] SQLCipher temp files contain plaintext canary: {plaintext_temp}");
}
