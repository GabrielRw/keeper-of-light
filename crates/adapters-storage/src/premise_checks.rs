//! `PremiseCheckRepository` on the encrypted library (migration 0022).

use pai_application::ports::{
    CheckedEntry, PremiseCheckRecord, PremiseCheckRepository, RepoError, StoredPremiseCheck,
};
use pai_domain::premise::Verdict;
use pai_domain::time::Timestamp;
use rusqlite::params;

use crate::Library;
use crate::journal::corrupt;

impl PremiseCheckRepository for Library {
    fn save_premise_check(&self, c: &StoredPremiseCheck) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let answer = c.answer_id.to_string();
            tx.execute("DELETE FROM premise_checks WHERE answer_id = ?1", [&answer])?;
            tx.execute(
                "INSERT INTO premise_checks (answer_id, claim, verdict, model_id, checked_at_ms, checked_at_offset_min)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    answer,
                    c.claim,
                    c.verdict.code(),
                    c.model_id,
                    c.checked_at.unix_ms(),
                    c.checked_at.offset_minutes()
                ],
            )?;
            for (side, entries) in [("for", &c.supporting), ("against", &c.opposing)] {
                for e in entries {
                    tx.execute(
                        "INSERT OR IGNORE INTO premise_check_entries (answer_id, side, entry_id, source_id)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![answer, side, e.entry_id.to_string(), e.source_id.to_string()],
                    )?;
                }
            }
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn list_premise_checks(&self, limit: u32) -> Result<Vec<PremiseCheckRecord>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<PremiseCheckRecord>> {
            let mut stmt = conn.prepare(
                "SELECT p.answer_id, p.claim, p.verdict, p.model_id, p.checked_at_ms, p.checked_at_offset_min,
                        a.conversation_id, q.content, q.created_at_ms, q.created_at_offset_min
                 FROM premise_checks p
                 JOIN agent_messages a ON a.id = p.answer_id
                 JOIN agent_messages q ON q.conversation_id = a.conversation_id AND q.seq = a.seq - 1
                 ORDER BY q.created_at_ms DESC, p.answer_id
                 LIMIT ?1",
            )?;
            let mut entries = conn.prepare(
                "SELECT side, entry_id, source_id FROM premise_check_entries WHERE answer_id = ?1
                 ORDER BY side, rowid",
            )?;
            let rows: Vec<(String, PremiseCheckRecord)> = stmt
                .query_map([limit], |row| {
                    let answer: String = row.get(0)?;
                    let verdict: String = row.get(2)?;
                    Ok((
                        answer.clone(),
                        PremiseCheckRecord {
                            check: StoredPremiseCheck {
                                answer_id: answer.parse().map_err(corrupt("answer id"))?,
                                claim: row.get(1)?,
                                verdict: Verdict::from_code(&verdict).unwrap_or(Verdict::TooLittle),
                                supporting: Vec::new(),
                                opposing: Vec::new(),
                                model_id: row.get(3)?,
                                checked_at: Timestamp::new(row.get(4)?, row.get(5)?)
                                    .map_err(corrupt("timestamp"))?,
                            },
                            conversation_id: row
                                .get::<_, String>(6)?
                                .parse()
                                .map_err(corrupt("conversation id"))?,
                            question: row.get(7)?,
                            asked_at: Timestamp::new(row.get(8)?, row.get(9)?)
                                .map_err(corrupt("timestamp"))?,
                        },
                    ))
                })?
                .collect::<rusqlite::Result<_>>()?;
            let mut out = Vec::with_capacity(rows.len());
            for (answer, mut record) in rows {
                let named: Vec<(String, CheckedEntry)> = entries
                    .query_map([answer], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            CheckedEntry {
                                entry_id: r.get::<_, String>(1)?.parse().map_err(corrupt("entry id"))?,
                                source_id: r.get::<_, String>(2)?.parse().map_err(corrupt("source id"))?,
                            },
                        ))
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                for (side, e) in named {
                    if side == "for" {
                        record.check.supporting.push(e);
                    } else {
                        record.check.opposing.push(e);
                    }
                }
                out.push(record);
            }
            Ok(out)
        };
        run().map_err(|e| self.repo_error(e))
    }
}

#[cfg(test)]
mod tests {
    use pai_application::ports::{
        AgentMessage, AgentRole, CheckedEntry, Conversation, ConversationRepository, LibraryKey,
        PremiseCheckRepository, StoredPremiseCheck,
    };
    use pai_domain::ids::{AgentMessageId, ConversationId, JournalEntryId, SourceId};
    use pai_domain::premise::Verdict;
    use pai_domain::time::Timestamp;
    use uuid::Uuid;

    use crate::{Library, OpenMode};

    fn message(
        id: u128,
        conversation: ConversationId,
        role: AgentRole,
        content: &str,
        ms: i64,
    ) -> AgentMessage {
        AgentMessage {
            id: AgentMessageId::from_uuid(Uuid::from_u128(id)),
            conversation_id: conversation,
            role,
            content: content.into(),
            created_at: Timestamp::new(ms, 60).unwrap(),
            evidence: Vec::new(),
            memories: Vec::new(),
            notes: Vec::new(),
            generation: None,
        }
    }

    #[test]
    fn a_check_is_kept_with_its_question_and_goes_with_its_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &dir.path().join("l.db"),
            &LibraryKey::from_bytes([7; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap();
        let conversation = ConversationId::from_uuid(Uuid::from_u128(1));
        lib.create_conversation(&Conversation {
            id: conversation,
            title: "t".into(),
            created_at: Timestamp::new(1_000, 60).unwrap(),
        })
        .unwrap();
        lib.append_message(&message(
            10,
            conversation,
            AgentRole::User,
            "I always run, right?",
            2_000,
        ))
        .unwrap();
        lib.append_message(&message(11, conversation, AgentRole::Assistant, "Answer.", 3_000))
            .unwrap();
        let entry = |n: u128| CheckedEntry {
            entry_id: JournalEntryId::from_uuid(Uuid::from_u128(100 + n)),
            source_id: SourceId::from_uuid(Uuid::from_u128(200 + n)),
        };
        let mut check = StoredPremiseCheck {
            answer_id: AgentMessageId::from_uuid(Uuid::from_u128(11)),
            claim: "They run often.".into(),
            verdict: Verdict::Mixed,
            supporting: vec![entry(1), entry(2)],
            opposing: vec![entry(3)],
            model_id: "m".into(),
            checked_at: Timestamp::new(4_000, 60).unwrap(),
        };
        lib.save_premise_check(&check).unwrap();
        // Checking the same answer again replaces the check.
        check.verdict = Verdict::Against;
        check.supporting = vec![entry(1)];
        lib.save_premise_check(&check).unwrap();
        let listed = lib.list_premise_checks(10).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].check, check);
        assert_eq!(listed[0].question, "I always run, right?");
        assert_eq!(listed[0].conversation_id, conversation);
        assert_eq!(listed[0].asked_at, Timestamp::new(2_000, 60).unwrap());

        lib.delete_conversation(conversation).unwrap();
        assert!(lib.list_premise_checks(10).unwrap().is_empty());
    }
}
