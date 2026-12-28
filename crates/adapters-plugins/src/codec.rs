//! The JSON form of host API 1, shared by the page bridge and the WebAssembly
//! import. A call is an object with an `op` field:
//!
//! ```json
//! {"op": "storage.get", "key": "k"}
//! {"op": "storage.set", "key": "k", "value": "any string"}
//! {"op": "storage.delete", "key": "k"}
//! {"op": "storage.keys", "prefix": "answers/"}
//! {"op": "journal.write", "text": "my answer", "question": "optional"}
//! {"op": "journal.write", "text": "a note", "written_at": 1700000000000}
//! {"op": "notes.save", "notes": [{"path": "a.md", "title": "A", "text": "…", "author": "user" | "someone_else",
//!   "modified": 1700000000000}], "missing": ["old.md"]}
//! {"op": "notes.list"}
//! {"op": "notes.delete", "paths": ["a.md"]}
//! {"op": "model.chat", "prompt": "…", "system": "optional", "max_tokens": 300}
//! {"op": "logic.run", "function": "summarize", "input": "any string"}
//! ```
//!
//! The reply is `{"ok": <value>}` or `{"error": "…", "code": "not_permitted" |
//! "invalid" | "failed"}`.

use pai_domain::note::NoteInput;
use pai_domain::plugin::{HostCall, HostCallError, HostReply};
use pai_domain::privacy::Authorship;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "op", deny_unknown_fields)]
enum CallJson {
    #[serde(rename = "storage.get")]
    StorageGet { key: String },
    #[serde(rename = "storage.set")]
    StorageSet { key: String, value: String },
    #[serde(rename = "storage.delete")]
    StorageDelete { key: String },
    #[serde(rename = "storage.keys")]
    StorageKeys {
        #[serde(default)]
        prefix: String,
    },
    #[serde(rename = "journal.write")]
    JournalWrite {
        text: String,
        question: Option<String>,
        /// Unix milliseconds (UTC).
        written_at: Option<i64>,
    },
    #[serde(rename = "notes.save")]
    NotesSave {
        notes: Vec<NoteJson>,
        #[serde(default)]
        missing: Vec<String>,
    },
    #[serde(rename = "notes.list")]
    NotesList {},
    #[serde(rename = "notes.delete")]
    NotesDelete { paths: Vec<String> },
    #[serde(rename = "model.chat")]
    ModelChat {
        prompt: String,
        system: Option<String>,
        #[serde(default = "default_tokens")]
        max_tokens: u32,
    },
    #[serde(rename = "logic.run")]
    LogicRun {
        function: String,
        #[serde(default)]
        input: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteJson {
    path: String,
    title: String,
    text: String,
    author: Option<NoteAuthorJson>,
    /// Unix milliseconds (UTC).
    modified: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum NoteAuthorJson {
    User,
    SomeoneElse,
}

fn default_tokens() -> u32 {
    400
}

pub fn decode_call(value: Value) -> Result<HostCall, HostCallError> {
    let call: CallJson =
        serde_json::from_value(value).map_err(|_| HostCallError::Invalid("unknown or malformed call"))?;
    Ok(match call {
        CallJson::StorageGet { key } => HostCall::StorageGet { key },
        CallJson::StorageSet { key, value } => HostCall::StorageSet { key, value },
        CallJson::StorageDelete { key } => HostCall::StorageDelete { key },
        CallJson::StorageKeys { prefix } => HostCall::StorageKeys { prefix },
        CallJson::JournalWrite {
            text,
            question,
            written_at,
        } => HostCall::JournalWrite {
            text,
            question,
            written_at_ms: written_at,
        },
        CallJson::NotesSave { notes, missing } => HostCall::NotesSave {
            notes: notes
                .into_iter()
                .map(|n| NoteInput {
                    path: n.path,
                    title: n.title,
                    text: n.text,
                    author: match n.author {
                        Some(NoteAuthorJson::User) => Authorship::User,
                        Some(NoteAuthorJson::SomeoneElse) => Authorship::ThirdParty,
                        None => Authorship::Unknown,
                    },
                    modified_ms: n.modified,
                })
                .collect(),
            missing,
        },
        CallJson::NotesList {} => HostCall::NotesList,
        CallJson::NotesDelete { paths } => HostCall::NotesDelete { paths },
        CallJson::ModelChat {
            prompt,
            system,
            max_tokens,
        } => HostCall::ModelChat {
            system,
            prompt,
            max_tokens,
        },
        CallJson::LogicRun { function, input } => HostCall::LogicRun { function, input },
    })
}

pub fn decode_call_bytes(bytes: &[u8]) -> Result<HostCall, HostCallError> {
    let value = serde_json::from_slice(bytes).map_err(|_| HostCallError::Invalid("the call is not JSON"))?;
    decode_call(value)
}

pub fn encode_reply(result: &Result<HostReply, HostCallError>) -> Value {
    match result {
        Ok(reply) => json!({ "ok": match reply {
            HostReply::Nothing => Value::Null,
            HostReply::Value(v) => v.clone().map_or(Value::Null, Value::String),
            HostReply::Keys(k) => json!(k),
            HostReply::NotesSaved(c) => json!({
                "added": c.added, "updated": c.updated, "moved": c.moved, "unchanged": c.unchanged,
            }),
            HostReply::Count(n) => json!(n),
            HostReply::Text(t) | HostReply::EntryId(t) => Value::String(t.clone()),
        }}),
        Err(e) => json!({
            "error": e.to_string(),
            "code": match e {
                HostCallError::NotPermitted(_) => "not_permitted",
                HostCallError::Invalid(_) => "invalid",
                HostCallError::Failed(_) => "failed",
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::plugin::Permission;

    use super::*;

    #[test]
    fn notes_say_who_wrote_them_only_when_told() {
        let call = decode_call(json!({"op":"notes.save","notes":[
            {"path":"a.md","title":"A","text":"mine","author":"user","modified":5},
            {"path":"b.md","title":"B","text":"theirs","author":"someone_else"},
            {"path":"c.md","title":"C","text":"?"},
        ]}))
        .unwrap();
        let HostCall::NotesSave { notes, missing } = call else {
            panic!("wrong call")
        };
        let authors: Vec<_> = notes.iter().map(|n| n.author).collect();
        assert_eq!(
            authors,
            [Authorship::User, Authorship::ThirdParty, Authorship::Unknown]
        );
        assert_eq!(notes[0].modified_ms, Some(5));
        assert!(missing.is_empty());
        assert_eq!(decode_call(json!({"op":"notes.list"})), Ok(HostCall::NotesList));
        let bad = json!({"op":"notes.save","notes":[{"path":"a","title":"A","text":"x","author":"ai"}]});
        assert!(decode_call(bad).is_err());
    }

    #[test]
    fn calls_round_trip() {
        assert_eq!(
            decode_call(json!({"op":"storage.set","key":"a","value":"1"})),
            Ok(HostCall::StorageSet {
                key: "a".into(),
                value: "1".into()
            })
        );
        assert_eq!(
            decode_call(json!({"op":"model.chat","prompt":"hi"})),
            Ok(HostCall::ModelChat {
                system: None,
                prompt: "hi".into(),
                max_tokens: 400
            })
        );
        assert!(decode_call(json!({"op":"fs.read","path":"/etc"})).is_err());
        assert!(decode_call(json!({"op":"storage.get","key":"a","extra":1})).is_err());
        assert!(decode_call_bytes(b"not json").is_err());
    }

    #[test]
    fn replies_are_tagged() {
        assert_eq!(encode_reply(&Ok(HostReply::Value(None))), json!({"ok": null}));
        assert_eq!(
            encode_reply(&Ok(HostReply::Keys(vec!["a".into()]))),
            json!({"ok": ["a"]})
        );
        assert_eq!(
            encode_reply(&Err(HostCallError::NotPermitted(Permission::ModelChat))),
            json!({"error": "this plugin was not given the `model.chat` permission", "code": "not_permitted"})
        );
    }
}
