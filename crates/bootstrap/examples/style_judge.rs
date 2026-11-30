//! Judge Style Studio blind trials without the UI (ADR 0007), through the same
//! container use cases as the app. No model is loaded.
//!
//!   style_judge <root> briefs          held-out samples: id, brief and original
//!   style_judge <root> brief <sample> <file>
//!                                      replace a brief before its trial is written; the
//!                                      file holds a `Topic: …` line, then `- ` key points
//!   style_judge <root> show            pending trials: original + drafts by position
//!   style_judge <root> judge <trial> <best 1-3> <r1> <r2> <r3>
//!   style_judge <root> results         per-context results
//!   style_judge <root> profile <label> observations of a context, with their keys
//!   style_judge <root> hide <label> <key>
//!                                      hide an observation (as the Profiles tab does)
//!
//! `<root>` is the `style_demo` root. Like the app, it never reveals which arm
//! wrote which draft. Build with CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true
//! (or in debug) so the container stays in dev mode (file key).

use std::path::PathBuf;

use pai_application::style_eval::JudgmentInput;
use pai_bootstrap::{ChatChoice, Container, EmbedderChoice, HostContext, SpeechChoice};
use pai_domain::style::StyleLabel;
use pai_domain::style_eval::{BriefSource, DraftBrief};
use pai_domain::style_profile::{ObservationKey, ObservationOverride};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || !cfg!(debug_assertions) {
        eprintln!(
            "usage: style_judge <root> briefs | brief <sample> <file> | show | \
             judge <trial> <best> <r1> <r2> <r3> | results"
        );
        eprintln!("(dev mode only: build in debug or with CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true)");
        std::process::exit(2);
    }
    let root = PathBuf::from(&args[1]);
    let c = Container::init(HostContext {
        app_name: "Keeper of Light AI".into(),
        app_version: "judge".into(),
        app_id: "com.personalai.style-demo".into(),
        host_name: "style_judge".into(),
        host_version: "0".into(),
        default_app_data_dir: root.join("app-data"),
        config_dir: root.join("config"),
        dev_mode: true,
        embedder: EmbedderChoice::Disabled,
        chat: ChatChoice::Disabled,
        speech: SpeechChoice::Disabled,
    })
    .expect("container");

    let label_arg = |i: usize| -> StyleLabel {
        args.get(i)
            .and_then(|l| l.parse().ok())
            .expect("a label: text_messages, conversations, essays, professional, social, other")
    };
    match args[2].as_str() {
        "profile" => {
            let label = label_arg(3);
            for p in c
                .style_profiles(pai_domain::ids::WritingProfileId::DEFAULT)
                .unwrap()
                .into_iter()
                .filter(|p| p.label == label)
            {
                for o in p.observations {
                    let state = match o.owner_override {
                        Some(ObservationOverride::Hidden) => " (hidden)",
                        Some(ObservationOverride::Corrected(_)) => " (reworded)",
                        None => "",
                    };
                    println!(
                        "{}  {}{state}",
                        o.key,
                        pai_domain::style_eval::prompt_wording(&o.observed)
                    );
                }
            }
        }
        "hide" => {
            let label = label_arg(3);
            let key: ObservationKey = args
                .get(4)
                .and_then(|k| k.parse().ok())
                .expect("an observation key");
            c.set_observation_override(label, &key, Some(ObservationOverride::Hidden))
                .expect("hide");
            println!("hidden {key} in {}", label.code());
        }
        "briefs" => {
            for label in StyleLabel::ALL {
                for case in c.list_style_test_cases(label).unwrap() {
                    let text = c.get_writing_sample(case.sample.id).unwrap().text;
                    println!(
                        "==================== SAMPLE {} ({}, {} trial(s))",
                        case.sample.id,
                        label.code(),
                        case.trials
                    );
                    println!(
                        "---- BRIEF ({})\nTopic: {}",
                        case.case.source.code(),
                        case.case.brief.topic()
                    );
                    for p in case.case.brief.key_points() {
                        println!("- {p}");
                    }
                    println!("---- ORIGINAL\n{}", text.trim());
                }
            }
        }
        "brief" => {
            let sample = args.get(3).and_then(|s| s.parse().ok()).expect("sample id");
            let file = std::fs::read_to_string(args.get(4).expect("brief file")).expect("brief file");
            let case = StyleLabel::ALL
                .into_iter()
                .flat_map(|l| c.list_style_test_cases(l).unwrap())
                .find(|t| t.sample.id == sample)
                .expect("a held-out sample");
            // The drafts of an existing trial were written from the old brief.
            assert!(case.trials == 0, "this sample already has a trial");
            let brief = DraftBrief::parse_proposal(&file, case.case.brief.language()).expect("brief");
            c.set_style_test_case(sample, brief, BriefSource::ModelEdited)
                .expect("set brief");
            println!("brief replaced for {sample}");
        }
        "show" => {
            for label in StyleLabel::ALL {
                for case in c.list_style_test_cases(label).unwrap() {
                    let Some(trial) = case.pending_trial else { continue };
                    let view = c.get_blind_trial(trial).unwrap();
                    println!("==================== TRIAL {trial} ({})", label.code());
                    println!("---- BRIEF\n{}", case.case.brief.full_text());
                    println!("---- ORIGINAL\n{}", view.original.trim());
                    for (i, d) in view.drafts.iter().enumerate() {
                        println!("---- DRAFT {}\n{}", i + 1, d.trim());
                    }
                }
            }
        }
        "judge" => {
            let n = |i: usize| -> u8 { args.get(i).and_then(|s| s.parse().ok()).expect("numbers") };
            let best = n(4);
            assert!((1..=3).contains(&best), "best is 1, 2 or 3");
            c.judge_style_trial(
                args[3].parse().expect("trial id"),
                &JudgmentInput {
                    best_position: usize::from(best - 1),
                    ratings: [n(5), n(6), n(7)],
                    edit: None,
                },
            )
            .expect("judge");
            println!("judged {}", args[3]);
        }
        "results" => {
            for r in c.style_test_results().unwrap() {
                println!(
                    "{} — n = {}{}",
                    r.label.code(),
                    r.n,
                    if r.too_few { " (too few)" } else { "" }
                );
                for a in r.arms {
                    println!(
                        "  arm {}: wins {} ({:.0}%), mean rating {:.2}, profile distance {}, \
                         copied 8-grams {:.0}%, longest copy {:.0}, possible new facts {:.1} \
                         ({:.1} from examples), copy-guard rewrites {:.2}, off-brief {:.0}%, \
                         drift-guard rewrites {:.2}, borrowed {}",
                        a.arm.code(),
                        a.wins,
                        a.win_rate * 100.0,
                        a.mean_rating,
                        a.mean_profile_distance.map_or("–".into(), |d| format!("{d:.2}")),
                        a.mean_copy_share * 100.0,
                        a.mean_longest_copy,
                        a.mean_unsupported,
                        a.mean_lifted,
                        a.mean_rewrites,
                        a.mean_off_brief * 100.0,
                        a.mean_drift_rewrites,
                        a.mean_borrowed
                            .map_or("–".into(), |b| format!("{:.0}%", b * 100.0))
                    );
                }
            }
        }
        other => {
            eprintln!("unknown command {other}");
            std::process::exit(2);
        }
    }
}
