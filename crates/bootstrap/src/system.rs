//! System adapters for the clock and id ports.

use chrono::{Local, Offset};
use pai_application::ports::{Clock, IdGenerator};
use pai_domain::time::Timestamp;
use uuid::Uuid;

/// Wall clock with the Mac's current timezone offset.
#[derive(Debug, Default)]
pub(crate) struct SystemClock {
    /// Tests only: a fixed start time that advances one second per reading,
    /// so prompts (which state today's date) do not change from day to day.
    #[cfg(test)]
    pinned: std::sync::Mutex<Option<Timestamp>>,
}

impl SystemClock {
    #[cfg(test)]
    pub(crate) fn pin(&self, at: Timestamp) {
        *self.pinned.lock().unwrap() = Some(at);
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        #[cfg(test)]
        if let Some(t) = self.pinned.lock().unwrap().as_mut() {
            let now = *t;
            *t = Timestamp::new(now.unix_ms() + 1000, now.offset_minutes()).expect("valid");
            return now;
        }
        let now = Local::now();
        let offset_minutes = (now.offset().fix().local_minus_utc() / 60) as i16;
        Timestamp::new(now.timestamp_millis(), offset_minutes)
            .unwrap_or_else(|_| Timestamp::new(now.timestamp_millis(), 0).expect("UTC is valid"))
    }
}

/// Time-ordered UUID v7: unique and sortable by creation.
#[derive(Debug, Default)]
pub(crate) struct UuidV7Ids;

impl IdGenerator for UuidV7Ids {
    fn new_id(&self) -> Uuid {
        Uuid::now_v7()
    }
}

/// Total memory of this Mac, read once from `sysctl hw.memsize` (no network,
/// no personal data). `None` elsewhere or if it cannot be read.
pub(crate) fn total_memory_bytes() -> Option<u64> {
    let out = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}
