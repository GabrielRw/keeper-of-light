//! The speech model's lifecycle (ADR 0013), like the chat model's:
//! - loaded lazily: the editor asks for a warm-up when recording starts, so the
//!   model loads while the person speaks;
//! - unloaded after a few idle minutes, so ~1 GB is not held while the person
//!   only types;
//! - freed on shutdown.
//!
//! Audio passes through [`SpeechHost::transcribe`] and is dropped there.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pai_application::ports::{ModelError, SpeechTranscriber};

/// Unload the speech model after this long without dictation.
pub(crate) const SPEECH_IDLE_UNLOAD: Duration = Duration::from_secs(5 * 60);

/// Builds the transcriber (verifies and loads the model). Called on demand.
pub(crate) type SpeechLoader = Box<dyn Fn() -> Result<Arc<dyn SpeechTranscriber>, String> + Send + Sync>;

/// Whether dictation can work. Safe to show in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictationStatus {
    /// Installed, not in memory: the first dictation loads it.
    NotLoaded,
    Ready,
    /// The model is not downloaded (Settings → Models).
    NotInstalled,
    /// Turned off, or it failed to load.
    Unavailable(String),
}

struct Loaded {
    model: Arc<dyn SpeechTranscriber>,
    last_used: Instant,
}

struct State {
    loaded: Option<Loaded>,
    last_error: Option<String>,
}

pub(crate) struct SpeechHost {
    loader: Option<SpeechLoader>,
    state: Mutex<State>,
    reaper: Mutex<Option<(mpsc::Sender<()>, JoinHandle<()>)>>,
}

impl SpeechHost {
    /// `loader: None` means dictation is turned off.
    pub(crate) fn new(loader: Option<SpeechLoader>, idle_unload: Duration) -> Arc<Self> {
        let host = Arc::new(Self {
            loader,
            state: Mutex::new(State {
                loaded: None,
                last_error: None,
            }),
            reaper: Mutex::new(None),
        });
        let (stop, inbox) = mpsc::channel::<()>();
        let weak = Arc::downgrade(&host);
        let tick = (idle_unload / 4).clamp(Duration::from_millis(10), Duration::from_secs(30));
        if let Ok(handle) = thread::Builder::new()
            .name("pai-speech-reaper".into())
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

    pub(crate) fn is_enabled(&self) -> bool {
        self.loader.is_some()
    }

    pub(crate) fn status(&self) -> DictationStatus {
        let s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        match (&s.loaded, &s.last_error, &self.loader) {
            (_, _, None) => DictationStatus::Unavailable("dictation is turned off".into()),
            (Some(_), _, _) => DictationStatus::Ready,
            (None, Some(e), _) => DictationStatus::Unavailable(e.clone()),
            (None, None, _) => DictationStatus::NotLoaded,
        }
    }

    /// The model, loading it if needed (concurrent callers wait for one load).
    pub(crate) fn acquire(&self) -> Result<Arc<dyn SpeechTranscriber>, String> {
        let loader = self.loader.as_ref().ok_or("dictation is turned off")?;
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
        Ok(Arc::clone(&loaded.model))
    }

    /// Forget a load error, e.g. after the model was downloaded.
    pub(crate) fn reset_error(&self) {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).last_error = None;
    }

    /// Drop the loaded model and any error: the next use loads the chosen one.
    /// A running transcription finishes with the model it started with.
    pub(crate) fn unload(&self) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        s.loaded = None;
        s.last_error = None;
    }

    fn touch(&self) {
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

    fn unload_if_idle(&self, idle: Duration) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if s.loaded.as_ref().is_some_and(|l| l.last_used.elapsed() >= idle) {
            // A running transcription holds its own Arc; memory frees after it.
            s.loaded = None;
        }
    }

    pub(crate) fn shutdown(&self) {
        let reaper = self.reaper.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some((stop, handle)) = reaper {
            let _ = stop.send(());
            let _ = handle.join();
        }
        self.state.lock().unwrap_or_else(|p| p.into_inner()).loaded = None;
    }
}

/// Wraps the loaded model so each use refreshes the idle timer.
pub(crate) struct Touching<'a> {
    pub(crate) host: &'a SpeechHost,
    pub(crate) model: Arc<dyn SpeechTranscriber>,
}

impl SpeechTranscriber for Touching<'_> {
    fn model_id(&self) -> &str {
        self.model.model_id()
    }
    fn transcribe(&self, samples: &[f32]) -> Result<String, ModelError> {
        let out = self.model.transcribe(samples);
        self.host.touch();
        out
    }
}

#[cfg(test)]
mod tests {
    use pai_application::testing::FakeTranscriber;

    use super::*;

    fn counting_loader(loads: Arc<Mutex<u32>>) -> SpeechLoader {
        Box::new(move || {
            *loads.lock().unwrap() += 1;
            Ok(Arc::new(FakeTranscriber::saying("hello")) as Arc<dyn SpeechTranscriber>)
        })
    }

    #[test]
    fn loads_once_then_unloads_when_idle() {
        let loads = Arc::new(Mutex::new(0));
        let host = SpeechHost::new(
            Some(counting_loader(Arc::clone(&loads))),
            Duration::from_millis(40),
        );
        assert_eq!(host.status(), DictationStatus::NotLoaded);
        host.acquire().unwrap();
        host.acquire().unwrap();
        assert_eq!(*loads.lock().unwrap(), 1);
        assert_eq!(host.status(), DictationStatus::Ready);

        let deadline = Instant::now() + Duration::from_secs(5);
        while host.status() == DictationStatus::Ready && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(host.status(), DictationStatus::NotLoaded);
        host.acquire().unwrap();
        assert_eq!(*loads.lock().unwrap(), 2);
        host.shutdown();
    }

    #[test]
    fn a_failed_load_is_reported_and_retried() {
        let host = SpeechHost::new(
            Some(Box::new(|| Err("Parakeet is not installed".to_string()))),
            SPEECH_IDLE_UNLOAD,
        );
        assert!(host.acquire().is_err());
        assert_eq!(
            host.status(),
            DictationStatus::Unavailable("Parakeet is not installed".into())
        );
        host.reset_error();
        assert_eq!(host.status(), DictationStatus::NotLoaded);
        host.shutdown();
    }

    #[test]
    fn turned_off_without_a_loader() {
        let host = SpeechHost::new(None, SPEECH_IDLE_UNLOAD);
        assert!(!host.is_enabled());
        assert!(host.acquire().is_err());
        host.shutdown();
    }
}
