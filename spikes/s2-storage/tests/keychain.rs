//! Claim 2: key in the macOS Keychain via `keyring`; generate on first run,
//! load on later runs, open the encrypted DB with it, delete at the end.

use s2_storage::*;

#[test]
fn keychain_key_lifecycle_opens_encrypted_db() {
    // Unique account per run so parallel/aborted runs never collide.
    let account = format!("test-{}", std::process::id());
    let _ = delete_key(KEYCHAIN_SERVICE, &account);

    struct Cleanup(String);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = delete_key(KEYCHAIN_SERVICE, &self.0);
        }
    }
    let _cleanup = Cleanup(account.clone());

    eprintln!("keyring store status: {:?}", keyring::Entry::store_status());

    // First run: created.
    let ((k1, created1), t1) = time(|| get_or_create_key(KEYCHAIN_SERVICE, &account).unwrap());
    assert!(created1, "first call must create the key");
    // Later run: loaded, identical.
    let ((k2, created2), t2) = time(|| get_or_create_key(KEYCHAIN_SERVICE, &account).unwrap());
    assert!(!created2, "second call must load, not create");
    assert_eq!(k1, k2);
    assert_ne!(k1, [0u8; 32]);
    eprintln!("keychain create {t1:?}, load {t2:?}");

    // The item is visible to the `security` CLI (same login keychain).
    let out = std::process::Command::new("security")
        .args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", &account])
        .output()
        .unwrap();
    assert!(out.status.success(), "security CLI could not find the item");

    // Use it.
    let dir = fresh_data_dir("keychain");
    let db = dir.join("kc.db");
    {
        let conn = open_encrypted(&db, &k1, &OpenOptions::default()).unwrap();
        create_schema(&conn).unwrap();
    }
    let (k3, _) = get_or_create_key(KEYCHAIN_SERVICE, &account).unwrap();
    let conn = open_encrypted(&db, &k3, &OpenOptions { create: false, ..Default::default() }).unwrap();
    let n: i64 = conn
        .query_row("SELECT count(*) FROM sqlite_master WHERE name='segment_vec'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    drop(conn);

    // Delete, then it's gone.
    assert!(delete_key(KEYCHAIN_SERVICE, &account).unwrap());
    assert!(!delete_key(KEYCHAIN_SERVICE, &account).unwrap());
    let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &account).unwrap();
    assert!(matches!(entry.get_secret(), Err(keyring::Error::NoEntry)));
    std::fs::remove_dir_all(dir).unwrap();
}
