//! `StyleEvalRepository` on the encrypted library (migration 0008, ADR 0007).

use pai_application::ports::{RepoError, StyleEvalRepository};
use pai_domain::ids::{TrialId, WritingSampleId};
use pai_domain::style::StyleLabel;
use pai_domain::style_eval::{
    Arm, ArmJudgment, DraftBrief, EditStats, Screening, TestCase, Trial, TrialDraft,
};
use pai_domain::time::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::Library;
use crate::journal::corrupt;

const TRIAL_COLUMNS: &str = "id, sample_id, style_label, model_id, seed, arm_order,
    created_at_ms, created_at_offset_min, judged_at_ms, judged_at_offset_min";

fn ts(row: &Row<'_>, i: usize) -> rusqlite::Result<Timestamp> {
    Timestamp::new(row.get(i)?, row.get(i + 1)?).map_err(corrupt("timestamp"))
}

fn case_row(row: &Row<'_>) -> rusqlite::Result<TestCase> {
    let points: String = row.get(2)?;
    let points: Vec<String> = points.lines().map(str::to_owned).collect();
    let language = row
        .get::<_, Option<String>>(3)?
        .map(|l| l.parse())
        .transpose()
        .map_err(corrupt("draft language"))?;
    Ok(TestCase {
        sample_id: row.get::<_, String>(0)?.parse().map_err(corrupt("sample id"))?,
        brief: DraftBrief::new(&row.get::<_, String>(1)?, &points, language).map_err(corrupt("brief"))?,
        source: row
            .get::<_, String>(4)?
            .parse()
            .map_err(corrupt("brief source"))?,
        created_at: ts(row, 5)?,
    })
}

fn trial_row(row: &Row<'_>) -> rusqlite::Result<Trial> {
    let text = |i: usize| row.get::<_, String>(i);
    let judged_at = match row.get::<_, Option<i64>>(8)? {
        Some(_) => Some(ts(row, 8)?),
        None => None,
    };
    Ok(Trial {
        id: text(0)?.parse().map_err(corrupt("trial id"))?,
        sample_id: text(1)?.parse().map_err(corrupt("sample id"))?,
        label: text(2)?.parse().map_err(corrupt("style label"))?,
        model_id: text(3)?,
        seed: row.get(4)?,
        order: text(5)?.parse().map_err(corrupt("arm order"))?,
        created_at: ts(row, 6)?,
        judged_at,
        drafts: Vec::new(),
    })
}

fn draft_row(row: &Row<'_>) -> rusqlite::Result<TrialDraft> {
    let example_ids: String = row.get(2)?;
    let example_ids = example_ids
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<WritingSampleId>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(corrupt("example id"))?;
    let rating: Option<u8> = row.get(7)?;
    let judgment = match rating {
        None => None,
        Some(rating) => Some(ArmJudgment {
            rating,
            best: row.get::<_, Option<bool>>(8)?.unwrap_or(false),
            edit: match row.get::<_, Option<u32>>(9)? {
                Some(words) => Some(EditStats {
                    words,
                    ratio: row.get::<_, f64>(10)? as f32,
                    seconds: row.get(11)?,
                }),
                None => None,
            },
        }),
    };
    Ok(TrialDraft {
        arm: row.get::<_, String>(0)?.parse().map_err(corrupt("arm"))?,
        text: row.get(1)?,
        example_ids,
        screening: Screening {
            profile_distance: row.get::<_, Option<f64>>(3)?.map(|d| d as f32),
            longest_copy: row.get(4)?,
            copy_share: row.get::<_, f64>(5)? as f32,
            unsupported: row.get(6)?,
            lifted: row.get(12)?,
            rewrites: row.get(13)?,
            off_brief: row.get::<_, f64>(14)? as f32,
            drift_rewrites: row.get(15)?,
            borrowed: row.get::<_, Option<f64>>(16)?.map(|b| b as f32),
        },
        judgment,
    })
}

/// Load a trial's drafts in arm order.
fn with_drafts(conn: &Connection, mut trial: Trial) -> rusqlite::Result<Trial> {
    let mut stmt = conn.prepare_cached(
        "SELECT arm, draft_text, example_ids, profile_distance, longest_copy, copy_share, unsupported,
                rating, best, edit_words, edit_ratio, edit_seconds, lifted, rewrites,
                off_brief, drift_rewrites, borrowed
         FROM style_trial_drafts WHERE trial_id = ?1 ORDER BY arm",
    )?;
    trial.drafts = stmt
        .query_map([trial.id.to_string()], draft_row)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(trial)
}

impl StyleEvalRepository for Library {
    fn set_test_case(&self, case: &TestCase) -> Result<bool, RepoError> {
        let b = &case.brief;
        self.conn()
            .execute(
                "INSERT INTO style_test_cases
                     (sample_id, topic, key_points, language, brief_source, created_at_ms, created_at_offset_min)
                 SELECT id, ?2, ?3, ?4, ?5, ?6, ?7 FROM writing_samples WHERE id = ?1
                 ON CONFLICT (sample_id) DO UPDATE SET
                     topic = excluded.topic, key_points = excluded.key_points, language = excluded.language,
                     brief_source = excluded.brief_source, created_at_ms = excluded.created_at_ms,
                     created_at_offset_min = excluded.created_at_offset_min",
                params![
                    case.sample_id.to_string(),
                    b.topic(),
                    b.key_points().join("\n"),
                    b.language().map(|l| l.code()),
                    case.source.code(),
                    case.created_at.unix_ms(),
                    case.created_at.offset_minutes(),
                ],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn remove_test_case(&self, sample: WritingSampleId) -> Result<bool, RepoError> {
        self.conn()
            .execute(
                "DELETE FROM style_test_cases WHERE sample_id = ?1",
                [sample.to_string()],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn get_test_case(&self, sample: WritingSampleId) -> Result<Option<TestCase>, RepoError> {
        self.conn()
            .query_row(
                "SELECT sample_id, topic, key_points, language, brief_source, created_at_ms, created_at_offset_min
                 FROM style_test_cases WHERE sample_id = ?1",
                [sample.to_string()],
                case_row,
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn list_test_cases(&self, label: StyleLabel) -> Result<Vec<TestCase>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<TestCase>> {
            let mut stmt = conn.prepare(
                "SELECT c.sample_id, c.topic, c.key_points, c.language, c.brief_source,
                        c.created_at_ms, c.created_at_offset_min
                 FROM style_test_cases c JOIN writing_samples w ON w.id = c.sample_id
                 WHERE w.style_label = ?1
                 ORDER BY c.created_at_ms, c.sample_id",
            )?;
            stmt.query_map([label.code()], case_row)?.collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn save_trial(&self, t: &Trial) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            tx.execute(
                &format!("INSERT INTO style_trials ({TRIAL_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
                params![
                    t.id.to_string(),
                    t.sample_id.to_string(),
                    t.label.code(),
                    t.model_id,
                    t.seed,
                    t.order.code(),
                    t.created_at.unix_ms(),
                    t.created_at.offset_minutes(),
                    t.judged_at.map(|j| j.unix_ms()),
                    t.judged_at.map(|j| j.offset_minutes()),
                ],
            )?;
            for d in &t.drafts {
                let ids: Vec<String> = d.example_ids.iter().map(ToString::to_string).collect();
                let j = d.judgment;
                tx.execute(
                    "INSERT INTO style_trial_drafts
                         (trial_id, arm, draft_text, example_ids, profile_distance, longest_copy, copy_share,
                          unsupported, rating, best, edit_words, edit_ratio, edit_seconds, lifted, rewrites,
                          off_brief, drift_rewrites, borrowed)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                    params![
                        t.id.to_string(),
                        d.arm.code(),
                        d.text,
                        ids.join(","),
                        d.screening.profile_distance.map(f64::from),
                        d.screening.longest_copy,
                        f64::from(d.screening.copy_share),
                        d.screening.unsupported,
                        j.map(|j| j.rating),
                        j.map(|j| j.best),
                        j.and_then(|j| j.edit).map(|e| e.words),
                        j.and_then(|j| j.edit).map(|e| f64::from(e.ratio)),
                        j.and_then(|j| j.edit).map(|e| e.seconds),
                        d.screening.lifted,
                        d.screening.rewrites,
                        f64::from(d.screening.off_brief),
                        d.screening.drift_rewrites,
                        d.screening.borrowed.map(f64::from),
                    ],
                )?;
            }
            tx.commit()
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn get_trial(&self, id: TrialId) -> Result<Option<Trial>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Option<Trial>> {
            let trial = conn
                .query_row(
                    &format!("SELECT {TRIAL_COLUMNS} FROM style_trials WHERE id = ?1"),
                    [id.to_string()],
                    trial_row,
                )
                .optional()?;
            trial.map(|t| with_drafts(&conn, t)).transpose()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn list_trials(&self, label: StyleLabel) -> Result<Vec<Trial>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<Trial>> {
            let mut stmt = conn.prepare(&format!(
                "SELECT {TRIAL_COLUMNS} FROM style_trials WHERE style_label = ?1
                 ORDER BY created_at_ms DESC, id DESC"
            ))?;
            let trials: Vec<Trial> = stmt
                .query_map([label.code()], trial_row)?
                .collect::<rusqlite::Result<_>>()?;
            trials.into_iter().map(|t| with_drafts(&conn, t)).collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn record_judgment(
        &self,
        id: TrialId,
        judgments: &[(Arm, ArmJudgment)],
        at: Timestamp,
    ) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            let updated = tx.execute(
                "UPDATE style_trials SET judged_at_ms = ?2, judged_at_offset_min = ?3
                 WHERE id = ?1 AND judged_at_ms IS NULL",
                params![id.to_string(), at.unix_ms(), at.offset_minutes()],
            )?;
            if updated == 0 {
                return Ok(false);
            }
            // Erase every draft text, judged arm or not.
            tx.execute(
                "UPDATE style_trial_drafts SET draft_text = NULL WHERE trial_id = ?1",
                [id.to_string()],
            )?;
            for (arm, j) in judgments {
                tx.execute(
                    "UPDATE style_trial_drafts
                     SET rating = ?3, best = ?4, edit_words = ?5, edit_ratio = ?6, edit_seconds = ?7
                     WHERE trial_id = ?1 AND arm = ?2",
                    params![
                        id.to_string(),
                        arm.code(),
                        j.rating,
                        j.best,
                        j.edit.map(|e| e.words),
                        j.edit.map(|e| f64::from(e.ratio)),
                        j.edit.map(|e| e.seconds),
                    ],
                )?;
            }
            tx.commit()?;
            Ok(true)
        };
        let recorded = write().map_err(|e| self.repo_error(e))?;
        if recorded {
            // Overwrite the freed draft text (secure_delete) and empty the WAL.
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .map_err(|e| self.repo_error(e))?;
        }
        Ok(recorded)
    }
}
