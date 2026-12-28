//! Tauri host for Keeper of Light AI.
//!
//! This crate is an inbound adapter only: each command converts IPC input,
//! calls one use case on the [`Container`], and maps the result to a typed DTO.
//! It never touches SQL, files or models directly (ARCHITECTURE.md §8).

#![forbid(unsafe_code)]

mod commands;

use std::sync::Arc;

use pai_bootstrap::{ChatChoice, Container, EmbedderChoice, HostContext, SpeechChoice};
use tauri::{Manager, RunEvent};
use tauri_specta::{Builder, collect_commands};

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        commands::app_info,
        commands::capture_journal_entry,
        commands::list_journal_day,
        commands::list_journal_days,
        commands::list_calendar_range,
        commands::get_journal_entry,
        commands::change_entry_scope,
        commands::edit_journal_entry,
        commands::forget_journal_entry,
        commands::guided_question,
        commands::capture_guided_answer,
        commands::guided_follow_up,
        commands::guided_warm_up,
        commands::guided_preview_follow_up,
        commands::cancel_guided_preview,
        commands::guided_end,
        commands::remove_guided_question,
        commands::search_library,
        commands::search_status,
        commands::ask_agent,
        commands::cancel_agent,
        commands::chat_status,
        commands::dictation_status,
        commands::dictation_warm_up,
        commands::transcribe_dictation,
        commands::list_conversations,
        commands::get_conversation,
        commands::delete_conversation,
        commands::list_models,
        commands::install_model,
        commands::cancel_model_install,
        commands::set_active_chat_model,
        commands::set_active_speech_model,
        commands::delete_model,
        commands::discard_model_download,
        commands::machine_memory,
        commands::reveal_recovery_code,
        commands::restore_recovery_code,
        commands::export_library,
        commands::consolidation_status,
        commands::consolidate_now,
        commands::list_memory_candidates,
        commands::approve_memory_candidate,
        commands::reject_memory_candidate,
        commands::list_memories,
        commands::memory_patterns,
        commands::premise_assumptions,
        commands::questionnaire_items,
        commands::personality_map,
        commands::save_questionnaire,
        commands::delete_questionnaire,
        commands::add_trait_example,
        commands::remove_trait_example,
        commands::forget_memory,
        commands::confirm_memory,
        commands::read_sample_file,
        commands::import_writing_samples,
        commands::list_writing_samples,
        commands::writing_sample_counts,
        commands::writing_profiles,
        commands::create_writing_profile,
        commands::demo_people,
        commands::add_demo_profiles,
        commands::remove_demo_profiles,
        commands::get_writing_sample,
        commands::set_sample_authorship,
        commands::set_sample_label,
        commands::delete_writing_sample,
        commands::style_profiles,
        commands::set_observation_override,
        commands::find_style_examples,
        commands::list_style_test_cases,
        commands::set_style_test_case,
        commands::remove_style_test_case,
        commands::propose_style_brief,
        commands::create_style_trial,
        commands::get_blind_trial,
        commands::judge_style_trial,
        commands::style_test_results,
        commands::pick_folder,
        commands::plan_storage,
        commands::move_storage,
        commands::restart_app,
        commands::check_update,
        commands::install_update,
        commands::preview_plugin,
        commands::install_plugin,
        commands::remove_plugin,
        commands::installed_plugins,
        commands::plugin_call,
    ])
}

/// Writes the TypeScript bindings to `src/lib/ipc/bindings.ts`.
pub fn export_bindings() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/ipc/bindings.ts");
    specta_builder()
        .export(
            specta_typescript::Typescript::default().header("// @ts-nocheck\n/* eslint-disable */"),
            path,
        )
        .expect("failed to export typescript bindings");
}

fn host_context(app: &tauri::AppHandle) -> Result<HostContext, Box<dyn std::error::Error>> {
    let pkg = app.package_info();
    // Debug builds only: open another dev library (e.g. the Style Studio demo
    // data from `style_demo`) without touching the usual one.
    let dev_root = if cfg!(debug_assertions) {
        std::env::var_os("PAI_DEV_APP_DATA").map(std::path::PathBuf::from)
    } else {
        None
    };
    Ok(HostContext {
        app_name: pkg.name.clone(),
        app_version: pkg.version.to_string(),
        app_id: app.config().identifier.clone(),
        host_name: "Tauri".into(),
        host_version: tauri::VERSION.into(),
        default_app_data_dir: match &dev_root {
            Some(root) => root.clone(),
            None => app.path().app_data_dir()?,
        },
        config_dir: match &dev_root {
            Some(root) => root.join("config"),
            None => app.path().app_config_dir()?,
        },
        // Debug builds use a separate `library-dev` folder and a file key, so
        // rebuilding never triggers Keychain prompts or touches the real library.
        dev_mode: cfg!(debug_assertions),
        // bge-m3 from the models folder; search is keyword-only until it is there.
        embedder: EmbedderChoice::Default,
        // Qwen3.5-4B from the models folder, loaded on the first question.
        chat: ChatChoice::Default,
        speech: SpeechChoice::Default,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings();

    tauri::Builder::default()
        // Folder picker for the storage location, used from Rust only (no JS
        // permissions are granted to the plugin).
        .plugin(tauri_plugin_dialog::init())
        // Plugin pages (ADR 0018): kolplugin://<plugin id>/<path>, served from
        // the installed package only, under a strict per-plugin CSP.
        .register_asynchronous_uri_scheme_protocol("kolplugin", |ctx, request, responder| {
            let Some(container) = ctx
                .app_handle()
                .try_state::<Arc<Container>>()
                .map(|s| Arc::clone(&s))
            else {
                responder.respond(
                    tauri::http::Response::builder()
                        .status(503)
                        .body(Vec::new())
                        .unwrap_or_default(),
                );
                return;
            };
            let uri = request.uri().clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(commands::plugin_response(&container, &uri))
            });
        })
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let container = Container::init(host_context(app.handle())?)?;
            app.manage(Arc::new(container));
            app.manage(commands::AgentCancel::default());
            app.manage(commands::GuidedGeneration::default());
            app.manage(commands::InstallCancel::default());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // Tauri may exit without dropping managed state. Stop the indexer
            // and free the models explicitly: llama.cpp's Metal backend
            // asserts (crashing the app on quit) if its buffers outlive it.
            if let RunEvent::Exit = event
                && let Some(container) = app.try_state::<Arc<Container>>()
            {
                container.shutdown();
            }
        });
}

#[cfg(test)]
mod tests {
    /// `cargo test` regenerates the bindings so they never drift from Rust.
    #[test]
    fn export_bindings() {
        super::export_bindings();
    }
}
