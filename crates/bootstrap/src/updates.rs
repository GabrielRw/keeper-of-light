//! App updates from a folder on this Mac (ADR 0014). No network: a release
//! (`scripts/release.sh`) writes a signed archive and `latest.json` into the
//! updates folder, and the owner installs it from Settings.

use std::path::PathBuf;

use pai_adapters_update::{self as update, UpdateError};
use pai_application::AppError;

use crate::Container;

/// The release key's public half (`~/.tauri/personal-ai-updates.key.pub`).
/// Only archives signed with its private half are installed.
pub const UPDATE_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEY4RkQ2RDA0QTY3ODZDRjkKUldUNWJIaW1CRzM5K01kai9CcDVLVEhuTXJOcy9OMXFuais1SnpLZ04yVHdJR2oxNDZTbEkzQ2UK";

/// Folder name in the home folder, unless `PAI_UPDATES_DIR` is set. It keeps
/// the app's former name: installs from before the rename to Keeper of Light
/// AI read this folder, and must find the release that renames them.
pub const UPDATES_FOLDER: &str = "Personal AI Updates";

/// A newer version waiting in the updates folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateView {
    pub version: String,
    pub notes: String,
    pub date: Option<String>,
}

fn to_app(e: UpdateError) -> AppError {
    AppError::ServiceUnavailable(e.to_string())
}

impl Container {
    /// Where releases are looked for.
    pub fn updates_dir(&self) -> PathBuf {
        if let Some(dir) = std::env::var_os("PAI_UPDATES_DIR") {
            return PathBuf::from(dir);
        }
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join(UPDATES_FOLDER)
    }

    /// The update in the updates folder, if it is newer than this app.
    pub fn check_update(&self) -> Result<Option<UpdateView>, AppError> {
        let current = self.get_app_info()?.runtime.app_version;
        Ok(update::find(&self.updates_dir(), &current)
            .map_err(to_app)?
            .map(|u| UpdateView {
                version: u.version,
                notes: u.notes,
                date: u.date,
            }))
    }

    /// Verify and install the waiting update in place of the running app.
    /// The caller restarts the app afterwards. Returns the new version.
    pub fn install_update(&self) -> Result<String, AppError> {
        let current = self.get_app_info()?.runtime.app_version;
        let found = update::find(&self.updates_dir(), &current)
            .map_err(to_app)?
            .ok_or(AppError::NotFound)?;
        let exe =
            std::env::current_exe().map_err(|_| AppError::EnvironmentUnavailable("current executable"))?;
        let bundle = update::running_bundle(&exe).ok_or_else(|| {
            AppError::ServiceUnavailable(
                "updates install only into an installed app, not a development build".into(),
            )
        })?;
        update::install(&found, UPDATE_PUBLIC_KEY, &bundle).map_err(to_app)?;
        Ok(found.version)
    }
}
