//! Spike S2 binary.
//!
//!   s2-storage bench                       performance numbers (use --release)
//!   s2-storage keychain-demo [--keep]      first run creates the key, later runs load it
//!   s2-storage keychain-delete             delete the demo Keychain item
//!   s2-storage writer <db> <hexkey> <wal|wal-exclusive|delete>
//!   s2-storage pending-tx <db> <hexkey> <wal|wal-exclusive|delete>
//!
//! `writer` / `pending-tx` are child processes driven by tests/disconnect.rs
//! (so a SIGBUS on volume loss kills the child, not the test harness).

use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

use rand::SeedableRng;
use rand::rngs::StdRng;
use s2_storage::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("bench") => bench(),
        Some("keychain-demo") => keychain_demo(args.iter().any(|a| a == "--keep")),
        Some("keychain-delete") => {
            println!("deleted: {:?}", delete_key(KEYCHAIN_SERVICE, "demo"));
        }
        Some("writer") => writer(&args[2], &args[3], args[4].parse().unwrap()),
        Some("profile") => profile(args[2] == "1", args[3].parse().unwrap(), args[4].parse().unwrap()),
        Some("pending-tx") => pending_tx(&args[2], &args[3], args[4].parse().unwrap()),
        _ => {
            eprintln!("usage: s2-storage bench | keychain-demo [--keep] | keychain-delete | writer ... | pending-tx ...");
            std::process::exit(2);
        }
    }
}

fn parse_key(hex_key: &str) -> Key {
    hex::decode(hex_key).unwrap().try_into().unwrap()
}

fn out(line: impl AsRef<str>) {
    let mut o = std::io::stdout().lock();
    writeln!(o, "{}", line.as_ref()).unwrap();
    o.flush().unwrap();
}

fn res<T: std::fmt::Debug>(r: rusqlite::Result<T>) -> String {
    match r {
        Ok(v) => format!("OK {v:?}"),
        Err(rusqlite::Error::SqliteFailure(e, msg)) => {
            format!("ERR code={:?} extended={} msg={:?}", e.code, e.extended_code, msg)
        }
        Err(e) => format!("ERR {e}"),
    }
}

/// Child: create schema, then commit 1 entry (4 segments) per transaction in
/// a loop until a write fails; then probe reads/writes/queries and close.
fn writer(db: &str, hex_key: &str, journal: Journal) {
    let key = parse_key(hex_key);
    let mut conn = open_encrypted(
        std::path::Path::new(db),
        &key,
        &OpenOptions { journal, ..Default::default() },
    )
    .unwrap();
    create_schema(&conn).unwrap();
    if journal != Journal::Delete {
        conn.execute_batch("PRAGMA wal_autocheckpoint = 0;").unwrap();
    }
    let mut rng = StdRng::seed_from_u64(3);
    insert_journal(&mut conn, &mut rng, 25, 4).unwrap();
    let mut committed: i64 = conn.query_row("SELECT count(*) FROM source_segments", [], |r| r.get(0)).unwrap();
    out(format!("COMMITTED {committed}"));
    out("READY");
    loop {
        match insert_journal(&mut conn, &mut rng, 1, 4) {
            Ok(_) => {
                committed += 4;
                out(format!("COMMITTED {committed}"));
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => {
                out(format!("LOG first failing write: {}", res::<()>(Err(e))));
                break;
            }
        }
    }
    out(format!(
        "LOG read count: {}",
        res(conn.query_row("SELECT count(*) FROM source_segments", [], |r| r.get::<_, i64>(0)))
    ));
    out(format!("LOG second write: {}", res(insert_journal(&mut conn, &mut rng, 1, 1).map(|r| r.len()))));
    let q = random_unit_vector(&mut rng);
    out(format!("LOG knn: {}", res(knn_metadata(&conn, &q, 5, &["private_only"]).map(|r| r.len()))));
    out(format!("LOG fts: {}", res(fts_search(&conn, "foret", &["private_only"], 5).map(|r| r.len()))));
    out(format!("LOG close: {:?}", conn.close().map_err(|(_, e)| e.to_string())));
    out("DONE");
}

/// Child: open, BEGIN, write a lot without committing, wait for "go" on
/// stdin (the parent detaches the volume meanwhile), then try COMMIT.
fn pending_tx(db: &str, hex_key: &str, journal: Journal) {
    let key = parse_key(hex_key);
    let conn = open_encrypted(
        std::path::Path::new(db),
        &key,
        &OpenOptions { journal, create: false, ..Default::default() },
    )
    .unwrap();
    let mut rng = StdRng::seed_from_u64(5);
    conn.execute_batch(
        "BEGIN;
         INSERT INTO sources VALUES (777777,'journal','pending','h',datetime('now'),'private_only');",
    )
    .unwrap();
    for i in 0..3000 {
        conn.execute(
            "INSERT INTO source_segments(source_id,segment_index,text,token_count) VALUES (777777,?1,?2,40)",
            rusqlite::params![i, random_sentence(&mut rng, 40)],
        )
        .unwrap();
    }
    out("TX_OPEN");
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).unwrap();
    out(format!("LOG COMMIT after detach: {}", res(conn.execute_batch("COMMIT"))));
    out(format!(
        "LOG read after commit attempt: {}",
        res(conn.query_row("SELECT count(*) FROM source_segments", [], |r| r.get::<_, i64>(0)))
    ));
    out(format!("LOG ROLLBACK: {}", res(conn.execute_batch("ROLLBACK"))));
    out(format!("LOG close: {:?}", conn.close().map_err(|(_, e)| e.to_string())));
    out("DONE");
}

fn keychain_demo(keep: bool) {
    let ((key, created), t) = time(|| get_or_create_key(KEYCHAIN_SERVICE, "demo").unwrap());
    println!(
        "{} key in Keychain service={KEYCHAIN_SERVICE} account=demo in {t:?}; fingerprint={}",
        if created { "CREATED" } else { "LOADED" },
        &hex::encode(key)[..8]
    );
    if !keep {
        println!("deleted: {:?}", delete_key(KEYCHAIN_SERVICE, "demo"));
    }
}

/// Isolate encryption / page-cache effects:
///   s2-storage profile <encrypted 0|1> <cache_size_kib> <entries (x4 segments)>
fn profile(encrypted: bool, cache_kib: i64, entries: usize) {
    let dir = fresh_data_dir("profile");
    let db = dir.join("p.db");
    let mut conn = if encrypted {
        open_encrypted(&db, &random_key(), &OpenOptions::default()).unwrap()
    } else {
        register_sqlite_vec();
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA temp_store=MEMORY;").unwrap();
        c
    };
    conn.execute_batch(&format!("PRAGMA cache_size = -{cache_kib};")).unwrap();
    create_schema(&conn).unwrap();
    let mut rng = StdRng::seed_from_u64(9);
    let (rows, t) = time(|| insert_journal(&mut conn, &mut rng, entries, 4).unwrap());
    let queries: Vec<Vec<f32>> = (0..20).map(|_| random_unit_vector(&mut rng)).collect();
    let mut knn = vec![];
    let mut knn_part = vec![];
    for q in &queries {
        knn.push(time(|| knn_metadata(&conn, q, 10, &["public_content"]).unwrap()).1);
        knn_part.push(time(|| knn_partition(&conn, q, 10, "public_content").unwrap()).1);
    }
    println!(
        "encrypted={encrypted} cache={cache_kib}KiB segments={}: insert {:.0} seg/s | KNN metadata median {} | KNN partition median {}",
        rows.len(),
        rows.len() as f64 / t.as_secs_f64(),
        ms(pct(knn, 0.5)),
        ms(pct(knn_part, 0.5))
    );
    drop(conn);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

fn pct(mut v: Vec<Duration>, p: f64) -> Duration {
    v.sort();
    v[((v.len() as f64 - 1.0) * p).round() as usize]
}

fn ms(d: Duration) -> String {
    format!("{:.3} ms", d.as_secs_f64() * 1e3)
}

fn bench() {
    let dir = fresh_data_dir("bench");
    let key = random_key();
    println!("# S2 bench (data dir on external SSD: {})", dir.display());

    // --- open + key derivation ---
    for mode in [KeyMode::Raw, KeyMode::Passphrase] {
        let db = dir.join(format!("open-{mode:?}.db"));
        {
            let c = open_encrypted(&db, &key, &OpenOptions { mode, ..Default::default() }).unwrap();
            create_schema(&c).unwrap();
        }
        let mut times = vec![];
        for _ in 0..10 {
            let (_c, t) = time(|| {
                open_encrypted(&db, &key, &OpenOptions { mode, create: false, ..Default::default() }).unwrap()
            });
            times.push(t);
        }
        let c = open_encrypted(&db, &key, &OpenOptions { mode, create: false, ..Default::default() }).unwrap();
        println!(
            "open+key+first read [{mode:?}] kdf_iter={}: median {} p90 {}",
            pragma_string(&c, "kdf_iter"),
            ms(pct(times.clone(), 0.5)),
            ms(pct(times, 0.9))
        );
    }

    // --- insert throughput by journal mode (1k segments, 1 tx and 1 tx/entry) ---
    for journal in [Journal::Wal, Journal::WalExclusive, Journal::Delete] {
        let db = dir.join(format!("journal-{journal:?}.db"));
        let mut conn = open_encrypted(&db, &key, &OpenOptions { journal, ..Default::default() }).unwrap();
        conn.execute_batch("PRAGMA cache_size = -262144;").unwrap();
        create_schema(&conn).unwrap();
        let mut rng = StdRng::seed_from_u64(1);
        let (_, t1) = time(|| insert_journal(&mut conn, &mut rng, 250, 4).unwrap());
        let (_, t2) = time(|| {
            for _ in 0..100 {
                insert_journal(&mut conn, &mut rng, 1, 4).unwrap();
            }
        });
        println!(
            "journal {journal:?}: 1000 segments in 1 tx {:.0} seg/s; 100 small tx (4 seg each) {:.2} ms/tx",
            1000.0 / t1.as_secs_f64(),
            t2.as_secs_f64() * 1e3 / 100.0
        );
    }

    // --- inserts / queries at two sizes ---
    for (entries, label) in [(250usize, "1k"), (2500usize, "10k")] {
        let db = dir.join(format!("lib-{label}.db"));
        let mut conn = open_encrypted(&db, &key, &OpenOptions::default()).unwrap();
        // Default cache (2 MiB) is pathological with vec0's ~4 MiB chunk blobs
        // under SQLCipher (see `profile`); use 256 MiB here.
        conn.execute_batch("PRAGMA cache_size = -262144;").unwrap();
        create_schema(&conn).unwrap();
        let mut rng = StdRng::seed_from_u64(9);
        let t = Instant::now();
        let rows = insert_journal(&mut conn, &mut rng, entries, 4).unwrap();
        let el = t.elapsed();
        // includes random generation of 1024 floats per row, 2 vec0 tables,
        // FTS trigger, relational rows; single transaction.
        println!(
            "\n## {} segments\ninsert (1 tx, 3 tables + FTS + 2x vec0): {} total, {:.0} segments/s",
            rows.len(),
            ms(el),
            rows.len() as f64 / el.as_secs_f64()
        );
        let size: u64 = db_files(&db).iter().map(|p| std::fs::metadata(p).unwrap().len()).sum();
        println!("db+wal size: {:.1} MB", size as f64 / 1e6);

        let queries: Vec<Vec<f32>> = (0..30).map(|_| random_unit_vector(&mut rng)).collect();
        let run = |name: &str, f: &mut dyn FnMut(&Vec<f32>) -> usize| {
            for q in queries.iter().take(3) {
                f(q); // warm-up
            }
            let mut ts = vec![];
            let mut n = 0;
            for q in &queries {
                let (k, t) = time(|| f(q));
                n = k;
                ts.push(t);
            }
            println!("{name:<48} median {:>10}  p90 {:>10}  (rows {n})", ms(pct(ts.clone(), 0.5)), ms(pct(ts, 0.9)));
        };
        run("KNN k=10 no filter (metadata table)", &mut |q| {
            knn_metadata(&conn, q, 10, &SCOPES).unwrap().len()
        });
        run("KNN k=10 metadata IN (public_content)", &mut |q| {
            knn_metadata(&conn, q, 10, &["public_content"]).unwrap().len()
        });
        run("KNN k=10 metadata IN (3 scopes)", &mut |q| {
            knn_metadata(&conn, q, 10, &["personal_agent", "professional", "public_content"]).unwrap().len()
        });
        run("KNN k=10 partition key = public_content", &mut |q| {
            knn_partition(&conn, q, 10, "public_content").unwrap().len()
        });
        run("KNN k=10 rowid IN (SELECT ... join scopes)", &mut |q| {
            knn_rowid_in(&conn, q, 10, &["public_content"]).unwrap().len()
        });
        let words = ["foret", "cafe AND creme", "\"cafe creme\"", "noel", "eleve*", "hopital OR theatre"];
        let wi = std::cell::Cell::new(0usize);
        run("FTS5 MATCH + scope join, top 10 by rank", &mut |_| {
            wi.set(wi.get() + 1);
            fts_search(&conn, words[wi.get() % words.len()], &["personal_agent", "public_content"], 10).unwrap().len()
        });
        drop(rows);
        conn.close().unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
