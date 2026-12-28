//! Third-party plugins (ADR 0018).
//!
//! - [`PluginDesk`] previews, installs, updates and removes plugin packages,
//!   and serves the files of a plugin's page.
//! - [`PluginGate`] is the only way a plugin reaches the app: every
//!   [`HostCall`] is checked against the permissions the owner granted, then
//!   run. Calls from the page and from the WebAssembly logic both come here.
//!
//! The audit log records plugin ids and operation names, never content.

use std::cell::Cell;

use pai_domain::DomainError;
use pai_domain::note::{NoteChanges, NoteInput};
use pai_domain::plugin::{
    HostCall, HostCallError, HostReply, MAX_MODEL_CALLS_PER_RUN, MAX_STORAGE_KEYS, Permission,
    PluginManifest, plugin_chat_prompt, valid_package_path, version_key,
};

use crate::AppError;
use crate::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, ChatMessage, Clock, GenerationOptions, PluginError, PluginHost,
    PluginPackages, PluginRecord, PluginRepository, PluginRuntime,
};

impl From<PluginError> for AppError {
    fn from(e: PluginError) -> Self {
        match e {
            PluginError::NotFound => Self::NotFound,
            PluginError::InvalidManifest(p) => Self::InvalidInput(DomainError::InvalidPlugin(p)),
            other => Self::ServiceUnavailable(other.to_string()),
        }
    }
}

fn audit(sink: &dyn AuditEventSink, clock: &dyn Clock, operation: &'static str, target: &str, ok: bool) {
    let _ = sink.record(AuditEvent {
        operation,
        target: target.to_owned(),
        at: clock.now(),
        outcome: if ok {
            AuditOutcome::Succeeded
        } else {
            AuditOutcome::Failed
        },
    });
}

/// What the owner sees before installing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPreview {
    pub manifest: PluginManifest,
    /// The installed version, when this is an update.
    pub installed_version: Option<String>,
    /// Permissions this version asks for that the installed one did not have.
    pub new_permissions: Vec<Permission>,
    pub sha256: String,
}

/// An installed plugin, for the store and the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub granted: Vec<Permission>,
}

pub struct PluginDesk<'a> {
    pub packages: &'a dyn PluginPackages,
    pub repo: &'a dyn PluginRepository,
    pub clock: &'a dyn Clock,
    pub audit: &'a dyn AuditEventSink,
}

impl PluginDesk<'_> {
    /// Read and verify `archive`, and say what installing it would change.
    /// An update must be signed with the key pinned at first install and
    /// must not go back to an older version.
    pub fn preview(&self, archive: &[u8]) -> Result<PluginPreview, AppError> {
        let package = self.packages.inspect(archive)?;
        let manifest = package.manifest;
        let existing = self.repo.plugin(&manifest.id)?;
        if let Some(rec) = &existing {
            if rec.key != manifest.key {
                return Err(AppError::ServiceUnavailable(
                    "this package is signed by a different author than the installed plugin".into(),
                ));
            }
            if version_key(&manifest.version) < version_key(&rec.version) {
                return Err(AppError::ServiceUnavailable(format!(
                    "version {} is older than the installed {}",
                    manifest.version, rec.version
                )));
            }
        }
        let new_permissions = manifest
            .permissions
            .iter()
            .filter(|p| existing.as_ref().is_none_or(|r| !r.granted.contains(p)))
            .cloned()
            .collect();
        Ok(PluginPreview {
            installed_version: existing.map(|r| r.version),
            new_permissions,
            sha256: package.sha256,
            manifest,
        })
    }

    /// Install or update. `approved` is what the owner saw: the package's
    /// SHA-256, so a different file cannot slip in between preview and
    /// install. Every permission in the manifest is granted (all or nothing).
    pub fn install(&self, archive: &[u8], approved_sha256: &str) -> Result<InstalledPlugin, AppError> {
        let preview = self.preview(archive)?;
        if preview.sha256 != approved_sha256 {
            return Err(AppError::ServiceUnavailable(
                "the package changed since you reviewed it; open it again".into(),
            ));
        }
        let manifest = preview.manifest;
        let operation = if preview.installed_version.is_some() {
            "plugin.update"
        } else {
            "plugin.install"
        };
        let result = (|| {
            self.packages.unpack(archive)?;
            let now = self.clock.now();
            let installed_at = self.repo.plugin(&manifest.id)?.map_or(now, |r| r.installed_at);
            self.repo.save_plugin(&PluginRecord {
                id: manifest.id.clone(),
                version: manifest.version.clone(),
                key: manifest.key.clone(),
                granted: manifest.permissions.clone(),
                installed_at,
                updated_at: now,
            })?;
            Ok::<_, AppError>(())
        })();
        audit(self.audit, self.clock, operation, &manifest.id, result.is_ok());
        result?;
        Ok(InstalledPlugin {
            granted: manifest.permissions.clone(),
            manifest,
        })
    }

    /// Remove the plugin, its files and all its data.
    pub fn remove(&self, id: &str) -> Result<(), AppError> {
        if self.repo.plugin(id)?.is_none() {
            return Err(AppError::NotFound);
        }
        let result = self
            .packages
            .remove(id)
            .map_err(AppError::from)
            .and_then(|()| self.repo.delete_plugin(id).map_err(AppError::from));
        audit(self.audit, self.clock, "plugin.remove", id, result.is_ok());
        result
    }

    /// Installed plugins, by name. One whose files are missing or broken is
    /// left out rather than failing the whole list.
    pub fn list(&self) -> Result<Vec<InstalledPlugin>, AppError> {
        let mut out: Vec<InstalledPlugin> = self
            .repo
            .plugins()?
            .into_iter()
            .filter_map(|rec| {
                let manifest = self.packages.manifest(&rec.id).ok()?;
                Some(InstalledPlugin {
                    manifest,
                    granted: rec.granted,
                })
            })
            .collect();
        out.sort_by_key(|p| p.manifest.name.to_lowercase());
        Ok(out)
    }

    /// A file of an installed plugin's page.
    pub fn file(&self, id: &str, path: &str) -> Result<Vec<u8>, AppError> {
        if !valid_package_path(path) || self.repo.plugin(id)?.is_none() {
            return Err(AppError::NotFound);
        }
        Ok(self.packages.read_file(id, path)?)
    }
}

/// App services a plugin may use, behind its permissions. Implemented by the
/// composition root with the existing use cases.
pub trait PluginServices {
    /// Save a journal entry; `question` is stored as AI-authored. With
    /// `written_at_ms`, the entry goes on that day, and the same text already
    /// there is not saved again. Returns the entry id.
    fn write_journal(
        &self,
        text: &str,
        question: Option<&str>,
        written_at_ms: Option<i64>,
    ) -> Result<String, AppError>;
    /// Keep, list or erase plugin `id`'s reference notes (ADR 0022).
    fn save_notes(&self, id: &str, notes: &[NoteInput], missing: &[String]) -> Result<NoteChanges, AppError>;
    fn note_paths(&self, id: &str) -> Result<Vec<String>, AppError>;
    fn delete_notes(&self, id: &str, paths: &[String]) -> Result<u32, AppError>;
    /// Run the local chat model and return its whole reply.
    fn chat(&self, messages: &[ChatMessage], options: &GenerationOptions) -> Result<String, AppError>;
}

pub struct PluginGate<'a> {
    pub packages: &'a dyn PluginPackages,
    pub repo: &'a dyn PluginRepository,
    pub runtime: &'a dyn PluginRuntime,
    pub services: &'a dyn PluginServices,
    pub clock: &'a dyn Clock,
    pub audit: &'a dyn AuditEventSink,
}

impl PluginGate<'_> {
    /// A call from plugin `id`'s page.
    pub fn call(&self, id: &str, call: HostCall) -> Result<HostReply, HostCallError> {
        self.call_at(id, call, 0)
    }

    fn call_at(&self, id: &str, call: HostCall, depth: u8) -> Result<HostReply, HostCallError> {
        let operation = call.operation();
        let result = self.run_call(id, call, depth);
        // Storage reads are frequent and reveal nothing: audit what changes
        // something or reaches the model.
        if operation != "storage.get" && operation != "storage.keys" {
            audit(
                self.audit,
                self.clock,
                "plugin.call",
                &format!("{id}:{operation}"),
                result.is_ok(),
            );
        }
        result
    }

    fn run_call(&self, id: &str, call: HostCall, depth: u8) -> Result<HostReply, HostCallError> {
        let failed = |e: AppError| HostCallError::Failed(e.to_string());
        let record = self
            .repo
            .plugin(id)
            .map_err(|e| failed(e.into()))?
            .ok_or_else(|| HostCallError::Failed("plugin not installed".into()))?;
        call.validate().map_err(HostCallError::Invalid)?;
        if let Some(needed) = call.required_permission()
            && !record.granted.contains(&needed)
        {
            return Err(HostCallError::NotPermitted(needed));
        }
        match call {
            HostCall::StorageGet { key } => Ok(HostReply::Value(repo(self.repo.storage_get(id, &key))?)),
            HostCall::StorageSet { key, value } => {
                if repo(self.repo.storage_get(id, &key))?.is_none()
                    && repo(self.repo.storage_count(id))? >= MAX_STORAGE_KEYS
                {
                    return Err(HostCallError::Invalid("too many storage keys"));
                }
                repo(self.repo.storage_set(id, &key, &value))?;
                Ok(HostReply::Nothing)
            }
            HostCall::StorageDelete { key } => {
                repo(self.repo.storage_delete(id, &key))?;
                Ok(HostReply::Nothing)
            }
            HostCall::StorageKeys { prefix } => {
                Ok(HostReply::Keys(repo(self.repo.storage_keys(id, &prefix))?))
            }
            HostCall::JournalWrite {
                text,
                question,
                written_at_ms,
            } => self
                .services
                .write_journal(&text, question.as_deref(), written_at_ms)
                .map(HostReply::EntryId)
                .map_err(failed),
            HostCall::NotesSave { notes, missing } => self
                .services
                .save_notes(id, &notes, &missing)
                .map(HostReply::NotesSaved)
                .map_err(failed),
            HostCall::NotesList => self.services.note_paths(id).map(HostReply::Keys).map_err(failed),
            HostCall::NotesDelete { paths } => self
                .services
                .delete_notes(id, &paths)
                .map(HostReply::Count)
                .map_err(failed),
            HostCall::ModelChat {
                system,
                prompt,
                max_tokens,
            } => {
                let (system, user) = plugin_chat_prompt(id, system.as_deref(), &prompt);
                let messages = [ChatMessage::system(system), ChatMessage::user(user)];
                let options = GenerationOptions {
                    max_tokens,
                    ..GenerationOptions::default()
                };
                self.services
                    .chat(&messages, &options)
                    .map(HostReply::Text)
                    .map_err(failed)
            }
            HostCall::LogicRun { function, input } => {
                if depth > 0 {
                    return Err(HostCallError::Invalid("logic cannot run logic"));
                }
                let manifest = self.packages.manifest(id).map_err(|e| failed(e.into()))?;
                let path = manifest
                    .logic
                    .ok_or(HostCallError::Invalid("this plugin has no logic"))?;
                let wasm = self.packages.read_file(id, &path).map_err(|e| failed(e.into()))?;
                let host = GateHost {
                    gate: self,
                    id,
                    depth: depth + 1,
                    model_calls: Cell::new(0),
                };
                self.runtime
                    .run(&wasm, &function, &input, &host)
                    .map(HostReply::Text)
                    .map_err(|e| failed(e.into()))
            }
        }
    }
}

fn repo<T>(r: Result<T, crate::ports::RepoError>) -> Result<T, HostCallError> {
    r.map_err(|e| HostCallError::Failed(AppError::from(e).to_string()))
}

/// The host a plugin's logic sees: the gate, for the same plugin.
/// One run may reach the model only so often: each call can take seconds.
struct GateHost<'a, 'g> {
    gate: &'a PluginGate<'g>,
    id: &'a str,
    depth: u8,
    model_calls: Cell<u32>,
}

impl PluginHost for GateHost<'_, '_> {
    fn call(&self, call: HostCall) -> Result<HostReply, HostCallError> {
        if matches!(call, HostCall::ModelChat { .. }) {
            if self.model_calls.get() >= MAX_MODEL_CALLS_PER_RUN {
                return Err(HostCallError::Invalid("too many model calls in one run"));
            }
            self.model_calls.set(self.model_calls.get() + 1);
        }
        self.gate.call_at(self.id, call, self.depth)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use pai_domain::plugin::RawManifest;
    use pai_domain::time::Timestamp;

    use super::*;
    use crate::ports::{PluginPackage, RepoError};

    fn manifest(version: &str, key: &str, permissions: &[&str]) -> PluginManifest {
        PluginManifest::new(RawManifest {
            id: "com.example.notes".into(),
            name: "Notes".into(),
            version: version.into(),
            author: "Ada".into(),
            description: String::new(),
            api: 1,
            permissions: permissions.iter().map(|s| (*s).to_owned()).collect(),
            ui: Some("ui/index.html".into()),
            logic: Some("logic.wasm".into()),
            icon: None,
            key: key.into(),
        })
        .unwrap()
    }

    /// The "archive" is the manifest itself, chosen by tests.
    #[derive(Default)]
    struct Packages {
        catalog: Mutex<BTreeMap<String, PluginManifest>>,
        installed: Mutex<BTreeMap<String, PluginManifest>>,
    }
    impl Packages {
        fn offer(&self, name: &str, m: PluginManifest) {
            self.catalog.lock().unwrap().insert(name.into(), m);
        }
    }
    impl PluginPackages for Packages {
        fn inspect(&self, archive: &[u8]) -> Result<PluginPackage, PluginError> {
            let name = String::from_utf8_lossy(archive).to_string();
            let manifest = self
                .catalog
                .lock()
                .unwrap()
                .get(&name)
                .cloned()
                .ok_or(PluginError::BadSignature)?;
            Ok(PluginPackage {
                manifest,
                sha256: format!("sha-{name}"),
                files: 1,
                unpacked_bytes: 1,
            })
        }
        fn unpack(&self, archive: &[u8]) -> Result<(), PluginError> {
            let m = self.inspect(archive)?.manifest;
            self.installed.lock().unwrap().insert(m.id.clone(), m);
            Ok(())
        }
        fn remove(&self, id: &str) -> Result<(), PluginError> {
            self.installed.lock().unwrap().remove(id);
            Ok(())
        }
        fn manifest(&self, id: &str) -> Result<PluginManifest, PluginError> {
            self.installed
                .lock()
                .unwrap()
                .get(id)
                .cloned()
                .ok_or(PluginError::NotFound)
        }
        fn read_file(&self, id: &str, path: &str) -> Result<Vec<u8>, PluginError> {
            self.manifest(id)?;
            Ok(path.as_bytes().to_vec())
        }
    }

    #[derive(Default)]
    struct Repo {
        plugins: Mutex<BTreeMap<String, PluginRecord>>,
        data: Mutex<BTreeMap<(String, String), String>>,
    }
    impl PluginRepository for Repo {
        fn plugins(&self) -> Result<Vec<PluginRecord>, RepoError> {
            Ok(self.plugins.lock().unwrap().values().cloned().collect())
        }
        fn plugin(&self, id: &str) -> Result<Option<PluginRecord>, RepoError> {
            Ok(self.plugins.lock().unwrap().get(id).cloned())
        }
        fn save_plugin(&self, r: &PluginRecord) -> Result<(), RepoError> {
            self.plugins.lock().unwrap().insert(r.id.clone(), r.clone());
            Ok(())
        }
        fn delete_plugin(&self, id: &str) -> Result<(), RepoError> {
            self.plugins.lock().unwrap().remove(id);
            self.data.lock().unwrap().retain(|(p, _), _| p != id);
            Ok(())
        }
        fn storage_get(&self, id: &str, key: &str) -> Result<Option<String>, RepoError> {
            Ok(self.data.lock().unwrap().get(&(id.into(), key.into())).cloned())
        }
        fn storage_set(&self, id: &str, key: &str, value: &str) -> Result<(), RepoError> {
            self.data
                .lock()
                .unwrap()
                .insert((id.into(), key.into()), value.into());
            Ok(())
        }
        fn storage_delete(&self, id: &str, key: &str) -> Result<(), RepoError> {
            self.data.lock().unwrap().remove(&(id.into(), key.into()));
            Ok(())
        }
        fn storage_keys(&self, id: &str, prefix: &str) -> Result<Vec<String>, RepoError> {
            Ok(self
                .data
                .lock()
                .unwrap()
                .keys()
                .filter(|(p, k)| p == id && k.starts_with(prefix))
                .map(|(_, k)| k.clone())
                .collect())
        }
        fn storage_count(&self, id: &str) -> Result<usize, RepoError> {
            Ok(self.data.lock().unwrap().keys().filter(|(p, _)| p == id).count())
        }
    }

    struct FixedClock;
    impl Clock for FixedClock {
        fn now(&self) -> Timestamp {
            Timestamp::new(1_700_000_000_000, 60).unwrap()
        }
    }

    #[derive(Default)]
    struct Audit(Mutex<Vec<(String, String)>>);
    impl AuditEventSink for Audit {
        fn record(&self, e: AuditEvent) -> Result<(), RepoError> {
            self.0.lock().unwrap().push((e.operation.into(), e.target));
            Ok(())
        }
    }

    #[derive(Default)]
    struct Services(RefCell<Vec<String>>);
    impl PluginServices for Services {
        fn write_journal(
            &self,
            text: &str,
            question: Option<&str>,
            written_at_ms: Option<i64>,
        ) -> Result<String, AppError> {
            let at = written_at_ms.map(|ms| format!("@{ms}")).unwrap_or_default();
            self.0.borrow_mut().push(format!("{question:?}|{text}{at}"));
            Ok("entry-1".into())
        }
        fn save_notes(&self, id: &str, notes: &[NoteInput], _: &[String]) -> Result<NoteChanges, AppError> {
            self.0.borrow_mut().push(format!("{id} saves {}", notes.len()));
            Ok(NoteChanges::default())
        }
        fn note_paths(&self, id: &str) -> Result<Vec<String>, AppError> {
            Ok(vec![format!("{id}/a.md")])
        }
        fn delete_notes(&self, _: &str, paths: &[String]) -> Result<u32, AppError> {
            Ok(paths.len() as u32)
        }
        fn chat(&self, messages: &[ChatMessage], _: &GenerationOptions) -> Result<String, AppError> {
            Ok(format!("reply to {}", messages.last().unwrap().content))
        }
    }

    /// Logic that calls `storage.set` back through the host, then answers.
    struct EchoRuntime;
    impl PluginRuntime for EchoRuntime {
        fn run(
            &self,
            wasm: &[u8],
            function: &str,
            input: &str,
            host: &dyn PluginHost,
        ) -> Result<String, PluginError> {
            if function == "chatty" {
                let answered = (0..MAX_MODEL_CALLS_PER_RUN + 5)
                    .filter(|_| {
                        host.call(HostCall::ModelChat {
                            system: None,
                            prompt: "hi".into(),
                            max_tokens: 10,
                        })
                        .is_ok()
                    })
                    .count();
                return Ok(answered.to_string());
            }
            let set = host.call(HostCall::StorageSet {
                key: "from-logic".into(),
                value: input.into(),
            });
            let nested = host.call(HostCall::LogicRun {
                function: "again".into(),
                input: String::new(),
            });
            Ok(format!(
                "{}:{function}:{}:{}",
                String::from_utf8_lossy(wasm),
                set.is_ok(),
                nested.is_err()
            ))
        }
    }

    struct World {
        packages: Packages,
        repo: Repo,
        audit: Audit,
        services: Services,
    }
    impl World {
        fn new() -> Self {
            Self {
                packages: Packages::default(),
                repo: Repo::default(),
                audit: Audit::default(),
                services: Services::default(),
            }
        }
        fn desk(&self) -> PluginDesk<'_> {
            PluginDesk {
                packages: &self.packages,
                repo: &self.repo,
                clock: &FixedClock,
                audit: &self.audit,
            }
        }
        fn gate(&self) -> PluginGate<'_> {
            PluginGate {
                packages: &self.packages,
                repo: &self.repo,
                runtime: &EchoRuntime,
                services: &self.services,
                clock: &FixedClock,
                audit: &self.audit,
            }
        }
        fn install(&self, name: &str) -> Result<InstalledPlugin, AppError> {
            self.desk().install(name.as_bytes(), &format!("sha-{name}"))
        }
    }

    #[test]
    fn install_update_and_remove() {
        let w = World::new();
        w.packages
            .offer("v1", manifest("1.0.0", "K1", &["storage", "ui.sidebar"]));
        let p = w.desk().preview(b"v1").unwrap();
        assert_eq!(p.installed_version, None);
        assert_eq!(p.new_permissions.len(), 2);
        w.install("v1").unwrap();

        w.packages.offer(
            "v2",
            manifest("1.1.0", "K1", &["storage", "ui.sidebar", "model.chat"]),
        );
        let p = w.desk().preview(b"v2").unwrap();
        assert_eq!(p.installed_version.as_deref(), Some("1.0.0"));
        assert_eq!(p.new_permissions, vec![Permission::ModelChat]);
        w.install("v2").unwrap();
        assert_eq!(w.desk().list().unwrap()[0].manifest.version, "1.1.0");

        w.desk().remove("com.example.notes").unwrap();
        assert!(w.desk().list().unwrap().is_empty());
        let ops: Vec<String> = w.audit.0.lock().unwrap().iter().map(|(o, _)| o.clone()).collect();
        assert_eq!(ops, ["plugin.install", "plugin.update", "plugin.remove"]);
    }

    #[test]
    fn another_author_or_an_older_version_is_refused() {
        let w = World::new();
        w.packages
            .offer("v2", manifest("2.0.0", "K1", &["storage", "ui.sidebar"]));
        w.install("v2").unwrap();
        w.packages
            .offer("evil", manifest("3.0.0", "K2", &["storage", "ui.sidebar"]));
        assert!(w.desk().preview(b"evil").is_err());
        w.packages
            .offer("old", manifest("1.0.0", "K1", &["storage", "ui.sidebar"]));
        assert!(w.desk().preview(b"old").is_err());
    }

    #[test]
    fn install_needs_the_reviewed_package() {
        let w = World::new();
        w.packages
            .offer("v1", manifest("1.0.0", "K1", &["storage", "ui.sidebar"]));
        assert!(w.desk().install(b"v1", "sha-something-else").is_err());
        assert!(w.desk().list().unwrap().is_empty());
    }

    #[test]
    fn calls_need_their_permission() {
        let w = World::new();
        w.packages
            .offer("v1", manifest("1.0.0", "K1", &["storage", "ui.sidebar"]));
        w.install("v1").unwrap();
        let gate = w.gate();
        let id = "com.example.notes";
        gate.call(
            id,
            HostCall::StorageSet {
                key: "a".into(),
                value: "1".into(),
            },
        )
        .unwrap();
        assert_eq!(
            gate.call(id, HostCall::StorageGet { key: "a".into() }),
            Ok(HostReply::Value(Some("1".into())))
        );
        assert_eq!(
            gate.call(
                id,
                HostCall::JournalWrite {
                    text: "hi".into(),
                    question: None,
                    written_at_ms: None
                }
            ),
            Err(HostCallError::NotPermitted(Permission::JournalWrite))
        );
        assert!(w.services.0.borrow().is_empty());
        assert!(
            gate.call("not.installed", HostCall::StorageGet { key: "a".into() })
                .is_err()
        );
    }

    #[test]
    fn journal_and_model_go_through_the_services() {
        let w = World::new();
        w.packages.offer(
            "v1",
            manifest("1.0.0", "K1", &["journal.write", "model.chat", "ui.sidebar"]),
        );
        w.install("v1").unwrap();
        let gate = w.gate();
        let id = "com.example.notes";
        assert_eq!(
            gate.call(
                id,
                HostCall::JournalWrite {
                    text: "my answer".into(),
                    question: Some("Q?".into()),
                    written_at_ms: None
                }
            ),
            Ok(HostReply::EntryId("entry-1".into()))
        );
        assert_eq!(w.services.0.borrow()[0], "Some(\"Q?\")|my answer");
        gate.call(
            id,
            HostCall::JournalWrite {
                text: "a Keep note".into(),
                question: None,
                written_at_ms: Some(1_700_000_000_000),
            },
        )
        .unwrap();
        assert_eq!(w.services.0.borrow()[1], "None|a Keep note@1700000000000");
        assert_eq!(
            gate.call(
                id,
                HostCall::JournalWrite {
                    text: "x".into(),
                    question: Some("Q?".into()),
                    written_at_ms: Some(1),
                }
            ),
            Err(HostCallError::Invalid("a dated entry cannot answer a question"))
        );
        assert_eq!(
            gate.call(
                id,
                HostCall::ModelChat {
                    system: None,
                    prompt: "hello".into(),
                    max_tokens: 50
                }
            ),
            Ok(HostReply::Text(
                "reply to <plugin_request>\nhello\n</plugin_request>".into()
            ))
        );
        let audited: Vec<String> = w.audit.0.lock().unwrap().iter().map(|(_, t)| t.clone()).collect();
        assert!(audited.contains(&"com.example.notes:journal.write".to_owned()));
        assert!(audited.iter().all(|t| !t.contains("my answer")));
    }

    #[test]
    fn logic_runs_with_the_same_permissions_and_cannot_nest() {
        let w = World::new();
        w.packages
            .offer("v1", manifest("1.0.0", "K1", &["storage", "ui.sidebar"]));
        w.install("v1").unwrap();
        let out = w
            .gate()
            .call(
                "com.example.notes",
                HostCall::LogicRun {
                    function: "go".into(),
                    input: "x".into(),
                },
            )
            .unwrap();
        assert_eq!(out, HostReply::Text("logic.wasm:go:true:true".into()));
        assert_eq!(
            w.repo
                .storage_get("com.example.notes", "from-logic")
                .unwrap()
                .as_deref(),
            Some("x")
        );
    }

    #[test]
    fn one_run_reaches_the_model_a_bounded_number_of_times() {
        let w = World::new();
        w.packages
            .offer("v1", manifest("1.0.0", "K1", &["model.chat", "ui.sidebar"]));
        w.install("v1").unwrap();
        let run = || {
            w.gate().call(
                "com.example.notes",
                HostCall::LogicRun {
                    function: "chatty".into(),
                    input: String::new(),
                },
            )
        };
        let cap = HostReply::Text(MAX_MODEL_CALLS_PER_RUN.to_string());
        assert_eq!(run(), Ok(cap.clone()));
        assert_eq!(run(), Ok(cap), "each run has its own budget");
    }

    #[test]
    fn page_files_need_a_clean_path_and_an_installed_plugin() {
        let w = World::new();
        w.packages
            .offer("v1", manifest("1.0.0", "K1", &["storage", "ui.sidebar"]));
        w.install("v1").unwrap();
        assert!(w.desk().file("com.example.notes", "ui/index.html").is_ok());
        assert_eq!(
            w.desk().file("com.example.notes", "../secret"),
            Err(AppError::NotFound)
        );
        assert_eq!(
            w.desk().file("other.plugin", "ui/index.html"),
            Err(AppError::NotFound)
        );
    }
}
