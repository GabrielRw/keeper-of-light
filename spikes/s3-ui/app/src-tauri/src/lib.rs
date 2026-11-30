use serde::Serialize;
use specta::Type;
use tauri::Manager;
use tauri_specta::{collect_commands, Builder};

#[cfg(all(feature = "snapshot", target_os = "macos"))]
mod snapshot;

/// Basic information about the running app, shown in Settings.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    /// Where the app would keep its local data (not created by this spike).
    pub data_dir: String,
}

#[tauri::command]
#[specta::specta]
fn app_info(app: tauri::AppHandle) -> Result<AppInfo, String> {
    let pkg = app.package_info();
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .display()
        .to_string();
    Ok(AppInfo {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
        tauri_version: tauri::VERSION.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir,
    })
}

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![app_info])
}

/// Writes the TypeScript bindings to `src/lib/ipc/bindings.ts`.
pub fn export_bindings() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/ipc/bindings.ts");
    specta_builder()
        .export(
            specta_typescript::Typescript::default()
                .header("// @ts-nocheck\n/* eslint-disable */"),
            path,
        )
        .expect("failed to export typescript bindings");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings();

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            #[cfg(all(feature = "snapshot", target_os = "macos"))]
            snapshot::start(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn export_bindings() {
        super::export_bindings();
    }
}
