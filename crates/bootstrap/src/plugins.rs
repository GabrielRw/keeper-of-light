//! Third-party plugin wiring (ADR 0018): packages in the app's data folder,
//! records and plugin data in the library, logic in the WebAssembly sandbox,
//! and the journal and model behind the plugin's permissions.

use std::path::PathBuf;

use pai_adapters_plugins::codec::{decode_call, encode_reply};
use pai_adapters_plugins::{PluginFolder, WasmSandbox};
use pai_application::AppError;
use pai_application::domain::note::{NoteChanges, NoteInput};
use pai_application::guided::ShownQuestion;
use pai_application::journal::DatedNote;
use pai_application::notes::SaveNotes;
use pai_application::plugins::{InstalledPlugin, PluginDesk, PluginGate, PluginPreview, PluginServices};
use pai_application::ports::{ChatMessage, Clock, GenerationOptions, NoteRepository, StreamControl};
use serde_json::Value;

use crate::Container;

/// What a plugin may use of the app, through the existing use cases.
struct Services<'a>(&'a Container);

impl PluginServices for Services<'_> {
    fn write_journal(
        &self,
        text: &str,
        question: Option<&str>,
        written_at_ms: Option<i64>,
    ) -> Result<String, AppError> {
        if let Some(written_at_ms) = written_at_ms {
            let note = DatedNote {
                text: text.to_owned(),
                written_at_ms,
            };
            return Ok(self.0.capture_dated_note(&note)?.entry_id().to_string());
        }
        let view = match question {
            Some(q) => {
                let shown = ShownQuestion {
                    text: q.to_owned(),
                    shown_at_ms: self.0.clock.now().unix_ms(),
                };
                self.0.capture_guided_answer(None, Some(&shown), text)?
            }
            None => self.0.capture_journal_entry(text)?,
        };
        Ok(view.id.to_string())
    }

    fn save_notes(&self, id: &str, notes: &[NoteInput], missing: &[String]) -> Result<NoteChanges, AppError> {
        let done = SaveNotes {
            notes: self.0.library()?,
            ids: &self.0.ids,
        }
        .execute(id, notes, missing)?;
        self.0.nudge_indexer();
        Ok(done)
    }

    fn note_paths(&self, id: &str) -> Result<Vec<String>, AppError> {
        Ok(NoteRepository::note_paths(self.0.library()?, id)?)
    }

    fn delete_notes(&self, id: &str, paths: &[String]) -> Result<u32, AppError> {
        Ok(NoteRepository::delete_notes(self.0.library()?, id, paths)?)
    }

    fn chat(&self, messages: &[ChatMessage], options: &GenerationOptions) -> Result<String, AppError> {
        let (chat, _generating) = self.0.chat.acquire().map_err(AppError::ModelUnavailable)?;
        let mut out = String::new();
        let result = chat.generate(messages, options, &mut |piece| {
            out.push_str(piece);
            StreamControl::Continue
        });
        self.0.chat.touch();
        result.map_err(|e| AppError::ModelUnavailable(e.to_string()))?;
        Ok(out)
    }
}

impl Container {
    fn plugins_dir(&self) -> PathBuf {
        let data = self.dev_keys_dir.parent().unwrap_or(&self.dev_keys_dir);
        // Debug builds keep their own plugins, as they keep their own library.
        data.join(if self.dev_mode { "plugins-dev" } else { "plugins" })
    }

    fn with_plugin_desk<T>(
        &self,
        f: impl FnOnce(&PluginDesk<'_>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let library = self.library()?;
        let folder = PluginFolder::new(self.plugins_dir());
        f(&PluginDesk {
            packages: &folder,
            repo: library,
            clock: &self.clock,
            audit: library,
        })
    }

    /// Read and verify a package, and say what installing it would change.
    pub fn preview_plugin(&self, archive: &[u8]) -> Result<PluginPreview, AppError> {
        self.with_plugin_desk(|d| d.preview(archive))
    }

    /// Install the package the owner reviewed (`sha256` from the preview).
    pub fn install_plugin(&self, archive: &[u8], sha256: &str) -> Result<InstalledPlugin, AppError> {
        self.with_plugin_desk(|d| d.install(archive, sha256))
    }

    pub fn remove_plugin(&self, id: &str) -> Result<(), AppError> {
        self.with_plugin_desk(|d| d.remove(id))
    }

    pub fn installed_plugins(&self) -> Result<Vec<InstalledPlugin>, AppError> {
        self.with_plugin_desk(|d| d.list())
    }

    /// A file of a plugin's page, for the `kolplugin:` scheme.
    pub fn plugin_file(&self, id: &str, path: &str) -> Result<Vec<u8>, AppError> {
        self.with_plugin_desk(|d| d.file(id, path))
    }

    /// A host API call from plugin `id`'s page, in its JSON form. Always
    /// answers with the JSON reply, errors included.
    pub fn plugin_call(&self, id: &str, call: Value) -> Value {
        let library = match self.library() {
            Ok(l) => l,
            Err(e) => {
                return encode_reply(&Err(pai_application::domain::plugin::HostCallError::Failed(
                    e.to_string(),
                )));
            }
        };
        let folder = PluginFolder::new(self.plugins_dir());
        let sandbox = WasmSandbox::default();
        let services = Services(self);
        let gate = PluginGate {
            packages: &folder,
            repo: library,
            runtime: &sandbox,
            services: &services,
            clock: &self.clock,
            audit: library,
        };
        encode_reply(&decode_call(call).and_then(|c| gate.call(id, c)))
    }
}

#[cfg(test)]
#[path = "../../adapters-plugins/examples/pack_plugin.rs"]
mod pack_plugin;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::pack_plugin;
    use crate::Container;
    use crate::tests::host;

    const ID: &str = "dev.keeper.hello-notes";

    /// Hello Notes through the container, as its page uses it in the app:
    /// install, serve the page, then every call the page makes.
    #[test]
    fn hello_notes_installs_and_its_page_calls_work() {
        let tmp = tempfile::tempdir().unwrap();
        let c = Container::init(host(tmp.path())).unwrap();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../adapters-plugins/examples/hello-notes");
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let archive = pack_plugin::pack_with(&folder, &kp.sk).unwrap();

        let preview = c.preview_plugin(&archive).unwrap();
        assert!(
            c.installed_plugins().unwrap().is_empty(),
            "preview installs nothing"
        );
        assert!(
            c.install_plugin(&archive, "0".repeat(64).as_str()).is_err(),
            "only the reviewed package"
        );
        let installed = c.install_plugin(&archive, &preview.sha256).unwrap();
        assert_eq!(installed.manifest.id, ID);
        assert_eq!(c.installed_plugins().unwrap().len(), 1);

        let page = String::from_utf8(c.plugin_file(ID, "ui/index.html").unwrap()).unwrap();
        assert!(page.contains("/__keeper.js"));
        assert!(c.plugin_file(ID, "ui/app.js").is_ok());
        assert!(c.plugin_file(ID, "SHA256SUMS").is_err());
        assert!(c.plugin_file(ID, "../plugin.json").is_err());

        let call = |v| c.plugin_call(ID, v);
        assert_eq!(
            call(json!({"op": "logic.run", "function": "count_words", "input": "two words"})),
            json!({"ok": "2"})
        );
        assert_eq!(
            call(json!({"op": "storage.set", "key": "note/1", "value": "hello there"})),
            json!({"ok": null})
        );
        assert_eq!(
            call(json!({"op": "storage.keys", "prefix": "note/"})),
            json!({"ok": ["note/1"]})
        );
        assert_eq!(
            call(json!({"op": "storage.get", "key": "note/1"})),
            json!({"ok": "hello there"})
        );
        let wrote = call(json!({"op": "journal.write", "text": "hello there"}));
        assert!(wrote["ok"].is_string(), "{wrote}");
        assert_eq!(c.list_journal_day(None).unwrap().entries.len(), 1);
        assert_eq!(
            call(json!({"op": "storage.delete", "key": "note/1"})),
            json!({"ok": null})
        );
        assert_eq!(
            call(json!({"op": "storage.keys", "prefix": "note/"})),
            json!({"ok": []})
        );

        // Not granted, unknown or malformed: refused, never a panic.
        assert_eq!(
            call(json!({"op": "model.chat", "prompt": "hi"}))["code"],
            "not_permitted"
        );
        assert_eq!(call(json!({"op": "nope"}))["code"], "invalid");
        let stranger = c.plugin_call("someone.else", json!({"op": "storage.keys", "prefix": ""}));
        assert!(
            stranger.get("ok").is_none() && stranger["error"].is_string(),
            "{stranger}"
        );

        call(json!({"op": "storage.set", "key": "note/2", "value": "x"}));
        c.remove_plugin(ID).unwrap();
        assert!(c.installed_plugins().unwrap().is_empty());
        assert!(c.plugin_file(ID, "ui/index.html").is_err());
        c.install_plugin(&archive, &preview.sha256).unwrap();
        assert_eq!(
            call(json!({"op": "storage.keys", "prefix": ""})),
            json!({"ok": []}),
            "removal took its data"
        );
    }
}
