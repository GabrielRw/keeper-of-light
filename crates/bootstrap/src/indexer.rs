//! Background semantic indexing.
//!
//! One thread owned by the container:
//! 1. loads the embedding model (off the startup path: hashing + loading
//!    takes seconds),
//! 2. embeds every pending chunk in small batches,
//! 3. sleeps until a capture nudges it, or shutdown stops it.
//!
//! What is pending is derived from storage, so nothing is lost if the app is
//! killed mid-way: the next start picks up where it stopped.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pai_adapters_storage::Library;
use pai_application::notes::IndexPendingNotes;
use pai_application::ports::EmbeddingModel;
use pai_application::search::IndexPendingChunks;

/// Chunks per batch: small, so shutdown and new captures are noticed quickly.
const BATCH: u32 = 8;
/// How often to re-check while a chat answer is being generated.
const YIELD_POLL: Duration = Duration::from_millis(100);
/// Safety net: re-check for pending work occasionally even without a nudge.
const IDLE_RECHECK: Duration = Duration::from_secs(60);

/// How semantic (meaning-based) search is doing. Safe to show in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemanticStatus {
    /// The model is being verified and loaded.
    Loading,
    Ready {
        model_id: String,
    },
    /// Keyword search still works. The message explains why.
    Unavailable(String),
}

/// What the indexer shares with the container.
pub(crate) struct Semantic {
    pub(crate) status: RwLock<SemanticStatus>,
    pub(crate) model: RwLock<Option<Arc<dyn EmbeddingModel>>>,
}

impl Semantic {
    pub(crate) fn new() -> Self {
        Self {
            status: RwLock::new(SemanticStatus::Loading),
            model: RwLock::new(None),
        }
    }

    pub(crate) fn status(&self) -> SemanticStatus {
        self.status.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub(crate) fn model(&self) -> Option<Arc<dyn EmbeddingModel>> {
        self.model.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn set(&self, status: SemanticStatus, model: Option<Arc<dyn EmbeddingModel>>) {
        *self.model.write().unwrap_or_else(|p| p.into_inner()) = model;
        *self.status.write().unwrap_or_else(|p| p.into_inner()) = status;
    }

    /// Back to "loading" before a new indexer starts.
    pub(crate) fn reset(&self) {
        self.set(SemanticStatus::Loading, None);
    }

    /// Drop the container's reference so the model can be freed.
    pub(crate) fn unload(&self, reason: &str) {
        self.set(SemanticStatus::Unavailable(reason.into()), None);
    }
}

/// Produces the embedding model inside the indexer thread.
pub(crate) type ModelLoader = Box<dyn FnOnce() -> Result<Arc<dyn EmbeddingModel>, String> + Send>;

enum Signal {
    Nudge,
    Stop,
}

pub(crate) struct Indexer {
    signals: mpsc::Sender<Signal>,
    handle: JoinHandle<()>,
}

impl Indexer {
    /// `generating` counts chat answers in progress: indexing pauses while
    /// it is non-zero, so the GPU serves the user first.
    pub(crate) fn start(
        library: Arc<Library>,
        semantic: Arc<Semantic>,
        load: ModelLoader,
        generating: Arc<AtomicUsize>,
    ) -> Option<Self> {
        let (signals, inbox) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("pai-indexer".into())
            .spawn(move || run(&library, &semantic, load, &inbox, &generating))
            .ok()?;
        Some(Self { signals, handle })
    }

    /// New content to index (e.g. after a capture). Never blocks.
    pub(crate) fn nudge(&self) {
        let _ = self.signals.send(Signal::Nudge);
    }

    /// Stop after the current batch and wait for the thread to finish, so the
    /// model it holds is released before the process exits.
    pub(crate) fn stop(self) {
        let _ = self.signals.send(Signal::Stop);
        let _ = self.handle.join();
    }
}

fn run(
    library: &Library,
    semantic: &Semantic,
    load: ModelLoader,
    inbox: &mpsc::Receiver<Signal>,
    generating: &AtomicUsize,
) {
    let model = match load() {
        Ok(model) => model,
        Err(reason) => {
            semantic.set(SemanticStatus::Unavailable(reason), None);
            // Still wait for Stop so shutdown has a thread to join.
            while !matches!(inbox.recv(), Ok(Signal::Stop) | Err(_)) {}
            return;
        }
    };
    semantic.set(
        SemanticStatus::Ready {
            model_id: model.model_id().to_owned(),
        },
        Some(Arc::clone(&model)),
    );

    let index = IndexPendingChunks {
        vectors: library,
        embedder: model.as_ref(),
    };
    let index_notes = IndexPendingNotes {
        notes: library,
        embedder: model.as_ref(),
    };
    loop {
        // Drain all pending work, checking for Stop between batches.
        loop {
            match inbox.try_recv() {
                Ok(Signal::Stop) | Err(mpsc::TryRecvError::Disconnected) => return,
                Ok(Signal::Nudge) | Err(mpsc::TryRecvError::Empty) => {}
            }
            // Yield to a chat answer in progress (one heavy GPU job at a time).
            if generating.load(Ordering::SeqCst) > 0 {
                match inbox.recv_timeout(YIELD_POLL) {
                    Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(Signal::Nudge) | Err(RecvTimeoutError::Timeout) => continue,
                }
            }
            // The journal first: thousands of notes never hold up an entry.
            let batch = match index.execute(BATCH) {
                Ok(p) if p.remaining == 0 => index_notes.execute(BATCH),
                other => other,
            };
            match batch {
                Ok(progress) if progress.remaining == 0 || progress.stored == 0 => break,
                Ok(_) => {}
                // Storage unavailable (e.g. unplugged drive): wait for the next nudge.
                Err(_) => break,
            }
        }
        match inbox.recv_timeout(IDLE_RECHECK) {
            Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Signal::Nudge) | Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
