//! Claims 1, 3, 4: SQLCipher opens with a key; one encrypted file holds normal
//! tables + FTS5 + sqlite-vec; scope filtering inside the vector query; the
//! file (and its WAL) contain no plaintext; the wrong key fails.

use rand::SeedableRng;
use rand::rngs::StdRng;
use s2_storage::*;

const PUBLIC_ONLY: &[&str] = &["public_content"];
const AGENT_CTX: &[&str] = &["personal_agent", "professional", "public_content"];

#[test]
fn build_has_sqlcipher_fts5_and_sqlite_vec_in_one_library() {
    let dir = fresh_data_dir("features");
    let db = dir.join("features.db");
    let conn = open_encrypted(&db, &random_key(), &OpenOptions::default()).unwrap();

    let cipher_version: String = conn.query_row("PRAGMA cipher_version", [], |r| r.get(0)).unwrap();
    let provider: String = conn.query_row("PRAGMA cipher_provider", [], |r| r.get(0)).unwrap();
    let provider_version: String =
        conn.query_row("PRAGMA cipher_provider_version", [], |r| r.get(0)).unwrap();
    let (sqlite_version, vec_version): (String, String) = conn
        .query_row("SELECT sqlite_version(), vec_version()", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    let fts5: i64 = conn
        .query_row("SELECT sqlite_compileoption_used('ENABLE_FTS5')", [], |r| r.get(0))
        .unwrap();
    let opts: Vec<String> = conn
        .prepare("PRAGMA compile_options")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let kdf_iter = pragma_string(&conn, "kdf_iter");
    let page_size = pragma_string(&conn, "cipher_page_size");
    let temp_store = pragma_string(&conn, "temp_store");
    eprintln!("cipher_version={cipher_version} provider={provider} {provider_version}");
    eprintln!("sqlite_version={sqlite_version} vec_version={vec_version} fts5={fts5}");
    eprintln!("kdf_iter={kdf_iter} cipher_page_size={page_size} temp_store={temp_store}");
    eprintln!("compile_options={opts:?}");

    assert!(cipher_version.starts_with('4'), "{cipher_version}");
    // On macOS without OPENSSL_DIR, libsqlite3-sys builds SQLCipher against CommonCrypto.
    assert_eq!(provider, "commoncrypto");
    assert_eq!(fts5, 1);
    assert!(vec_version.starts_with("v0.1"));
    // vec0 lives in the same connection as the cipher codec: create one.
    conn.execute_batch("CREATE VIRTUAL TABLE t USING vec0(e float[4]); INSERT INTO t(rowid,e) VALUES (1,'[1,2,3,4]');")
        .unwrap();
    assert_eq!(temp_store, "Integer(2)"); // MEMORY
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn one_encrypted_file_holds_tables_fts5_and_vec0_with_scope_filtering() {
    let dir = fresh_data_dir("store");
    let db = dir.join("library.db");
    let key = random_key();
    let mut conn = open_encrypted(&db, &key, &OpenOptions::default()).unwrap();
    create_schema(&conn).unwrap();

    let mut rng = StdRng::seed_from_u64(42);
    // 250 entries x 4 segments = 1000 segments / vectors.
    let rows = insert_journal(&mut conn, &mut rng, 250, 4).unwrap();
    assert_eq!(rows.len(), 1000);
    let n: i64 = conn.query_row("SELECT count(*) FROM segment_vec", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1000);

    // ---- FTS5 with French diacritics (unicode61 remove_diacritics 2) ----
    conn.execute(
        "INSERT INTO sources(id, kind, display_name, content_hash, imported_at, default_permission_scope)
         VALUES (100000, 'journal', 'fts probe', 'x', datetime('now'), 'public_content')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO journal_entries(id, created_at, source_id, entry_kind, privacy_scope, processing_status)
         VALUES (100000, datetime('now'), 100000, 'text', 'public_content', 'indexed')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO source_segments(id, source_id, segment_index, text, token_count)
         VALUES (100000, 100000, 0, 'À Noël, l''élève naïve a bu un café crème près de la forêt, déjà.', 12)",
        [],
    )
    .unwrap();
    for (q, must_hit) in [
        ("noel", true),            // Noël
        ("eleve", true),           // élève
        ("naive", true),           // naïve
        ("cafe AND creme", true),  // café crème
        ("foret", true),           // forêt
        ("deja", true),            // déjà
        ("\"cafe creme\"", true),  // phrase
        ("élève", true),           // accented query also folds
        ("ELEVE", true),           // case folding
        ("eleve*", true),          // prefix
    ] {
        let hits = fts_search(&conn, q, PUBLIC_ONLY, 50).unwrap();
        let found = hits.iter().any(|h| h.0 == 100000);
        eprintln!("fts {q:>18} -> {} hits (probe found: {found}) e.g. {:?}", hits.len(), hits.first());
        assert_eq!(found, must_hit, "query {q}");
        assert!(hits.iter().all(|h| h.1 == "public_content"), "scope leak in FTS");
    }
    // The public probe row must not appear when only private_only is allowed.
    let private_hits = fts_search(&conn, "noel", &["private_only"], 1000).unwrap();
    assert!(private_hits.iter().all(|h| h.1 == "private_only"));
    assert!(!private_hits.iter().any(|h| h.0 == 100000));

    // ---- KNN, scope filter inside the vector query ----
    let q = random_unit_vector(&mut rng);
    for (name, allowed) in [("public only", PUBLIC_ONLY), ("agent ctx", AGENT_CTX)] {
        let truth = brute_force_knn(&rows, &q, 10, allowed);

        // A: metadata column IN (...)
        let a = knn_metadata(&conn, &q, 10, allowed).unwrap();
        assert_eq!(a.len(), 10, "{name}: metadata filter must still return k rows");
        assert!(a.iter().all(|r| allowed.contains(&r.1.as_str())), "{name}: leak via metadata");
        assert_eq!(a.iter().map(|r| r.0).collect::<Vec<_>>(), truth, "{name}: metadata != exact");

        // C: segment_id IN (SELECT ... FROM relational tables)
        let c = knn_rowid_in(&conn, &q, 10, allowed).unwrap();
        assert!(c.iter().all(|r| allowed.contains(&r.1.as_str())), "{name}: leak via rowid IN");
        assert_eq!(c.iter().map(|r| r.0).collect::<Vec<_>>(), truth, "{name}: rowid IN != exact");

        // D: post-filter: safe but under-fills
        let d = knn_post_filter(&conn, &q, 10, allowed).unwrap();
        assert!(d.iter().all(|r| allowed.contains(&r.1.as_str())));
        eprintln!(
            "knn {name}: metadata={} rowid_in={} post_filter={} (of k=10)",
            a.len(),
            c.len(),
            d.len()
        );
    }

    // B: partition key, single scope
    let truth = brute_force_knn(&rows, &q, 10, PUBLIC_ONLY);
    let b = knn_partition(&conn, &q, 10, "public_content").unwrap();
    assert!(b.iter().all(|r| r.1 == "public_content"));
    assert_eq!(b.iter().map(|r| r.0).collect::<Vec<_>>(), truth);
    // Partition key with IN (...) — report whether supported.
    // GOTCHA: partition key + IN (...) runs one KNN per partition and returns
    // k rows PER PARTITION (not a global top-k). Still no leak, but callers
    // must re-sort and LIMIT themselves.
    let part_in: Vec<(i64, String, f64)> = conn
        .prepare(
            "SELECT segment_id, privacy_scope, distance FROM segment_vec_part
             WHERE embedding MATCH ?1 AND k = 10 AND privacy_scope IN ('public_content','professional')",
        )
        .unwrap()
        .query_map([vec_to_blob(&q)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    eprintln!("partition key IN(...) with k=10 -> {} rows", part_in.len());
    assert!(part_in.iter().all(|r| r.1 == "public_content" || r.1 == "professional"));
    let mut merged = part_in.clone();
    merged.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
    merged.truncate(10);
    assert_eq!(
        merged.iter().map(|r| r.0).collect::<Vec<_>>(),
        brute_force_knn(&rows, &q, 10, &["public_content", "professional"])
    );
    // Metadata != (deny-list form)
    let neq: Vec<String> = conn
        .prepare(
            "SELECT privacy_scope FROM segment_vec
             WHERE embedding MATCH ?1 AND k = 10 AND privacy_scope != 'private_only'",
        )
        .unwrap()
        .query_map([vec_to_blob(&q)], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(neq.len(), 10);
    assert!(neq.iter().all(|s| s != "private_only"));

    // ---- Scope change: metadata must be updated with the relational row ----
    let top_public = knn_metadata(&conn, &q, 1, PUBLIC_ONLY).unwrap()[0].0;
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "UPDATE journal_entries SET privacy_scope = 'private_only'
             WHERE source_id = (SELECT source_id FROM source_segments WHERE id = ?1)",
            [top_public],
        )
        .unwrap();
        tx.execute(
            "UPDATE segment_vec SET privacy_scope = 'private_only'
             WHERE segment_id IN (SELECT s2.id FROM source_segments s1 JOIN source_segments s2
                                  ON s2.source_id = s1.source_id WHERE s1.id = ?1)",
            [top_public],
        )
        .unwrap();
        tx.commit().unwrap();
    }
    let after = knn_metadata(&conn, &q, 10, PUBLIC_ONLY).unwrap();
    assert!(!after.iter().any(|r| r.0 == top_public), "re-scoped row still returned");
    let after_c = knn_rowid_in(&conn, &q, 10, PUBLIC_ONLY).unwrap();
    assert!(!after_c.iter().any(|r| r.0 == top_public));

    // Round-trip: close and reopen with the same key, data still there.
    drop(conn);
    let conn = open_encrypted(&db, &key, &OpenOptions { create: false, ..Default::default() }).unwrap();
    let n: i64 = conn.query_row("SELECT count(*) FROM segments_fts", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1001);
    let ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ok, "ok");
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Claim 4: no SQLite header, no plaintext (tables, FTS, vectors, WAL),
/// wrong key fails. A plaintext control DB proves the detector works.
#[test]
fn file_and_wal_contain_no_plaintext_and_wrong_key_fails() {
    let dir = fresh_data_dir("enc");
    let db = dir.join("enc.db");
    let plain_db = dir.join("control-plaintext.db");
    let key = random_key();

    // Distinctive canaries.
    let text_canary = "ZQXJ-canary-Kœur-déjà-vu-élève-4815162342";
    let fts_only_token = "zqxjftsonlytoken"; // goes to FTS too
    let mut canary_vec = vec![0f32; DIM];
    for (i, x) in canary_vec.iter_mut().enumerate() {
        *x = 1234.5678 + i as f32; // recognisable float bytes
    }
    let vec_needle = vec_to_blob(&canary_vec[..8]); // 32 bytes

    let populate = |conn: &mut rusqlite::Connection| {
        create_schema(conn).unwrap();
        let mut rng = StdRng::seed_from_u64(7);
        insert_journal(conn, &mut rng, 50, 4).unwrap();
        conn.execute_batch(&format!(
            "INSERT INTO sources VALUES (900000,'journal','canary','h',datetime('now'),'private_only');
             INSERT INTO journal_entries VALUES (900000,datetime('now'),900000,'text','private_only','indexed');
             INSERT INTO source_segments(id,source_id,segment_index,text,token_count)
               VALUES (900000,900000,0,'{text_canary} {fts_only_token}',3);"
        ))
        .unwrap();
        conn.execute(
            "INSERT INTO segment_vec(segment_id, embedding, privacy_scope, source_id) VALUES (900000, ?1, 'private_only', 900000)",
            [vec_to_blob(&canary_vec)],
        )
        .unwrap();
    };

    // --- encrypted DB, keep it open with WAL un-checkpointed ---
    let mut conn = open_encrypted(&db, &key, &OpenOptions::default()).unwrap();
    conn.execute_batch("PRAGMA wal_autocheckpoint = 0;").unwrap();
    populate(&mut conn);
    let wal = dir.join("enc.db-wal");
    let wal_bytes = std::fs::read(&wal).unwrap();
    assert!(wal_bytes.len() > 100_000, "expected un-checkpointed data in WAL");
    // WAL header magic (0x377f0682/3) is plaintext by design; frames are not.
    eprintln!("WAL size {} header {:02x?}", wal_bytes.len(), &wal_bytes[..4]);
    for (name, needle) in [
        ("text canary", text_canary.as_bytes()),
        ("fts token", fts_only_token.as_bytes()),
        ("vector bytes", &vec_needle[..]),
        ("schema sql", b"CREATE VIRTUAL TABLE".as_slice()),
        ("french word", "forêt".as_bytes()),
    ] {
        assert!(!contains(&wal_bytes, needle), "{name} found in plaintext in WAL");
    }

    // FTS index really holds the token (so absence on disk is meaningful).
    let hits = fts_search(&conn, fts_only_token, &["private_only"], 5).unwrap();
    assert_eq!(hits.len(), 1);

    // Checkpoint into the main file and close.
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    drop(conn);

    let all: Vec<_> = db_files(&db);
    eprintln!("files after close: {all:?}");
    let main_bytes = std::fs::read(&db).unwrap();
    assert_ne!(&main_bytes[..16], SQLITE_HEADER, "SQLite header present -> not encrypted");
    for f in &all {
        let bytes = std::fs::read(f).unwrap();
        for (name, needle) in [
            ("text canary", text_canary.as_bytes()),
            ("fts token", fts_only_token.as_bytes()),
            ("vector bytes", &vec_needle[..]),
            ("schema sql", b"CREATE".as_slice()),
            ("table name", b"source_segments".as_slice()),
            ("sqlite header", SQLITE_HEADER.as_slice()),
            ("french word", "forêt".as_bytes()),
        ] {
            assert!(!contains(&bytes, needle), "{name} found in {}", f.display());
        }
    }
    // Also with the system grep, as the spike brief asks.
    let out = std::process::Command::new("grep")
        .args(["-c", "-a", text_canary, db.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "0");

    // --- control: same data in a plaintext DB IS detectable ---
    {
        let mut p = rusqlite::Connection::open(&plain_db).unwrap();
        populate(&mut p);
    }
    let pbytes = std::fs::read(&plain_db).unwrap();
    assert_eq!(&pbytes[..16], SQLITE_HEADER);
    assert!(contains(&pbytes, text_canary.as_bytes()));
    assert!(contains(&pbytes, fts_only_token.as_bytes()));
    assert!(contains(&pbytes, &vec_needle));

    // --- wrong key / no key / raw-vs-passphrase mismatch all fail ---
    let wrong = open_encrypted(&db, &random_key(), &OpenOptions { create: false, ..Default::default() });
    let wrong_err = wrong.err().expect("wrong key must fail").to_string();
    eprintln!("wrong key error: {wrong_err}");
    assert!(wrong_err.contains("file is not a database"), "{wrong_err}");

    let no_key = rusqlite::Connection::open(&db)
        .and_then(|c| c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)));
    eprintln!("no key error: {:?}", no_key.as_ref().err().map(|e| e.to_string()));
    assert!(no_key.is_err());

    let mismatched = open_encrypted(
        &db,
        &key,
        &OpenOptions { mode: KeyMode::Passphrase, create: false, journal: Journal::Wal },
    );
    assert!(mismatched.is_err(), "raw key used as passphrase must fail");

    // And the right key still works.
    let conn = open_encrypted(&db, &key, &OpenOptions { create: false, ..Default::default() }).unwrap();
    let n: i64 = conn.query_row("SELECT count(*) FROM source_segments", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 201);
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}
