//! `ConversationRepository` on the encrypted library (migration 0002).

use pai_application::ports::{
    AgentMessage, AgentRole, Conversation, ConversationRepository, ConversationSummary, EvidenceRef,
    GenerationStats, MemoryRef, NoteRef, RepoError,
};
use pai_domain::ids::ConversationId;
use pai_domain::time::Timestamp;
use rusqlite::{OptionalExtension, Row, params};

use crate::Library;
use crate::journal::corrupt;

fn role_code(role: AgentRole) -> &'static str {
    match role {
        AgentRole::User => "user",
        AgentRole::Assistant => "assistant",
    }
}

fn conversation_row(row: &Row<'_>) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        id: row
            .get::<_, String>(0)?
            .parse()
            .map_err(corrupt("conversation id"))?,
        title: row.get(1)?,
        created_at: Timestamp::new(row.get(2)?, row.get(3)?).map_err(corrupt("timestamp"))?,
    })
}

impl ConversationRepository for Library {
    fn create_conversation(&self, c: &Conversation) -> Result<(), RepoError> {
        self.conn()
            .execute(
                "INSERT INTO agent_conversations (id, title, created_at_ms, created_at_offset_min)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    c.id.to_string(),
                    c.title,
                    c.created_at.unix_ms(),
                    c.created_at.offset_minutes()
                ],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn append_message(&self, m: &AgentMessage) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let seq: i64 = tx.query_row(
                "SELECT coalesce(max(seq), 0) + 1 FROM agent_messages WHERE conversation_id = ?1",
                [m.conversation_id.to_string()],
                |r| r.get(0),
            )?;
            let (model_id, stats) = match &m.generation {
                Some((id, s)) => (Some(id.as_str()), Some(*s)),
                None => (None, None),
            };
            tx.execute(
                "INSERT INTO agent_messages (id, conversation_id, seq, role, content, created_at_ms,
                     created_at_offset_min, model_id, prompt_tokens, generated_tokens, ttft_ms, total_ms, stopped)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    m.id.to_string(),
                    m.conversation_id.to_string(),
                    seq,
                    role_code(m.role),
                    m.content,
                    m.created_at.unix_ms(),
                    m.created_at.offset_minutes(),
                    model_id,
                    stats.map(|s| s.prompt_tokens),
                    stats.map(|s| s.generated_tokens),
                    stats.map(|s| s.time_to_first_token_ms),
                    stats.map(|s| s.total_ms),
                    stats.map(|s| s.stopped),
                ],
            )?;
            for e in &m.evidence {
                tx.execute(
                    "INSERT INTO agent_message_evidence (message_id, number, entry_id, source_id, cited)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        m.id.to_string(),
                        e.number,
                        e.entry_id.to_string(),
                        e.source_id.to_string(),
                        e.cited
                    ],
                )?;
            }
            for r in &m.memories {
                tx.execute(
                    "INSERT INTO agent_message_memories (message_id, number, claim_id, cited)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![m.id.to_string(), r.number, r.claim_id.to_string(), r.cited],
                )?;
            }
            for n in &m.notes {
                tx.execute(
                    "INSERT INTO agent_message_notes (message_id, number, note_id, given, cited)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        m.id.to_string(),
                        n.number,
                        n.note_id.to_string(),
                        n.given,
                        n.cited
                    ],
                )?;
            }
            tx.commit()
        };
        write().map_err(|e| {
            // A missing conversation is a foreign-key violation: report it as a conflict.
            self.repo_error(e)
        })
    }

    fn list_conversations(&self, limit: u32) -> Result<Vec<ConversationSummary>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<ConversationSummary>> {
            let mut stmt = conn.prepare(
                "SELECT c.id, c.title, c.created_at_ms, c.created_at_offset_min,
                        count(m.id),
                        coalesce(max(m.created_at_ms), c.created_at_ms) AS last_ms,
                        coalesce((SELECT m2.created_at_offset_min FROM agent_messages m2
                                  WHERE m2.conversation_id = c.id ORDER BY m2.seq DESC LIMIT 1),
                                 c.created_at_offset_min)
                 FROM agent_conversations c
                 LEFT JOIN agent_messages m ON m.conversation_id = c.id
                 GROUP BY c.id
                 ORDER BY last_ms DESC, c.id DESC
                 LIMIT ?1",
            )?;
            stmt.query_map([limit], |row| {
                Ok(ConversationSummary {
                    conversation: conversation_row(row)?,
                    message_count: row.get(4)?,
                    last_message_at: Timestamp::new(row.get(5)?, row.get(6)?)
                        .map_err(corrupt("timestamp"))?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn get_messages(&self, id: ConversationId) -> Result<Option<Vec<AgentMessage>>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Option<Vec<AgentMessage>>> {
            let exists = conn
                .query_row(
                    "SELECT 1 FROM agent_conversations WHERE id = ?1",
                    [id.to_string()],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if !exists {
                return Ok(None);
            }
            let mut evidence_stmt = conn.prepare(
                "SELECT entry_id, source_id, number, cited FROM agent_message_evidence
                 WHERE message_id = ?1 ORDER BY number",
            )?;
            let mut memories_stmt = conn.prepare(
                "SELECT claim_id, number, cited FROM agent_message_memories WHERE message_id = ?1 ORDER BY number",
            )?;
            let mut notes_stmt = conn.prepare(
                "SELECT note_id, number, given, cited FROM agent_message_notes WHERE message_id = ?1 ORDER BY number",
            )?;
            let mut stmt = conn.prepare(
                "SELECT id, role, content, created_at_ms, created_at_offset_min, model_id,
                        prompt_tokens, generated_tokens, ttft_ms, total_ms, stopped
                 FROM agent_messages WHERE conversation_id = ?1 ORDER BY seq",
            )?;
            let rows: Vec<(String, AgentMessage)> = stmt
                .query_map([id.to_string()], |row| {
                    let message_id: String = row.get(0)?;
                    let role = match row.get::<_, String>(1)?.as_str() {
                        "user" => AgentRole::User,
                        _ => AgentRole::Assistant,
                    };
                    let model_id: Option<String> = row.get(5)?;
                    let generation = match model_id {
                        Some(model) => Some((
                            model,
                            GenerationStats {
                                prompt_tokens: row.get::<_, Option<u32>>(6)?.unwrap_or(0),
                                // Not stored: only for timing the current call.
                                reused_prompt_tokens: 0,
                                generated_tokens: row.get::<_, Option<u32>>(7)?.unwrap_or(0),
                                time_to_first_token_ms: row.get::<_, Option<u32>>(8)?.unwrap_or(0),
                                total_ms: row.get::<_, Option<u32>>(9)?.unwrap_or(0),
                                stopped: row.get::<_, Option<bool>>(10)?.unwrap_or(false),
                            },
                        )),
                        None => None,
                    };
                    Ok((
                        message_id.clone(),
                        AgentMessage {
                            id: message_id.parse().map_err(corrupt("message id"))?,
                            conversation_id: id,
                            role,
                            content: row.get(2)?,
                            created_at: Timestamp::new(row.get(3)?, row.get(4)?)
                                .map_err(corrupt("timestamp"))?,
                            evidence: Vec::new(),
                            memories: Vec::new(),
                            notes: Vec::new(),
                            generation,
                        },
                    ))
                })?
                .collect::<rusqlite::Result<_>>()?;
            let mut messages = Vec::with_capacity(rows.len());
            for (message_id, mut m) in rows {
                m.memories = memories_stmt
                    .query_map([&message_id], |r| {
                        Ok(MemoryRef {
                            claim_id: r.get::<_, String>(0)?.parse().map_err(corrupt("memory id"))?,
                            number: r.get(1)?,
                            cited: r.get(2)?,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                m.notes = notes_stmt
                    .query_map([&message_id], |r| {
                        Ok(NoteRef {
                            note_id: r.get::<_, String>(0)?.parse().map_err(corrupt("note id"))?,
                            number: r.get(1)?,
                            given: r.get(2)?,
                            cited: r.get(3)?,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                m.evidence = evidence_stmt
                    .query_map([message_id], |r| {
                        Ok(EvidenceRef {
                            entry_id: r.get::<_, String>(0)?.parse().map_err(corrupt("entry id"))?,
                            source_id: r.get::<_, String>(1)?.parse().map_err(corrupt("source id"))?,
                            number: r.get(2)?,
                            cited: r.get(3)?,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                messages.push(m);
            }
            Ok(Some(messages))
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn delete_conversation(&self, id: ConversationId) -> Result<bool, RepoError> {
        let deleted = self
            .conn()
            .execute("DELETE FROM agent_conversations WHERE id = ?1", [id.to_string()])
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))?;
        if deleted {
            // Overwritten pages are zeroed (secure_delete); empty the WAL too.
            self.conn()
                .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .map_err(|e| self.repo_error(e))?;
        }
        Ok(deleted)
    }
}
