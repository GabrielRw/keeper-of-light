//! Style Studio end to end on real data and the real local models, headless
//! (ADR 0006–0007). Uses the same `Container` as the app, on an **isolated**
//! library under `<root>`, so the owner's libraries are never touched.
//!
//!   CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true \
//!   cargo run --release -p pai-bootstrap --example style_demo -- \
//!       <root> <letters-folder> <models-folder> [trials] [stage] [skip]
//!
//! `<letters-folder>` holds any of `personal/` or `essays/` (imported as Essays),
//! `social/` (Social) and `others/` (Social, authorship "someone else"), and `business/`
//! (Professional), e.g. from `just twain-letters`. Debug assertions keep the
//! container in dev mode (file key, `library-dev`): no Keychain access.
//!
//! Steps: import (once), print both profiles, run example retrieval for a few
//! topics, then hold out `[trials]` letters (default 3), have the model propose
//! their briefs and write the three drafts. Draft texts are NOT printed, so the
//! owner can still judge them blind in the app (Style Studio → Blind test).
//!
//! `[stage]` is `all` (default), `briefs` (stop after proposing the briefs, so
//! they can be corrected with `style_judge … brief` before any draft is
//! written) or `trials` (write the drafts for the held-out letters that have
//! no trial yet) or `retrial` (one more trial for each held-out letter whose
//! trials are all judged: same letters and briefs, e.g. after a prompt change).
//! `[skip]` shifts which letters are held out (default 0), to
//! get letters other than those of an earlier round.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pai_application::ports::{LabelFilter, SampleFilter};
use pai_application::style::SampleUpload;
use pai_bootstrap::{ChatChoice, Container, EmbedderChoice, HostContext, SemanticStatus, SpeechChoice};
use pai_domain::privacy::Authorship;
use pai_domain::style::{SampleOrigin, StyleLabel};
use pai_domain::style_eval::{BriefSource, DraftLanguage, prompt_wording};

fn uploads(dir: &Path, prefix: &str) -> Vec<SampleUpload> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| SampleUpload {
            origin: SampleOrigin::File {
                path: format!("{prefix}/{}", p.file_name().unwrap().to_string_lossy()),
            },
            title: None,
            text: std::fs::read_to_string(p).unwrap(),
            written_at: None,
        })
        .collect()
}

fn import(c: &Container, dir: &Path, prefix: &str, label: StyleLabel, authorship: Authorship) {
    if !dir.is_dir() {
        return;
    }
    let all = uploads(dir, prefix);
    let (mut imported, mut skipped) = (0, 0);
    for batch in all.chunks(100) {
        let r = c
            .import_writing_samples(
                pai_domain::ids::WritingProfileId::DEFAULT,
                batch,
                authorship,
                Some(label),
            )
            .expect("import");
        imported += r.imported.len();
        skipped += r.skipped.len();
    }
    println!(
        "- {prefix}: {imported} imported as {} ({}), {skipped} skipped",
        label.code(),
        authorship.code()
    );
}

fn wait_for_meaning(c: &Container) -> bool {
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        match c.search_status().semantic {
            SemanticStatus::Ready { .. } => return true,
            SemanticStatus::Unavailable(m) => {
                println!("(meaning search unavailable: {m})");
                return false;
            }
            _ if Instant::now() > deadline => return false,
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "usage: style_demo <root> <letters-folder> <models-folder> [trials] [all|briefs|trials] [skip]"
        );
        std::process::exit(2);
    }
    let root = PathBuf::from(&args[1]);
    let letters = PathBuf::from(&args[2]);
    let models = PathBuf::from(&args[3]);
    let trials: usize = args.get(4).map_or(3, |n| n.parse().expect("trials"));
    let stage = args.get(5).map_or("all", String::as_str);
    assert!(
        matches!(stage, "all" | "briefs" | "trials" | "retrial"),
        "stage is all, briefs, trials or retrial"
    );
    let skip: usize = args.get(6).map_or(0, |n| n.parse().expect("skip"));
    if !cfg!(debug_assertions) {
        eprintln!("build with CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true (dev mode, no Keychain)");
        std::process::exit(2);
    }

    // The isolated root's models folder points at the real models.
    let app_data = root.join("app-data");
    std::fs::create_dir_all(&app_data).unwrap();
    let link = app_data.join("models");
    if !link.exists() {
        std::os::unix::fs::symlink(&models, &link).expect("link models");
    }
    let c = Container::init(HostContext {
        app_name: "Keeper of Light AI".into(),
        app_version: "demo".into(),
        app_id: "com.personalai.style-demo".into(),
        host_name: "style_demo".into(),
        host_version: "0".into(),
        default_app_data_dir: app_data,
        config_dir: root.join("config"),
        dev_mode: true,
        embedder: EmbedderChoice::Default,
        chat: ChatChoice::Default,
        speech: SpeechChoice::Disabled,
    })
    .expect("container");
    println!("# Style Studio demo\n\nLibrary: {}\n", root.display());

    // 1. Import (once).
    if c.writing_sample_counts(None).unwrap().total == 0 {
        println!("## Import");
        let user = Authorship::User;
        import(
            &c,
            &letters.join("personal"),
            "personal",
            StyleLabel::Essays,
            user,
        );
        import(
            &c,
            &letters.join("business"),
            "business",
            StyleLabel::Professional,
            user,
        );
        import(&c, &letters.join("essays"), "essays", StyleLabel::Essays, user);
        import(&c, &letters.join("social"), "social", StyleLabel::Social, user);
        // Someone else's text in the same context (promos, quotes): imported
        // as third-party, so it must never reach the profile or examples.
        import(
            &c,
            &letters.join("others"),
            "others",
            StyleLabel::Social,
            Authorship::ThirdParty,
        );
    }
    let counts = c.writing_sample_counts(None).unwrap();
    println!(
        "\n{} samples, {} yours, {} need review\n",
        counts.total, counts.style_eligible, counts.needs_review
    );

    // 2. Profiles.
    println!("## Profiles");
    for p in c
        .style_profiles(pai_domain::ids::WritingProfileId::DEFAULT)
        .unwrap()
    {
        println!(
            "\n### {} ({} samples, {} words{})",
            p.label.code(),
            p.stats.samples,
            p.stats.words,
            if p.thin { ", thin" } else { "" }
        );
        for o in &p.observations {
            println!("- {}", prompt_wording(&o.observed));
        }
    }

    // The context under test: Essays for letters, Social for posts.
    let label = if letters.join("personal").is_dir() || letters.join("essays").is_dir() {
        StyleLabel::Essays
    } else {
        StyleLabel::Social
    };

    // 3. Example retrieval (not needed to propose briefs).
    let meaning = stage != "briefs" && wait_for_meaning(&c);
    println!("\n## Example retrieval (meaning: {meaning})");
    let topics: &[&str] = if stage == "briefs" {
        &[]
    } else {
        if letters.join("essays").is_dir() {
            &[
                "why ideology is dangerous",
                "how to write a good paragraph",
                "chaos, order and the unknown",
            ]
        } else if label == StyleLabel::Essays {
            &[
                "a sea voyage to Europe and the Holy Land",
                "money troubles and a failing publishing company",
                "grief after the death of a daughter",
            ]
        } else {
            &[
                "climate policy and Net Zero",
                "the birth of a grandchild",
                "Marxism and its moral consequences",
            ]
        }
    };
    for &topic in topics {
        let t = Instant::now();
        let r = c
            .find_style_examples(pai_domain::ids::WritingProfileId::DEFAULT, topic, label, 3)
            .unwrap();
        println!(
            "\n**{topic}** ({:.1}s, meaning {})",
            t.elapsed().as_secs_f32(),
            r.used_meaning
        );
        for e in r.examples {
            println!(
                "- {} — topic {:.2}, style fit {:.2}",
                e.sample.origin.path().unwrap_or_default(),
                e.topic,
                e.style_fit
            );
        }
    }

    // 4. Blind trials: hold out letters of 150–400 words, spread over the years.
    if trials == 0 {
        return;
    }
    println!("\n## Blind trials (drafts not shown: judge them in the app)");
    let essays = c
        .list_writing_samples(
            &SampleFilter {
                profile: None,
                authorship: Some(Authorship::User),
                label: LabelFilter::Is(label),
            },
            2000,
        )
        .unwrap();
    let existing = c.list_style_test_cases(label).unwrap();
    let held_out_chars = if letters.join("essays").is_dir() {
        300 * 5..=750 * 6
    } else {
        150 * 5..=400 * 6
    };
    let mut candidates: Vec<_> = essays
        .iter()
        // Letters of about 150–400 words; for long-form passages, 300–750.
        .filter(|s| held_out_chars.contains(&(s.char_count as usize)))
        .filter(|s| existing.iter().all(|t| t.sample.id != s.id))
        .collect();
    candidates.sort_by_key(|s| s.origin.path().unwrap_or_default().to_owned());
    let step = (candidates.len() / trials.max(1)).max(1);
    let to_propose = if stage == "trials" || stage == "retrial" {
        0
    } else {
        trials.saturating_sub(existing.len())
    };
    for s in candidates.iter().skip(skip).step_by(step).take(to_propose) {
        let t = Instant::now();
        let brief = c
            .propose_style_brief(s.id, Some(DraftLanguage::English))
            .expect("brief");
        c.set_style_test_case(s.id, brief.clone(), BriefSource::ModelEdited)
            .unwrap();
        println!(
            "\n**{}** (brief in {:.0}s)\n- Topic: {}",
            s.origin.path().unwrap_or_default(),
            t.elapsed().as_secs_f32(),
            brief.topic()
        );
        for p in brief.key_points() {
            println!("  - {p}");
        }
    }
    if stage == "briefs" {
        println!("\nBriefs only: check them (style_judge <root> briefs), then run the `trials` stage.");
        return;
    }
    for case in c.list_style_test_cases(label).unwrap() {
        // `retrial`: a new trial for each held-out letter whose trials are
        // all judged (same letter and brief, after a prompt change).
        let done = case.trials > 0 && stage != "retrial";
        if done || case.pending_trial.is_some() {
            continue;
        }
        let t = Instant::now();
        let id = c.create_style_trial(case.sample.id).expect("trial");
        let view = c.get_blind_trial(id).unwrap();
        let words: Vec<usize> = view.drafts.iter().map(|d| d.split_whitespace().count()).collect();
        println!(
            "\nTrial for {} written in {:.0}s; draft lengths by position {:?} words",
            case.sample.title,
            t.elapsed().as_secs_f32(),
            words
        );
    }
    println!("\nOpen Style Studio → Blind test (Essays) on this library to judge them.");
}
