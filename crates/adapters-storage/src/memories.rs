//! `MemoryRepository` on the encrypted library (migration 0003).

use pai_application::ports::{
    ClaimVector, ConsolidationStats, ConsolidationWork, MemoryRepository, RepoError,
};
use pai_domain::ids::{CandidateId, ClaimId, SourceId};
use pai_domain::memory::{Candidate, Claim, EvidenceSpan, ReviewStatus};
use pai_domain::time::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::Library;
use crate::journal::corrupt;

const CANDIDATE_COLUMNS: &str = "id, kind, statement, source_id, segment_id, byte_start, byte_end, quote,
    written_at_ms, written_at_offset_min, proposed_at_ms, proposed_at_offset_min, extractor_id, status, similar_to, doubted, occurrence";

fn ts(row: &Row<'_>, ms: usize) -> rusqlite::Result<Timestamp> {
    Timestamp::new(row.get(ms)?, row.get(ms + 1)?).map_err(corrupt("timestamp"))
}

fn candidate_row(row: &Row<'_>) -> rusqlite::Result<Candidate> {
    let text = |i: usize| row.get::<_, String>(i);
    Ok(Candidate {
        id: text(0)?.parse().map_err(corrupt("candidate id"))?,
        kind: text(1)?.parse().map_err(corrupt("memory kind"))?,
        statement: text(2)?,
        evidence: EvidenceSpan {
            source_id: text(3)?.parse().map_err(corrupt("source id"))?,
            segment_id: text(4)?.parse().map_err(corrupt("segment id"))?,
            byte_start: row.get::<_, i64>(5)? as usize,
            byte_end: row.get::<_, i64>(6)? as usize,
            quote: text(7)?,
            written_at: ts(row, 8)?,
        },
        proposed_at: ts(row, 10)?,
        extractor: text(12)?,
        status: text(13)?.parse().map_err(corrupt("review status"))?,
        similar_to: row
            .get::<_, Option<String>>(14)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("memory id"))?,
        doubted: row.get::<_, i64>(15)? != 0,
        occurrence: row
            .get::<_, Option<String>>(16)?
            .map(|s| s.parse())
            .transpose()
            .map_err(corrupt("memory occurrence"))?,
    })
}

fn insert_evidence(tx: &Transaction<'_>, claim: ClaimId, seq: i64, e: &EvidenceSpan) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO claim_evidence (claim_id, seq, source_id, segment_id, byte_start, byte_end, quote,
                                     written_at_ms, written_at_offset_min)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            claim.to_string(),
            seq,
            e.source_id.to_string(),
            e.segment_id.to_string(),
            e.byte_start as i64,
            e.byte_end as i64,
            e.quote,
            e.written_at.unix_ms(),
            e.written_at.offset_minutes(),
        ],
    )?;
    Ok(())
}

fn insert_claim(tx: &Transaction<'_>, c: &Claim) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO memory_claims (id, kind, statement, as_of_ms, as_of_offset_min, approved_at_ms,
                                    approved_at_offset_min, superseded_by, scope)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            c.id.to_string(),
            c.kind.code(),
            c.statement,
            c.as_of.unix_ms(),
            c.as_of.offset_minutes(),
            c.approved_at.unix_ms(),
            c.approved_at.offset_minutes(),
            c.superseded_by.map(|s| s.to_string()),
            c.scope.map(|s| s.code()),
        ],
    )?;
    for (i, e) in c.evidence.iter().enumerate() {
        insert_evidence(tx, c.id, i as i64, e)?;
    }
    Ok(())
}

/// Mark a pending candidate approved into `claim`. Fails if not pending.
fn mark_approved(
    tx: &Transaction<'_>,
    candidate: CandidateId,
    claim: ClaimId,
    at_ms: i64,
) -> rusqlite::Result<()> {
    let n = tx.execute(
        "UPDATE memory_candidates SET status = 'approved', claim_id = ?2, reviewed_at_ms = ?3
         WHERE id = ?1 AND status = 'pending'",
        params![candidate.to_string(), claim.to_string(), at_ms],
    )?;
    if n == 0 {
        // Surfaces as RepoError::Conflict through the constraint mapping.
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
            Some("candidate is not pending".into()),
        ));
    }
    Ok(())
}

fn load_claim(conn: &Connection, id: &str) -> rusqlite::Result<Option<Claim>> {
    let Some(mut claim) = conn
        .query_row(
            "SELECT id, kind, statement, as_of_ms, as_of_offset_min, approved_at_ms, approved_at_offset_min,
                    superseded_by, needs_review, scope
             FROM memory_claims WHERE id = ?1",
            [id],
            |row| {
                Ok(Claim {
                    id: row.get::<_, String>(0)?.parse().map_err(corrupt("memory id"))?,
                    kind: row.get::<_, String>(1)?.parse().map_err(corrupt("memory kind"))?,
                    statement: row.get(2)?,
                    as_of: ts(row, 3)?,
                    approved_at: ts(row, 5)?,
                    evidence: Vec::new(),
                    superseded_by: row
                        .get::<_, Option<String>>(7)?
                        .map(|s| s.parse())
                        .transpose()
                        .map_err(corrupt("memory id"))?,
                    needs_review: row.get::<_, i64>(8)? != 0,
                    scope: row
                        .get::<_, Option<String>>(9)?
                        .map(|s| s.parse())
                        .transpose()
                        .map_err(corrupt("memory scope"))?,
                })
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT source_id, segment_id, byte_start, byte_end, quote, written_at_ms, written_at_offset_min
         FROM claim_evidence WHERE claim_id = ?1 ORDER BY seq",
    )?;
    claim.evidence = stmt
        .query_map([id], |row| {
            Ok(EvidenceSpan {
                source_id: row.get::<_, String>(0)?.parse().map_err(corrupt("source id"))?,
                segment_id: row.get::<_, String>(1)?.parse().map_err(corrupt("segment id"))?,
                byte_start: row.get::<_, i64>(2)? as usize,
                byte_end: row.get::<_, i64>(3)? as usize,
                quote: row.get(4)?,
                written_at: ts(row, 5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(claim))
}

fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn from_blob(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

impl MemoryRepository for Library {
    fn pending_sources(
        &self,
        extractor_id: &str,
        max_attempts: u32,
        limit: u32,
    ) -> Result<Vec<ConsolidationWork>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<ConsolidationWork>> {
            let mut stmt = conn.prepare(
                "SELECT e.source_id, s.id, s.text, e.created_at_ms, e.created_at_offset_min
                 FROM journal_entries e
                 JOIN source_segments s ON s.source_id = e.source_id AND s.segment_index = 0
                 LEFT JOIN consolidation_jobs j ON j.source_id = e.source_id AND j.extractor_id = ?1
                 WHERE j.source_id IS NULL OR (j.done = 0 AND j.attempts < ?2)
                 ORDER BY e.created_at_ms, e.id
                 LIMIT ?3",
            )?;
            stmt.query_map(params![extractor_id, max_attempts, limit], |row| {
                Ok(ConsolidationWork {
                    source_id: row.get::<_, String>(0)?.parse().map_err(corrupt("source id"))?,
                    segment_id: row.get::<_, String>(1)?.parse().map_err(corrupt("segment id"))?,
                    text: row.get(2)?,
                    written_at: ts(row, 3)?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn record_extraction(
        &self,
        source_id: SourceId,
        extractor_id: &str,
        result: Result<&[Candidate], &str>,
        at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            if let Ok(candidates) = result {
                for c in candidates {
                    tx.execute(
                        &format!(
                            "INSERT INTO memory_candidates ({CANDIDATE_COLUMNS})
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
                        ),
                        params![
                            c.id.to_string(),
                            c.kind.code(),
                            c.statement,
                            c.evidence.source_id.to_string(),
                            c.evidence.segment_id.to_string(),
                            c.evidence.byte_start as i64,
                            c.evidence.byte_end as i64,
                            c.evidence.quote,
                            c.evidence.written_at.unix_ms(),
                            c.evidence.written_at.offset_minutes(),
                            c.proposed_at.unix_ms(),
                            c.proposed_at.offset_minutes(),
                            c.extractor,
                            c.status.code(),
                            c.similar_to.map(|s| s.to_string()),
                            i64::from(c.doubted),
                            c.occurrence.map(|o| o.code()),
                        ],
                    )?;
                }
            }
            let (done, error) = match result {
                Ok(_) => (1, None),
                Err(e) => (0, Some(e)),
            };
            tx.execute(
                "INSERT INTO consolidation_jobs (source_id, extractor_id, done, attempts, last_error,
                                                 last_attempt_ms, last_attempt_offset_min)
                 VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6)
                 ON CONFLICT (source_id, extractor_id) DO UPDATE SET
                     done = excluded.done, attempts = attempts + 1, last_error = excluded.last_error,
                     last_attempt_ms = excluded.last_attempt_ms,
                     last_attempt_offset_min = excluded.last_attempt_offset_min",
                params![
                    source_id.to_string(),
                    extractor_id,
                    done,
                    error,
                    at.unix_ms(),
                    at.offset_minutes()
                ],
            )?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn consolidation_stats(
        &self,
        extractor_id: &str,
        max_attempts: u32,
    ) -> Result<ConsolidationStats, RepoError> {
        let pending = self.pending_sources(extractor_id, max_attempts, u32::MAX)?.len() as u64;
        let conn = self.conn();
        let run = || -> rusqlite::Result<ConsolidationStats> {
            let failed: i64 = conn.query_row(
                "SELECT count(*) FROM consolidation_jobs WHERE extractor_id = ?1 AND done = 0 AND attempts >= ?2",
                params![extractor_id, max_attempts],
                |r| r.get(0),
            )?;
            let waiting: i64 = conn.query_row(
                "SELECT count(*) FROM memory_candidates WHERE status = 'pending'",
                [],
                |r| r.get(0),
            )?;
            let last = conn
                .query_row(
                    "SELECT last_attempt_ms, last_attempt_offset_min FROM consolidation_jobs
                     WHERE extractor_id = ?1 ORDER BY last_attempt_ms DESC LIMIT 1",
                    [extractor_id],
                    |r| ts(r, 0),
                )
                .optional()?;
            Ok(ConsolidationStats {
                pending_sources: pending,
                failed_sources: failed as u64,
                candidates_waiting: waiting as u64,
                last_run_at: last,
            })
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn list_candidates(&self, status: ReviewStatus, limit: u32) -> Result<Vec<Candidate>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<Candidate>> {
            let mut stmt = conn.prepare(&format!(
                "SELECT {CANDIDATE_COLUMNS} FROM memory_candidates WHERE status = ?1
                 ORDER BY doubted,
                          -- Same as pai_application::memory::review_rank.
                          CASE WHEN occurrence = 'wants_or_plans' OR kind = 'decision' THEN 0
                               WHEN occurrence = 'habit' THEN 1
                               WHEN occurrence = 'feels_or_thinks' THEN 2
                               WHEN occurrence IS NULL THEN 3
                               ELSE 4 END,
                          proposed_at_ms, rowid
                 LIMIT ?2"
            ))?;
            stmt.query_map(params![status.code(), limit], candidate_row)?
                .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn get_candidate(&self, id: CandidateId) -> Result<Option<Candidate>, RepoError> {
        self.conn()
            .query_row(
                &format!("SELECT {CANDIDATE_COLUMNS} FROM memory_candidates WHERE id = ?1"),
                [id.to_string()],
                candidate_row,
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn candidates_for_source(&self, source_id: SourceId) -> Result<Vec<Candidate>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<Candidate>> {
            let mut stmt = conn.prepare(&format!(
                "SELECT {CANDIDATE_COLUMNS} FROM memory_candidates WHERE source_id = ?1 ORDER BY rowid"
            ))?;
            stmt.query_map([source_id.to_string()], candidate_row)?.collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn reject_candidate(&self, id: CandidateId, at: Timestamp) -> Result<bool, RepoError> {
        self.conn()
            .execute(
                "UPDATE memory_candidates SET status = 'rejected', reviewed_at_ms = ?2 WHERE id = ?1",
                params![id.to_string(), at.unix_ms()],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn approve_as_new(&self, candidate: CandidateId, claim: &Claim) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            mark_approved(&tx, candidate, claim.id, claim.approved_at.unix_ms())?;
            insert_claim(&tx, claim)?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn approve_as_same(
        &self,
        candidate: CandidateId,
        claim: ClaimId,
        evidence: &EvidenceSpan,
        at: Timestamp,
    ) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let next: i64 = tx.query_row(
                "SELECT coalesce(max(seq), -1) + 1 FROM claim_evidence WHERE claim_id = ?1",
                [claim.to_string()],
                |r| r.get(0),
            )?;
            mark_approved(&tx, candidate, claim, at.unix_ms())?;
            insert_evidence(&tx, claim, next, evidence)?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn approve_as_update(
        &self,
        candidate: CandidateId,
        older: ClaimId,
        newer: &Claim,
    ) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            mark_approved(&tx, candidate, newer.id, newer.approved_at.unix_ms())?;
            insert_claim(&tx, newer)?;
            tx.execute(
                "UPDATE memory_claims SET superseded_by = ?2 WHERE id = ?1",
                params![older.to_string(), newer.id.to_string()],
            )?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn list_claims(&self, include_superseded: bool, limit: u32) -> Result<Vec<Claim>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<Claim>> {
            let ids: Vec<String> = conn
                .prepare(
                    "SELECT id FROM memory_claims WHERE ?1 OR superseded_by IS NULL
                     ORDER BY approved_at_ms DESC, id DESC LIMIT ?2",
                )?
                .query_map(params![include_superseded, limit], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut claims = Vec::with_capacity(ids.len());
            for id in ids {
                if let Some(c) = load_claim(&conn, &id)? {
                    claims.push(c);
                }
            }
            Ok(claims)
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn get_claim(&self, id: ClaimId) -> Result<Option<Claim>, RepoError> {
        load_claim(&self.conn(), &id.to_string()).map_err(|e| self.repo_error(e))
    }

    fn claim_vectors(&self, model_id: &str) -> Result<Vec<ClaimVector>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<ClaimVector>> {
            let mut stmt = conn.prepare(
                "SELECT v.claim_id, v.vector FROM claim_vectors v
                 JOIN memory_claims c ON c.id = v.claim_id
                 WHERE v.model_id = ?1 AND c.superseded_by IS NULL AND c.needs_review = 0",
            )?;
            stmt.query_map([model_id], |row| {
                Ok(ClaimVector {
                    claim_id: row.get::<_, String>(0)?.parse().map_err(corrupt("memory id"))?,
                    vector: from_blob(&row.get::<_, Vec<u8>>(1)?),
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn set_claim_vector(&self, id: ClaimId, model_id: &str, vector: &[f32]) -> Result<(), RepoError> {
        self.conn()
            .execute(
                "INSERT INTO claim_vectors (claim_id, model_id, vector) VALUES (?1, ?2, ?3)
                 ON CONFLICT (claim_id) DO UPDATE SET model_id = excluded.model_id, vector = excluded.vector",
                params![id.to_string(), model_id, to_blob(vector)],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn confirm_claim(&self, id: ClaimId, statement: &str) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            let found = tx.execute(
                "UPDATE memory_claims SET statement = ?2, needs_review = 0 WHERE id = ?1",
                params![id.to_string(), statement],
            )? > 0;
            tx.execute("DELETE FROM claim_vectors WHERE claim_id = ?1", [id.to_string()])?;
            tx.commit()?;
            Ok(found)
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn forget_claim(&self, id: ClaimId) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut erase = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            let id = id.to_string();
            // Keep the proposals as rejected so the memory is not proposed again.
            tx.execute(
                "UPDATE memory_candidates SET status = 'rejected', claim_id = NULL WHERE claim_id = ?1",
                [&id],
            )?;
            tx.execute(
                "DELETE FROM agent_messages WHERE id IN (
                     SELECT message_id FROM agent_message_memories WHERE claim_id = ?1)",
                [&id],
            )?;
            tx.execute(
                "UPDATE memory_claims SET superseded_by = NULL WHERE superseded_by = ?1",
                [&id],
            )?;
            let erased = tx.execute("DELETE FROM memory_claims WHERE id = ?1", [&id])? > 0;
            tx.commit()?;
            Ok(erased)
        };
        let erased = erase().map_err(|e| self.repo_error(e))?;
        if erased {
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .map_err(|e| self.repo_error(e))?;
        }
        Ok(erased)
    }
}
