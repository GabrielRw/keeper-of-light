//! Local app settings stored as `settings.json` (release) or
//! `settings-dev.json` (development builds) in the OS config folder, so a dev
//! build never follows a release build's chosen library folder.
//!
//! Only non-sensitive preferences live here (folder locations). Secrets go to
//! the Keychain (ADR-0004); personal data goes to the encrypted library.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::BootstrapError;

const FILE_NAME: &str = "settings.json";
const DEV_FILE_NAME: &str = "settings-dev.json";

/// Settings file name for this kind of build.
pub(crate) fn file_name(dev_mode: bool) -> &'static str {
    if dev_mode { DEV_FILE_NAME } else { FILE_NAME }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// User-chosen library folder. `None` means the OS default.
    pub data_dir: Option<PathBuf>,
    /// User-chosen models folder. `None` means the OS default (internal disk).
    pub models_dir: Option<PathBuf>,
    // `persona` (tu/vous, agreement) was a setting until 2026-11-22; the app
    // now always says "tu" with neutral agreement. Old files that still hold
    // it load fine: unknown keys are ignored.
    /// Which built-in models are used (Settings → Models).
    pub models: ModelSettings,
    /// Old copies left by a storage move, deleted at the next start once the
    /// library opens from its new folder (`storage_move`). Empty otherwise.
    pub pending_cleanup: Vec<MovedFile>,
}

/// A file that was copied and verified: `from` may be deleted once `to` is in
/// use and still has the same size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovedFile {
    pub from: PathBuf,
    pub to: PathBuf,
    pub size: u64,
}

/// The user's choice among the built-in (catalog) models.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelSettings {
    /// Catalog id of the chat model. `None` means the default (Qwen3.5-4B).
    pub active_chat: Option<String>,
    /// Catalog id of the dictation model. `None` means the default (Parakeet v2, English).
    pub active_speech: Option<String>,
}

impl Settings {
    pub fn load_or_default(config_dir: &Path, file: &str) -> Result<Self, BootstrapError> {
        let path = config_dir.join(file);
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|source| BootstrapError::SettingsFormat { path, source }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(BootstrapError::Settings { path, source }),
        }
    }

    /// Write atomically (temp file + rename) so a crash never leaves half a file.
    pub fn save(&self, config_dir: &Path, file: &str) -> Result<(), BootstrapError> {
        std::fs::create_dir_all(config_dir).map_err(|source| BootstrapError::CreateDir {
            path: config_dir.to_path_buf(),
            source,
        })?;
        let path = config_dir.join(file);
        let tmp = config_dir.join(format!("{file}.tmp"));
        let json = serde_json::to_vec_pretty(self).expect("settings serialize");
        std::fs::write(&tmp, json)
            .and_then(|()| std::fs::rename(&tmp, &path))
            .map_err(|source| BootstrapError::Settings { path, source })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults_and_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            Settings::load_or_default(tmp.path(), FILE_NAME).unwrap(),
            Settings::default()
        );

        let s = Settings {
            data_dir: Some("/x/library".into()),
            models_dir: None,
            ..Default::default()
        };
        s.save(tmp.path(), FILE_NAME).unwrap();
        assert_eq!(Settings::load_or_default(tmp.path(), FILE_NAME).unwrap(), s);
    }

    #[test]
    fn an_old_file_with_the_removed_persona_choice_still_loads() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(FILE_NAME),
            br#"{"dataDir":"/x/library","persona":{"register":"vous","gender":"feminine"}}"#,
        )
        .unwrap();
        let s = Settings::load_or_default(tmp.path(), FILE_NAME).unwrap();
        assert_eq!(s.data_dir, Some("/x/library".into()));
    }

    #[test]
    fn an_old_file_with_plugin_settings_still_loads() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(FILE_NAME),
            br#"{"dataDir":"/x/library","linkedin":{"clientId":"abc","redirectUri":null}}"#,
        )
        .unwrap();
        let s = Settings::load_or_default(tmp.path(), FILE_NAME).unwrap();
        assert_eq!(s.data_dir, Some("/x/library".into()));
    }

    #[test]
    fn corrupt_file_is_reported_not_ignored() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(FILE_NAME), b"{not json").unwrap();
        assert!(matches!(
            Settings::load_or_default(tmp.path(), FILE_NAME),
            Err(BootstrapError::SettingsFormat { .. })
        ));
    }
}
