# Spike S2: Encrypted storage + FTS5 + sqlite-vec

> Date: 2026-11-15. Machine: MacBook Air M4, macOS (Darwin 27), Rust 1.99.1, Xcode clang 21.
> Data dir: `spikes/s2-storage/data/`, on the external APFS SSD "Crucial X9" (USB).
> Status: all claims tested with running code. `cargo test` passes (6 integration tests).

## Verdict

**Yes.** One SQLCipher-encrypted SQLite file holds normal tables, an FTS5 index and sqlite-vec `vec0` tables together.

- sqlite-vec links against the SQLCipher build, and there is only one copy of SQLite in the binary.
- The key comes from the macOS Keychain.
- Nothing readable reaches disk: the main file, the WAL, the FTS index and the vectors are all encrypted. Temp files stay in memory.

Caveats:

1. **The default page cache is far too small for vec0 under SQLCipher.**
   - With the 2 MiB default: about 176 inserts/s, and KNN takes 43 ms over 4k rows.
   - With `PRAGMA cache_size=-262144` (256 MiB): 6–11k inserts/s, and KNN takes 0.3–8 ms.
   - Once pages are in the cache, encryption costs almost nothing.
2. **WAL with the shared-memory index crashes the process with SIGBUS when the external volume disappears.** The `-shm` file is memory-mapped. Data is not corrupted, but the app dies. On removable volumes, use WAL + `locking_mode=EXCLUSIVE` (heap wal-index, one connection) or `journal_mode=DELETE`.
3. **Temp files are plaintext if they reach disk.** Keep `temp_store=MEMORY` and build with `SQLITE_TEMP_STORE=3`.
4. **The vec0 scope column is a copy.** Update it in the same transaction as `journal_entries`, or use a `rowid IN (SELECT …)` allow-list.

## Crate versions and features

| Crate | Version | Notes |
| --- | --- | --- |
| rusqlite | 0.43.0 | `bundled-sqlcipher` |
| libsqlite3-sys | 0.40.0 | via rusqlite |
| sqlcipher-src | 420.0.0+sqlcipher-4.20.0-sqlite-3.54.1 | SQLCipher 4.20.0 community, SQLite 3.54.1 |
| sqlite-vec | =0.1.9 | Latest stable. Registered with `sqlite3_auto_extension`. |
| keyring | 4.2.0 (`v1`) | keyring-core 1.0.1, apple-native-keyring-store 1.0.2 (login keychain), security-framework 3.7.0 |
| getrandom 0.3.4, rand 0.9.5, hex 0.4.3, libc 0.2.191 | | Key, test data, fd inspection |

### `bundled-sqlcipher` vs `-vendored-openssl`

Both build and work.

- **`bundled-sqlcipher` (chosen):** needs no OpenSSL.
  - When `OPENSSL_DIR` and `OPENSSL_LIB_DIR` are unset on Apple, the build defines `SQLCIPHER_CRYPTO_CC` and links Security and CoreFoundation, so `cipher_provider=commoncrypto`.
  - The binary links only system frameworks.
  - If `OPENSSL_DIR` is set, the build silently switches to that OpenSSL, linked dynamically.
- **`bundled-sqlcipher-vendored-openssl`:** gives `cipher_provider=openssl` (OpenSSL 3.6.3, static, about 1m46s for the first build). Only worth it for cross-platform parity.

**Compile options:** ENABLE_FTS5, FTS3, JSON1, RTREE, LOAD_EXTENSION, HAS_CODEC, TEMP_STORE=2, THREADSAFE=1.
**Defaults:** kdf_iter=256000 (PBKDF2-HMAC-SHA512), cipher_page_size=4096.

### One copy of SQLite

- sqlite-vec is compiled with `-DSQLITE_CORE`. Its archive `libsqlite_vec0.a` defines no `sqlite3_*` symbols other than `sqlite3_vec_init`.
- It has 74 undefined `sqlite3_*` references, which the linker resolves against SQLCipher.
- The binary defines `_sqlite3_open_v2` once and does not link `libsqlite3.dylib`. There were no duplicate-symbol errors.
- `cipher_version`, `sqlite_version()` and `vec_version()` all answer on the same keyed connection.

## What was built

- **`open_encrypted()`:** runs `PRAGMA key`, sets `temp_store=MEMORY`, forces a first read to verify the key, sets the journal mode, and turns on `foreign_keys`.
- **Schema:** trimmed from ARCHITECTURE.md §9: `sources`, `source_segments`, `journal_entries`.
- **FTS:** an external-content FTS5 table, `segments_fts`, over `source_segments.text`. Triggers keep it in sync. It uses the `unicode61 remove_diacritics 2` tokenizer.
- **Vector tables:**
  - `segment_vec(segment_id INTEGER PRIMARY KEY, embedding float[1024] distance_metric=cosine, privacy_scope TEXT /*metadata*/, +source_id INTEGER)`
  - `segment_vec_part(segment_id INTEGER PRIMARY KEY, privacy_scope TEXT PARTITION KEY, embedding float[1024] distance_metric=cosine)`
- **Test data:** 250 entries × 4 segments = 1,000 rows of random French text, with random unit 1024-d vectors. The four privacy scopes are assigned round-robin.

## Scope filtering inside vector queries

Each approach was compared with an exact brute-force top-k computed over the allowed rows only.

| Approach | SQL | Result |
| --- | --- | --- |
| A. Metadata column | `embedding MATCH ? AND k=10 AND privacy_scope IN (…)` (also `=` and `!=`) | ✅ Filter applied during the scan: k allowed rows, exact, no leak. **Recommended.** |
| B. Partition key | `… AND privacy_scope = 'public_content'` | ✅ Fastest for one scope. ⚠️ `IN (a,b)` returns k rows per partition (20 for k=10), so re-sort and limit yourself. |
| C. rowid allow-list | `… AND segment_id IN (SELECT s.id FROM source_segments s JOIN journal_entries j … WHERE j.privacy_scope IN (…))` | ✅ Exact, no leak, no copied column (uses `sqlite3_vtab_in`). |
| D. Post-filter | KNN, then JOIN + WHERE | No leak, but under-fills: 3 of 10 rows (public), 8 of 10 (agent). **Do not use.** |

- After a scope change made in one transaction (`journal_entries` + `segment_vec`), the row disappears from A and C.
- FTS filters through a join with `j.privacy_scope IN (SELECT value FROM json_each(?))`.
- French FTS matches noel, eleve, naive, foret, deja, `cafe AND creme`, the phrase `"cafe creme"`, `élève`, `ELEVE` and `eleve*`.

## Encryption verification

- The file has no `SQLite format 3\0` header. Its first 16 bytes are SQLCipher's random salt.
- These canaries were searched for: a unique text string with accents, an FTS-only token, the raw bytes of a stored vector, `CREATE`, `source_segments` and `forêt`.
  - **None was found** in the `.db`, the `-wal` (22 MB, not yet checkpointed) or the `-shm`.
  - A plaintext control file with the same data is detected by the same search, so the check works.
- Only the 32-byte WAL header is plaintext, as SQLite designs it.
- Wrong key, no key, and the raw key used as a passphrase all fail with "file is not a database". The key is derived lazily, so a read is forced right after `PRAGMA key`.

## Keychain

- `Entry::new(service, account)`, `get_secret` (`Error::NoEntry` if missing), `set_secret` and `delete_credential` all work. The key is 32 random bytes stored as a login-keychain generic password.
- Timing: create about 11–15 ms, load about 2–6 ms. Tests delete the item afterwards (Drop guard, unique account per run).
- No prompt when the same binary creates and reads the item.
- **One anomaly:** when a different unsigned build read the item (created by the release build, read by the debug build), loading took 5.85 s instead of about 6 ms. This is consistent with a Keychain access dialog that someone answered.
- Production should be a stable, Developer-ID-signed app. The data-protection keychain (`protected` feature) needs a signed app with an entitlement.
- No items remain.

## Temp files and WAL

**Method:** SQLite unlinks `etilqs_*` temp files right after creating them, so watching `$TMPDIR` sees nothing. Instead, a watcher thread polls the process's own fds every 0.5 ms (`/dev/fd` + `fcntl(F_GETPATH)`) and `pread`s each new file to look for a canary.

**Workload:** 100k rows (about 60 MB of text) with a 256 KiB cache. Operations: `ORDER BY random()`, `CREATE INDEX`, an FTS rebuild over 30k rows, `DISTINCT`, then `VACUUM`.

| Setting | New fds during workload | Plaintext found |
| --- | --- | --- |
| `temp_store=MEMORY` | none | n/a |
| `temp_store=FILE` | 5 `etilqs_*` files of up to 8 MB+ | **4 of 5 contain journal text in clear** |
| `SQLITE_TEMP_STORE=3` build + `FILE` | none (the pragma is ignored) | n/a |

**Recommendation:** add `[env] LIBSQLITE3_FLAGS="-DSQLITE_TEMP_STORE=3"` to `.cargo/config.toml`. Verified: `compile_options` then shows `TEMP_STORE=3`.

**WAL:**
- WAL frames are encrypted, and `-shm` holds only the index.
- checkpoint(TRUNCATE) + close leaves only the `.db` file.
- On external volumes, use WAL + EXCLUSIVE or DELETE (see below).

## Disconnect simulation

**Setup:**
- A 96 MB APFS image stored on the Crucial X9, mounted under `/Volumes`.
- A child process commits 4 segments per transaction in a loop while the parent runs `hdiutil detach -force` (70–240 ms).
- Phase 2: a 3,000-row transaction is left open at detach, then `COMMIT` is attempted.
- After re-attach, checks: `integrity_check`, `cipher_integrity_check`, FTS `integrity-check`, and relational vs vec0 row counts.
- The real drive was never ejected.

| Mode | When the volume vanishes | Errors seen by rusqlite | After re-attach |
| --- | --- | --- | --- |
| WAL (shared `-shm`) | SIGBUS: process killed, in both phases | n/a | OK. 452/452 commits survived; the open transaction was rolled back. |
| WAL + EXCLUSIVE | Graceful | First write: SQLITE_ERROR "Internal sqlite-vec error: could not write vector blob". Then SQLITE_CORRUPT(11); KNN returns "chunks iter error". COMMIT → IOERR_WRITE(778), then IOERR_FSTAT(1802). Close OK. | OK. 380/380 survived; the open transaction was rolled back. |
| DELETE, sync=FULL | Graceful | SQLITE_CORRUPT(11). COMMIT → IOERR_CORRUPTFS(8458). Close OK. | OK. 300/300 survived; the open transaction was rolled back. |

- While the volume is detached, opening with or without CREATE fails with "unable to open database file". Nothing falls back to another location.
- There was no corruption in any mode.
- EXCLUSIVE must be set **before the first read** of an existing WAL database.
- **Volume loss shows up as SQLITE_CORRUPT.** The app must therefore:
  - check that the volume and path still exist before treating an error as corruption;
  - never repair or recreate the database in that case;
  - open existing libraries without `SQLITE_OPEN_CREATE`.
- **Limit:** a detached disk image is not a physical yank. The host cache may have saved writes that a real unplug would lose. Use `synchronous=FULL` where every save must be durable.

## Performance (release build, DB on the external SSD)

- **Open + key + first read:** raw `x'…'` key 0.3–0.8 ms; passphrase (kdf_iter 256000) 87–194 ms.
- **Keychain:** create about 11–15 ms, load about 2–6 ms.
- **Inserts with a 256 MiB cache** (3 relational rows + FTS + 2 vec0 rows per segment):
  - 1k segments in one transaction: 6,372 seg/s, 44.6 MB.
  - 10k segments in one transaction: 10,779 seg/s, 201 MB (about half that size with one vec0 table).
  - Small transaction (4 segments): WAL 1.18 ms, WAL-exclusive 1.15 ms, DELETE 4.23 ms.

| Query (k=10, median) | 1k | 10k (p90) |
| --- | --- | --- |
| KNN, no filter | 0.83 ms | 8.2 ms (8.7) |
| KNN, metadata IN (public) | 0.33 ms | 3.4 ms (3.6) |
| KNN, metadata IN (3 scopes) | 0.68 ms | 6.9 ms (7.0) |
| KNN, partition key | 0.27 ms | 1.8 ms (1.9) |
| KNN, rowid IN | 0.31 ms | 3.1 ms (3.2) |
| FTS + scope join | 0.27 ms | 2.0 ms (3.4) |

**Cache-size effect** (4k segments):

| Setup | Insert | KNN metadata | KNN partition |
| --- | --- | --- | --- |
| Plaintext, 2 MiB | 732/s | 7.8 ms | 2.9 ms |
| Plaintext, 256 MiB | 5,639/s | 6.6 ms | 2.5 ms |
| **SQLCipher, 2 MiB** | **176/s** | **43 ms** | 11.6 ms |
| SQLCipher, 256 MiB | 5,462/s | 2.7 ms | 1.4 ms |

**Why:** vec0 chunk BLOBs are about 1024 vectors × 4 KiB, roughly 4 MiB each, and every page miss costs a decrypt plus an HMAC check. Size the cache to about 4 KiB × the number of vectors, or lower vec0's `chunk_size`. Note that decrypted pages live in process RAM.

## Gotchas

1. Set `cache_size` large. The default is 10–30× slower under SQLCipher.
2. No shared-memory WAL on external volumes (SIGBUS). Set EXCLUSIVE before the first read, or use DELETE.
3. Temp files are plaintext if they spill to disk. Use MEMORY plus `SQLITE_TEMP_STORE=3`.
4. The key is derived lazily. Force a read after `PRAGMA key`.
5. A raw key and a passphrase are different keys. Use a raw key: PBKDF2 adds about 90–190 ms per open for no gain on a random 256-bit key.
6. Partition key + `IN` returns k rows per partition.
7. The vec0 scope column is a copy. Update it in the same transaction.
8. Volume loss looks like SQLITE_CORRUPT, and sqlite-vec hides the underlying I/O errors.
9. Open existing libraries without CREATE.
10. The Keychain prompts after rebuilds of unsigned binaries, so sign the app. keyring 4.x has a new API compared with the 3.x examples online.
11. `hdiutil -mountpoint` on the SSD is denied without root, and `hdiutil` shows a deprecation warning.
12. Setting `OPENSSL_DIR` switches the crypto provider.
13. sqlite-vec is pre-1.0 and uses brute-force search: fine up to about 10^5 vectors.

## Fallbacks (not needed)

- A second SQLCipher file for vectors (`ATTACH … KEY`), or an in-memory index built at unlock.
- Vendored OpenSSL.
- DELETE journal mode for multiple connections, or shared WAL only when the library is on the internal disk.

## How to run

```bash
cd spikes/s2-storage
cargo test                              # all claims, about 1 min
cargo test --release -- --nocapture     # with diagnostics
cargo run --release -- bench
cargo run --release -- profile 1 2000 1000   # encrypted, default cache
cargo run --release -- keychain-demo --keep  # CREATED, then LOADED
cargo run --release -- keychain-delete
```

| Test file | Claims covered |
| --- | --- |
| `tests/storage.rs` | 1, 3, 4 |
| `tests/keychain.rs` | 2 |
| `tests/tempfiles.rs` | 5 |
| `tests/disconnect.rs` | 6: three journal modes, via child processes of the binary |
| `bench` / `profile` in `src/main.rs` | 7 |
