use pai_domain::DomainError;
use thiserror::Error;

use crate::ports::RepoError;

/// Errors returned by application use cases.
///
/// Messages are safe to show in the UI: they never contain journal content.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AppError {
    #[error("the environment could not provide `{0}`")]
    EnvironmentUnavailable(&'static str),
    /// The user's input broke a domain rule (empty entry, too long, ...).
    #[error("{0}")]
    InvalidInput(#[from] DomainError),
    #[error("not found")]
    NotFound,
    /// The library could not be read or written (e.g. its drive is unplugged).
    #[error("the library is not available: {0}")]
    StorageUnavailable(String),
    #[error("stored data could not be read: {0}")]
    StorageCorrupt(String),
    /// A local model is missing, unverified or failed.
    #[error("the local model is not available: {0}")]
    ModelUnavailable(String),
    /// An outside service or source refused, failed or is not set up.
    #[error("{0}")]
    ServiceUnavailable(String),
}

impl From<RepoError> for AppError {
    fn from(e: RepoError) -> Self {
        match e {
            RepoError::Unavailable(m) => Self::StorageUnavailable(m),
            RepoError::Corrupt(m) => Self::StorageCorrupt(m),
            RepoError::Conflict(m) => Self::StorageCorrupt(format!("conflict: {m}")),
        }
    }
}
