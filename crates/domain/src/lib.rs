//! # pai-domain
//!
//! Pure business rules: privacy scopes, authorship, provenance and journal
//! capture (docs/ARCHITECTURE.md §4, §17).
//!
//! This crate must stay free of I/O, async runtimes, databases, model engines
//! and UI frameworks. `scripts/check-architecture.mjs` enforces its allowed
//! dependencies. Ids and timestamps are passed in from outside (ports), so
//! every rule here is deterministic and unit-testable.

#![forbid(unsafe_code)]

pub mod agent;
pub mod chunk;
pub mod dates;
pub mod error;
pub mod evidence;
pub mod guided;
pub mod ids;
pub mod inference;
pub mod inquiry;
pub mod journal;
pub mod memory;
pub mod note;
pub mod patterns;
pub mod plugin;
pub mod premise;
pub mod privacy;
pub mod questionnaire;
pub mod recovery;
pub mod search;
pub mod source;
pub mod speech;
pub mod style;
pub mod style_eval;
pub mod style_profile;
pub mod time;

pub use error::DomainError;

/// Semantic version of the domain model, reported by the app for diagnostics.
pub const DOMAIN_MODEL_VERSION: &str = "0.6.0";
