//! Demo profiles (ADR 0012): bundled, read-only writing profiles of
//! public-domain authors, so a new owner can try the styles before adding
//! their own writing.
//!
//! - [`AddDemoProfiles`] adds each person of the seed as a profile with its
//!   samples. It is idempotent: a person already added only gets the samples
//!   it is missing.
//! - [`RemoveDemoProfiles`] permanently erases every demo profile and sample.
//!
//! Demo samples are sources like any other sample (ADR 0006 §1), so they are
//! never indexed for journal search, memory or answers. They have authorship
//! `third_party`, origin `demo` and scope Public. They count as style only
//! inside their own demo profile, which accepts no other sample.

use pai_domain::DomainError;
use pai_domain::ids::{SegmentId, SourceId, WritingProfileId, WritingSampleId};
use pai_domain::privacy::Authorship;
use pai_domain::style::{SampleIds, SampleInput, SampleOrigin, StyleLabel, WritingProfile, import_sample};

use crate::AppError;
use crate::ports::{RepoError, SampleFilter};
use crate::style::StyleDeps;

/// One bundled sample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoSample {
    pub label: StyleLabel,
    pub title: String,
    pub text: String,
    /// The public page it was taken from.
    pub source: String,
}

/// One demo person, as bundled with the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoPerson {
    /// Stable key (`franklin`). Never change a released key.
    pub key: String,
    /// Profile name ("Benjamin Franklin").
    pub name: String,
    /// One line on who they were and what the samples show.
    pub about: String,
    /// The credit line shown with the profile.
    pub credit: String,
    /// "Public domain", "CC BY 4.0"…
    pub licence: String,
    pub samples: Vec<DemoSample>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DemoReport {
    /// Profiles created by this call.
    pub profiles_added: u32,
    /// Samples created by this call.
    pub samples_added: u32,
    /// People not added because the owner already has a profile with the
    /// same name (and with the "(demo)" name too).
    pub skipped_people: Vec<String>,
}

pub struct AddDemoProfiles<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> AddDemoProfiles<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    pub fn execute(&self, people: &[DemoPerson]) -> Result<DemoReport, AppError> {
        let mut report = DemoReport::default();
        for person in people {
            let existing = self
                .deps
                .repo
                .list_profiles()?
                .into_iter()
                .find(|(p, _)| p.demo_key.as_deref() == Some(person.key.as_str()))
                .map(|(p, _)| p.id);
            let profile = match existing {
                Some(id) => id,
                None => match self.create(person)? {
                    Some(id) => {
                        report.profiles_added += 1;
                        id
                    }
                    None => {
                        report.skipped_people.push(person.name.clone());
                        continue;
                    }
                },
            };
            report.samples_added += self.fill(profile, person)?;
        }
        Ok(report)
    }

    /// Create the person's profile, under "Name (demo)" if the owner already
    /// uses the name. `None` if both names are taken.
    fn create(&self, person: &DemoPerson) -> Result<Option<WritingProfileId>, AppError> {
        for name in [person.name.clone(), format!("{} (demo)", person.name)] {
            let profile = WritingProfile {
                id: WritingProfileId::from_uuid(self.deps.ids.new_id()),
                name: pai_domain::style::profile_name(&name)?,
                created_at: self.deps.clock.now(),
                demo_key: Some(person.key.clone()),
            };
            match self.deps.repo.create_profile(&profile) {
                Ok(()) => {
                    self.deps
                        .audit("style.demo.add", format!("{} {}", profile.id, person.key), true);
                    return Ok(Some(profile.id));
                }
                Err(RepoError::Conflict(_)) => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(None)
    }

    /// Save the samples the profile does not have yet. Returns how many.
    fn fill(&self, profile: WritingProfileId, person: &DemoPerson) -> Result<u32, AppError> {
        let mut added = 0;
        for s in &person.samples {
            let ids = SampleIds {
                sample: WritingSampleId::from_uuid(self.deps.ids.new_id()),
                source: SourceId::from_uuid(self.deps.ids.new_id()),
                segment: SegmentId::from_uuid(self.deps.ids.new_id()),
            };
            let input = SampleInput {
                profile,
                origin: SampleOrigin::Demo {
                    source: s.source.clone(),
                },
                title: Some(&s.title),
                text: &s.text,
                written_at: None,
                authorship: Authorship::ThirdParty,
                label: Some(s.label),
            };
            let imported = import_sample(input, self.deps.clock.now(), ids)?;
            if self
                .deps
                .repo
                .sample_with_hash(&imported.sample.content_hash)?
                .is_some()
            {
                continue; // already there (or the owner pasted the same text)
            }
            match self.deps.repo.save_sample(&imported) {
                Ok(()) => added += 1,
                Err(RepoError::Conflict(_)) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(added)
    }
}

/// Permanently erase every demo profile and its samples, like deleting a
/// sample (secure delete). The owner's own profiles are never touched.
pub struct RemoveDemoProfiles<'a> {
    deps: StyleDeps<'a>,
}

impl<'a> RemoveDemoProfiles<'a> {
    pub fn new(deps: StyleDeps<'a>) -> Self {
        Self { deps }
    }

    /// Returns how many profiles were removed.
    pub fn execute(&self) -> Result<u32, AppError> {
        let demos: Vec<WritingProfileId> = self
            .deps
            .repo
            .list_profiles()?
            .into_iter()
            .filter(|(p, _)| p.is_demo())
            .map(|(p, _)| p.id)
            .collect();
        if demos.is_empty() {
            return Ok(0);
        }
        // A demo profile only ever holds demo samples; check anyway so an
        // owner's sample can never be erased here.
        for &profile in &demos {
            let filter = SampleFilter {
                profile: Some(profile),
                ..SampleFilter::default()
            };
            if self
                .deps
                .repo
                .list_samples(&filter, u32::MAX)?
                .iter()
                .any(|s| !s.sample.is_demo())
            {
                return Err(DomainError::DemoReadOnly.into());
            }
        }
        let removed = self.deps.repo.remove_demo_profiles();
        self.deps.audit(
            "style.demo.remove",
            format!("{} profiles", demos.len()),
            removed.is_ok(),
        );
        Ok(removed?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::StyleRepository;
    use crate::style::{
        CreateWritingProfile, DeleteWritingSample, ImportWritingSamples, SampleUpload, SetSampleAuthorship,
        SetSampleLabel,
    };
    use crate::testing::{FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds};
    use pai_domain::privacy::PrivacyScope;
    use pai_domain::search::ScopeFilter;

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
        fn demo(&self, key: &str) -> WritingProfileId {
            self.repo
                .list_profiles()
                .unwrap()
                .into_iter()
                .find(|(p, _)| p.demo_key.as_deref() == Some(key))
                .unwrap()
                .0
                .id
        }
    }

    fn person(key: &str, name: &str) -> DemoPerson {
        DemoPerson {
            key: key.into(),
            name: name.into(),
            about: "About.".into(),
            credit: "Credit.".into(),
            licence: "Public domain".into(),
            samples: (0..3)
                .map(|i| DemoSample {
                    label: StyleLabel::Social,
                    title: format!("{key} {i}"),
                    text: format!("{name} wrote line number {i}."),
                    source: "https://www.gutenberg.org/ebooks/1".into(),
                })
                .collect(),
        }
    }

    #[test]
    fn adding_is_idempotent_and_samples_are_public_third_party_and_eligible_in_their_profile() {
        let w = World::new();
        let people = [person("a", "Ada"), person("b", "Bea")];
        let r = AddDemoProfiles::new(w.deps()).execute(&people).unwrap();
        assert_eq!((r.profiles_added, r.samples_added), (2, 6));
        let again = AddDemoProfiles::new(w.deps()).execute(&people).unwrap();
        assert_eq!((again.profiles_added, again.samples_added), (0, 0));

        let ada = w.demo("a");
        let eligible = w
            .repo
            .eligible_samples(ada, StyleLabel::Social, &ScopeFilter::all())
            .unwrap();
        assert_eq!(eligible.len(), 3);
        for r in &eligible {
            assert_eq!(r.sample.authorship, Authorship::ThirdParty);
            assert_eq!(r.sample.scope, PrivacyScope::PublicContentApproved);
            assert!(r.sample.is_demo() && r.sample.is_style_eligible());
        }
        // Nothing reaches the owner's own profile.
        assert!(
            w.repo
                .eligible_samples(WritingProfileId::DEFAULT, StyleLabel::Social, &ScopeFilter::all())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_name_the_owner_uses_gets_a_demo_suffix() {
        let w = World::new();
        CreateWritingProfile::new(w.deps()).execute("ada").unwrap();
        AddDemoProfiles::new(w.deps())
            .execute(&[person("a", "Ada")])
            .unwrap();
        let names: Vec<String> = w
            .repo
            .list_profiles()
            .unwrap()
            .into_iter()
            .map(|(p, _)| p.name)
            .collect();
        assert!(names.contains(&"Ada (demo)".to_owned()));
    }

    #[test]
    fn demo_profiles_and_samples_are_read_only() {
        let w = World::new();
        AddDemoProfiles::new(w.deps())
            .execute(&[person("a", "Ada")])
            .unwrap();
        let ada = w.demo("a");
        let upload = SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: "Mine.".into(),
            written_at: None,
        };
        let read_only = Err(AppError::InvalidInput(DomainError::DemoReadOnly));
        assert_eq!(
            ImportWritingSamples::new(w.deps())
                .execute(ada, &[upload], Authorship::User, None)
                .map(|_| ()),
            read_only
        );
        let id = w
            .repo
            .eligible_samples(ada, StyleLabel::Social, &ScopeFilter::all())
            .unwrap()[0]
            .sample
            .id;
        assert_eq!(DeleteWritingSample::new(w.deps()).execute(id), read_only);
        assert_eq!(
            SetSampleLabel::new(w.deps()).execute(id, None).map(|_| ()),
            read_only
        );
        assert_eq!(
            SetSampleAuthorship::new(w.deps())
                .execute(id, Authorship::User)
                .map(|_| ()),
            read_only
        );
    }

    #[test]
    fn removing_erases_demo_profiles_only() {
        let w = World::new();
        let mine = SampleUpload {
            origin: SampleOrigin::Pasted,
            title: None,
            text: "My own words.".into(),
            written_at: None,
        };
        ImportWritingSamples::new(w.deps())
            .execute(
                WritingProfileId::DEFAULT,
                &[mine],
                Authorship::User,
                Some(StyleLabel::Social),
            )
            .unwrap();
        AddDemoProfiles::new(w.deps())
            .execute(&[person("a", "Ada"), person("b", "Bea")])
            .unwrap();
        assert_eq!(RemoveDemoProfiles::new(w.deps()).execute().unwrap(), 2);
        let profiles = w.repo.list_profiles().unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].1, 1, "the owner's sample stays");
        assert_eq!(RemoveDemoProfiles::new(w.deps()).execute().unwrap(), 0);
        let last = w.audit.events().last().unwrap().clone();
        assert_eq!(last.operation, "style.demo.remove");
    }
}
