//! `QuestionnaireRepository` on the encrypted library (migration 0023).

use pai_application::ports::{AnswerSheet, QuestionnaireRepository, RepoError, TraitExample};
use pai_domain::questionnaire::{Answers, Factor};
use pai_domain::time::Timestamp;
use rusqlite::{OptionalExtension, params};

use crate::Library;
use crate::journal::{corrupt, purge_erased};

impl QuestionnaireRepository for Library {
    fn save_sheet(&self, sheet: &AnswerSheet) -> Result<(), RepoError> {
        let digits: String = sheet
            .answers
            .as_slice()
            .iter()
            .map(|a| char::from(b'0' + a))
            .collect();
        let conn = self.conn();
        conn.execute(
            "INSERT OR REPLACE INTO questionnaire_sheet
                 (only_row, answers, answered_at_ms, answered_at_offset_min)
             VALUES (1, ?1, ?2, ?3)",
            params![
                digits,
                sheet.answered_at.unix_ms(),
                sheet.answered_at.offset_minutes()
            ],
        )
        .and_then(|_| purge_erased(&conn))
        .map_err(|e| self.repo_error(e))
    }

    fn sheet(&self) -> Result<Option<AnswerSheet>, RepoError> {
        self.conn()
            .query_row(
                "SELECT answers, answered_at_ms, answered_at_offset_min FROM questionnaire_sheet",
                [],
                |r| {
                    let digits: Vec<u8> = r
                        .get::<_, String>(0)?
                        .bytes()
                        .map(|b| b.wrapping_sub(b'0'))
                        .collect();
                    Ok(AnswerSheet {
                        answers: Answers::new(&digits).map_err(corrupt("answers"))?,
                        answered_at: Timestamp::new(r.get(1)?, r.get(2)?).map_err(corrupt("timestamp"))?,
                    })
                },
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn delete_sheet(&self) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut run = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM questionnaire_sheet", [])?;
            tx.execute("DELETE FROM trait_examples", [])?;
            tx.commit()?;
            purge_erased(&conn)
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn add_example(&self, e: &TraitExample) -> Result<(), RepoError> {
        self.conn()
            .execute(
                "INSERT INTO trait_examples (entry_id, factor, high, quote) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (entry_id, factor, quote) DO UPDATE SET high = excluded.high",
                params![e.entry_id.to_string(), e.factor.code(), e.high, e.quote],
            )
            .map(|_| ())
            .map_err(|e| self.repo_error(e))
    }

    fn remove_example(&self, e: &TraitExample) -> Result<bool, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<bool> {
            let gone = conn.execute(
                "DELETE FROM trait_examples WHERE entry_id = ?1 AND factor = ?2 AND quote = ?3",
                params![e.entry_id.to_string(), e.factor.code(), e.quote],
            )? > 0;
            if gone {
                purge_erased(&conn)?;
            }
            Ok(gone)
        };
        run().map_err(|e| self.repo_error(e))
    }

    fn examples(&self) -> Result<Vec<TraitExample>, RepoError> {
        let conn = self.conn();
        let run = || -> rusqlite::Result<Vec<TraitExample>> {
            let mut stmt = conn.prepare(
                "SELECT x.entry_id, x.factor, x.high, x.quote
                 FROM trait_examples x JOIN journal_entries e ON e.id = x.entry_id
                 ORDER BY e.created_at_ms, x.entry_id, x.quote",
            )?;
            stmt.query_map([], |r| {
                Ok(TraitExample {
                    entry_id: r.get::<_, String>(0)?.parse().map_err(corrupt("entry id"))?,
                    factor: Factor::from_code(&r.get::<_, String>(1)?).map_err(corrupt("factor"))?,
                    high: r.get(2)?,
                    quote: r.get(3)?,
                })
            })?
            .collect()
        };
        run().map_err(|e| self.repo_error(e))
    }
}
