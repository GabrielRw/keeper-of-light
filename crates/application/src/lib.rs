//! # pai-application
//!
//! Application use cases and the ports (traits) they need. Adapters implement
//! the ports; `pai-bootstrap` wires them; the Tauri host only calls use cases.

#![forbid(unsafe_code)]

pub mod agent;
pub mod app_info;
pub mod calendar;
pub mod dates;
pub mod demo_profiles;
pub mod dictation;
pub mod error;
pub mod export;
pub mod guided;
pub mod inference;
pub mod journal;
pub mod memory;
pub mod notes;
pub mod plugins;
pub mod ports;
pub mod premise;
pub mod questionnaire;
pub mod sample_files;
pub mod search;
pub mod style;
pub mod style_eval;
pub mod style_profile;

#[cfg(feature = "testing")]
pub mod testing;

pub use error::AppError;

/// Domain value types that appear in this crate's API (ids, dates, scopes),
/// re-exported so inbound adapters need not depend on `pai-domain` directly.
pub use pai_domain as domain;
