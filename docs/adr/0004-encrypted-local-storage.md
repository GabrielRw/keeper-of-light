# ADR 0004 — Encrypted Local Storage

- **Status:** Accepted
- **Date:** 2026-11-15
- **Evidence:** [Spike S2 report](../../spikes/s2-storage/REPORT.md)

## Context

The privacy docs require these to be protected at rest:

- sources, journal text and drafts;
- indexes, including the keyword index;
- embeddings, which count as sensitive.

There must be no plaintext temp files. The library may live on an external SSD that can be unplugged.

## Decision

**Store everything in one SQLCipher database file:** relational tables, the FTS5 keyword index and the sqlite-vec vector tables.

| Item | Choice |
| --- | --- |
| Driver | `rusqlite` 0.43 with `bundled-sqlcipher`. SQLCipher 4.20 / SQLite 3.54 uses CommonCrypto on macOS, so there is no OpenSSL dependency. |
| Vectors | `sqlite-vec` =0.1.9, linked statically and registered with `sqlite3_auto_extension`. There is exactly one copy of SQLite in the binary. |
| Key | 32 random bytes, stored in the macOS Keychain (`keyring` 4.x). Passed as a **raw key** (`x'…'`), which skips the 90–190 ms PBKDF2 cost. |
| Keyword search | FTS5 with `unicode61 remove_diacritics 2`. Verified on French text: noel = Noël, eleve = élève. |
| Scope filtering in vector search | **`rowid IN (SELECT chunk_id … WHERE scope IN (…))` allow-list** inside the KNN (revised 2026-11-16). Scope has one authoritative column (`sources.scope`), so there is no copy to keep in sync, and deleted or forgotten rows drop out automatically. S2 measured 3.1 ms against 3.4 ms for the metadata column at 10k vectors. **Filtering after the KNN is forbidden**: it returns too few results. |

### Mandatory connection settings

```sql
PRAGMA key = "x'<hex>'";      -- then force one read to verify the key
PRAGMA temp_store = MEMORY;   -- plus build flag SQLITE_TEMP_STORE=3
PRAGMA cache_size = -65536;   -- 64 MiB in M1; raise toward ~4 KiB × number of vectors (256 MiB at large scale)
PRAGMA foreign_keys = ON;
-- journal mode: see below
```

- Add `LIBSQLITE3_FLAGS="-DSQLITE_TEMP_STORE=3"` in `.cargo/config.toml`. Temp files that spill to disk were shown to contain journal text in clear. The flag only applies when cargo runs inside this repository, so a test (`temp_files_are_compiled_to_memory_only`) checks the compiled option.
- `PRAGMA secure_delete = ON` (from M2) so that forgotten content is overwritten, not just unlinked.
- **Journal mode:**
  - **Always** `WAL` + `locking_mode=EXCLUSIVE`, set **before the first read**, with a single connection (as implemented in M1). It is safe on external volumes, and one connection is enough for this app.
  - `DELETE` is the alternative if several connections are ever needed.
  - Plain shared-memory WAL on a disappearing volume crashes the app (SIGBUS).

### Handling a missing volume

- Open existing libraries **without** `SQLITE_OPEN_CREATE`, so a missing volume is never silently replaced by a new empty database.
- A lost volume surfaces as `SQLITE_CORRUPT` or `IOERR_*`. Before treating an error as corruption, check that the volume and path still exist. Never auto-repair or recreate in that case. Show a "library unavailable" state instead.

## Consequences

- One file to back up, export and delete. Encryption covers WAL frames and the index; only SQLite's 32-byte WAL header is plaintext.
- Decrypted pages live in process RAM (the 256 MiB cache). That is acceptable: the privacy docs already state that local processing cannot protect an unlocked, compromised device.
- sqlite-vec is pre-1.0 and searches by brute force: fine up to about 10^5 vectors (8 ms for KNN over 10k vectors). Revisit if libraries grow beyond that.
- The Keychain shows access prompts for unsigned dev builds that change between runs. Production must be a stable, Developer-ID-signed app.
- Fallbacks if needed later: a second encrypted file attached for vectors, or vendored OpenSSL for Windows/Linux parity.
