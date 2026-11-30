//! Style Studio use cases, first slice (ADR 0006): writing samples.
//!
//! - [`ImportWritingSamples`]: pasted text or plain-text/Markdown files.
//! - [`ListWritingSamples`], [`GetWritingSample`]: browse and filter.
//! - [`SetSampleAuthorship`], [`SetSampleLabel`]: the owner's review.
//! - [`DeleteWritingSample`]: permanent erase, like forgetting a journal entry.
//!
//! No model is involved. Audit events hold ids and codes, never text, titles
//! or file names.

use pai_domain::DomainError;
use pai_domain::ids::{SegmentId, SourceId, WritingProfileId, WritingSampleId};
use pai_domain::privacy::{Authorship, PrivacyScope};
use pai_domain::style::{
    SampleIds, SampleInput, SampleOrigin, SampleProblem, StyleLabel, WritingProfile, import_sample, preview,
    profile_name,
};
use pai_domain::time::Timestamp;

use crate::AppError;
use crate::ports::{
    AuditEvent, AuditEventSink, AuditOutcome, Clock, IdGenerator, RepoError, SampleCounts, SampleFilter,
    StyleRepository, WritingSampleRecord, WritingSampleSummary,
};

/// Most samples accepted in one import call. The UI sends large folders in
/// batches, so one call never carries megabytes of text.
pub const MAX_IMPORT_BATCH: usize = 100;

/// What the UI shows for one sample (no full text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingSampleView {
    pub id: WritingSampleId,
    pub title: String,
    pub origin: SampleOrigin,
    pub written_at: Option<Timestamp>,
    pub imported_at: Timestamp,
    pub authorship: Authorship,
    pub label: Option<StyleLabel>,
    pub scope: PrivacyScope,
    /// The owner wrote it, so it may be used as their style.
    pub style_eligible: bool,
    pub preview: String,
    pub char_count: u32,
}

impl From<WritingSampleSummary> for WritingSampleView {
    fn from(s: WritingSampleSummary) -> Self {
        Self {
            id: s.sample.id,
            style_eligible: s.sample.is_style_eligible(),
            title: s.sample.title,
            origin: s.sample.origin,
            written_at: s.sample.written_at,
            imported_at: s.sample.imported_at,
            authorship: s.sample.authorship,
            label: s.sample.label,
            scope: s.sample.scope,
            preview: s.preview,
            char_count: s.char_count,
        }
    }
}

pub(crate) fn summarize(r: WritingSampleRecord) -> WritingSampleSummary {
    WritingSampleSummary {
        preview: preview(&r.text),
        char_count: u32::try_from(r.text.chars().count()).unwrap_or(u32::MAX),
        sample: r.sample,
    }
}

/// One sample with its exact text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingSampleDetail {
    pub sample: WritingSampleView,
    pub text: String,
}

impl From<WritingSampleRecord> for WritingSampleDetail {
    fn from(r: WritingSampleRecord) -> Self {
        Self {
            text: r.text.clone(),
            sample: summarize(r).into(),
        }
    }
}

/// The ports the style use cases need, borrowed from the container.
#[derive(Clone, Copy)]
pub struct StyleDeps<'a> {
    pub repo: &'a dyn StyleRepository,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdGenerator,
    pub audit: &'a dyn AuditEventSink,
}

impl StyleDeps<'_> {
    pub(crate) fn audit(&self, operation: &'static str, target: String, ok: bool) {
        let _ = self.audit.record(AuditEvent {
            operation,
            target,
            at: self.clock.now(),
            outcome: if ok {
                AuditOutcome::Succeeded
            } else {
                AuditOutcome::Failed
            },
        });
    }
}

/// One piece of text to import, as read by the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleUpload {
    pub origin: SampleOrigin,
    pub title: Option<String>,
    pub text: String,
    pub written_at: Option<Timestamp>,
}

impl SampleUpload {
    /// How the import report names it: the file path, else the title.
    fn display_name(&self) -> String {
        match (&self.origin, &self.title) {
            (SampleOrigin::File { path }, _) => path.clone(),
            (SampleOrigin::Pasted, Some(title)) if !title.trim().is_empty() => title.trim().to_owned(),
            (SampleOrigin::Pasted, _) => "Pasted text".to_owned(),
            (SampleOrigin::LinkedInPost { .. }, _) => self.short_title("LinkedIn post"),
            (SampleOrigin::LinkedInComment { .. }, _) => self.short_title("LinkedIn comment"),
            (SampleOrigin::Demo { .. }, _) => self.short_title("Demo sample"),
        }
    }

    /// "LinkedIn post: first words…", so a skipped item can be recognised.
    fn short_title(&self, kind: &str) -> String {
        let first: String = self.text.split_whitespace().take(8).collect::<Vec<_>>().join(" ");
        format!("{kind}: {first}…")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Invalid(SampleProblem),
    /// The same text is already in Style Studio.
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedSample {
    /// File path or title, for the owner only (never audited).
    pub name: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportReport {
    pub imported: Vec<WritingSampleView>,
    pub skipped: Vec<SkippedSample>,
}

pub struct ImportWritingSamples<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> ImportWritingSamples<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    /// Import a batch with the authorship and label the owner chose for it.
    ///
    /// Each sample is saved atomically on its own: an invalid or duplicate
    /// one is skipped and reported, the rest are imported. A storage failure
    /// stops the batch (samples saved before it stay).
    pub fn execute(
        &self,
        profile: WritingProfileId,
        uploads: &[SampleUpload],
        authorship: Authorship,
        label: Option<StyleLabel>,
    ) -> Result<ImportReport, AppError> {
        if uploads.len() > MAX_IMPORT_BATCH {
            return Err(DomainError::InvalidSample(SampleProblem::TooManyFiles).into());
        }
        match self
            .deps
            .repo
            .list_profiles()?
            .into_iter()
            .find(|(p, _)| p.id == profile)
        {
            None => return Err(AppError::NotFound),
            // Demo profiles hold only their bundled samples (ADR 0012).
            Some((p, _)) if p.is_demo() => return Err(DomainError::DemoReadOnly.into()),
            Some(_) => {}
        }
        if uploads
            .iter()
            .any(|u| matches!(u.origin, SampleOrigin::Demo { .. }))
        {
            return Err(DomainError::DemoReadOnly.into());
        }
        let mut report = ImportReport::default();
        for upload in uploads {
            let skip = |reason| SkippedSample {
                name: upload.display_name(),
                reason,
            };
            let ids = SampleIds {
                sample: WritingSampleId::from_uuid(self.deps.ids.new_id()),
                source: SourceId::from_uuid(self.deps.ids.new_id()),
                segment: SegmentId::from_uuid(self.deps.ids.new_id()),
            };
            let input = SampleInput {
                profile,
                origin: upload.origin.clone(),
                title: upload.title.as_deref(),
                text: &upload.text,
                written_at: upload.written_at,
                authorship,
                label,
            };
            let imported = match import_sample(input, self.deps.clock.now(), ids) {
                Ok(imported) => imported,
                Err(DomainError::InvalidSample(problem)) => {
                    report.skipped.push(skip(SkipReason::Invalid(problem)));
                    continue;
                }
                Err(other) => return Err(other.into()),
            };
            if self
                .deps
                .repo
                .sample_with_hash(&imported.sample.content_hash)?
                .is_some()
            {
                report.skipped.push(skip(SkipReason::Duplicate));
                continue;
            }
            let saved = self.deps.repo.save_sample(&imported);
            self.deps
                .audit("style.import", imported.sample.id.to_string(), saved.is_ok());
            match saved {
                Ok(()) => report.imported.push(
                    summarize(WritingSampleRecord {
                        sample: imported.sample,
                        text: imported.segment.text,
                    })
                    .into(),
                ),
                // Saved by someone else in the meantime: the same text exists.
                Err(RepoError::Conflict(_)) => report.skipped.push(skip(SkipReason::Duplicate)),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(report)
    }
}

pub struct ListWritingSamples<'a> {
    repo: &'a dyn StyleRepository,
}

impl<'a> ListWritingSamples<'a> {
    /// Hard cap so a huge archive never floods the UI in one call.
    pub const MAX_LIMIT: u32 = 2_000;

    pub fn new(repo: &'a dyn StyleRepository) -> Self {
        Self { repo }
    }

    pub fn execute(&self, filter: &SampleFilter, limit: u32) -> Result<Vec<WritingSampleView>, AppError> {
        Ok(self
            .repo
            .list_samples(filter, limit.clamp(1, Self::MAX_LIMIT))?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Counts of one profile's samples, or of all with `None`.
    pub fn counts(&self, profile: Option<WritingProfileId>) -> Result<SampleCounts, AppError> {
        Ok(self.repo.sample_counts(profile)?)
    }
}

/// A writing profile and how many samples it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingProfileView {
    pub id: WritingProfileId,
    pub name: String,
    pub sample_count: u32,
    /// The demo person's key (ADR 0012); `None` for the owner's profiles.
    pub demo_key: Option<String>,
}

/// The owner's writing profiles, oldest first; "Me" is always there.
pub struct ListWritingProfiles<'a> {
    repo: &'a dyn StyleRepository,
}

impl<'a> ListWritingProfiles<'a> {
    pub fn new(repo: &'a dyn StyleRepository) -> Self {
        Self { repo }
    }

    pub fn execute(&self) -> Result<Vec<WritingProfileView>, AppError> {
        Ok(self
            .repo
            .list_profiles()?
            .into_iter()
            .map(|(p, sample_count)| WritingProfileView {
                id: p.id,
                name: p.name,
                sample_count,
                demo_key: p.demo_key,
            })
            .collect())
    }
}

/// Create a writing profile ("Work"). It starts with no samples.
pub struct CreateWritingProfile<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> CreateWritingProfile<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, name: &str) -> Result<WritingProfileView, AppError> {
        let name = profile_name(name)?;
        let lower = name.to_lowercase();
        if self
            .deps
            .repo
            .list_profiles()?
            .iter()
            .any(|(p, _)| p.name.to_lowercase() == lower)
        {
            return Err(DomainError::ProfileNameTaken.into());
        }
        let profile = WritingProfile {
            id: WritingProfileId::from_uuid(self.deps.ids.new_id()),
            name,
            created_at: self.deps.clock.now(),
            demo_key: None,
        };
        let saved = self.deps.repo.create_profile(&profile);
        // The name is the owner's words: audit the id only.
        self.deps
            .audit("style.create_profile", profile.id.to_string(), saved.is_ok());
        saved?;
        Ok(WritingProfileView {
            id: profile.id,
            name: profile.name,
            sample_count: 0,
            demo_key: None,
        })
    }
}

pub struct GetWritingSample<'a> {
    repo: &'a dyn StyleRepository,
}

impl<'a> GetWritingSample<'a> {
    pub fn new(repo: &'a dyn StyleRepository) -> Self {
        Self { repo }
    }

    pub fn execute(&self, id: WritingSampleId) -> Result<WritingSampleDetail, AppError> {
        self.repo
            .get_sample(id)?
            .map(Into::into)
            .ok_or(AppError::NotFound)
    }
}

/// Demo samples are read-only (ADR 0012).
fn refuse_demo(repo: &dyn StyleRepository, id: WritingSampleId) -> Result<(), AppError> {
    match repo.get_sample(id)? {
        Some(r) if r.sample.is_demo() => Err(DomainError::DemoReadOnly.into()),
        _ => Ok(()),
    }
}

/// The owner says who wrote a sample. Only `User` makes it style-eligible.
pub struct SetSampleAuthorship<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> SetSampleAuthorship<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(
        &self,
        id: WritingSampleId,
        authorship: Authorship,
    ) -> Result<WritingSampleView, AppError> {
        refuse_demo(self.deps.repo, id)?;
        let changed = self.deps.repo.set_sample_authorship(id, authorship)?;
        if !changed {
            return Err(AppError::NotFound);
        }
        self.deps.audit(
            "style.set_authorship",
            format!("{id} -> {}", authorship.code()),
            true,
        );
        // Nothing is derived from samples yet. When example caches or trained
        // artifacts exist, leaving `User` must invalidate them here (ADR 0006).
        GetWritingSample::new(self.deps.repo)
            .execute(id)
            .map(|d| d.sample)
    }
}

pub struct SetSampleLabel<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> SetSampleLabel<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(
        &self,
        id: WritingSampleId,
        label: Option<StyleLabel>,
    ) -> Result<WritingSampleView, AppError> {
        refuse_demo(self.deps.repo, id)?;
        if !self.deps.repo.set_sample_label(id, label)? {
            return Err(AppError::NotFound);
        }
        let code = label.map_or("none", StyleLabel::code);
        self.deps
            .audit("style.set_label", format!("{id} -> {code}"), true);
        GetWritingSample::new(self.deps.repo)
            .execute(id)
            .map(|d| d.sample)
    }
}

/// Permanently erase a sample (owner decision 2026-11-16: no trash). The
/// audit log keeps only the source id, like forgetting a journal entry.
pub struct DeleteWritingSample<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> DeleteWritingSample<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, id: WritingSampleId) -> Result<(), AppError> {
        let record = self.deps.repo.get_sample(id)?.ok_or(AppError::NotFound)?;
        if record.sample.is_demo() {
            // Remove demo people as a whole (ADR 0012).
            return Err(DomainError::DemoReadOnly.into());
        }
        let erased = self.deps.repo.delete_sample(id);
        self.deps.audit(
            "source.forget",
            record.sample.source_id.to_string(),
            matches!(erased, Ok(true)),
        );
        if erased? { Ok(()) } else { Err(AppError::NotFound) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::LabelFilter;
    use crate::testing::{FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds};

    struct World {
        repo: InMemoryLibrary,
        clock: FixedClock,
        ids: SequentialIds,
        audit: RecordingAudit,
    }

    impl World {
        fn new() -> Self {
            Self {
                repo: InMemoryLibrary::default(),
                clock: FixedClock::new(1_794_909_600_000, 60),
                ids: SequentialIds::default(),
                audit: RecordingAudit::default(),
            }
        }
        fn deps(&self) -> StyleDeps<'_> {
            StyleDeps {
                repo: &self.repo,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            }
        }
        fn import(&self, uploads: &[SampleUpload], authorship: Authorship) -> ImportReport {
            ImportWritingSamples::new(self.deps())
                .execute(WritingProfileId::DEFAULT, uploads, authorship, None)
                .unwrap()
        }
    }

    fn pasted(text: &str) -> SampleUpload {
        SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: text.into(),
            written_at: None,
        }
    }

    fn file(path: &str, text: &str) -> SampleUpload {
        SampleUpload {
            origin: SampleOrigin::File { path: path.into() },
            title: None,
            text: text.into(),
            written_at: None,
        }
    }

    #[test]
    fn import_saves_valid_files_and_reports_the_rest() {
        let w = World::new();
        let report = w.import(
            &[
                file("posts/launch.md", "On a livré la v2."),
                file("posts/empty.md", "   "),
                file("photo.jpg", "binary"),
                file("posts/copy.md", "On a livré la v2."),
                file("notes.txt", "Salut, ça va ?"),
            ],
            Authorship::User,
        );
        let titles: Vec<_> = report.imported.iter().map(|v| v.title.as_str()).collect();
        assert_eq!(titles, ["launch", "notes"]);
        assert!(report.imported.iter().all(|v| v.style_eligible));
        assert!(
            report
                .imported
                .iter()
                .all(|v| v.scope == PrivacyScope::PrivateOnly)
        );
        let skipped: Vec<_> = report
            .skipped
            .iter()
            .map(|s| (s.name.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            [
                ("posts/empty.md", SkipReason::Invalid(SampleProblem::Empty)),
                (
                    "photo.jpg",
                    SkipReason::Invalid(SampleProblem::UnsupportedFileType)
                ),
                ("posts/copy.md", SkipReason::Duplicate),
            ]
        );

        // Re-importing the same folder imports nothing new.
        let again = w.import(&[file("posts/launch.md", "On a livré la v2.")], Authorship::User);
        assert!(again.imported.is_empty());
        assert_eq!(again.skipped[0].reason, SkipReason::Duplicate);

        let events = w.audit.events();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.operation == "style.import"));
        assert!(
            events
                .iter()
                .all(|e| !e.target.contains("launch") && !e.target.contains("livré")),
            "audit must hold ids only"
        );
    }

    #[test]
    fn import_rejects_oversized_batches() {
        let w = World::new();
        let many: Vec<_> = (0..=MAX_IMPORT_BATCH)
            .map(|i| file(&format!("{i}.txt"), &format!("text {i}")))
            .collect();
        assert_eq!(
            ImportWritingSamples::new(w.deps()).execute(
                WritingProfileId::DEFAULT,
                &many,
                Authorship::User,
                None
            ),
            Err(AppError::InvalidInput(DomainError::InvalidSample(
                SampleProblem::TooManyFiles
            )))
        );
        assert_eq!(w.repo.sample_counts(None).unwrap().total, 0);
    }

    #[test]
    fn pasted_text_takes_the_given_title_and_label() {
        let w = World::new();
        let pasted = SampleUpload {
            origin: SampleOrigin::Pasted,
            title: Some("Réponse à Léa".into()),
            text: "Haha oui carrément, on se voit demain".into(),
            written_at: None,
        };
        let report = ImportWritingSamples::new(w.deps())
            .execute(
                WritingProfileId::DEFAULT,
                &[pasted],
                Authorship::Unknown,
                Some(StyleLabel::TextMessages),
            )
            .unwrap();
        let v = &report.imported[0];
        assert_eq!(v.title, "Réponse à Léa");
        assert_eq!(v.label, Some(StyleLabel::TextMessages));
        assert!(!v.style_eligible, "unknown authorship is not the owner's style");
        assert_eq!(v.char_count, 37);
    }

    #[test]
    fn owner_review_changes_authorship_and_label() {
        let w = World::new();
        let id = w.import(&[file("a.md", "texte")], Authorship::Unknown).imported[0].id;

        let v = SetSampleAuthorship::new(w.deps())
            .execute(id, Authorship::User)
            .unwrap();
        assert!(v.style_eligible);
        let v = SetSampleLabel::new(w.deps())
            .execute(id, Some(StyleLabel::Essays))
            .unwrap();
        assert_eq!(v.label, Some(StyleLabel::Essays));
        let v = SetSampleAuthorship::new(w.deps())
            .execute(id, Authorship::ThirdParty)
            .unwrap();
        assert!(!v.style_eligible);

        let ops: Vec<_> = w.audit.events().iter().map(|e| e.operation).collect();
        assert_eq!(
            ops,
            [
                "style.import",
                "style.set_authorship",
                "style.set_label",
                "style.set_authorship"
            ]
        );
        assert_eq!(w.audit.events()[2].target, format!("{id} -> essays"));

        let unknown = WritingSampleId::from_uuid(uuid::Uuid::from_u128(999));
        assert_eq!(
            SetSampleAuthorship::new(w.deps()).execute(unknown, Authorship::User),
            Err(AppError::NotFound)
        );
        assert_eq!(
            SetSampleLabel::new(w.deps()).execute(unknown, None),
            Err(AppError::NotFound)
        );
    }

    #[test]
    fn list_filters_and_get_returns_exact_text() {
        let w = World::new();
        let mine = w
            .import(&[file("mine.md", "  à moi\n")], Authorship::User)
            .imported[0]
            .id;
        w.import(&[file("theirs.md", "à eux")], Authorship::ThirdParty);

        let list = ListWritingSamples::new(&w.repo);
        let only_mine = list
            .execute(
                &SampleFilter {
                    profile: None,
                    authorship: Some(Authorship::User),
                    label: LabelFilter::Any,
                },
                0,
            )
            .unwrap();
        assert_eq!(only_mine.iter().map(|v| v.id).collect::<Vec<_>>(), [mine]);
        assert_eq!(list.execute(&SampleFilter::default(), 50).unwrap().len(), 2);
        assert_eq!(
            list.counts(None).unwrap(),
            SampleCounts {
                total: 2,
                needs_review: 0,
                style_eligible: 1
            }
        );
        assert_eq!(
            GetWritingSample::new(&w.repo).execute(mine).unwrap().text,
            "  à moi\n"
        );
    }

    #[test]
    fn delete_erases_and_audits_only_the_source_id() {
        let w = World::new();
        let v = w
            .import(&[file("secret.md", "très intime")], Authorship::User)
            .imported[0]
            .clone();
        DeleteWritingSample::new(w.deps()).execute(v.id).unwrap();
        assert_eq!(
            GetWritingSample::new(&w.repo).execute(v.id),
            Err(AppError::NotFound)
        );
        let last = w.audit.events().last().unwrap().clone();
        assert_eq!(last.operation, "source.forget");
        assert_eq!(last.outcome, AuditOutcome::Succeeded);
        assert!(!last.target.contains("secret") && !last.target.contains("intime"));
        assert_eq!(
            DeleteWritingSample::new(w.deps()).execute(v.id),
            Err(AppError::NotFound)
        );
        // The same text can be imported again after deletion.
        assert_eq!(
            w.import(&[file("secret.md", "très intime")], Authorship::User)
                .imported
                .len(),
            1
        );
    }

    #[test]
    fn the_in_memory_fake_honours_the_style_contract() {
        crate::testing::contract::style_repository(InMemoryLibrary::default);
    }

    #[test]
    fn profiles_keep_their_own_samples_and_names_are_unique() {
        let w = World::new();
        let deps = w.deps();
        let names = |w: &World| {
            ListWritingProfiles::new(&w.repo)
                .execute()
                .unwrap()
                .into_iter()
                .map(|p| (p.name, p.sample_count))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&w), [("Me".to_string(), 0)], "every library starts with Me");

        let work = CreateWritingProfile::new(deps).execute("  Work ").unwrap();
        assert_eq!(work.name, "Work");
        assert_eq!(
            CreateWritingProfile::new(deps).execute("work"),
            Err(AppError::InvalidInput(DomainError::ProfileNameTaken))
        );
        assert!(matches!(
            CreateWritingProfile::new(deps).execute("   "),
            Err(AppError::InvalidInput(DomainError::InvalidProfileName { .. }))
        ));

        ImportWritingSamples::new(deps)
            .execute(
                work.id,
                &[pasted("Pour le boulot.")],
                Authorship::User,
                Some(StyleLabel::Professional),
            )
            .unwrap();
        ImportWritingSamples::new(deps)
            .execute(
                WritingProfileId::DEFAULT,
                &[pasted("Pour moi.")],
                Authorship::User,
                Some(StyleLabel::Professional),
            )
            .unwrap();
        assert_eq!(names(&w), [("Me".to_string(), 1), ("Work".to_string(), 1)]);
        let list = ListWritingSamples::new(&w.repo);
        assert_eq!(list.counts(Some(work.id)).unwrap().total, 1);
        assert_eq!(list.counts(None).unwrap().total, 2);
        let only_work = list
            .execute(
                &SampleFilter {
                    profile: Some(work.id),
                    ..SampleFilter::default()
                },
                10,
            )
            .unwrap();
        assert_eq!(only_work.len(), 1);
        assert_eq!(only_work[0].title, "Pour le boulot.");

        // An unknown profile takes nothing.
        let ghost = WritingProfileId::from_uuid(uuid::Uuid::from_u128(77));
        assert_eq!(
            ImportWritingSamples::new(deps).execute(ghost, &[pasted("x")], Authorship::User, None),
            Err(AppError::NotFound)
        );
        // Names are the owner's words: the audit holds ids only.
        assert!(w.audit.events().iter().all(|e| !e.target.contains("Work")));
    }
}
