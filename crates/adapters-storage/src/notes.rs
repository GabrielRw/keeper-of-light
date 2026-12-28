//! `NoteRepository` on the encrypted library (ADR 0022, migration 0024).

use pai_application::ports::{ChunkId, NewNote, NoteHit, NoteRepository, PendingChunk, RepoError};
use pai_domain::ids::NoteId;
use pai_domain::note::{NoteChanges, ReferenceNote};
use pai_domain::search::SearchQuery;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Library;
use crate::journal::corrupt;
use crate::keywords::fts_expression;
use crate::vectors::{MAX_DIMENSIONS, to_blob};

fn vectors_exist(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'note_vectors')",
        [],
        |r| r.get(0),
    )
}

fn model(conn: &Connection) -> rusqlite::Result<Option<(String, usize)>> {
    conn.query_row("SELECT model_id, dimensions FROM note_index_meta", [], |r| {
        Ok((r.get(0)?, r.get::<_, i64>(1)? as usize))
    })
    .optional()
}

/// Remove a note's passages with their vectors (which have no foreign keys).
fn drop_chunks(tx: &Transaction<'_>, note: &str) -> rusqlite::Result<()> {
    if vectors_exist(tx)? {
        tx.execute(
            "DELETE FROM note_vectors WHERE chunk_id IN (SELECT chunk_id FROM note_chunks WHERE note_id = ?1)",
            [note],
        )?;
    }
    tx.execute("DELETE FROM note_chunks WHERE note_id = ?1", [note])?;
    Ok(())
}

fn add_chunks(tx: &Transaction<'_>, note: &str, n: &NewNote) -> rusqlite::Result<()> {
    let mut insert = tx.prepare_cached(
        "INSERT INTO note_chunks (note_id, chunk_index, title, text) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (i, text) in n.chunks.iter().enumerate() {
        insert.execute(params![note, i as i64, n.input.title, text])?;
    }
    Ok(())
}

/// Erase a note and every answer that was given it.
fn erase_note(tx: &Transaction<'_>, note: &str) -> rusqlite::Result<()> {
    drop_chunks(tx, note)?;
    tx.execute(
        "DELETE FROM agent_messages WHERE id IN (SELECT message_id FROM agent_message_notes
                                             WHERE note_id = ?1 AND given = 1)",
        [note],
    )?;
    tx.execute("DELETE FROM agent_message_notes WHERE note_id = ?1", [note])?;
    tx.execute("DELETE FROM reference_notes WHERE id = ?1", [note])?;
    Ok(())
}

/// Erase every note of a plugin that is being removed.
pub(crate) fn erase_plugin_notes(tx: &Transaction<'_>, plugin: &str) -> rusqlite::Result<bool> {
    let ids: Vec<String> = tx
        .prepare("SELECT id FROM reference_notes WHERE plugin_id = ?1")?
        .query_map([plugin], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in &ids {
        erase_note(tx, id)?;
    }
    Ok(!ids.is_empty())
}

/// Finish erasing: drop deleted words from the index and empty the WAL.
pub(crate) fn purge_notes(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "INSERT INTO note_chunks_fts (note_chunks_fts) VALUES ('optimize');
         PRAGMA wal_checkpoint(TRUNCATE);",
    )
}

impl NoteRepository for Library {
    fn save_notes(
        &self,
        plugin: &str,
        notes: &[NewNote],
        missing: &[String],
    ) -> Result<NoteChanges, RepoError> {
        let mut conn = self.conn();
        let mut run = || -> rusqlite::Result<NoteChanges> {
            let tx = conn.transaction()?;
            let mut done = NoteChanges::default();
            // Notes whose path is gone, by hash: where a moved note comes from.
            let mut gone: Vec<(String, String, String)> = Vec::new();
            if !missing.is_empty() {
                let mut find = tx.prepare(
                    "SELECT id, content_hash, title FROM reference_notes WHERE plugin_id = ?1 AND path = ?2",
                )?;
                for path in missing {
                    let row = find
                        .query_row([plugin, path], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                        .optional()?;
                    gone.extend(row);
                }
            }
            for n in notes {
                let i = &n.input;
                let there: Option<(String, String, String)> = tx
                    .query_row(
                        "SELECT id, content_hash, title FROM reference_notes WHERE plugin_id = ?1 AND path = ?2",
                        [plugin, &i.path],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()?;
                let moved = match &there {
                    Some(_) => None,
                    None => gone
                        .iter()
                        .position(|(_, hash, _)| hash == n.hash.as_hex())
                        .map(|at| gone.swap_remove(at)),
                };
                let was_moved = moved.is_some();
                let Some((id, hash, title)) = there.or(moved) else {
                    let id = n.id.to_string();
                    tx.execute(
                        "INSERT INTO reference_notes (id, plugin_id, path, title, text, content_hash, author, modified_ms)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![id, plugin, i.path, i.title, i.text, n.hash.as_hex(), i.author.code(), i.modified_ms],
                    )?;
                    add_chunks(&tx, &id, n)?;
                    done.added += 1;
                    continue;
                };
                tx.execute(
                    "UPDATE reference_notes SET path = ?2, title = ?3, text = ?4, content_hash = ?5, author = ?6,
                                                modified_ms = ?7
                     WHERE id = ?1",
                    params![id, i.path, i.title, i.text, n.hash.as_hex(), i.author.code(), i.modified_ms],
                )?;
                let same_text = hash == n.hash.as_hex();
                if !(same_text && title == i.title) {
                    drop_chunks(&tx, &id)?;
                    add_chunks(&tx, &id, n)?;
                }
                match (was_moved, same_text) {
                    (true, _) => done.moved += 1,
                    (false, true) => done.unchanged += 1,
                    (false, false) => done.updated += 1,
                }
            }
            tx.commit()?;
            Ok(done)
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn note_paths(&self, plugin: &str) -> Result<Vec<String>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<String>> {
            conn.prepare("SELECT path FROM reference_notes WHERE plugin_id = ?1 ORDER BY path")?
                .query_map([plugin], |r| r.get(0))?
                .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn delete_notes(&self, plugin: &str, paths: &[String]) -> Result<u32, RepoError> {
        let mut conn = self.conn();
        let mut run = || -> rusqlite::Result<u32> {
            let tx = conn.transaction()?;
            let mut erased = 0;
            for path in paths {
                let id: Option<String> = tx
                    .query_row(
                        "SELECT id FROM reference_notes WHERE plugin_id = ?1 AND path = ?2",
                        [plugin, path],
                        |r| r.get(0),
                    )
                    .optional()?;
                if let Some(id) = id {
                    erase_note(&tx, &id)?;
                    erased += 1;
                }
            }
            tx.commit()?;
            Ok(erased)
        };
        let erased = run().map_err(|e| self.repo_error(e))?;
        if erased > 0 {
            purge_notes(&conn).map_err(|e| self.repo_error(e))?;
        }
        Ok(erased)
    }

    fn get_note(&self, id: NoteId) -> Result<Option<ReferenceNote>, RepoError> {
        self.conn()
            .query_row(
                "SELECT path, title, text, author, modified_ms FROM reference_notes WHERE id = ?1",
                [id.to_string()],
                |r| {
                    Ok(ReferenceNote {
                        id,
                        path: r.get(0)?,
                        title: r.get(1)?,
                        text: r.get(2)?,
                        author: r.get::<_, String>(3)?.parse().map_err(corrupt("author"))?,
                        modified_ms: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn search_note_words(&self, query: &SearchQuery, limit: u32) -> Result<Vec<NoteId>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<NoteId>> {
            conn.prepare(
                "SELECT c.note_id FROM note_chunks_fts
                 JOIN note_chunks c ON c.chunk_id = note_chunks_fts.rowid
                 WHERE note_chunks_fts MATCH ?1 ORDER BY note_chunks_fts.rank LIMIT ?2",
            )?
            .query_map(params![fts_expression(query), limit], |r| {
                r.get::<_, String>(0)?.parse().map_err(corrupt("note id"))
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn use_note_model(&self, model_id: &str, dimensions: usize) -> Result<(), RepoError> {
        if dimensions == 0 || dimensions > MAX_DIMENSIONS {
            return Err(RepoError::Conflict(format!(
                "unsupported vector size {dimensions}"
            )));
        }
        let mut conn = self.conn();
        let mut run = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            let same = model(&tx)?.is_some_and(|(m, d)| m == model_id && d == dimensions);
            if !(same && vectors_exist(&tx)?) {
                tx.execute_batch(&format!(
                    "DROP TABLE IF EXISTS note_vectors;
                     CREATE VIRTUAL TABLE note_vectors USING vec0 (
                         chunk_id INTEGER PRIMARY KEY,
                         embedding float[{dimensions}] distance_metric=cosine
                     );"
                ))?;
                tx.execute(
                    "INSERT OR REPLACE INTO note_index_meta (only_row, model_id, dimensions) VALUES (1, ?1, ?2)",
                    params![model_id, dimensions as i64],
                )?;
            }
            tx.commit()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn pending_note_chunks(&self, limit: u32) -> Result<Vec<PendingChunk>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<PendingChunk>> {
            let done = if vectors_exist(&conn)? {
                "WHERE chunk_id NOT IN (SELECT chunk_id FROM note_vectors)"
            } else {
                ""
            };
            conn.prepare(&format!(
                "SELECT chunk_id, title || char(10) || text FROM note_chunks {done} ORDER BY chunk_id LIMIT ?1"
            ))?
            .query_map([limit], |r| {
                Ok(PendingChunk {
                    chunk_id: ChunkId(r.get(0)?),
                    text: r.get(1)?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn pending_note_count(&self) -> Result<u64, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<i64> {
            let all: i64 = conn.query_row("SELECT count(*) FROM note_chunks", [], |r| r.get(0))?;
            let done: i64 = if vectors_exist(&conn)? {
                conn.query_row("SELECT count(*) FROM note_vectors", [], |r| r.get(0))?
            } else {
                0
            };
            Ok((all - done).max(0))
        };
        run().map(|n| n as u64).map_err(|e| self.repo_error(e))
    }

    fn store_note_vectors(&self, vectors: &[(ChunkId, Vec<f32>)]) -> Result<u32, RepoError> {
        let mut conn = self.conn();
        let dims = model(&conn)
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
                // Skip passages erased while the model was running.
                let exists: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM note_chunks WHERE chunk_id = ?1)",
                    [id.0],
                    |r| r.get(0),
                )?;
                if exists {
                    tx.execute("DELETE FROM note_vectors WHERE chunk_id = ?1", [id.0])?;
                    tx.execute(
                        "INSERT INTO note_vectors (chunk_id, embedding) VALUES (?1, ?2)",
                        params![id.0, to_blob(v)],
                    )?;
                    stored += 1;
                }
            }
            tx.commit()?;
            Ok(stored)
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn nearest_notes(&self, query: &[f32], k: u32) -> Result<Vec<NoteHit>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<NoteHit>> {
            if !vectors_exist(&conn)? {
                return Ok(Vec::new());
            }
            conn.prepare(
                "SELECT c.note_id, v.distance, c.text FROM note_vectors v
                 JOIN note_chunks c ON c.chunk_id = v.chunk_id
                 WHERE v.embedding MATCH ?1 AND v.k = ?2 ORDER BY v.distance",
            )?
            .query_map(params![to_blob(query), k], |r| {
                Ok(NoteHit {
                    note_id: r.get::<_, String>(0)?.parse().map_err(corrupt("note id"))?,
                    similarity: (1.0 - r.get::<_, f64>(1)?) as f32,
                    text: r.get(2)?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }
}
