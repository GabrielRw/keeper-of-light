//! `GetAppInfo`: the first end-to-end use case (M0).
//!
//! It proves the full path React → Tauri command → use case → port → adapter
//! and back, without the UI touching anything privileged directly.

use std::path::PathBuf;

use crate::AppError;

/// Where the app keeps things on disk.
///
/// User data and model weights are kept apart (architecture invariant 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageLocations {
    /// Encrypted personal library (journal, sources, memories).
    pub data_dir: PathBuf,
    /// Downloaded model weights. Kept on internal storage by default
    /// (ADR-0003: memory-mapped models crash the app if their volume vanishes).
    pub models_dir: PathBuf,
}

/// Facts about the running build and host, provided by the outer layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFacts {
    pub app_name: String,
    pub app_version: String,
    pub host_name: String,
    pub host_version: String,
    pub os: String,
    pub arch: String,
}

/// Port: anything that can describe the runtime and storage locations.
pub trait AppEnvironment: Send + Sync {
    fn runtime_facts(&self) -> Result<RuntimeFacts, AppError>;
    fn storage_locations(&self) -> Result<StorageLocations, AppError>;
}

/// Result of [`GetAppInfo`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    pub runtime: RuntimeFacts,
    pub storage: StorageLocations,
    pub domain_model_version: &'static str,
}

/// Use case: describe the running app for the Settings → About screen.
pub struct GetAppInfo<'a> {
    env: &'a dyn AppEnvironment,
}

impl<'a> GetAppInfo<'a> {
    pub fn new(env: &'a dyn AppEnvironment) -> Self {
        Self { env }
    }

    pub fn execute(&self) -> Result<AppInfo, AppError> {
        Ok(AppInfo {
            runtime: self.env.runtime_facts()?,
            storage: self.env.storage_locations()?,
            domain_model_version: pai_domain::DOMAIN_MODEL_VERSION,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeEnv {
        storage: Result<StorageLocations, AppError>,
    }

    impl AppEnvironment for FakeEnv {
        fn runtime_facts(&self) -> Result<RuntimeFacts, AppError> {
            Ok(RuntimeFacts {
                app_name: "Keeper of Light AI".into(),
                app_version: "0.1.0".into(),
                host_name: "test-host".into(),
                host_version: "1.0".into(),
                os: "macos".into(),
                arch: "aarch64".into(),
            })
        }
        fn storage_locations(&self) -> Result<StorageLocations, AppError> {
            self.storage.clone()
        }
    }

    #[test]
    fn returns_runtime_and_separate_storage_locations() {
        let env = FakeEnv {
            storage: Ok(StorageLocations {
                data_dir: "/data/library".into(),
                models_dir: "/data/models".into(),
            }),
        };
        let info = GetAppInfo::new(&env).execute().unwrap();
        assert_eq!(info.runtime.app_name, "Keeper of Light AI");
        assert_ne!(info.storage.data_dir, info.storage.models_dir);
        assert_eq!(info.domain_model_version, pai_domain::DOMAIN_MODEL_VERSION);
    }

    #[test]
    fn propagates_environment_errors() {
        let env = FakeEnv {
            storage: Err(AppError::EnvironmentUnavailable("data_dir")),
        };
        assert_eq!(
            GetAppInfo::new(&env).execute(),
            Err(AppError::EnvironmentUnavailable("data_dir"))
        );
    }
}
