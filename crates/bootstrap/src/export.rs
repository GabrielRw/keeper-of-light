//! Writing an export folder (plaintext, owner-only).

use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use pai_application::export::{ExportConversation, ExportEntry, LibraryExport};
use pai_domain::time::{LocalDate, Timestamp};
use serde_json::json;

const README: &str = "Keeper of Light AI export\n\n\
This folder is NOT encrypted. Anyone who can read it can read your journal.\n\
Keep it somewhere safe, or delete it when you no longer need it.\n\n\
- journal/YYYY-MM-DD.md: each day's entries, exactly as written. A guided-journal question is\n\
  quoted above its answer and marked as AI-generated.\n\
- journal.json: the same entries with their ids, times and privacy scopes.\n\
- conversations/: your conversations with the agent. Answers are AI-generated.\n\
- conversations.json: the same conversations as data.\n";

fn iso(t: Timestamp) -> String {
    let offset = t.offset_minutes();
    let sign = if offset < 0 { '-' } else { '+' };
    format!(
        "{}T{}:00{sign}{:02}:{:02}",
        t.local_date(),
        t.local_time_hhmm(),
        offset.abs() / 60,
        offset.abs() % 60
    )
}

fn write_file(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(contents.as_bytes())?;
    f.sync_all()
}

fn mkdir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

/// File-name-safe version of a conversation title.
fn slug(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    s.chars().take(60).collect()
}

pub(crate) fn write(
    folder: &Path,
    export: &LibraryExport,
    day_md: fn(LocalDate, &[ExportEntry]) -> String,
    conversation_md: fn(&ExportConversation) -> String,
) -> std::io::Result<()> {
    mkdir(folder)?;
    write_file(&folder.join("README.txt"), README)?;

    mkdir(&folder.join("journal"))?;
    let mut entries_json = Vec::new();
    for (date, entries) in &export.days {
        write_file(
            &folder.join("journal").join(format!("{date}.md")),
            &day_md(*date, entries),
        )?;
        for e in entries {
            entries_json.push(json!({
                "id": e.id,
                "date": date.to_string(),
                "writtenAt": iso(e.written_at),
                "scope": e.scope.code(),
                "text": e.text,
                "question_ai_generated": e.question,
            }));
        }
    }
    write_file(
        &folder.join("journal.json"),
        &serde_json::to_string_pretty(&entries_json).expect("serializes"),
    )?;

    mkdir(&folder.join("conversations"))?;
    let mut conversations_json = Vec::new();
    for (i, c) in export.conversations.iter().enumerate() {
        let name = format!("{:03} {} {}.md", i + 1, c.created_at.local_date(), slug(&c.title));
        write_file(&folder.join("conversations").join(name), &conversation_md(c))?;
        conversations_json.push(json!({
            "id": c.id,
            "title": c.title,
            "createdAt": iso(c.created_at),
            "messages": c.messages.iter().map(|m| json!({
                "role": m.role,
                "aiGenerated": m.role == "assistant",
                "writtenAt": iso(m.written_at),
                "content": m.content,
            })).collect::<Vec<_>>(),
        }));
    }
    write_file(
        &folder.join("conversations.json"),
        &serde_json::to_string_pretty(&conversations_json).expect("serializes"),
    )
}
