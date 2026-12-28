//! `VectorIndex` on sqlite-vec (`chunk_vectors`, a vec0 table keyed by chunk id).
//!
//! The table is created lazily, because its dimension comes from the model.
//! `vector_index_meta` records which model filled it; another model drops it.
//! Scope is never copied here: KNN filters with an allow-list sub-query that
//! joins to `sources.scope` (ADR-0004, revised 2026-11-16).

use pai_application::ports::{ChunkId, IndexStats, PendingChunk, RepoError, VectorHit, VectorIndex};
use pai_domain::search::ScopeFilter;
use rusqlite::{Connection, OptionalExtension, params};

use crate::Library;
use crate::journal::corrupt;
use crate::keywords::scopes_json;

/// Sanity bound for a model's output size (bge-m3: 1024).
pub(crate) const MAX_DIMENSIONS: usize = 8192;

pub(crate) fn table_exists(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'chunk_vectors')",
        [],
        |r| r.get(0),
    )
}

pub(crate) fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn current_model(conn: &Connection) -> rusqlite::Result<Option<(String, usize)>> {
    conn.query_row(
        "SELECT model_id, dimensions FROM vector_index_meta WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)),
    )
    .optional()
}

impl VectorIndex for Library {
    fn use_model(&self, model_id: &str, dimensions: usize) -> Result<(), RepoError> {
        if dimensions == 0 || dimensions > MAX_DIMENSIONS {
            return Err(RepoError::Conflict(format!(
                "unsupported vector size {dimensions}"
            )));
        }
        let mut conn = self.conn();
        let mut run = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let same = current_model(&tx)?.is_some_and(|(m, d)| m == model_id && d == dimensions);
            if !(same && table_exists(&tx)?) {
                tx.execute_batch(&format!(
                    "DROP TABLE IF EXISTS chunk_vectors;
                     CREATE VIRTUAL TABLE chunk_vectors USING vec0 (
                         chunk_id INTEGER PRIMARY KEY,
                         embedding float[{dimensions}] distance_metric=cosine
                     );"
                ))?;
                tx.execute(
                    "INSERT INTO vector_index_meta (id, model_id, dimensions) VALUES (1, ?1, ?2)
                     ON CONFLICT (id) DO UPDATE SET model_id = excluded.model_id,
                                                    dimensions = excluded.dimensions",
                    params![model_id, dimensions as i64],
                )?;
            }
            tx.commit()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn pending_chunks(&self, limit: u32) -> Result<Vec<PendingChunk>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<PendingChunk>> {
            let sql = if table_exists(&conn)? {
                "SELECT chunk_id, text FROM chunks
                 WHERE chunk_id NOT IN (SELECT chunk_id FROM chunk_vectors)
                 ORDER BY chunk_id LIMIT ?1"
            } else {
                "SELECT chunk_id, text FROM chunks ORDER BY chunk_id LIMIT ?1"
            };
            let mut stmt = conn.prepare(sql)?;
            stmt.query_map([limit], |r| {
                Ok(PendingChunk {
                    chunk_id: ChunkId(r.get(0)?),
                    text: r.get(1)?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn store_vectors(&self, vectors: &[(ChunkId, Vec<f32>)]) -> Result<u32, RepoError> {
        let mut conn = self.conn();
        let dims = current_model(&conn)
            .map_err(|e| self.repo_error(e))?
            .map(|(_, d)| d)
            .ok_or_else(|| RepoError::Conflict("no embedding model declared".into()))?;
        if vectors.iter().any(|(_, v)| v.len() != dims) {
            return Err(RepoError::Conflict("vector has the wrong dimensions".into()));
        }
        let mut run = || -> rusqlite::Result<u32> {
            let tx = conn.transaction()?;
            let mut stored = 0;
            for (id, v) in vectors {
                // Skip chunks erased while the model was running.
                let exists: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM chunks WHERE chunk_id = ?1)",
                    [id.0],
                    |r| r.get(0),
                )?;
                if !exists {
                    continue;
                }
                tx.execute("DELETE FROM chunk_vectors WHERE chunk_id = ?1", [id.0])?;
                tx.execute(
                    "INSERT INTO chunk_vectors (chunk_id, embedding) VALUES (?1, ?2)",
                    params![id.0, to_blob(v)],
                )?;
                stored += 1;
            }
            tx.commit()?;
            Ok(stored)
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn nearest(&self, query: &[f32], scopes: &ScopeFilter, k: u32) -> Result<Vec<VectorHit>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<VectorHit>> {
            if !table_exists(&conn)? {
                return Ok(Vec::new());
            }
            // The allow-list is inside the KNN, so k *allowed* chunks come back.
            let mut stmt = conn.prepare(
                "SELECT v.chunk_id, v.distance, c.text, e.id
                 FROM chunk_vectors v
                 JOIN chunks c ON c.chunk_id = v.chunk_id
                 JOIN source_segments s ON s.id = c.segment_id
                 JOIN journal_entries e ON e.source_id = s.source_id
                 WHERE v.embedding MATCH ?1 AND v.k = ?2
                   AND v.chunk_id IN (
                       SELECT c2.chunk_id FROM chunks c2
                       JOIN source_segments s2 ON s2.id = c2.segment_id
                       JOIN sources src ON src.id = s2.source_id
                       WHERE src.scope IN (SELECT value FROM json_each(?3)))
                 ORDER BY v.distance",
            )?;
            stmt.query_map(params![to_blob(query), k, scopes_json(scopes)], |r| {
                let distance: f64 = r.get(1)?;
                Ok(VectorHit {
                    chunk_id: ChunkId(r.get(0)?),
                    // Cosine distance = 1 - cosine similarity.
                    similarity: (1.0 - distance) as f32,
                    text: r.get(2)?,
                    entry_id: r.get::<_, String>(3)?.parse().map_err(corrupt("entry id"))?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn stats(&self) -> Result<IndexStats, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<IndexStats> {
            let total: i64 = conn.query_row("SELECT count(*) FROM chunks", [], |r| r.get(0))?;
            let indexed: i64 = if table_exists(&conn)? {
                conn.query_row("SELECT count(*) FROM chunk_vectors", [], |r| r.get(0))?
            } else {
                0
            };
            Ok(IndexStats {
                model_id: current_model(&conn)?.map(|(m, _)| m),
                indexed: indexed as u64,
                pending: (total - indexed).max(0) as u64,
            })
        };
        run().map_err(|e| self.repo_error(e))
    }
}
