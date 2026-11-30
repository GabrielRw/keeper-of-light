//! Style Studio slice 2 (ADR 0006 §6–§7): profiles with transparent
//! observations, the owner's overrides, and example retrieval for drafting.
//!
//! - [`GetStyleProfiles`]: one profile per context label with owner samples.
//! - [`SetObservationOverride`]: hide, correct or reset an observation.
//! - [`FindStyleExamples`]: the owner's samples of a context that best fit a
//!   topic, for a future draft request (Phase 3).
//!
//! Only samples with authorship `user` are ever read here; the repository
//! filters them inside its queries.

use pai_domain::DomainError;
use pai_domain::ids::WritingProfileId;
use pai_domain::search::ScopeFilter;
use pai_domain::style::StyleLabel;
use pai_domain::style_profile::{
    ObservationKey, ObservationOverride, Observed, ProfileStats, TOPIC_WEIGHT, compute_profile,
    embedding_text, style_fit, text_stats, word_overlap,
};

use crate::AppError;
use crate::memory::cosine;
use crate::ports::{AuditEvent, AuditEventSink, AuditOutcome, Clock, EmbeddingModel, StyleRepository};
use crate::style::{WritingSampleView, summarize};

/// One observation as the owner sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct ObservationView {
    pub key: ObservationKey,
    pub observed: Observed,
    /// Hidden, or reworded by the owner.
    pub owner_override: Option<ObservationOverride>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyleProfileView {
    pub label: StyleLabel,
    pub stats: ProfileStats,
    /// Few samples: observations are weak evidence.
    pub thin: bool,
    pub observations: Vec<ObservationView>,
}

pub struct GetStyleProfiles<'a> {
    repo: &'a dyn StyleRepository,
    /// Whose samples: one writing profile ("Me", "Work").
    profile: WritingProfileId,
}

impl<'a> GetStyleProfiles<'a> {
    pub fn new(repo: &'a dyn StyleRepository, profile: WritingProfileId) -> Self {
        Self { repo, profile }
    }

    /// Profiles of every context that has at least one owner-authored sample.
    pub fn execute(&self) -> Result<Vec<StyleProfileView>, AppError> {
        let mut out = Vec::new();
        for label in StyleLabel::ALL {
            if let Some(p) = self.one(label)? {
                out.push(p);
            }
        }
        Ok(out)
    }

    /// The profile of one context; `None` without owner-authored samples.
    pub fn one(&self, label: StyleLabel) -> Result<Option<StyleProfileView>, AppError> {
        self.one_in(label, &ScopeFilter::all())
    }

    /// The profile of one context, computed only from samples whose scope
    /// `scopes` allows (a public post must not learn habits from private
    /// writing).
    pub fn one_in(
        &self,
        label: StyleLabel,
        scopes: &ScopeFilter,
    ) -> Result<Option<StyleProfileView>, AppError> {
        let records = self.repo.eligible_samples(self.profile, label, scopes)?;
        if records.is_empty() {
            return Ok(None);
        }
        let texts: Vec<&str> = records.iter().map(|r| r.text.as_str()).collect();
        let computed = compute_profile(label, &texts);
        let overrides = self.repo.observation_overrides(label)?;
        Ok(Some(StyleProfileView {
            label,
            thin: computed.stats.is_thin(),
            stats: computed.stats,
            observations: computed
                .observations
                .into_iter()
                .map(|o| ObservationView {
                    owner_override: overrides
                        .iter()
                        .find(|(k, _)| *k == o.key)
                        .map(|(_, v)| v.clone()),
                    key: o.key,
                    observed: o.observed,
                })
                .collect(),
        }))
    }
}

pub struct SetObservationOverride<'a> {
    pub repo: &'a dyn StyleRepository,
    pub clock: &'a dyn Clock,
    pub audit: &'a dyn AuditEventSink,
}

impl SetObservationOverride<'_> {
    /// Hide or correct an observation the profile currently shows, or (with
    /// `None`) reset it. The audit holds the label and kind, never text.
    pub fn execute(
        &self,
        label: StyleLabel,
        key: &ObservationKey,
        value: Option<ObservationOverride>,
    ) -> Result<StyleProfileView, AppError> {
        // Overrides are kept per context, shared by every profile; they are
        // checked against the default profile ("Me").
        let profiles = GetStyleProfiles::new(self.repo, WritingProfileId::DEFAULT);
        let current = profiles.one(label)?.ok_or(AppError::NotFound)?;
        if value.is_some() && !current.observations.iter().any(|o| o.key == *key) {
            return Err(AppError::NotFound);
        }
        self.repo
            .set_observation_override(label, key, value.as_ref(), self.clock.now())?;
        let action = match value {
            None => "reset",
            Some(ObservationOverride::Hidden) => "hidden",
            Some(ObservationOverride::Corrected(_)) => "corrected",
        };
        let _ = self.audit.record(AuditEvent {
            operation: "style.observation_override",
            target: format!("{} {} -> {action}", label.code(), key.kind().code()),
            at: self.clock.now(),
            outcome: AuditOutcome::Succeeded,
        });
        profiles.one(label)?.ok_or(AppError::NotFound)
    }
}

/// Most examples one request may ask for.
pub const MAX_EXAMPLES: u32 = 20;
/// Longest topic accepted.
pub const MAX_TOPIC_CHARS: usize = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub struct StyleExample {
    pub sample: WritingSampleView,
    /// Cosine similarity to the topic (or word overlap without a model).
    pub topic: f32,
    /// Closeness of its sentence length to the profile's, in [0, 1].
    pub style_fit: f32,
    pub score: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyleExamples {
    pub examples: Vec<StyleExample>,
    /// `false`: no embedding model, ranked by shared words.
    pub used_meaning: bool,
}

pub struct FindStyleExamples<'a> {
    pub repo: &'a dyn StyleRepository,
    pub embedder: Option<&'a dyn EmbeddingModel>,
    /// Whose samples: one writing profile.
    pub profile: WritingProfileId,
}

impl FindStyleExamples<'_> {
    /// The `k` owner-authored samples of `label`, allowed by `scopes`, that
    /// best fit `topic`: `0.8 × topic + 0.2 × style fit` (ADR 0006 §7).
    pub fn execute(
        &self,
        topic: &str,
        label: StyleLabel,
        k: u32,
        scopes: &ScopeFilter,
    ) -> Result<StyleExamples, AppError> {
        let topic = topic.trim();
        if topic.is_empty() || topic.chars().count() > MAX_TOPIC_CHARS {
            return Err(DomainError::EmptyTopic.into());
        }
        let k = k.clamp(1, MAX_EXAMPLES) as usize;
        let records = self.repo.eligible_samples(self.profile, label, scopes)?;
        if records.is_empty() {
            return Ok(StyleExamples {
                examples: Vec::new(),
                used_meaning: self.embedder.is_some(),
            });
        }
        let profile_mean = compute_profile(
            label,
            &records.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        )
        .mean_sentence_words;

        let topic_scores: Vec<f32> = match self.embedder {
            Some(model) => {
                let model_err = |e: crate::ports::ModelError| AppError::ModelUnavailable(e.to_string());
                let query = model.embed_query(topic).map_err(model_err)?;
                let stored = self.repo.sample_vectors(model.model_id(), self.profile, label)?;
                let mut scores = Vec::with_capacity(records.len());
                for r in &records {
                    let vector = match stored.iter().find(|(id, _)| *id == r.sample.id) {
                        Some((_, v)) => v.clone(),
                        None => {
                            // Embedded on first use; kept for next time.
                            let v = model.embed_document(embedding_text(&r.text)).map_err(model_err)?;
                            self.repo.set_sample_vector(r.sample.id, model.model_id(), &v)?;
                            v
                        }
                    };
                    scores.push(cosine(&query, &vector));
                }
                scores
            }
            None => records.iter().map(|r| word_overlap(topic, &r.text)).collect(),
        };

        let mut examples: Vec<StyleExample> = records
            .into_iter()
            .zip(topic_scores)
            .map(|(r, topic)| {
                let fit = style_fit(text_stats(&r.text).mean_sentence_words(), profile_mean);
                StyleExample {
                    score: TOPIC_WEIGHT * topic + (1.0 - TOPIC_WEIGHT) * fit,
                    topic,
                    style_fit: fit,
                    sample: summarize(r).into(),
                }
            })
            .collect();
        examples.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.sample.id.cmp(&b.sample.id))
        });
        examples.truncate(k);
        Ok(StyleExamples {
            examples,
            used_meaning: self.embedder.is_some(),
        })
    }
}

#[cfg(test)]
mod tests {
    use pai_domain::privacy::{Authorship, PrivacyScope};
    use pai_domain::style::SampleOrigin;
    use pai_domain::style_profile::ObservationKind;

    use super::*;
    use crate::style::{ImportWritingSamples, SampleUpload, StyleDeps};
    use crate::testing::{FakeEmbedder, FixedClock, InMemoryLibrary, RecordingAudit, SequentialIds};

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

        fn import(&self, texts: &[&str], authorship: Authorship, label: Option<StyleLabel>) {
            let uploads: Vec<_> = texts
                .iter()
                .map(|t| SampleUpload {
                    origin: SampleOrigin::Pasted,
                    title: None,
                    text: (*t).into(),
                    written_at: None,
                })
                .collect();
            let deps = StyleDeps {
                repo: &self.repo,
                clock: &self.clock,
                ids: &self.ids,
                audit: &self.audit,
            };
            ImportWritingSamples::new(deps)
                .execute(WritingProfileId::DEFAULT, &uploads, authorship, label)
                .unwrap();
        }

        fn set_override(
            &self,
            label: StyleLabel,
            key: &ObservationKey,
            value: Option<ObservationOverride>,
        ) -> Result<StyleProfileView, AppError> {
            SetObservationOverride {
                repo: &self.repo,
                clock: &self.clock,
                audit: &self.audit,
            }
            .execute(label, key, value)
        }
    }

    const SOCIAL: Option<StyleLabel> = Some(StyleLabel::Social);

    #[test]
    fn profiles_use_only_owner_samples_of_their_label() {
        let w = World::new();
        w.import(
            &["Salut ! Super journée.", "Salut ! On lance demain."],
            Authorship::User,
            SOCIAL,
        );
        w.import(
            &["Bonjour Madame. Veuillez trouver ci-joint."],
            Authorship::ThirdParty,
            SOCIAL,
        );
        w.import(&["Pas sûr de qui a écrit ça."], Authorship::Unknown, SOCIAL);
        w.import(&["Sans label."], Authorship::User, None);
        w.import(
            &["Cher client, merci."],
            Authorship::User,
            Some(StyleLabel::Professional),
        );

        let profiles = GetStyleProfiles::new(&w.repo, WritingProfileId::DEFAULT)
            .execute()
            .unwrap();
        let labels: Vec<_> = profiles.iter().map(|p| p.label).collect();
        assert_eq!(labels, [StyleLabel::Professional, StyleLabel::Social]);
        let social = &profiles[1];
        assert_eq!(social.stats.samples, 2, "third-party and unknown never count");
        assert!(social.thin);
        assert!(social.observations.iter().any(|o| o.observed
            == Observed::Opening {
                text: "salut".into(),
                samples: 2
            }));
    }

    #[test]
    fn owner_can_hide_correct_and_reset_an_observation() {
        let w = World::new();
        w.import(&["Salut ! Super.", "Salut ! Top."], Authorship::User, SOCIAL);
        let profile = GetStyleProfiles::new(&w.repo, WritingProfileId::DEFAULT)
            .one(StyleLabel::Social)
            .unwrap()
            .unwrap();
        let key = profile
            .observations
            .iter()
            .find(|o| o.key.kind() == ObservationKind::Opening)
            .unwrap()
            .key
            .clone();

        let p = w
            .set_override(StyleLabel::Social, &key, Some(ObservationOverride::Hidden))
            .unwrap();
        let o = p.observations.iter().find(|o| o.key == key).unwrap();
        assert_eq!(o.owner_override, Some(ObservationOverride::Hidden));

        let corrected = ObservationOverride::corrected("I open with a cheerful hello").unwrap();
        let p = w
            .set_override(StyleLabel::Social, &key, Some(corrected.clone()))
            .unwrap();
        assert_eq!(
            p.observations
                .iter()
                .find(|o| o.key == key)
                .unwrap()
                .owner_override,
            Some(corrected)
        );

        let p = w.set_override(StyleLabel::Social, &key, None).unwrap();
        assert_eq!(
            p.observations
                .iter()
                .find(|o| o.key == key)
                .unwrap()
                .owner_override,
            None
        );

        let events = w.audit.events();
        let last = events.last().unwrap();
        assert_eq!(last.operation, "style.observation_override");
        assert_eq!(last.target, "social opening -> reset");
        assert!(events.iter().all(|e| !e.target.contains("salut")));
    }

    #[test]
    fn overriding_an_unknown_observation_is_not_found() {
        let w = World::new();
        let key: ObservationKey = "phrase:0123456789ab".parse().unwrap();
        assert_eq!(
            w.set_override(StyleLabel::Social, &key, Some(ObservationOverride::Hidden)),
            Err(AppError::NotFound),
            "no profile yet"
        );
        w.import(&["Un texte. Deux phrases."], Authorship::User, SOCIAL);
        assert_eq!(
            w.set_override(StyleLabel::Social, &key, Some(ObservationOverride::Hidden)),
            Err(AppError::NotFound),
            "not an observation of this profile"
        );
    }

    #[test]
    fn examples_rank_by_meaning_and_embed_lazily() {
        let w = World::new();
        w.import(
            &[
                "Le budget du trimestre est validé.",
                "Belle randonnée en montagne ce week-end.",
                "On a parlé argent et dépenses.",
            ],
            Authorship::User,
            SOCIAL,
        );
        w.import(&["Le budget de mon voisin."], Authorship::ThirdParty, SOCIAL);
        let model =
            FakeEmbedder::with_synonyms(&[&["budget", "argent", "depense"], &["randonnee", "montagne"]]);
        let find = FindStyleExamples {
            repo: &w.repo,
            embedder: Some(&model),
            profile: WritingProfileId::DEFAULT,
        };
        let r = find
            .execute("finances et budget", StyleLabel::Social, 2, &ScopeFilter::all())
            .unwrap();
        assert!(r.used_meaning);
        let titles: Vec<_> = r.examples.iter().map(|e| e.sample.title.as_str()).collect();
        assert_eq!(titles.len(), 2);
        assert!(titles.iter().all(|t| !t.contains("randonnée")), "{titles:?}");
        assert!(r.examples.iter().all(|e| e.sample.style_eligible));
        assert!(r.examples[0].score >= r.examples[1].score);
        // Every eligible sample now has a vector; the third-party one does not.
        assert_eq!(
            w.repo
                .sample_vectors(model.model_id(), WritingProfileId::DEFAULT, StyleLabel::Social)
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn examples_fall_back_to_shared_words_and_respect_scopes() {
        let w = World::new();
        w.import(
            &["Le café de Noël.", "Une autre histoire."],
            Authorship::User,
            SOCIAL,
        );
        let find = FindStyleExamples {
            repo: &w.repo,
            embedder: None,
            profile: WritingProfileId::DEFAULT,
        };
        let r = find
            .execute("noel", StyleLabel::Social, 5, &ScopeFilter::all())
            .unwrap();
        assert!(!r.used_meaning);
        assert_eq!(r.examples[0].sample.title, "Le café de Noël.");
        assert_eq!(r.examples[0].topic, 1.0);
        assert_eq!(r.examples.len(), 2);

        // Samples start Private Only: a Professional-only request sees none.
        let work = ScopeFilter::only([PrivacyScope::Professional]).unwrap();
        assert!(
            find.execute("noel", StyleLabel::Social, 5, &work)
                .unwrap()
                .examples
                .is_empty()
        );
        assert_eq!(
            find.execute("  ", StyleLabel::Social, 5, &ScopeFilter::all()),
            Err(AppError::InvalidInput(DomainError::EmptyTopic))
        );
    }

    #[test]
    fn the_in_memory_fake_honours_the_style_contract() {
        crate::testing::contract::style_profile_repository(InMemoryLibrary::default);
    }
}
