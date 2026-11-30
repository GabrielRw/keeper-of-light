//! `StyleRepository` on the encrypted library (migration 0006, ADR 0006).

use pai_application::ports::{
    JournalRepository, LabelFilter, RepoError, SampleCounts, SampleFilter, StyleRepository,
    WritingSampleRecord, WritingSampleSummary,
};
use pai_domain::ids::{SourceId, WritingProfileId, WritingSampleId};
use pai_domain::privacy::{Authorship, PrivacyScope};
use pai_domain::search::ScopeFilter;
use pai_domain::source::ContentHash;
use pai_domain::style::{ImportedSample, SampleOrigin, StyleLabel, WritingProfile, WritingSample, preview};
use pai_domain::style_profile::{ObservationKey, ObservationOverride};
use pai_domain::time::Timestamp;
use rusqlite::{OptionalExtension, Row, params};

use crate::Library;
use crate::journal::{corrupt, erase_source, purge_erased};
use crate::keywords::scopes_json;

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

/// Style-eligible samples of one context (`?1`) in one profile (`?3`):
/// written by the owner, or bundled demo writing (only ever stored in its
/// read-only demo profile, ADR 0012). Keep in step with
/// `WritingSample::is_style_eligible`.
const ELIGIBLE_AUTHOR: &str = "(src.author = 'user' OR w.origin_kind = 'demo')";
const ELIGIBLE: &str =
    "(src.author = 'user' OR w.origin_kind = 'demo') AND w.style_label = ?1 AND w.profile_id = ?3";

/// Authorship, scope and hash come from `sources`, their single home. The
/// last column is the text, or the start of it for lists.
const SELECT_SAMPLE: &str = "
    SELECT w.id, w.source_id, s.id, w.title, w.origin_kind, w.origin_path,
           w.written_at_ms, w.written_at_offset_min, src.imported_at_ms, src.imported_at_offset_min,
           src.content_hash, src.author, w.style_label, src.scope, length(s.text), {TEXT}, w.profile_id
    FROM writing_samples w
    JOIN sources src ON src.id = w.source_id
    JOIN source_segments s ON s.source_id = w.source_id AND s.segment_index = 0";

/// Enough raw text for a [`preview`] in lists, without loading whole essays.
const PREVIEW_SOURCE_CHARS: u32 = 2_000;

fn select(text: &str) -> String {
    SELECT_SAMPLE.replace("{TEXT}", text)
}

fn sample_row(row: &Row<'_>) -> rusqlite::Result<(WritingSample, u32, String)> {
    let text = |i: usize| row.get::<_, String>(i);
    let written_at = match (row.get::<_, Option<i64>>(6)?, row.get::<_, Option<i16>>(7)?) {
        (Some(ms), Some(offset)) => Some(Timestamp::new(ms, offset).map_err(corrupt("timestamp"))?),
        _ => None,
    };
    let sample = WritingSample {
        id: text(0)?.parse().map_err(corrupt("sample id"))?,
        profile: text(16)?.parse().map_err(corrupt("profile id"))?,
        source_id: text(1)?.parse().map_err(corrupt("source id"))?,
        segment_id: text(2)?.parse().map_err(corrupt("segment id"))?,
        title: text(3)?,
        origin: SampleOrigin::from_parts(&text(4)?, row.get(5)?).map_err(corrupt("sample origin"))?,
        written_at,
        imported_at: Timestamp::new(row.get(8)?, row.get(9)?).map_err(corrupt("timestamp"))?,
        content_hash: ContentHash::from_hex(&text(10)?).map_err(corrupt("content hash"))?,
        authorship: text(11)?.parse().map_err(corrupt("authorship"))?,
        label: row
            .get::<_, Option<String>>(12)?
            .map(|l| l.parse())
            .transpose()
            .map_err(corrupt("style label"))?,
        scope: text(13)?.parse().map_err(corrupt("scope"))?,
    };
    Ok((sample, row.get(14)?, text(15)?))
}

impl Library {
    fn sample_source(&self, id: WritingSampleId) -> Result<Option<SourceId>, RepoError> {
        self.conn()
            .query_row(
                "SELECT source_id FROM writing_samples WHERE id = ?1",
                [id.to_string()],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| self.repo_error(e))?
            .map(|s| {
                s.parse()
                    .map_err(|_| RepoError::Corrupt("stored source id is not valid".into()))
            })
            .transpose()
    }
}

impl StyleRepository for Library {
    fn save_sample(&self, i: &ImportedSample) -> Result<(), RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<Result<(), &'static str>> {
            let tx = conn.transaction()?;
            let duplicate = tx
                .query_row(
                    "SELECT 1 FROM writing_samples w JOIN sources src ON src.id = w.source_id
                     WHERE src.content_hash = ?1",
                    [i.sample.content_hash.as_hex()],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if duplicate {
                return Ok(Err("the same text is already a writing sample"));
            }
            let profile_exists = tx
                .query_row(
                    "SELECT 1 FROM writing_profiles WHERE id = ?1",
                    [i.sample.profile.to_string()],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if !profile_exists {
                return Ok(Err("that writing profile does not exist"));
            }
            tx.execute(
                "INSERT INTO sources (id, kind, content_hash, imported_at_ms, imported_at_offset_min,
                                      author, processing_status, scope)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    i.source.id.to_string(),
                    i.source.kind.code(),
                    i.source.content_hash.as_hex(),
                    i.source.imported_at.unix_ms(),
                    i.source.imported_at.offset_minutes(),
                    i.source.author.code(),
                    i.source.processing_status.code(),
                    i.source.scope.code(),
                ],
            )?;
            tx.execute(
                "INSERT INTO source_segments (id, source_id, segment_index, text, actual_author)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    i.segment.id.to_string(),
                    i.segment.source_id.to_string(),
                    i.segment.index,
                    i.segment.text,
                    i.segment.actual_author.code(),
                ],
            )?;
            let s = &i.sample;
            tx.execute(
                "INSERT INTO writing_samples (id, source_id, title, origin_kind, origin_path,
                                              written_at_ms, written_at_offset_min, style_label, profile_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    s.id.to_string(),
                    s.source_id.to_string(),
                    s.title,
                    s.origin.kind_code(),
                    s.origin.path(),
                    s.written_at.map(|t| t.unix_ms()),
                    s.written_at.map(|t| t.offset_minutes()),
                    s.label.map(StyleLabel::code),
                    s.profile.to_string(),
                ],
            )?;
            tx.commit()?;
            Ok(Ok(()))
        };
        match write() {
            Ok(Ok(())) => Ok(()),
            Ok(Err(why)) => Err(RepoError::Conflict(why.into())),
            Err(e) => Err(self.repo_error(e)),
        }
    }

    fn sample_with_hash(&self, hash: &ContentHash) -> Result<Option<WritingSampleId>, RepoError> {
        self.conn()
            .query_row(
                "SELECT w.id FROM writing_samples w JOIN sources src ON src.id = w.source_id
                 WHERE src.content_hash = ?1",
                [hash.as_hex()],
                |row| row.get::<_, String>(0)?.parse().map_err(corrupt("sample id")),
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn get_sample(&self, id: WritingSampleId) -> Result<Option<WritingSampleRecord>, RepoError> {
        self.conn()
            .query_row(
                &format!("{} WHERE w.id = ?1", select("s.text")),
                [id.to_string()],
                |row| sample_row(row).map(|(sample, _, text)| WritingSampleRecord { sample, text }),
            )
            .optional()
            .map_err(|e| self.repo_error(e))
    }

    fn list_samples(
        &self,
        filter: &SampleFilter,
        limit: u32,
    ) -> Result<Vec<WritingSampleSummary>, RepoError> {
        let label = match filter.label {
            LabelFilter::Any => "any",
            LabelFilter::Unlabelled => "none",
            LabelFilter::Is(l) => l.code(),
        };
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<WritingSampleSummary>> {
            let mut stmt = conn.prepare(&format!(
                "{} WHERE (?1 IS NULL OR src.author = ?1)
                   AND (?2 = 'any' OR (?2 = 'none' AND w.style_label IS NULL) OR w.style_label = ?2)
                   AND (?4 IS NULL OR w.profile_id = ?4)
                 ORDER BY src.imported_at_ms DESC, w.title, w.id
                 LIMIT ?3",
                select(&format!("substr(s.text, 1, {PREVIEW_SOURCE_CHARS})"))
            ))?;
            stmt.query_map(
                params![
                    filter.authorship.map(Authorship::code),
                    label,
                    limit,
                    filter.profile.map(|p| p.to_string())
                ],
                |row| {
                    sample_row(row).map(|(sample, char_count, start)| WritingSampleSummary {
                        sample,
                        preview: preview(&start),
                        char_count,
                    })
                },
            )?
            .collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn sample_counts(&self, profile: Option<WritingProfileId>) -> Result<SampleCounts, RepoError> {
        self.conn()
            .query_row(
                &format!(
                    "SELECT count(*),
                        coalesce(sum(src.author = 'unknown'), 0),
                        coalesce(sum({ELIGIBLE_AUTHOR}), 0)
                 FROM writing_samples w JOIN sources src ON src.id = w.source_id
                 WHERE ?1 IS NULL OR w.profile_id = ?1"
                ),
                [profile.map(|p| p.to_string())],
                |row| {
                    Ok(SampleCounts {
                        total: row.get(0)?,
                        needs_review: row.get(1)?,
                        style_eligible: row.get(2)?,
                    })
                },
            )
            .map_err(|e| self.repo_error(e))
    }

    fn set_sample_authorship(&self, id: WritingSampleId, authorship: Authorship) -> Result<bool, RepoError> {
        let mut conn = self.conn();
        let mut write = || -> rusqlite::Result<bool> {
            let tx = conn.transaction()?;
            let source = "(SELECT source_id FROM writing_samples WHERE id = ?2)";
            let changed = tx.execute(
                &format!("UPDATE sources SET author = ?1 WHERE id = {source}"),
                params![authorship.code(), id.to_string()],
            )? > 0;
            tx.execute(
                &format!("UPDATE source_segments SET actual_author = ?1 WHERE source_id = {source}"),
                params![authorship.code(), id.to_string()],
            )?;
            tx.commit()?;
            Ok(changed)
        };
        write().map_err(|e| self.repo_error(e))
    }

    fn set_sample_label(&self, id: WritingSampleId, label: Option<StyleLabel>) -> Result<bool, RepoError> {
        self.conn()
            .execute(
                "UPDATE writing_samples SET style_label = ?1 WHERE id = ?2",
                params![label.map(StyleLabel::code), id.to_string()],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn set_sample_scope(&self, id: WritingSampleId, scope: PrivacyScope) -> Result<bool, RepoError> {
        self.conn()
            .execute(
                "UPDATE sources SET scope = ?1
                 WHERE id = (SELECT source_id FROM writing_samples WHERE id = ?2)",
                params![scope.code(), id.to_string()],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn eligible_samples(
        &self,
        profile: WritingProfileId,
        label: StyleLabel,
        scopes: &ScopeFilter,
    ) -> Result<Vec<WritingSampleRecord>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<WritingSampleRecord>> {
            let mut stmt = conn.prepare(&format!(
                "{} WHERE {ELIGIBLE} AND src.scope IN (SELECT value FROM json_each(?2))
                   AND w.id NOT IN (SELECT sample_id FROM style_test_cases)
                 ORDER BY src.imported_at_ms, w.id",
                select("s.text")
            ))?;
            stmt.query_map(
                params![label.code(), scopes_json(scopes), profile.to_string()],
                |row| sample_row(row).map(|(sample, _, text)| WritingSampleRecord { sample, text }),
            )?
            .collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn sample_vectors(
        &self,
        model_id: &str,
        profile: WritingProfileId,
        label: StyleLabel,
    ) -> Result<Vec<(WritingSampleId, Vec<f32>)>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<(WritingSampleId, Vec<f32>)>> {
            let mut stmt = conn.prepare(&format!(
                "SELECT v.sample_id, v.vector FROM sample_vectors v
                 JOIN writing_samples w ON w.id = v.sample_id
                 JOIN sources src ON src.id = w.source_id
                 WHERE {ELIGIBLE} AND v.model_id = ?2
                 ORDER BY v.sample_id"
            ))?;
            stmt.query_map(params![label.code(), model_id, profile.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?.parse().map_err(corrupt("sample id"))?,
                    from_blob(&row.get::<_, Vec<u8>>(1)?),
                ))
            })?
            .collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn set_sample_vector(
        &self,
        id: WritingSampleId,
        model_id: &str,
        vector: &[f32],
    ) -> Result<bool, RepoError> {
        self.conn()
            .execute(
                "INSERT INTO sample_vectors (sample_id, model_id, vector)
                 SELECT id, ?2, ?3 FROM writing_samples WHERE id = ?1
                 ON CONFLICT (sample_id) DO UPDATE SET model_id = excluded.model_id, vector = excluded.vector",
                params![id.to_string(), model_id, to_blob(vector)],
            )
            .map(|n| n > 0)
            .map_err(|e| self.repo_error(e))
    }

    fn list_profiles(&self) -> Result<Vec<(WritingProfile, u32)>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<(WritingProfile, u32)>> {
            let mut stmt = conn.prepare(
                "SELECT p.id, p.name, p.created_at_ms,
                        (SELECT count(*) FROM writing_samples w WHERE w.profile_id = p.id),
                        p.demo_key
                 FROM writing_profiles p
                 ORDER BY p.created_at_ms, p.name",
            )?;
            stmt.query_map([], |row| {
                Ok((
                    WritingProfile {
                        id: row.get::<_, String>(0)?.parse().map_err(corrupt("profile id"))?,
                        name: row.get(1)?,
                        created_at: Timestamp::new(row.get(2)?, 0).map_err(corrupt("timestamp"))?,
                        demo_key: row.get(4)?,
                    },
                    row.get(3)?,
                ))
            })?
            .collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn create_profile(&self, p: &WritingProfile) -> Result<(), RepoError> {
        let conn = self.conn();
        let taken = conn
            .query_row(
                "SELECT 1 FROM writing_profiles
                 WHERE id = ?1 OR name = ?2 COLLATE NOCASE OR (?3 IS NOT NULL AND demo_key = ?3)",
                params![p.id.to_string(), p.name, p.demo_key],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| self.repo_error(e))?
            .is_some();
        if taken {
            return Err(RepoError::Conflict(
                "a profile with this name already exists".into(),
            ));
        }
        conn.execute(
            "INSERT INTO writing_profiles (id, name, created_at_ms, demo_key) VALUES (?1, ?2, ?3, ?4)",
            params![p.id.to_string(), p.name, p.created_at.unix_ms(), p.demo_key],
        )
        .map(|_| ())
        .map_err(|e| self.repo_error(e))
    }

    fn observation_overrides(
        &self,
        label: StyleLabel,
    ) -> Result<Vec<(ObservationKey, ObservationOverride)>, RepoError> {
        let conn = self.conn();
        let query = || -> rusqlite::Result<Vec<(ObservationKey, ObservationOverride)>> {
            let mut stmt = conn.prepare(
                "SELECT observation_key, action, corrected_text FROM style_observation_overrides
                 WHERE style_label = ?1 ORDER BY observation_key",
            )?;
            stmt.query_map([label.code()], |row| {
                let key: ObservationKey = row
                    .get::<_, String>(0)?
                    .parse()
                    .map_err(corrupt("observation key"))?;
                let value = match (
                    row.get::<_, String>(1)?.as_str(),
                    row.get::<_, Option<String>>(2)?,
                ) {
                    ("hidden", _) => ObservationOverride::Hidden,
                    (_, Some(text)) => ObservationOverride::Corrected(text),
                    (other, None) => {
                        return Err(corrupt("override")(pai_domain::DomainError::UnknownValue {
                            kind: "override action",
                            value: other.to_owned(),
                        }));
                    }
                };
                Ok((key, value))
            })?
            .collect()
        };
        query().map_err(|e| self.repo_error(e))
    }

    fn set_observation_override(
        &self,
        label: StyleLabel,
        key: &ObservationKey,
        value: Option<&ObservationOverride>,
        at: Timestamp,
    ) -> Result<(), RepoError> {
        let conn = self.conn();
        let result = match value {
            None => conn.execute(
                "DELETE FROM style_observation_overrides WHERE style_label = ?1 AND observation_key = ?2",
                params![label.code(), key.as_str()],
            ),
            Some(v) => {
                let (action, text) = match v {
                    ObservationOverride::Hidden => ("hidden", None),
                    ObservationOverride::Corrected(t) => ("corrected", Some(t.as_str())),
                };
                conn.execute(
                    "INSERT INTO style_observation_overrides
                         (style_label, observation_key, action, corrected_text, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (style_label, observation_key) DO UPDATE SET
                         action = excluded.action, corrected_text = excluded.corrected_text,
                         updated_at_ms = excluded.updated_at_ms",
                    params![label.code(), key.as_str(), action, text, at.unix_ms()],
                )
            }
        };
        result.map(|_| ()).map_err(|e| self.repo_error(e))
    }

    fn remove_demo_profiles(&self) -> Result<u32, RepoError> {
        let mut conn = self.conn();
        let mut erase = || -> rusqlite::Result<u32> {
            let tx = conn.transaction()?;
            let sources: Vec<String> = tx
                .prepare(
                    "SELECT w.source_id FROM writing_samples w
                     JOIN writing_profiles p ON p.id = w.profile_id
                     WHERE p.demo_key IS NOT NULL",
                )?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for source in sources {
                let id: SourceId = source.parse().map_err(corrupt("source id"))?;
                erase_source(&tx, id)?;
            }
            let removed = tx.execute("DELETE FROM writing_profiles WHERE demo_key IS NOT NULL", [])?;
            tx.commit()?;
            Ok(u32::try_from(removed).unwrap_or(u32::MAX))
        };
        let removed = erase().map_err(|e| self.repo_error(e))?;
        if removed > 0 {
            purge_erased(&conn).map_err(|e| self.repo_error(e))?;
        }
        Ok(removed)
    }

    fn delete_sample(&self, id: WritingSampleId) -> Result<bool, RepoError> {
        // The same erase as forgetting a journal entry: one transaction,
        // cascading to the segment and the sample, then secure-delete and a
        // WAL checkpoint.
        match self.sample_source(id)? {
            Some(source) => self.forget_source(source),
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use pai_application::ports::{
        ConsolidationWork, KeywordSearch, LibraryKey, MemoryRepository, SampleFilter, StyleRepository,
    };
    use pai_domain::ids::{SegmentId, SourceId, WritingSampleId};
    use pai_domain::privacy::Authorship;
    use pai_domain::search::{ScopeFilter, SearchQuery};
    use pai_domain::style::{SampleIds, SampleInput, SampleOrigin, import_sample};
    use pai_domain::time::Timestamp;
    use uuid::Uuid;

    use crate::{Library, OpenMode};

    fn open(dir: &std::path::Path) -> Library {
        Library::open(
            &dir.join("l.db"),
            &LibraryKey::from_bytes([7; 32]),
            OpenMode::CreateIfMissing,
        )
        .unwrap()
    }

    fn save(lib: &Library, n: u128, text: &str) -> pai_domain::style::ImportedSample {
        let s = import_sample(
            SampleInput {
                profile: pai_domain::ids::WritingProfileId::DEFAULT,
                origin: SampleOrigin::File {
                    path: format!("{n}.md"),
                },
                title: None,
                text,
                written_at: None,
                authorship: Authorship::User,
                label: None,
            },
            Timestamp::new(1_794_909_600_000, 60).unwrap(),
            SampleIds {
                sample: WritingSampleId::from_uuid(Uuid::from_u128(n * 10 + 1)),
                source: SourceId::from_uuid(Uuid::from_u128(n * 10 + 2)),
                segment: SegmentId::from_uuid(Uuid::from_u128(n * 10 + 3)),
            },
        )
        .unwrap();
        lib.save_sample(&s).unwrap();
        s
    }

    fn count(lib: &Library, sql: &str) -> i64 {
        lib.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn samples_stay_out_of_journal_search_and_consolidation() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = open(tmp.path());
        save(&lib, 1, "Zanzibar est une île magnifique");
        let query = SearchQuery::parse("zanzibar").unwrap();
        let all = ScopeFilter::all();
        assert!(lib.search_keywords(&query, &all, 10).unwrap().is_empty());
        let pending: Vec<ConsolidationWork> = lib.pending_sources("x", 3, 10).unwrap();
        assert!(pending.is_empty());
        assert_eq!(count(&lib, "SELECT count(*) FROM chunks"), 0);
    }

    #[test]
    fn authorship_is_kept_on_source_and_segment() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = open(tmp.path());
        let s = save(&lib, 1, "texte");
        assert!(
            lib.set_sample_authorship(s.sample.id, Authorship::ThirdParty)
                .unwrap()
        );
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM sources src JOIN source_segments s ON s.source_id = src.id
                 WHERE src.author = 'third_party' AND s.actual_author = 'third_party'"
            ),
            1
        );
    }

    #[test]
    fn delete_erases_source_segment_and_sample_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = open(tmp.path());
        let keep = save(&lib, 1, "garde-moi");
        let gone = save(&lib, 2, "efface-moi");
        assert!(lib.delete_sample(gone.sample.id).unwrap());
        for table in ["sources", "source_segments", "writing_samples"] {
            assert_eq!(
                count(&lib, &format!("SELECT count(*) FROM {table}")),
                1,
                "{table}"
            );
        }
        assert_eq!(
            lib.list_samples(&SampleFilter::default(), 10).unwrap()[0]
                .sample
                .id,
            keep.sample.id
        );
    }
}
