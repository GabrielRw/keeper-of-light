//! The chat model's lifecycle (memory policy, ADR-0003 rule 1):
//! - loaded lazily, on the first question (it takes a few seconds and ~3–4 GB);
//! - unloaded after a period without questions, so it does not hold memory
//!   while the user is only journaling;
//! - while it generates, background indexing yields (one heavy GPU job at a time);
//! - freed on shutdown, before the process exits.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pai_application::ports::InferenceModel;

/// Unload the chat model after this long without a question.
pub(crate) const IDLE_UNLOAD: Duration = Duration::from_secs(10 * 60);

/// Builds the chat model (verifies and loads it). Called on demand.
pub(crate) type ChatLoader = Box<dyn Fn() -> Result<Arc<dyn InferenceModel>, String> + Send + Sync>;

/// How the chat model is doing. Safe to show in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatStatus {
    /// Not in memory; loads on the next question.
    NotLoaded,
    Ready {
        model_id: String,
    },
    Unavailable(String),
}

struct Loaded {
    model: Arc<dyn InferenceModel>,
    last_used: Instant,
}

struct State {
    loaded: Option<Loaded>,
    last_error: Option<String>,
    /// Background model work (memory extraction) waits until then: the user
    /// is in a guided-journal sitting and needs the model at short notice.
    foreground_until: Option<Instant>,
}

pub(crate) struct ChatHost {
    loader: Option<ChatLoader>,
    state: Mutex<State>,
    /// Generations in progress; the indexer waits while this is non-zero.
    pub(crate) generating: Arc<AtomicUsize>,
    reaper: Mutex<Option<(mpsc::Sender<()>, JoinHandle<()>)>>,
}

/// Counts a generation as "in progress" for as long as it lives.
pub(crate) struct GenerationGuard(Arc<AtomicUsize>);

impl Drop for GenerationGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ChatHost {
    /// `loader: None` means chat is turned off.
    pub(crate) fn new(loader: Option<ChatLoader>, idle_unload: Duration) -> Arc<Self> {
        let host = Arc::new(Self {
            loader,
            state: Mutex::new(State {
                loaded: None,
                last_error: None,
                foreground_until: None,
            }),
            generating: Arc::new(AtomicUsize::new(0)),
            reaper: Mutex::new(None),
        });
        // The reaper holds a weak reference so it never keeps the host alive.
        let (stop, inbox) = mpsc::channel::<()>();
        let weak = Arc::downgrade(&host);
        let tick = (idle_unload / 4).clamp(Duration::from_millis(10), Duration::from_secs(30));
        if let Ok(handle) = thread::Builder::new()
            .name("pai-chat-reaper".into())
            .spawn(move || {
                loop {
                    match inbox.recv_timeout(tick) {
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    let Some(host) = weak.upgrade() else { return };
                    host.unload_if_idle(idle_unload);
                }
            })
        {
            *host.reaper.lock().unwrap_or_else(|p| p.into_inner()) = Some((stop, handle));
        }
        host
    }

    pub(crate) fn status(&self) -> ChatStatus {
        let s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        match (&s.loaded, &s.last_error, &self.loader) {
            (_, _, None) => ChatStatus::Unavailable("chat is turned off".into()),
            (Some(l), _, _) => ChatStatus::Ready {
                model_id: l.model.model_id().to_owned(),
            },
            (None, Some(e), _) => ChatStatus::Unavailable(e.clone()),
            (None, None, _) => ChatStatus::NotLoaded,
        }
    }

    /// The model, loading it if needed, plus a guard that marks a generation
    /// in progress until dropped.
    pub(crate) fn acquire(&self) -> Result<(Arc<dyn InferenceModel>, GenerationGuard), String> {
        let loader = self.loader.as_ref().ok_or("chat is turned off")?;
        // Loading under the lock: concurrent first questions wait for one load.
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if s.loaded.is_none() {
            match loader() {
                Ok(model) => {
                    s.loaded = Some(Loaded {
                        model,
                        last_used: Instant::now(),
                    });
                    s.last_error = None;
                }
                Err(e) => {
                    s.last_error = Some(e.clone());
                    return Err(e);
                }
            }
        }
        let loaded = s.loaded.as_mut().expect("just loaded");
        loaded.last_used = Instant::now();
        self.generating.fetch_add(1, Ordering::SeqCst);
        Ok((
            Arc::clone(&loaded.model),
            GenerationGuard(Arc::clone(&self.generating)),
        ))
    }

    /// Keep background model work (memory extraction) paused for `d`, while
    /// the user is in an interactive flow that needs quick answers.
    pub(crate) fn hold_foreground(&self, d: Duration) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .foreground_until = Some(Instant::now() + d);
    }

    /// End a foreground hold now (the user left the guided journal, or asked
    /// for background work explicitly).
    pub(crate) fn release_foreground(&self) {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .foreground_until = None;
    }

    /// `true` while a foreground hold is active.
    pub(crate) fn foreground_held(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .foreground_until
            .is_some_and(|until| Instant::now() < until)
    }

    /// Mark the model as just used (call when a generation ends).
    pub(crate) fn touch(&self) {
        if let Some(l) = self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .loaded
            .as_mut()
        {
            l.last_used = Instant::now();
        }
    }

    /// Release the loaded model now (the user chose another one). A running
    /// generation keeps its own reference and finishes; the next request
    /// loads the new choice.
    pub(crate) fn unload(&self) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        s.loaded = None;
        s.last_error = None;
    }

    fn unload_if_idle(&self, idle: Duration) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let idle_long_enough = s.loaded.as_ref().is_some_and(|l| l.last_used.elapsed() >= idle);
        if idle_long_enough && self.generating.load(Ordering::SeqCst) == 0 {
            // Dropping the last reference stops the worker and frees memory.
            s.loaded = None;
        }
    }

    /// Stop the reaper and release the model (it is freed once any running
    /// generation finishes). Idempotent.
    pub(crate) fn shutdown(&self) {
        let reaper = self.reaper.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some((stop, handle)) = reaper {
            let _ = stop.send(());
            let _ = handle.join();
        }
        self.state.lock().unwrap_or_else(|p| p.into_inner()).loaded = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use pai_application::testing::FakeChat;

    use super::*;

    fn counting_loader(loads: Arc<AtomicU32>) -> ChatLoader {
        Box::new(move || {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok(Arc::new(FakeChat::replying("ok")) as Arc<dyn InferenceModel>)
        })
    }

    #[test]
    fn loads_lazily_once_and_unloads_when_idle() {
        let loads = Arc::new(AtomicU32::new(0));
        let host = ChatHost::new(
            Some(counting_loader(Arc::clone(&loads))),
            Duration::from_millis(80),
        );
        assert_eq!(host.status(), ChatStatus::NotLoaded);
        assert_eq!(loads.load(Ordering::SeqCst), 0, "nothing loaded at start");

        drop(host.acquire().unwrap());
        drop(host.acquire().unwrap());
        assert_eq!(loads.load(Ordering::SeqCst), 1, "loaded once");
        assert!(matches!(host.status(), ChatStatus::Ready { .. }));

        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(host.status(), ChatStatus::NotLoaded, "unloaded after idling");
        drop(host.acquire().unwrap());
        assert_eq!(loads.load(Ordering::SeqCst), 2, "reloaded on demand");
        host.shutdown();
    }

    #[test]
    fn never_unloads_during_a_generation_and_counts_it() {
        let host = ChatHost::new(Some(counting_loader(Arc::default())), Duration::from_millis(30));
        let (_model, guard) = host.acquire().unwrap();
        assert_eq!(host.generating.load(Ordering::SeqCst), 1);
        std::thread::sleep(Duration::from_millis(150));
        assert!(
            matches!(host.status(), ChatStatus::Ready { .. }),
            "kept while generating"
        );
        drop(guard);
        assert_eq!(host.generating.load(Ordering::SeqCst), 0);
        host.shutdown();
        assert_eq!(host.status(), ChatStatus::NotLoaded);
    }

    #[test]
    fn load_failures_are_reported_and_retried() {
        let host = ChatHost::new(Some(Box::new(|| Err("model file missing".into()))), IDLE_UNLOAD);
        assert_eq!(host.acquire().err().as_deref(), Some("model file missing"));
        assert_eq!(
            host.status(),
            ChatStatus::Unavailable("model file missing".into())
        );
        host.shutdown();
    }

    #[test]
    fn unloading_makes_the_next_request_load_again() {
        let loads = Arc::new(AtomicU32::new(0));
        let host = ChatHost::new(Some(counting_loader(Arc::clone(&loads))), IDLE_UNLOAD);
        let (model, guard) = host.acquire().unwrap();
        host.unload();
        assert_eq!(host.status(), ChatStatus::NotLoaded);
        assert_eq!(
            model.model_id(),
            "fake-chat-v1",
            "a running generation keeps its model"
        );
        drop(guard);
        drop(host.acquire().unwrap());
        assert_eq!(loads.load(Ordering::SeqCst), 2);
        host.shutdown();
    }

    #[test]
    fn a_foreground_hold_expires() {
        let host = ChatHost::new(None, Duration::from_secs(60));
        assert!(!host.foreground_held());
        host.hold_foreground(Duration::from_secs(60));
        assert!(host.foreground_held());
        host.hold_foreground(Duration::ZERO);
        assert!(!host.foreground_held());
        host.hold_foreground(Duration::from_secs(60));
        host.release_foreground();
        assert!(!host.foreground_held());
    }
}
