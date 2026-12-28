//! Export the library in open, readable formats (Phase 0 "basic export";
//! PRIVACY_AND_SECURITY.md §12). The export is plaintext by design: it is the
//! user's way out. The caller must warn about that before writing it.

use pai_domain::privacy::PrivacyScope;
use pai_domain::time::{LocalDate, Timestamp};

use crate::AppError;
use crate::ports::{AgentRole, ConversationRepository, JournalRepository};

/// Days fetched per export (far more than a lifetime of journaling).
const MAX_DAYS: u32 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportEntry {
    pub id: String,
    pub written_at: Timestamp,
    pub scope: PrivacyScope,
    pub text: String,
    /// The guided-journal question this entry answers (AI-generated).
    pub question: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMessage {
    /// `"user"` or `"assistant"` (AI-generated).
    pub role: &'static str,
    pub written_at: Timestamp,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportConversation {
    pub id: String,
    pub title: String,
    pub created_at: Timestamp,
    pub messages: Vec<ExportMessage>,
}

/// Everything the user wrote, plus their agent conversations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryExport {
    /// Grouped by local day, oldest day first; entries oldest first.
    pub days: Vec<(LocalDate, Vec<ExportEntry>)>,
    pub conversations: Vec<ExportConversation>,
}

impl LibraryExport {
    pub fn entry_count(&self) -> usize {
        self.days.iter().map(|(_, e)| e.len()).sum()
    }
}

pub struct ExportLibrary<'a> {
    pub journal: &'a dyn JournalRepository,
    pub conversations: &'a dyn ConversationRepository,
}

impl ExportLibrary<'_> {
    pub fn execute(&self) -> Result<LibraryExport, AppError> {
        let mut days = Vec::new();
        let mut summaries = self.journal.list_days(MAX_DAYS)?;
        summaries.reverse(); // oldest first
        for day in summaries {
            let entries = self
                .journal
                .list_by_date(day.date)?
                .into_iter()
                .map(|r| ExportEntry {
                    id: r.entry.id.to_string(),
                    written_at: r.entry.created_at,
                    scope: r.entry.scope,
                    text: r.text,
                    question: r.question,
                })
                .collect();
            days.push((day.date, entries));
        }
        let mut conversations = Vec::new();
        let mut summaries = self.conversations.list_conversations(u32::MAX)?;
        summaries.reverse(); // oldest first
        for c in summaries {
            let messages = self
                .conversations
                .get_messages(c.conversation.id)?
                .unwrap_or_default()
                .into_iter()
                .map(|m| ExportMessage {
                    role: match m.role {
                        AgentRole::User => "user",
                        AgentRole::Assistant => "assistant",
                    },
                    written_at: m.created_at,
                    content: m.content,
                })
                .collect();
            conversations.push(ExportConversation {
                id: c.conversation.id.to_string(),
                title: c.conversation.title,
                created_at: c.conversation.created_at,
                messages,
            });
        }
        Ok(LibraryExport { days, conversations })
    }
}

/// One day of the journal as Markdown, exactly as written.
pub fn day_markdown(date: LocalDate, entries: &[ExportEntry]) -> String {
    let mut md = format!("# {date}\n");
    for e in entries {
        md.push_str(&format!(
            "\n## {} · {}\n\n",
            e.written_at.local_time_hhmm(),
            e.scope.code(),
        ));
        if let Some(q) = &e.question {
            md.push_str(&format!(
                "> *Question asked by the app (AI-generated):* {}\n\n",
                q.trim()
            ));
        }
        md.push_str(&format!("{}\n", e.text.trim_end()));
    }
    md
}

/// One agent conversation as Markdown. Answers are marked as AI-generated.
pub fn conversation_markdown(c: &ExportConversation) -> String {
    let mut md = format!(
        "# {}\n\nStarted {} {}\n",
        c.title,
        c.created_at.local_date(),
        c.created_at.local_time_hhmm()
    );
    for m in &c.messages {
        let who = if m.role == "user" {
            "You"
        } else {
            "Assistant (AI-generated)"
        };
        md.push_str(&format!(
            "\n## {who} · {} {}\n\n{}\n",
            m.written_at.local_date(),
            m.written_at.local_time_hhmm(),
            m.content.trim_end()
        ));
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{AgentDeps, QueryPersonalAgent};
    use crate::journal::{CaptureJournalEntry, JournalDeps};
    use crate::ports::{GenerationOptions, StreamControl};
    use crate::testing::{
        FakeChat, FakeEmbedder, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds,
    };

    #[test]
    fn exports_every_entry_by_day_and_conversations_with_ai_marked() {
        let (lib, clock, ids, audit) = (
            InMemoryLibrary::default(),
            FixedClock::new(1_794_823_200_000, 60),
            SequentialIds::default(),
            RecordingAudit::default(),
        );
        let deps = || JournalDeps {
            repo: &lib,
            clock: &clock,
            ids: &ids,
            audit: &audit,
        };
        CaptureJournalEntry::new(deps())
            .execute("Lundi : réunion budget.\n\nDeux paragraphes.")
            .unwrap();
        clock.set(1_794_823_200_000 - 86_400_000, 60);
        CaptureJournalEntry::new(deps())
            .execute("Dimanche au canal.")
            .unwrap();
        let (embedder, chat) = (FakeEmbedder::with_synonyms(&[]), FakeChat::citing_first());
        QueryPersonalAgent {
            deps: AgentDeps {
                journal: &lib,
                keywords: &lib,
                vectors: &lib,
                embedder: Some(&embedder),
                chat: &chat,
                conversations: &lib,
                memories: None,
                dates: None,
                notes: None,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            },
            persona: Default::default(),
            voice: None,
            options: GenerationOptions::default(),
        }
        .execute(None, "Et le budget ?", &mut |_| StreamControl::Continue)
        .unwrap();

        let export = ExportLibrary {
            journal: &lib,
            conversations: &lib,
        }
        .execute()
        .unwrap();
        assert_eq!(export.entry_count(), 2);
        assert_eq!(export.days[0].0.to_string(), "2026-11-15", "oldest day first");
        let md = day_markdown(export.days[1].0, &export.days[1].1);
        assert!(md.starts_with("# 2026-11-16\n"));
        assert!(md.contains("## 11:00 · private_only"));
        assert!(
            md.contains("Lundi : réunion budget.\n\nDeux paragraphes."),
            "text exactly as written"
        );

        let guided = crate::guided::CaptureGuidedAnswer { deps: deps() }
            .execute(
                None,
                Some(&crate::guided::ShownQuestion {
                    text: "Qu'est-ce qui te préoccupe ?".into(),
                    shown_at_ms: 0,
                }),
                "Le dossier Martin.",
            )
            .unwrap();
        let export_g = ExportLibrary {
            journal: &lib,
            conversations: &lib,
        }
        .execute()
        .unwrap();
        let (date, entries) = &export_g.days[0];
        assert_eq!(date, &guided.local_date);
        let md = day_markdown(*date, entries);
        assert!(md.contains(
            "> *Question asked by the app (AI-generated):* Qu'est-ce qui te préoccupe ?\n\nLe dossier Martin.\n"
        ));

        assert_eq!(export.conversations.len(), 1);
        let conv = conversation_markdown(&export.conversations[0]);
        assert!(conv.contains("## You ·") && conv.contains("## Assistant (AI-generated) ·"));
    }
}
