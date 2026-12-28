//! Integration tests for the encrypted library (M1 exit criteria).

use std::path::Path;

use pai_adapters_storage::{Library, LibraryError, OpenMode};
use pai_application::ports::{JournalRepository, LibraryKey};
use pai_application::testing::contract;
use pai_domain::ids::{JournalEntryId, SegmentId, SourceId, TurnId};
use pai_domain::journal::{CaptureIds, capture_text_entry};
use pai_domain::time::Timestamp;
use uuid::Uuid;

fn key(b: u8) -> LibraryKey {
    LibraryKey::from_bytes([b; 32])
}

fn ids(n: u128) -> CaptureIds {
    CaptureIds {
        source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 1)),
        segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 2)),
        entry: JournalEntryId::from_uuid(Uuid::from_u128(n * 10 + 3)),
        turn: TurnId::from_uuid(Uuid::from_u128(n * 10 + 4)),
    }
}

fn now() -> Timestamp {
    Timestamp::new(1_794_823_200_000, 60).unwrap()
}

fn read_all(dir: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        all.extend(std::fs::read(entry.unwrap().path()).unwrap());
    }
    all
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn sqlcipher_library_honours_the_contracts() {
    let tmp = tempfile::tempdir().unwrap();
    let counter = std::cell::Cell::new(0);
    let make = || {
        counter.set(counter.get() + 1);
        let path = tmp.path().join(format!("lib-{}.db", counter.get()));
        Library::open(&path, &key(1), OpenMode::CreateIfMissing).unwrap()
    };
    contract::journal_repository(make);
    contract::keyword_search(make);
    contract::vector_index(make);
    contract::conversation_repository(make);
    contract::memory_repository(make);
    contract::note_repository(make);
    contract::calendar_repository(make);
    contract::style_repository(make);
    contract::style_profile_repository(make);
    contract::style_eval_repository(make);
}

#[test]
fn entries_survive_closing_and_reopening() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("library.db");
    let c = capture_text_entry("Persisté après redémarrage.", now(), ids(1)).unwrap();
    {
        let lib = Library::open(&path, &key(1), OpenMode::CreateIfMissing).unwrap();
        lib.save_capture(&c).unwrap();
    }
    let lib = Library::open(&path, &key(1), OpenMode::ExistingOnly).unwrap();
    assert_eq!(
        lib.get_entry(c.entry.id).unwrap().unwrap().text,
        "Persisté après redémarrage."
    );
}

#[test]
fn file_and_wal_contain_no_plaintext() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("library.db");
    let canary = "CANARY-forêt-7f3a91 secret journal text";
    let mut lib = Some(Library::open(&path, &key(1), OpenMode::CreateIfMissing).unwrap());
    let c = capture_text_entry(canary, now(), ids(1)).unwrap();
    lib.as_ref().unwrap().save_capture(&c).unwrap();

    // Check while the WAL still holds the write, then again after closing.
    for when in ["open", "closed"] {
        if when == "closed" {
            drop(lib.take());
        }
        let bytes = read_all(tmp.path());
        assert!(!bytes.is_empty());
        for needle in [
            canary.as_bytes(),
            b"CANARY",
            b"journal_entries",
            b"SQLite format 3",
        ] {
            assert!(!contains(&bytes, needle), "found plaintext {needle:?} ({when})");
        }
    }
}

#[test]
fn wrong_key_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("library.db");
    drop(Library::open(&path, &key(1), OpenMode::CreateIfMissing).unwrap());
    assert!(matches!(
        Library::open(&path, &key(2), OpenMode::ExistingOnly),
        Err(LibraryError::WrongKey)
    ));
}

#[test]
fn existing_only_never_creates_a_new_library() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("missing/library.db");
    assert!(matches!(
        Library::open(&path, &key(1), OpenMode::ExistingOnly),
        Err(LibraryError::Missing(_))
    ));
    assert!(!path.exists());
}

#[test]
fn plain_sqlite_cannot_read_the_file() {
    // The system `sqlite3` has no SQLCipher: it must not be able to read anything.
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("library.db");
    drop(Library::open(&path, &key(1), OpenMode::CreateIfMissing).unwrap());

    let Ok(out) = std::process::Command::new("/usr/bin/sqlite3")
        .arg(&path)
        .arg("SELECT name FROM sqlite_master;")
        .output()
    else {
        eprintln!("skipping: /usr/bin/sqlite3 not available");
        return;
    };
    assert!(
        !out.status.success(),
        "plain sqlite3 opened the encrypted library"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("not a database") || stderr.contains("encrypted"),
        "{stderr}"
    );
}
