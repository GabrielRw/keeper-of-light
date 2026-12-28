//! `PluginRepository` on the encrypted library (ADR 0018).

use pai_application::ports::{PluginRecord, PluginRepository, RepoError};
use pai_domain::plugin::Permission;
use pai_domain::time::Timestamp;
use rusqlite::{OptionalExtension, params};

use crate::Library;
use crate::journal::corrupt;

fn record(row: &rusqlite::Row<'_>) -> rusqlite::Result<PluginRecord> {
    let granted: String = row.get(3)?;
    let granted = granted
        .split_whitespace()
        .map(Permission::parse)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| rusqlite::Error::InvalidColumnType(3, "granted".into(), rusqlite::types::Type::Text))?;
    Ok(PluginRecord {
        id: row.get(0)?,
        version: row.get(1)?,
        key: row.get(2)?,
        granted,
        installed_at: Timestamp::new(row.get(4)?, row.get(5)?).map_err(corrupt("installed_at"))?,
        updated_at: Timestamp::new(row.get(6)?, row.get(7)?).map_err(corrupt("updated_at"))?,
    })
}

const COLUMNS: &str = "id, version, author_key, granted, installed_at_ms, installed_at_offset, updated_at_ms, updated_at_offset";

/// `LIKE` pattern for keys starting with `prefix`, escaping `%`, `_` and `\`.
fn prefix_pattern(prefix: &str) -> String {
    let mut p = String::with_capacity(prefix.len() + 1);
    for c in prefix.chars() {
        if matches!(c, '%' | '_' | '\\') {
            p.push('\\');
        }
        p.push(c);
    }
    p.push('%');
    p
}

impl PluginRepository for Library {
    fn plugins(&self) -> Result<Vec<PluginRecord>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<PluginRecord>> {
            let mut stmt = conn.prepare_cached(&format!("SELECT {COLUMNS} FROM plugins ORDER BY id"))?;
            stmt.query_map([], record)?.collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn plugin(&self, id: &str) -> Result<Option<PluginRecord>, RepoError> {
        self.conn()
            .query_row(
                &format!("SELECT {COLUMNS} FROM plugins WHERE id = ?1"),
                [id],
                record,
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn save_plugin(&self, r: &PluginRecord) -> Result<(), RepoError> {
        let granted: Vec<String> = r.granted.iter().map(ToString::to_string).collect();
        self.conn()
            .execute(
                "INSERT INTO plugins (id, version, author_key, granted, installed_at_ms, installed_at_offset,
                                      updated_at_ms, updated_at_offset)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (id) DO UPDATE SET version = excluded.version, author_key = excluded.author_key,
                     granted = excluded.granted, updated_at_ms = excluded.updated_at_ms,
                     updated_at_offset = excluded.updated_at_offset",
                params![
                    r.id,
                    r.version,
                    r.key,
                    granted.join(" "),
                    r.installed_at.unix_ms(),
                    r.installed_at.offset_minutes(),
                    r.updated_at.unix_ms(),
                    r.updated_at.offset_minutes(),
                ],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn delete_plugin(&self, id: &str) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut run = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM plugin_data WHERE plugin_id = ?1", [id])?;
            tx.execute("DELETE FROM plugins WHERE id = ?1", [id])?;
            let had_notes = crate::notes::erase_plugin_notes(&tx, id)?;
            tx.commit()?;
            if had_notes {
                crate::notes::purge_notes(&conn)?;
            }
            Ok(())
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn storage_get(&self, id: &str, key: &str) -> Result<Option<String>, RepoError> {
        self.conn()
            .query_row(
                "SELECT value FROM plugin_data WHERE plugin_id = ?1 AND key = ?2",
                [id, key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn storage_set(&self, id: &str, key: &str, value: &str) -> Result<(), RepoError> {
        self.conn()
            .execute(
                "INSERT INTO plugin_data (plugin_id, key, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (plugin_id, key) DO UPDATE SET value = excluded.value",
                [id, key, value],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn storage_delete(&self, id: &str, key: &str) -> Result<(), RepoError> {
        self.conn()
            .execute(
                "DELETE FROM plugin_data WHERE plugin_id = ?1 AND key = ?2",
                [id, key],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn storage_keys(&self, id: &str, prefix: &str) -> Result<Vec<String>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<String>> {
            let mut stmt = conn.prepare_cached(
                "SELECT key FROM plugin_data WHERE plugin_id = ?1 AND key LIKE ?2 ESCAPE '\\' ORDER BY key",
            )?;
            stmt.query_map([id, &prefix_pattern(prefix)], |r| r.get(0))?
                .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn storage_count(&self, id: &str) -> Result<usize, RepoError> {
        self.conn()
            .query_row(
                "SELECT COUNT(*) FROM plugin_data WHERE plugin_id = ?1",
                [id],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n as usize)
            .map_err(|e| self.repo_error(e))
    }
}

#[cfg(test)]
mod tests {
    use pai_application::ports::{LibraryKey, PluginRecord, PluginRepository};
    use pai_domain::plugin::Permission;
    use pai_domain::time::Timestamp;

    use crate::{Library, OpenMode};

    fn lib(dir: &std::path::Path) -> Library {
        Library::open(
            &dir.join("l.db"),
            &LibraryKey::from_bytes([7; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap()
    }

    fn rec(version: &str) -> PluginRecord {
        let t = Timestamp::new(1_794_823_200_000, 60).unwrap();
        PluginRecord {
            id: "com.example.notes".into(),
            version: version.into(),
            key: "RWQkey".into(),
            granted: vec![Permission::Storage, Permission::Network("api.example.com".into())],
            installed_at: t,
            updated_at: t,
        }
    }

    #[test]
    fn plugins_and_their_data_round_trip_and_go_together() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        lib.save_plugin(&rec("1.0.0")).unwrap();
        lib.save_plugin(&rec("1.1.0")).unwrap();
        assert_eq!(lib.plugins().unwrap(), vec![rec("1.1.0")]);

        let id = "com.example.notes";
        lib.storage_set(id, "answers/1", "a").unwrap();
        lib.storage_set(id, "answers/2", "b").unwrap();
        lib.storage_set(id, "answers_x", "c").unwrap();
        lib.storage_set(id, "answers/1", "a2").unwrap();
        assert_eq!(lib.storage_get(id, "answers/1").unwrap().as_deref(), Some("a2"));
        assert_eq!(
            lib.storage_keys(id, "answers/").unwrap(),
            ["answers/1", "answers/2"]
        );
        assert_eq!(
            lib.storage_keys(id, "answers_").unwrap(),
            ["answers_x"],
            "_ is not a wildcard"
        );
        assert_eq!(lib.storage_count(id).unwrap(), 3);
        lib.storage_delete(id, "answers_x").unwrap();
        assert_eq!(lib.storage_count(id).unwrap(), 2);

        lib.delete_plugin(id).unwrap();
        assert!(lib.plugin(id).unwrap().is_none());
        assert_eq!(lib.storage_count(id).unwrap(), 0);
    }
}
