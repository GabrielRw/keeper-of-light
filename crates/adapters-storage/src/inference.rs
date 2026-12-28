//! `InferenceGraphRepository` on the encrypted library (ADR 0019,
//! experimental). Schema: `migrations/0019_inference_graph.sql`.

use pai_application::ports::{InferenceGraphRepository, RepoError, RevisionRecord};
use pai_domain::ids::{InferenceId, PropositionId, SegmentId, SourceId};
use pai_domain::inference::{
    Derivation, Inference, InferenceGraph, Origin, Premise, Proposition, Review, Scope,
};
use pai_domain::memory::EvidenceSpan;
use pai_domain::privacy::Authorship;
use pai_domain::time::Timestamp;
use rusqlite::{Row, params};

use crate::Library;
use crate::journal::corrupt;

fn ts(row: &Row<'_>, ms: usize) -> rusqlite::Result<Timestamp> {
    Timestamp::new(row.get(ms)?, row.get(ms + 1)?).map_err(corrupt("timestamp"))
}

/// Columns `source_id … written_at_offset_min` starting at `i`, if present.
fn span(row: &Row<'_>, i: usize) -> rusqlite::Result<Option<EvidenceSpan>> {
    let Some(source): Option<String> = row.get(i)? else {
        return Ok(None);
    };
    Ok(Some(EvidenceSpan {
        source_id: source.parse::<SourceId>().map_err(corrupt("source id"))?,
        segment_id: row
            .get::<_, String>(i + 1)?
            .parse::<SegmentId>()
            .map_err(corrupt("segment id"))?,
        byte_start: row.get::<_, i64>(i + 2)? as usize,
        byte_end: row.get::<_, i64>(i + 3)? as usize,
        quote: row.get(i + 4)?,
        written_at: ts(row, i + 5)?,
    }))
}

fn span_params(s: Option<&EvidenceSpan>) -> [Option<rusqlite::types::Value>; 7] {
    use rusqlite::types::Value;
    match s {
        None => Default::default(),
        Some(s) => [
            Some(Value::Text(s.source_id.to_string())),
            Some(Value::Text(s.segment_id.to_string())),
            Some(Value::Integer(s.byte_start as i64)),
            Some(Value::Integer(s.byte_end as i64)),
            Some(Value::Text(s.quote.clone())),
            Some(Value::Integer(s.written_at.unix_ms())),
            Some(Value::Integer(i64::from(s.written_at.offset_minutes()))),
        ],
    }
}

const SELECT_PROPOSITIONS: &str = "SELECT id, text, origin, author, generated_by,
        source_id, segment_id, byte_start, byte_end, quote, written_at_ms, written_at_offset_min,
        as_of_ms, as_of_offset_min, scope, review, retracted, limits
    FROM inference_propositions ORDER BY id";

fn proposition_row(row: &Row<'_>) -> rusqlite::Result<Proposition> {
    let origin = match row.get::<_, String>(2)?.as_str() {
        "generated" => Origin::Generated { by: row.get(4)? },
        _ => Origin::Recorded {
            span: span(row, 5)?.ok_or_else(|| {
                corrupt("proposition")(pai_domain::DomainError::InvalidInference(
                    "a recorded statement lost its quote",
                ))
            })?,
            author: row
                .get::<_, String>(3)?
                .parse::<Authorship>()
                .map_err(corrupt("authorship"))?,
        },
    };
    let limits: String = row.get(17)?;
    Ok(Proposition {
        id: row
            .get::<_, String>(0)?
            .parse()
            .map_err(corrupt("proposition id"))?,
        text: row.get(1)?,
        origin,
        as_of: ts(row, 12)?,
        scope: row
            .get::<_, String>(14)?
            .parse::<Scope>()
            .map_err(corrupt("scope"))?,
        review: row
            .get::<_, String>(15)?
            .parse::<Review>()
            .map_err(corrupt("review"))?,
        retracted: row.get::<_, i64>(16)? != 0,
        limits: limits.lines().map(str::to_owned).collect(),
    })
}

impl InferenceGraphRepository for Library {
    fn load_graph(&self) -> Result<InferenceGraph, RepoError> {
        let conn = self.conn();
        let read = || -> rusqlite::Result<Result<InferenceGraph, pai_domain::DomainError>> {
            let props: Vec<Proposition> = conn
                .prepare(SELECT_PROPOSITIONS)?
                .query_map([], proposition_row)?
                .collect::<rusqlite::Result<_>>()?;
            let mut premises: Vec<(String, Premise)> = Vec::new();
            {
                let mut stmt = conn.prepare(
                    "SELECT step_id, proposition_id, explicit FROM inference_premises ORDER BY step_id, seq",
                )?;
                for r in stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        Premise {
                            proposition: row
                                .get::<_, String>(1)?
                                .parse()
                                .map_err(corrupt("proposition id"))?,
                            explicit: row.get::<_, i64>(2)? != 0,
                        },
                    ))
                })? {
                    premises.push(r?);
                }
            }
            let steps: Vec<Inference> = conn
                .prepare(
                    "SELECT id, conclusion_id, kind, derivation, reconstructed_by,
                            source_id, segment_id, byte_start, byte_end, quote, written_at_ms, written_at_offset_min,
                            retracted
                     FROM inference_steps ORDER BY id",
                )?
                .query_map([], |row| {
                    let id: String = row.get(0)?;
                    let derivation = match row.get::<_, String>(3)?.as_str() {
                        "reconstructed" => Derivation::Reconstructed { by: row.get(4)? },
                        _ => Derivation::Recorded(span(row, 5)?.ok_or_else(|| {
                            corrupt("step")(pai_domain::DomainError::InvalidInference(
                                "a recorded step lost its quote",
                            ))
                        })?),
                    };
                    Ok(Inference {
                        id: id.parse::<InferenceId>().map_err(corrupt("inference id"))?,
                        premises: premises.iter().filter(|(s, _)| *s == id).map(|(_, p)| *p).collect(),
                        conclusion: row.get::<_, String>(1)?.parse().map_err(corrupt("proposition id"))?,
                        kind: row.get::<_, String>(2)?.parse().map_err(corrupt("inference kind"))?,
                        derivation,
                        retracted: row.get::<_, i64>(12)? != 0,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            let conflicts: Vec<(PropositionId, PropositionId)> = conn
                .prepare("SELECT a, b FROM inference_conflicts")?
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?
                            .parse()
                            .map_err(corrupt("proposition id"))?,
                        row.get::<_, String>(1)?
                            .parse()
                            .map_err(corrupt("proposition id"))?,
                    ))
                })?
                .collect::<rusqlite::Result<_>>()?;
            // Rebuild through the domain rules, so stored data is checked too.
            let mut g = InferenceGraph::new();
            let build = || -> Result<InferenceGraph, pai_domain::DomainError> {
                for p in props {
                    g.add_proposition(p)?;
                }
                for s in steps {
                    g.add_inference(s)?;
                }
                for (a, b) in conflicts {
                    g.add_conflict(a, b)?;
                }
                Ok(g)
            };
            Ok(build())
        };
        read()
            .map_err(|e| self.repo_error(e))?
            .map_err(|e| RepoError::Corrupt(format!("inference graph: {e}")))
    }

    fn add_proposition(&self, p: &Proposition, at: Timestamp) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let (origin, generated_by, sp) = match &p.origin {
                Origin::Recorded { span, .. } => ("recorded", None, Some(span)),
                Origin::Generated { by } => ("generated", Some(by.as_str()), None),
            };
            let [s0, s1, s2, s3, s4, s5, s6] = span_params(sp);
            tx.execute(
                "INSERT INTO inference_propositions (id, text, origin, author, generated_by,
                    source_id, segment_id, byte_start, byte_end, quote, written_at_ms, written_at_offset_min,
                    as_of_ms, as_of_offset_min, scope, review, retracted, limits)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                params![
                    p.id.to_string(),
                    p.text,
                    origin,
                    p.origin.author().code(),
                    generated_by,
                    s0,
                    s1,
                    s2,
                    s3,
                    s4,
                    s5,
                    s6,
                    p.as_of.unix_ms(),
                    p.as_of.offset_minutes(),
                    p.scope.code(),
                    p.review.code(),
                    i64::from(p.retracted),
                    p.limits.join("\n"),
                ],
            )?;
            insert_revision(&tx, p.id, at, p.review, p.retracted)?;
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn add_inference(&self, i: &Inference) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let (derivation, by, sp) = match &i.derivation {
                Derivation::Recorded(span) => ("recorded", None, Some(span)),
                Derivation::Reconstructed { by } => ("reconstructed", Some(by.as_str()), None),
            };
            let [s0, s1, s2, s3, s4, s5, s6] = span_params(sp);
            tx.execute(
                "INSERT INTO inference_steps (id, conclusion_id, kind, derivation, reconstructed_by,
                    source_id, segment_id, byte_start, byte_end, quote, written_at_ms, written_at_offset_min, retracted)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    i.id.to_string(),
                    i.conclusion.to_string(),
                    i.kind.code(),
                    derivation,
                    by,
                    s0,
                    s1,
                    s2,
                    s3,
                    s4,
                    s5,
                    s6,
                    i64::from(i.retracted),
                ],
            )?;
            for (seq, p) in i.premises.iter().enumerate() {
                tx.execute(
                    "INSERT INTO inference_premises (step_id, seq, proposition_id, explicit) VALUES (?1, ?2, ?3, ?4)",
                    params![i.id.to_string(), seq as i64, p.proposition.to_string(), i64::from(p.explicit)],
                )?;
            }
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn add_conflict(&self, a: PropositionId, b: PropositionId) -> Result<(), RepoError> {
        let (a, b) = (a.min(b), a.max(b));
        self.conn()
            .execute(
                "INSERT OR IGNORE INTO inference_conflicts (a, b) VALUES (?1, ?2)",
                [a.to_string(), b.to_string()],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn record_revision(&self, id: PropositionId, r: RevisionRecord) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<usize> {
            let tx = conn.transaction()?;
            let n = tx.execute(
                "UPDATE inference_propositions SET review = ?2, retracted = ?3 WHERE id = ?1",
                params![id.to_string(), r.review.code(), i64::from(r.retracted)],
            )?;
            if n == 1 {
                insert_revision(&tx, id, r.at, r.review, r.retracted)?;
            }
            tx.commit()?;
            Ok(n)
        };
        match write().map_err(|e| self.repo_error(e))? {
            1 => Ok(()),
            _ => Err(RepoError::Conflict("no such proposition".into())),
        }
    }

    fn revisions(&self, id: PropositionId) -> Result<Vec<RevisionRecord>, RepoError> {
        let conn = self.conn();
        let read = || -> rusqlite::Result<Vec<RevisionRecord>> {
            conn.prepare(
                "SELECT at_ms, at_offset_min, review, retracted FROM inference_revisions
                 WHERE proposition_id = ?1 ORDER BY seq",
            )?
            .query_map([id.to_string()], |row| {
                Ok(RevisionRecord {
                    at: ts(row, 0)?,
                    review: row.get::<_, String>(2)?.parse().map_err(corrupt("review"))?,
                    retracted: row.get::<_, i64>(3)? != 0,
                })
            })?
            .collect()
        };
        read().map_err(|e| self.repo_error(e))
    }

    fn forget_proposition(&self, id: PropositionId) -> Result<u32, RepoError> {
        self.conn()
            .execute(
                "DELETE FROM inference_propositions WHERE id IN (
                    WITH RECURSIVE down(id) AS (
                        SELECT ?1
                        UNION
                        SELECT s.conclusion_id FROM inference_premises p
                        JOIN inference_steps s ON s.id = p.step_id
                        JOIN down ON down.id = p.proposition_id
                    )
                    SELECT id FROM down
                )",
                [id.to_string()],
            )
            .map(|n| n as u32)
            .map_err(|e| self.repo_error(e))
    }
}

fn insert_revision(
    tx: &rusqlite::Transaction<'_>,
    id: PropositionId,
    at: Timestamp,
    review: Review,
    retracted: bool,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO inference_revisions (proposition_id, at_ms, at_offset_min, review, retracted)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id.to_string(),
            at.unix_ms(),
            at.offset_minutes(),
            review.code(),
            i64::from(retracted)
        ],
    )?;
    Ok(())
}
