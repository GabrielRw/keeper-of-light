//! `JournalRepository` and `AuditEventSink` on the encrypted library.

use pai_application::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, DaySummary, JournalEntryRecord, JournalRepository, RepoError,
};
use pai_domain::chunk::CHUNKER_VERSION;
use pai_domain::ids::{JournalEntryId, JournalSessionId, SourceId};
use pai_domain::journal::{CapturedEntry, ConversationTurn, JournalEntry};
use pai_domain::privacy::PrivacyScope;
use pai_domain::time::{LocalDate, Timestamp};
use rusqlite::{OptionalExtension, Row, params};

use crate::Library;

/// Scope and processing status come from `sources`, their single home. The
/// user's text is segment 0; a guided question is the AI-authored segment of
/// the entry's assistant turn (ADR 0008).
const SELECT_ENTRY: &str = "
    SELECT e.id, e.source_id, e.created_at_ms, e.created_at_offset_min, e.entry_kind,
           src.scope, src.processing_status, s.text, s.actual_author, e.session_id,
           (SELECT q.text FROM journal_turns t
            JOIN source_segments q ON q.id = t.source_segment_id AND q.actual_author = 'ai_generated'
            WHERE t.entry_id = e.id AND t.speaker = 'assistant'
            ORDER BY t.created_at_ms LIMIT 1) AS question
    FROM journal_entries e
    JOIN sources src ON src.id = e.source_id
    JOIN source_segments s ON s.source_id = e.source_id AND s.segment_index = 0";

pub(crate) fn corrupt(what: &str) -> impl Fn(pai_domain::DomainError) -> rusqlite::Error + '_ {
    move |e| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            format!("{what}: {e}").into(),
        )
    }
}

fn row_to_record(row: &Row<'_>) -> rusqlite::Result<JournalEntryRecord> {
    let parse = |i: usize| row.get::<_, String>(i);
    Ok(JournalEntryRecord {
        entry: JournalEntry {
            id: parse(0)?.parse().map_err(corrupt("entry id"))?,
            source_id: parse(1)?.parse().map_err(corrupt("source id"))?,
            created_at: Timestamp::new(row.get(2)?, row.get(3)?).map_err(corrupt("timestamp"))?,
            kind: parse(4)?.parse().map_err(corrupt("entry kind"))?,
            scope: parse(5)?.parse().map_err(corrupt("scope"))?,
            processing_status: parse(6)?.parse().map_err(corrupt("status"))?,
            session_id: row
                .get::<_, Option<String>>(9)?
                .map(|s| s.parse())
                .transpose()
                .map_err(corrupt("session id"))?,
        },
        text: parse(7)?,
        author: parse(8)?.parse().map_err(corrupt("author"))?,
        question: row.get(10)?,
    })
}

fn insert_turn(tx: &rusqlite::Transaction<'_>, t: &ConversationTurn) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO journal_turns (id, entry_id, speaker, created_at_ms, created_at_offset_min,
                                    source_segment_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            t.id.to_string(),
            t.entry_id.to_string(),
            t.speaker.code(),
            t.created_at.unix_ms(),
            t.created_at.offset_minutes(),
            t.segment_id.to_string(),
        ],
    )?;
    Ok(())
}

/// Every row of one capture, inside the caller's transaction.
fn insert_capture(tx: &rusqlite::Transaction<'_>, c: &CapturedEntry) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO sources (id, kind, content_hash, imported_at_ms, imported_at_offset_min,
                                  author, processing_status, scope)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            c.source.id.to_string(),
            c.source.kind.code(),
            c.source.content_hash.as_hex(),
            c.source.imported_at.unix_ms(),
            c.source.imported_at.offset_minutes(),
            c.source.author.code(),
            c.source.processing_status.code(),
            c.source.scope.code(),
        ],
    )?;
    tx.execute(
        "INSERT INTO source_segments (id, source_id, segment_index, text, actual_author)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            c.segment.id.to_string(),
            c.segment.source_id.to_string(),
            c.segment.index,
            c.segment.text,
            c.segment.actual_author.code(),
        ],
    )?;
    // Chunks in the same transaction: keyword search is consistent at save.
    {
        let mut insert = tx.prepare(
            "INSERT INTO chunks (segment_id, chunk_index, byte_start, byte_end, text, chunker_version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for chunk in &c.chunks {
            insert.execute(params![
                c.segment.id.to_string(),
                chunk.index,
                chunk.byte_start as i64,
                chunk.byte_end as i64,
                chunk.text,
                CHUNKER_VERSION,
            ])?;
        }
    }
    tx.execute(
        "INSERT INTO journal_entries (id, source_id, created_at_ms, created_at_offset_min, local_date,
                                          entry_kind, session_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            c.entry.id.to_string(),
            c.entry.source_id.to_string(),
            c.entry.created_at.unix_ms(),
            c.entry.created_at.offset_minutes(),
            c.entry.local_date().to_string(),
            c.entry.kind.code(),
            c.entry.session_id.map(|s| s.to_string()),
        ],
    )?;
    // A guided question: its own AI-authored segment, never chunked,
    // so it is never searched or extracted (ADR 0008).
    if let Some(p) = &c.prompt {
        tx.execute(
            "INSERT INTO source_segments (id, source_id, segment_index, text, actual_author)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                p.segment.id.to_string(),
                p.segment.source_id.to_string(),
                p.segment.index,
                p.segment.text,
                p.segment.actual_author.code(),
            ],
        )?;
        insert_turn(tx, &p.turn)?;
    }
    insert_turn(tx, &c.turn)?;
    Ok(())
}

/// Erase a source and everything derived from it, inside the caller's
/// transaction. `true` if it existed.
pub(crate) fn erase_source(tx: &rusqlite::Transaction<'_>, id: SourceId) -> rusqlite::Result<bool> {
    // The vector table has no foreign keys: delete its rows first.
    if crate::vectors::table_exists(tx)? {
        tx.execute(
            "DELETE FROM chunk_vectors WHERE chunk_id IN (
                     SELECT c.chunk_id FROM chunks c
                     JOIN source_segments s ON s.id = c.segment_id
                     WHERE s.source_id = ?1)",
            [id.to_string()],
        )?;
    }
    // Memories with evidence from this source lose that evidence, and the
    // answers that were given them are erased. A memory left with no evidence
    // is erased (an older memory it had superseded becomes current again). One
    // that another entry still supports is kept, dated by what remains, but
    // marked for review and taken out of answers: its wording was written from
    // the removed text too. Its vector embedded the removed quote, so it goes.
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS forget_claims (id TEXT PRIMARY KEY); DELETE FROM forget_claims;",
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO forget_claims SELECT DISTINCT claim_id FROM claim_evidence WHERE source_id = ?1",
        [id.to_string()],
    )?;
    tx.execute(
        "DELETE FROM agent_messages WHERE id IN (
             SELECT message_id FROM agent_message_memories WHERE claim_id IN (SELECT id FROM forget_claims))",
        [],
    )?;
    tx.execute(
        "DELETE FROM claim_evidence WHERE source_id = ?1",
        [id.to_string()],
    )?;
    tx.execute_batch(
        "UPDATE memory_claims SET
             needs_review = 1,
             as_of_ms = (SELECT e.written_at_ms FROM claim_evidence e WHERE e.claim_id = memory_claims.id
                         ORDER BY e.written_at_ms LIMIT 1),
             as_of_offset_min = (SELECT e.written_at_offset_min FROM claim_evidence e
                                 WHERE e.claim_id = memory_claims.id ORDER BY e.written_at_ms LIMIT 1)
         WHERE id IN (SELECT id FROM forget_claims)
           AND EXISTS (SELECT 1 FROM claim_evidence e WHERE e.claim_id = memory_claims.id);
         DELETE FROM claim_vectors WHERE claim_id IN (SELECT id FROM forget_claims);
         DELETE FROM forget_claims WHERE id IN (SELECT claim_id FROM claim_evidence);
         UPDATE memory_claims SET superseded_by = NULL WHERE superseded_by IN (SELECT id FROM forget_claims);
         UPDATE memory_candidates SET claim_id = NULL WHERE claim_id IN (SELECT id FROM forget_claims);
         DELETE FROM memory_claims WHERE id IN (SELECT id FROM forget_claims);
         DELETE FROM forget_claims;",
    )?;
    // Agent answers that were given this source may paraphrase it.
    tx.execute(
        "DELETE FROM agent_messages WHERE id IN (
                 SELECT message_id FROM agent_message_evidence WHERE source_id = ?1)",
        [id.to_string()],
    )?;
    // Cascades to segments, chunks (and their FTS rows via triggers),
    // journal entries and turns.
    let erased = tx.execute("DELETE FROM sources WHERE id = ?1", [id.to_string()])? > 0;
    Ok(erased)
}

/// FTS5 keeps deleted tokens until segments merge; `optimize` rewrites the
/// index without them. With `secure_delete = ON` the freed pages are zeroed,
/// and the checkpoint empties the WAL.
pub(crate) fn purge_erased(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "INSERT INTO chunks_fts (chunks_fts) VALUES ('optimize');
         PRAGMA wal_checkpoint(TRUNCATE);",
    )
}

impl JournalRepository for Library {
    fn save_capture(&self, c: &CapturedEntry) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            insert_capture(&tx, c)?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn get_entry(&self, id: JournalEntryId) -> Result<Option<JournalEntryRecord>, RepoError> {
        self.conn()
            .query_row(
                &format!("{SELECT_ENTRY} WHERE e.id = ?1"),
                [id.to_string()],
                row_to_record,
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn list_by_date(&self, date: LocalDate) -> Result<Vec<JournalEntryRecord>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<JournalEntryRecord>> {
            let mut stmt = conn.prepare(&format!(
                "{SELECT_ENTRY} WHERE e.local_date = ?1 ORDER BY e.created_at_ms, e.id"
            ))?;
            stmt.query_map([date.to_string()], row_to_record)?.collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn list_days(&self, limit: u32) -> Result<Vec<DaySummary>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<DaySummary>> {
            let mut stmt = conn.prepare(
                "SELECT local_date, count(*) FROM journal_entries
                 GROUP BY local_date ORDER BY local_date DESC LIMIT ?1",
            )?;
            stmt.query_map([limit], |row| {
                Ok(DaySummary {
                    date: row.get::<_, String>(0)?.parse().map_err(corrupt("local date"))?,
                    entry_count: row.get(1)?,
                })
            })?
            .collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn set_source_scope(&self, id: SourceId, scope: PrivacyScope) -> Result<bool, RepoError> {
        self.conn()
            .execute(
                "UPDATE sources SET scope = ?1 WHERE id = ?2",
                params![scope.code(), id.to_string()],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn forget_source(&self, id: SourceId) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut erase = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            let erased = erase_source(&tx, id)?;
            tx.commit()?;
            Ok(erased)
        };
        let erased = erase().map_err(|e| self.repo_error(e))?;
        if erased {
            purge_erased(&conn).map_err(|e| self.repo_error(e))?;
        }
        Ok(erased)
    }

    fn replace_capture(&self, old: SourceId, c: &CapturedEntry) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut swap = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            // Erase first: nothing is saved when the old entry is gone.
            if !erase_source(&tx, old)? {
                return Ok(false); // dropped transaction rolls back
            }
            insert_capture(&tx, c)?;
            tx.commit()?;
            Ok(true)
        };
        let replaced = swap().map_err(|e| self.repo_error(e))?;
        if replaced {
            purge_erased(&conn).map_err(|e| self.repo_error(e))?;
        }
        Ok(replaced)
    }

    fn list_session(&self, session: JournalSessionId) -> Result<Vec<JournalEntryRecord>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<JournalEntryRecord>> {
            let mut stmt = conn.prepare(&format!(
                "{SELECT_ENTRY} WHERE e.session_id = ?1 ORDER BY e.created_at_ms, e.id"
            ))?;
            stmt.query_map([session.to_string()], row_to_record)?.collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn remove_question(&self, entry: JournalEntryId) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut erase = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            // Only AI-authored segments behind assistant turns: never the answer.
            let segments: Vec<String> = tx
                .prepare(
                    "SELECT q.id FROM journal_turns t
                     JOIN source_segments q ON q.id = t.source_segment_id AND q.actual_author = 'ai_generated'
                     WHERE t.entry_id = ?1 AND t.speaker = 'assistant'",
                )?
                .query_map([entry.to_string()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for id in &segments {
                // Cascades to the assistant turn (and chunks, though it has none).
                tx.execute("DELETE FROM source_segments WHERE id = ?1", [id])?;
            }
            tx.commit()?;
            Ok(!segments.is_empty())
        };
        let removed = erase().map_err(|e| self.repo_error(e))?;
        if removed {
            // A follow-up can paraphrase the user: leave no copy in the WAL.
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .map_err(|e| self.repo_error(e))?;
        }
        Ok(removed)
    }
}

impl AuditEventSink for Library {
    fn record(&self, event: AuditEvent) -> Result<(), RepoError> {
        let outcome = match event.outcome {
            AuditOutcome::Succeeded => "succeeded",
            AuditOutcome::Failed => "failed",
        };
        self.conn()
            .execute(
                "INSERT INTO audit_events (operation, target, at_ms, outcome) VALUES (?1, ?2, ?3, ?4)",
                params![event.operation, event.target, event.at.unix_ms(), outcome],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }
}

#[cfg(test)]
mod forget_tests {
    use pai_application::ports::EmbeddingModel;
    use pai_application::ports::{JournalRepository, KeywordSearch, LibraryKey, VectorIndex};
    use pai_application::testing::FakeEmbedder;
    use pai_domain::ids::{JournalEntryId, SegmentId, SourceId, TurnId};
    use pai_domain::journal::{CaptureIds, capture_text_entry};
    use pai_domain::search::{ScopeFilter, SearchQuery};
    use pai_domain::time::Timestamp;
    use uuid::Uuid;

    use crate::{Library, OpenMode};

    fn ids(n: u128) -> CaptureIds {
        CaptureIds {
            source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 1)),
            segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 2)),
            entry: JournalEntryId::from_uuid(Uuid::from_u128(n * 10 + 3)),
            turn: TurnId::from_uuid(Uuid::from_u128(n * 10 + 4)),
        }
    }

    /// Every table in the schema, including FTS5 and vec0 shadow tables,
    /// whose rows contain `needle` in any text or blob column.
    fn tables_containing(lib: &Library, needle: &str) -> Vec<String> {
        let conn = lib.conn();
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut found = Vec::new();
        for t in tables {
            // Virtual tables are covered through their shadow tables.
            let Ok(mut stmt) = conn.prepare(&format!("SELECT * FROM \"{t}\"")) else {
                continue;
            };
            let n = stmt.column_count();
            let mut rows = stmt.query([]).unwrap();
            'rows: while let Some(row) = rows.next().unwrap() {
                for i in 0..n {
                    let hit = match row.get_ref(i).unwrap() {
                        rusqlite::types::ValueRef::Text(b) | rusqlite::types::ValueRef::Blob(b) => {
                            b.windows(needle.len()).any(|w| w == needle.as_bytes())
                        }
                        _ => false,
                    };
                    if hit {
                        found.push(t.clone());
                        break 'rows;
                    }
                }
            }
        }
        found
    }

    #[test]
    fn a_guided_question_is_never_indexed_or_extracted_and_removal_leaves_no_trace() {
        use pai_application::ports::MemoryRepository;
        use pai_domain::ids::JournalSessionId;
        use pai_domain::journal::{AskedQuestion, PromptIds, capture_guided_answer};

        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("l.db"),
            &LibraryKey::from_bytes([5; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap();
        let now = Timestamp::new(1_794_823_200_000, 60).unwrap();
        let canary = "zqxquestion";
        let question = format!("Tu sembles {canary}, qu'est-ce qui se passe ?");
        let c = capture_guided_answer(
            "Le dossier Martin me prend tout mon temps.",
            Some(AskedQuestion {
                text: &question,
                asked_at: now,
            }),
            JournalSessionId::from_uuid(Uuid::from_u128(77)),
            now,
            ids(3),
            PromptIds {
                segment: SegmentId::from_uuid(Uuid::from_u128(35)),
                turn: TurnId::from_uuid(Uuid::from_u128(36)),
            },
        )
        .unwrap();
        lib.save_capture(&c).unwrap();
        assert_eq!(
            lib.get_entry(c.entry.id).unwrap().unwrap().question.as_deref(),
            Some(question.as_str())
        );

        // Extraction reads the answer only; search never finds the question.
        let work = lib.pending_sources("x", 3, 10).unwrap();
        assert_eq!(work.len(), 1);
        assert_eq!(work[0].text, "Le dossier Martin me prend tout mon temps.");
        assert_eq!(work[0].segment_id, c.segment.id);
        let q = SearchQuery::parse(canary).unwrap();
        assert!(
            lib.search_keywords(&q, &ScopeFilter::all(), 10)
                .unwrap()
                .is_empty()
        );
        assert_eq!(lib.stats().unwrap().pending, 1, "one chunk: the answer");

        assert!(lib.remove_question(c.entry.id).unwrap());
        assert_eq!(tables_containing(&lib, canary), Vec::<String>::new());
        let after = lib.get_entry(c.entry.id).unwrap().unwrap();
        assert_eq!(after.question, None);
        assert_eq!(after.text, "Le dossier Martin me prend tout mon temps.");
    }

    #[test]
    fn forget_leaves_no_trace_in_any_table_or_index() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("l.db"),
            &LibraryKey::from_bytes([5; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap();
        let now = Timestamp::new(1_794_823_200_000, 60).unwrap();
        // Long enough for several chunks, so every chunk path is exercised.
        let canary = "zqxcanary";
        let text = format!("{} {canary} secret.", "Une phrase ordinaire. ".repeat(200));
        let keep = capture_text_entry("Une entrée à garder.", now, ids(1)).unwrap();
        let gone = capture_text_entry(&text, now, ids(2)).unwrap();
        assert!(gone.chunks.len() > 2);
        lib.save_capture(&keep).unwrap();
        lib.save_capture(&gone).unwrap();

        let model = FakeEmbedder::with_synonyms(&[&["phrase"]]);
        lib.use_model(model.model_id(), model.dimensions()).unwrap();
        let vecs: Vec<_> = lib
            .pending_chunks(100)
            .unwrap()
            .into_iter()
            .map(|p| (p.chunk_id, model.embed_document(&p.text).unwrap()))
            .collect();
        lib.store_vectors(&vecs).unwrap();

        // An agent answer that was given the entry, quoting it.
        {
            use pai_application::ports::{
                AgentMessage, AgentRole, Conversation, ConversationRepository, EvidenceRef,
            };
            use pai_domain::ids::{AgentMessageId, ConversationId};
            let conv = Conversation {
                id: ConversationId::from_uuid(Uuid::from_u128(500)),
                title: "Question".into(),
                created_at: now,
            };
            lib.create_conversation(&conv).unwrap();
            lib.append_message(&AgentMessage {
                id: AgentMessageId::from_uuid(Uuid::from_u128(501)),
                conversation_id: conv.id,
                role: AgentRole::Assistant,
                content: format!("Tu as écrit « {canary} » [1]."),
                created_at: now,
                evidence: vec![EvidenceRef {
                    entry_id: gone.entry.id,
                    source_id: gone.source.id,
                    number: 1,
                    cited: true,
                }],
                memories: Vec::new(),
                notes: Vec::new(),
                generation: None,
            })
            .unwrap();
            // A premise check of that answer, naming the entry.
            use pai_application::ports::{CheckedEntry, PremiseCheckRepository, StoredPremiseCheck};
            lib.save_premise_check(&StoredPremiseCheck {
                answer_id: AgentMessageId::from_uuid(Uuid::from_u128(501)),
                claim: format!("Ils aiment {canary}."),
                verdict: pai_domain::premise::Verdict::Against,
                supporting: Vec::new(),
                opposing: vec![CheckedEntry {
                    entry_id: gone.entry.id,
                    source_id: gone.source.id,
                }],
                model_id: "m".into(),
                checked_at: now,
            })
            .unwrap();
        }
        // A memory candidate and an approved memory derived from the entry.
        {
            use pai_application::ports::MemoryRepository;
            use pai_domain::ids::{CandidateId, ClaimId};
            use pai_domain::memory::{Candidate, Claim, EvidenceSpan, MemoryKind, ReviewStatus};
            let start = text.find(canary).unwrap();
            let evidence = EvidenceSpan {
                source_id: gone.source.id,
                segment_id: gone.segment.id,
                byte_start: start,
                byte_end: start + canary.len(),
                quote: canary.into(),
                written_at: now,
            };
            let candidate = |n: u128| Candidate {
                id: CandidateId::from_uuid(Uuid::from_u128(600 + n)),
                kind: MemoryKind::Fact,
                statement: format!("Le mot secret est {canary}."),
                evidence: evidence.clone(),
                proposed_at: now,
                extractor: "x".into(),
                status: ReviewStatus::Pending,
                similar_to: None,
                doubted: false,
                occurrence: None,
            };
            lib.record_extraction(gone.source.id, "x", Ok(&[candidate(1), candidate(2)]), now)
                .unwrap();
            lib.approve_as_new(
                candidate(1).id,
                &Claim {
                    id: ClaimId::from_uuid(Uuid::from_u128(700)),
                    kind: MemoryKind::Fact,
                    statement: format!("Le mot secret est {canary}."),
                    as_of: now,
                    approved_at: now,
                    evidence: vec![evidence.clone()],
                    superseded_by: None,
                    needs_review: false,
                    scope: None,
                },
            )
            .unwrap();
            lib.set_claim_vector(ClaimId::from_uuid(Uuid::from_u128(700)), "m", &[1.0])
                .unwrap();
        }
        // Dates it mentions (ADR 0010): spans only, so they are checked by id.
        let date_rows = |source: SourceId| -> i64 {
            lib.conn()
                .query_row(
                    "SELECT (SELECT count(*) FROM date_mentions WHERE source_id = ?1)
                          + (SELECT count(*) FROM date_mention_jobs WHERE source_id = ?1)",
                    [source.to_string()],
                    |r| r.get(0),
                )
                .unwrap()
        };
        {
            use pai_application::ports::DateMentionRepository;
            use pai_domain::dates::{RESOLVER_ID, resolve_dates_any};
            let mentions = resolve_dates_any("hier, et jeudi prochain", now.local_date());
            assert_eq!(mentions.len(), 2);
            for c in [&keep, &gone] {
                lib.record_date_mentions(c.source.id, c.segment.id, RESOLVER_ID, &mentions, now)
                    .unwrap();
            }
            assert_eq!(date_rows(gone.source.id), 3);
        }
        assert!(
            !tables_containing(&lib, canary).is_empty(),
            "canary is stored before forgetting"
        );

        assert!(lib.forget_source(gone.source.id).unwrap());
        assert_eq!(date_rows(gone.source.id), 0, "no date mention or job survives");
        assert_eq!(date_rows(keep.source.id), 3, "the kept entry keeps its dates");
        let premise_rows: i64 = lib
            .conn()
            .query_row(
                "SELECT (SELECT count(*) FROM premise_checks) + (SELECT count(*) FROM premise_check_entries)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            premise_rows, 0,
            "no premise check of an answer given the entry survives"
        );

        assert_eq!(
            tables_containing(&lib, canary),
            Vec::<String>::new(),
            "canary must be gone everywhere"
        );
        let q = SearchQuery::parse(canary).unwrap();
        assert!(
            lib.search_keywords(&q, &ScopeFilter::all(), 10)
                .unwrap()
                .is_empty()
        );
        let stats = lib.stats().unwrap();
        assert_eq!(
            (stats.indexed, stats.pending),
            (1, 0),
            "only the kept entry's vector remains"
        );
        assert!(lib.get_entry(keep.entry.id).unwrap().is_some());
    }

    /// The memory-research brief's question: when one source of a memory is
    /// corrected or deleted, a memory that another entry also supports stays,
    /// and nothing of the removed entry remains (fictional studio story).
    #[test]
    fn a_memory_with_other_support_survives_its_entry_being_forgotten() {
        use pai_application::ports::MemoryRepository;
        use pai_domain::ids::{CandidateId, ClaimId};
        use pai_domain::memory::{Candidate, Claim, EvidenceSpan, MemoryKind, ReviewStatus};

        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(
            &tmp.path().join("l.db"),
            &LibraryKey::from_bytes([6; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap();
        let t1 = Timestamp::new(1_794_823_200_000, 60).unwrap();
        let t2 = Timestamp::new(1_795_428_000_000, 60).unwrap();
        let canary = "zqxtuesday";
        let a = capture_text_entry(&format!("I paint at the studio, {canary} too."), t1, ids(1)).unwrap();
        let b = capture_text_entry("Studio again tonight, painting.", t2, ids(2)).unwrap();
        let only_a = capture_text_entry(&format!("Lunch with Ines, {canary}."), t1, ids(3)).unwrap();
        for c in [&a, &b, &only_a] {
            lib.save_capture(c).unwrap();
        }
        let span = |c: &pai_domain::journal::CapturedEntry, at| EvidenceSpan {
            source_id: c.source.id,
            segment_id: c.segment.id,
            byte_start: 0,
            byte_end: c.segment.text.len(),
            quote: c.segment.text.clone(),
            written_at: at,
        };
        let candidate = |n: u128, e: &EvidenceSpan, statement: &str| Candidate {
            id: CandidateId::from_uuid(Uuid::from_u128(800 + n)),
            kind: MemoryKind::Preference,
            statement: statement.into(),
            evidence: e.clone(),
            proposed_at: e.written_at,
            extractor: "x".into(),
            status: ReviewStatus::Pending,
            similar_to: None,
            doubted: false,
            occurrence: None,
        };
        let (ea, eb, eo) = (span(&a, t1), span(&b, t2), span(&only_a, t1));
        let (ca, cb, co) = (
            candidate(1, &ea, "Paints at the studio."),
            candidate(2, &eb, "Paints at the studio."),
            candidate(3, &eo, "Has lunch with Ines."),
        );
        lib.record_extraction(a.source.id, "x", Ok(std::slice::from_ref(&ca)), t1)
            .unwrap();
        lib.record_extraction(b.source.id, "x", Ok(std::slice::from_ref(&cb)), t2)
            .unwrap();
        lib.record_extraction(only_a.source.id, "x", Ok(std::slice::from_ref(&co)), t1)
            .unwrap();
        let shared = ClaimId::from_uuid(Uuid::from_u128(900));
        let single = ClaimId::from_uuid(Uuid::from_u128(901));
        let claim = |id, statement: &str, e: &EvidenceSpan| Claim {
            id,
            kind: MemoryKind::Preference,
            statement: statement.into(),
            as_of: e.written_at,
            approved_at: t2,
            evidence: vec![e.clone()],
            superseded_by: None,
            needs_review: false,
            scope: Some(pai_domain::inference::Scope::Most),
        };
        lib.approve_as_new(ca.id, &claim(shared, "Paints at the studio.", &ea))
            .unwrap();
        lib.approve_as_same(cb.id, shared, &eb, t2).unwrap();
        lib.approve_as_new(co.id, &claim(single, "Has lunch with Ines.", &eo))
            .unwrap();
        lib.set_claim_vector(shared, "m", &[1.0]).unwrap();

        assert!(lib.forget_source(a.source.id).unwrap());
        assert!(lib.forget_source(only_a.source.id).unwrap());

        let kept = lib
            .get_claim(shared)
            .unwrap()
            .expect("the memory still has another entry");
        assert_eq!(
            kept.evidence,
            vec![eb.clone()],
            "only the remaining entry supports it"
        );
        assert_eq!(kept.as_of, t2, "dated by its remaining evidence");
        assert!(kept.needs_review, "its wording may echo the removed entry");
        assert_eq!(
            kept.scope,
            Some(pai_domain::inference::Scope::Most),
            "the owner's scope is stored"
        );
        assert!(
            lib.claim_vectors("m").unwrap().is_empty(),
            "the vector embedded the removed quote"
        );
        assert!(
            lib.get_claim(single).unwrap().is_none(),
            "no other support: forgotten"
        );
        assert_eq!(tables_containing(&lib, canary), Vec::<String>::new());
    }
}
