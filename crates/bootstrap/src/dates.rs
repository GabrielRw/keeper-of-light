//! Backfill of the date-mention index (ADR 0010).
//!
//! One short-lived thread, started when the library opens: it resolves every
//! entry not yet indexed by the current rules, in small batches, then exits.
//! What is pending is derived from storage, so quitting mid-way loses nothing.
//! New entries are indexed inline at save (`Container::index_dates`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use pai_adapters_storage::Library;
use pai_application::dates::IndexDateMentions;

use crate::system::SystemClock;

/// Entries per batch: rules take microseconds, the transaction dominates.
pub(crate) const BATCH: u32 = 200;

pub(crate) struct DateBackfill {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

impl DateBackfill {
    pub(crate) fn start(library: Arc<Library>) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("pai-dates".into())
            .spawn(move || {
                let clock = SystemClock::default();
                let index = IndexDateMentions {
                    repo: library.as_ref(),
                    clock: &clock,
                    audit: library.as_ref(),
                };
                while !flag.load(Ordering::SeqCst) {
                    match index.execute(BATCH) {
                        Ok(p) if p.more => {}
                        // Done, or storage unavailable: the next launch resumes.
                        _ => break,
                    }
                }
            })
            .ok()?;
        Some(Self { stop, handle })
    }

    /// Stop after the current batch and wait for the thread.
    pub(crate) fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.handle.join();
    }
}
