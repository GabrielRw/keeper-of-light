//! Background memory consolidation (M4, ADR-0002).
//!
//! One thread, woken on demand ("Consolidate now") and once shortly after
//! launch. It processes one entry at a time, waits while a chat answer is
//! being generated (the user first), and stops promptly on shutdown. Progress
//! is stored per entry, so nothing is lost if the app quits mid-way.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pai_adapters_model::LlamaMemoryExtractor;
use pai_adapters_storage::Library;
use pai_application::memory::{ConsolidatePending, ConsolidationProgress, MemoryDeps};
use pai_application::ports::EmbeddingModel;
use pai_domain::agent::Persona;

use crate::chat_host::ChatHost;
use crate::indexer::Semantic;
use crate::system::{SystemClock, UuidV7Ids};

/// How often to re-check while the user's answer is being generated.
const YIELD_POLL: Duration = Duration::from_millis(200);

/// Shared, displayable state of the consolidator.
#[derive(Debug, Default)]
pub(crate) struct ConsolidatorState {
    pub(crate) running: AtomicBool,
    pub(crate) last: Mutex<Option<Result<ConsolidationProgress, String>>>,
}

enum Signal {
    RunNow,
    Stop,
}

pub(crate) struct Consolidator {
    signals: mpsc::Sender<Signal>,
    handle: JoinHandle<()>,
}

impl Consolidator {
    /// `auto_start_after`: run once this long after launch (`None`: only on demand).
    /// `extractor_id` stays the same whichever chat model is active, so a
    /// model switch never re-reads the journal (owner decision D12).
    pub(crate) fn start(
        library: Arc<Library>,
        extractor_id: String,
        chat: Arc<ChatHost>,
        semantic: Arc<Semantic>,
        state: Arc<ConsolidatorState>,
        auto_start_after: Option<Duration>,
    ) -> Option<Self> {
        let (signals, inbox) = mpsc::channel();
        let generating = Arc::clone(&chat.generating);
        let handle = thread::Builder::new()
            .name("pai-consolidator".into())
            .spawn(move || {
                let mut wait = auto_start_after;
                loop {
                    let signal = match wait.take() {
                        Some(delay) => match inbox.recv_timeout(delay) {
                            Ok(s) => s,
                            Err(RecvTimeoutError::Timeout) => Signal::RunNow,
                            Err(RecvTimeoutError::Disconnected) => return,
                        },
                        None => match inbox.recv() {
                            Ok(s) => s,
                            Err(_) => return,
                        },
                    };
                    match signal {
                        Signal::Stop => return,
                        Signal::RunNow => {
                            if run(
                                &library,
                                &extractor_id,
                                &chat,
                                &semantic,
                                &state,
                                &generating,
                                &inbox,
                            ) {
                                return;
                            }
                        }
                    }
                }
            })
            .ok()?;
        Some(Self { signals, handle })
    }

    pub(crate) fn run_now(&self) {
        let _ = self.signals.send(Signal::RunNow);
    }

    /// Stop after the current entry and wait for the thread.
    pub(crate) fn stop(self) {
        let _ = self.signals.send(Signal::Stop);
        let _ = self.handle.join();
    }
}

/// Process every pending entry. Returns `true` if asked to stop.
#[allow(clippy::too_many_arguments)]
fn run(
    library: &Library,
    extractor_id: &str,
    chat: &ChatHost,
    semantic: &Semantic,
    state: &ConsolidatorState,
    generating: &AtomicUsize,
    inbox: &mpsc::Receiver<Signal>,
) -> bool {
    state.running.store(true, Ordering::SeqCst);
    let mut total = ConsolidationProgress::default();
    let outcome = loop {
        // Stop requested? Extra "run now" signals are absorbed.
        match inbox.try_recv() {
            Ok(Signal::Stop) | Err(mpsc::TryRecvError::Disconnected) => {
                state.running.store(false, Ordering::SeqCst);
                return true;
            }
            Ok(Signal::RunNow) | Err(mpsc::TryRecvError::Empty) => {}
        }
        // The user's question first, and the guided journal while it is open.
        if generating.load(Ordering::SeqCst) > 0 || chat.foreground_held() {
            match inbox.recv_timeout(YIELD_POLL) {
                Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    state.running.store(false, Ordering::SeqCst);
                    return true;
                }
                _ => continue,
            }
        }
        let (model, _guard) = match chat.acquire() {
            Ok(m) => m,
            Err(e) => break Err(e),
        };
        // Always "tu" with neutral agreement (owner decision 2026-11-22).
        let persona = Persona::default();
        let extractor = LlamaMemoryExtractor::new(model)
            .with_id(extractor_id)
            .with_gender(persona.gender);
        let embedder: Option<Arc<dyn EmbeddingModel>> = semantic.model();
        let step = ConsolidatePending {
            deps: MemoryDeps {
                memories: library,
                embedder: embedder.as_deref(),
                clock: &SystemClock::default(),
                ids: &UuidV7Ids,
                audit: library,
            },
            extractor: &extractor,
        }
        .execute(1);
        chat.touch();
        match step {
            Ok(p) => {
                total.entries_processed += p.entries_processed;
                total.candidates_proposed += p.candidates_proposed;
                total.proposals_dropped += p.proposals_dropped;
                total.entries_failed += p.entries_failed;
                total.entries_remaining = p.entries_remaining;
                if p.entries_remaining == 0 || (p.entries_processed == 0 && p.entries_failed == 0) {
                    break Ok(total);
                }
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    *state.last.lock().unwrap_or_else(|p| p.into_inner()) = Some(outcome);
    state.running.store(false, Ordering::SeqCst);
    false
}
