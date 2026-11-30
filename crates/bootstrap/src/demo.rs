//! The bundled demo people (ADR 0012), read from
//! `demo-profiles/people.json` at build time. The app makes no network
//! calls, so the samples ship inside the binary.

use std::sync::OnceLock;

use pai_application::demo_profiles::{DemoPerson, DemoSample};
use pai_domain::style::StyleLabel;
use serde::Deserialize;

const SEED: &str = include_str!("../demo-profiles/people.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    people: Vec<SeedPerson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeedPerson {
    key: String,
    name: String,
    about: String,
    credit: String,
    licence: String,
    sources: Vec<SeedSource>,
    samples: Vec<SeedSample>,
}

/// A public work the samples come from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedSource {
    pub title: String,
    pub url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeedSample {
    label: String,
    title: String,
    text: String,
    source: String,
}

/// One bundled person with the works their samples come from.
#[derive(Debug, Clone)]
pub struct BundledPerson {
    pub person: DemoPerson,
    pub sources: Vec<SeedSource>,
}

/// The bundled people. The seed is checked by the tests below, so a broken
/// file fails `just check`, never the app.
pub fn people() -> &'static [BundledPerson] {
    static PEOPLE: OnceLock<Vec<BundledPerson>> = OnceLock::new();
    PEOPLE.get_or_init(|| parse(SEED).expect("the bundled demo seed is valid (tested)"))
}

fn parse(json: &str) -> Result<Vec<BundledPerson>, String> {
    let seed: Seed = serde_json::from_str(json).map_err(|e| e.to_string())?;
    seed.people
        .into_iter()
        .map(|p| {
            let samples = p
                .samples
                .into_iter()
                .map(|s| {
                    Ok(DemoSample {
                        label: s.label.parse::<StyleLabel>().map_err(|e| e.to_string())?,
                        title: s.title,
                        text: s.text,
                        source: s.source,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(BundledPerson {
                person: DemoPerson {
                    key: p.key,
                    name: p.name,
                    about: p.about,
                    credit: p.credit,
                    licence: p.licence,
                    samples,
                },
                sources: p.sources,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use pai_domain::source::ContentHash;
    use pai_domain::style::{MAX_PROFILE_NAME_CHARS, profile_name};

    use super::*;

    /// Below this a style card says "thin" (`THIN_SAMPLES` in the UI).
    const MIN_PER_STYLE: usize = 5;

    #[test]
    fn the_bundled_seed_is_valid() {
        let people = parse(SEED).unwrap();
        assert!(!people.is_empty(), "at least one demo person");
        let mut keys = HashSet::new();
        let mut hashes = HashSet::new();
        for b in &people {
            let p = &b.person;
            assert!(keys.insert(p.key.clone()), "duplicate key {}", p.key);
            assert!(
                p.key.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "key {} is lowercase ascii",
                p.key
            );
            assert_eq!(profile_name(&p.name).unwrap(), p.name);
            assert!(p.name.chars().count() + " (demo)".len() <= MAX_PROFILE_NAME_CHARS);
            assert!(!p.about.trim().is_empty() && !p.credit.trim().is_empty());
            assert!(!p.licence.trim().is_empty());
            let urls: HashSet<&str> = b.sources.iter().map(|s| s.url.as_str()).collect();
            let mut per_label: HashMap<StyleLabel, usize> = HashMap::new();
            for s in &p.samples {
                assert!(
                    urls.contains(s.source.as_str()),
                    "{}: {} is listed",
                    p.key,
                    s.source
                );
                assert!(s.source.starts_with("https://"));
                assert!(!s.title.trim().is_empty() && s.title.chars().count() <= 120);
                assert!(
                    !s.text.trim().is_empty() && s.text.chars().count() <= 4_000,
                    "{}: {} has a sensible length",
                    p.key,
                    s.title
                );
                assert!(
                    hashes.insert(ContentHash::of_text(&s.text)),
                    "{}: duplicate text",
                    p.key
                );
                *per_label.entry(s.label).or_default() += 1;
            }
            assert!(!per_label.is_empty());
            for (label, n) in per_label {
                assert!(n >= MIN_PER_STYLE, "{}: {} has {n} samples", p.key, label.code());
            }
        }
    }
}
