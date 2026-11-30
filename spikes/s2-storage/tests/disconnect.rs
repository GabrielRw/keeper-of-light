//! Claim 6: external SSD unplugged mid-session, simulated with a small APFS
//! disk image (stored on the external SSD under data/) that is force-detached
//! (`hdiutil detach -force`) while a child process is writing. The real
//! external drive is never ejected.
//!
//! The DB work runs in a child process (`s2-storage writer|pending-tx`) so
//! that a crash on volume loss (SIGBUS from the mmap'd `-shm` wal-index in
//! WAL mode) kills the child, not the test harness. The parent then
//! re-attaches the image and checks integrity.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use s2_storage::*;

const BIN: &str = env!("CARGO_BIN_EXE_s2-storage");

struct Image {
    dmg: PathBuf,
    mnt: PathBuf,
    device: Option<String>,
}

impl Image {
    fn create(dir: &Path, tag: &str) -> Image {
        let dmg = dir.join("s2-disk.dmg");
        let volname = format!("S2SPIKE{}{}", std::process::id(), tag.replace('-', ""));
        let out = Command::new("hdiutil")
            .args(["create", "-quiet", "-size", "96m", "-fs", "APFS", "-volname", &volname])
            .arg(&dmg)
            .output()
            .unwrap();
        assert!(out.status.success(), "hdiutil create: {}", String::from_utf8_lossy(&out.stderr));
        // NOTE: a custom `-mountpoint` inside the external SSD is refused
        // ("Permission denied") for a non-root user, so the image mounts at
        // /Volumes/<volname> — the same shape as the real drive.
        Image { dmg, mnt: PathBuf::from(format!("/Volumes/{volname}")), device: None }
    }

    fn attach(&mut self) {
        let out = Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-noautoopen"])
            .arg(&self.dmg)
            .output()
            .unwrap();
        assert!(out.status.success(), "hdiutil attach: {}", String::from_utf8_lossy(&out.stderr));
        let stdout = String::from_utf8_lossy(&out.stdout);
        self.device = stdout.split_whitespace().next().map(str::to_owned);
        assert!(stdout.contains(self.mnt.to_str().unwrap()), "unexpected mount point: {stdout}");
    }

    fn detach_force(&mut self) -> String {
        let dev = self.device.take().expect("not attached");
        let t = Instant::now();
        let out = Command::new("hdiutil").args(["detach", "-force", &dev]).output().unwrap();
        assert!(out.status.success(), "detach failed: {}", String::from_utf8_lossy(&out.stderr));
        format!("{} ({:?})", String::from_utf8_lossy(&out.stdout).trim(), t.elapsed())
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        if let Some(dev) = self.device.take() {
            let _ = Command::new("hdiutil").args(["detach", "-force", &dev]).output();
        }
        let _ = std::fs::remove_file(&self.dmg);
    }
}

fn describe(status: std::process::ExitStatus) -> String {
    match status.signal() {
        Some(10) => "killed by SIGBUS (10)".into(),
        Some(s) => format!("killed by signal {s}"),
        None => format!("exit code {:?}", status.code()),
    }
}

fn verify(db: &Path, key: &Key, journal: Journal) -> (i64, String, String) {
    let conn = open_encrypted(db, key, &OpenOptions { create: false, journal, ..Default::default() })
        .expect("reopen after re-attach");
    let ic: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    let cic: Vec<String> = conn
        .prepare("PRAGMA cipher_integrity_check")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let fts_ok = conn
        .execute_batch("INSERT INTO segments_fts(segments_fts) VALUES('integrity-check')")
        .is_ok();
    let n: i64 = conn.query_row("SELECT count(*) FROM source_segments", [], |r| r.get(0)).unwrap();
    let nv: i64 = conn.query_row("SELECT count(*) FROM segment_vec", [], |r| r.get(0)).unwrap();
    assert_eq!(n, nv, "vec0 and relational rows diverged");
    (n, ic, format!("cipher_integrity_check={cic:?} fts_integrity_ok={fts_ok}"))
}

/// Run one full scenario for a journal mode. Returns a log for the report.
fn scenario(journal: Journal, tag: &str) -> Vec<String> {
    let mut log = vec![];
    let dir = fresh_data_dir(&format!("disconnect-{tag}"));
    let mut img = Image::create(&dir, tag);
    img.attach();
    let db = img.mnt.join("library.db");
    let key = random_key();
    let hex_key = hex::encode(key);

    // ---- Phase 1: continuous writer, volume yanked underneath it ----
    let mut child = Command::new(BIN)
        .args(["writer", db.to_str().unwrap(), &hex_key, tag])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for l in stdout.lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let mut last_committed = 0i64;
    let mut lines = vec![];
    let mut ready_at: Option<Instant> = None;
    let mut detached = false;
    loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(l) => {
                if let Some(n) = l.strip_prefix("COMMITTED ") {
                    last_committed = n.parse().unwrap();
                } else {
                    if l == "READY" {
                        ready_at = Some(Instant::now());
                    }
                    lines.push(l);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
        }
        if !detached && ready_at.is_some_and(|t| t.elapsed() > Duration::from_millis(1000)) {
            let seen = last_committed;
            let m = img.detach_force();
            log.push(format!("phase1 detach -force: {m}; child had reported {seen} committed segments"));
            detached = true;
        }
    }
    let status = child.wait().unwrap();
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
    log.push(format!("phase1 child: {} (last COMMITTED line: {last_committed})", describe(status)));
    for l in lines.iter().filter(|l| l.starts_with("LOG")) {
        log.push(format!("phase1 child {l}"));
    }
    if let Some(last) = stderr.trim().lines().last() {
        log.push(format!("phase1 child stderr: {last}"));
    }
    assert!(detached);
    if journal != Journal::Wal {
        assert!(status.success(), "{tag}: child should fail gracefully, got {}", describe(status));
    }

    // While detached: the DB path is gone; open without CREATE fails cleanly.
    let r = open_encrypted(&db, &key, &OpenOptions { create: false, journal, ..Default::default() });
    log.push(format!(
        "while detached: mount dir exists={} open(create=false) -> {}",
        img.mnt.exists(),
        r.as_ref().err().map(|e| e.to_string()).unwrap_or("OK?!".into())
    ));
    assert!(r.is_err());
    let r2 = open_encrypted(&db, &key, &OpenOptions { create: true, journal, ..Default::default() });
    log.push(format!(
        "while detached: open(create=true) -> {}",
        r2.as_ref().err().map(|e| e.to_string()).unwrap_or("OK (created a new file!)".into())
    ));
    drop(r2);

    // Re-attach and verify.
    img.attach();
    let files: Vec<String> = std::fs::read_dir(&img.mnt)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("library"))
        .map(|e| format!("{}({}B)", e.file_name().to_string_lossy(), e.metadata().unwrap().len()))
        .collect();
    log.push(format!("after re-attach files: {files:?}"));
    let (n, ic, extra) = verify(&db, &key, journal);
    log.push(format!(
        "phase1 after re-attach: rows={n} last_committed_reported={last_committed} integrity_check={ic} {extra}"
    ));
    assert_eq!(ic, "ok");
    assert!(n >= 100, "baseline lost");

    // ---- Phase 2: big uncommitted transaction when the volume vanishes ----
    let before = n;
    let mut child = Command::new(BIN)
        .args(["pending-tx", db.to_str().unwrap(), &hex_key, tag])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut l = String::new();
    out.read_line(&mut l).unwrap();
    assert_eq!(l.trim(), "TX_OPEN");
    let m = img.detach_force();
    log.push(format!("phase2 detach -force with open write tx: {m}"));
    let _ = writeln!(child.stdin.take().unwrap(), "go");
    let rest: Vec<String> = out.lines().map_while(Result::ok).collect();
    let status = child.wait().unwrap();
    log.push(format!("phase2 child: {}", describe(status)));
    if journal != Journal::Wal {
        assert!(status.success(), "{tag}: child should fail gracefully, got {}", describe(status));
    }
    for l in rest.iter().filter(|l| l.starts_with("LOG")) {
        log.push(format!("phase2 child {l}"));
    }
    img.attach();
    let (n2, ic2, extra2) = verify(&db, &key, journal);
    log.push(format!("phase2 after re-attach: rows={n2} (before tx {before}) integrity_check={ic2} {extra2}"));
    assert_eq!(ic2, "ok");
    assert_eq!(n2, before, "uncommitted transaction must not survive");

    img.detach_force();
    drop(img);
    std::fs::remove_dir_all(&dir).unwrap();
    log
}

#[test]
fn force_detach_mid_session_then_reattach_without_corruption() {
    if Command::new("hdiutil").arg("help").output().is_err() {
        eprintln!("hdiutil not available; skipping");
        return;
    }
    for (journal, tag) in [
        (Journal::Wal, "wal"),
        (Journal::WalExclusive, "wal-exclusive"),
        (Journal::Delete, "delete"),
    ] {
        eprintln!("\n=== journal mode: {tag} ===");
        for l in scenario(journal, tag) {
            eprintln!("{l}");
        }
    }
}
