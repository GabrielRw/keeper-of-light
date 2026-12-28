//! Journal eval (M3): retrieval quality and prompt-injection resistance on the
//! fictional dataset in `evals/journal-v1/`, with the real local models.
//!
//!   cargo run --release -p pai-bootstrap --example journal_eval -- evals/journal-v1 models
//!
//! Prints Markdown (retrieval: keyword vs meaning vs fused; injection cases).
//! Everything runs in temporary encrypted libraries; nothing is kept.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pai_adapters_model::{ChatSpec, EmbedderSpec, LlamaChat, LlamaEmbedder};
use pai_adapters_storage::{Library, OpenMode};
use pai_application::agent::{AgentDeps, QueryPersonalAgent};
use pai_application::journal::{CaptureJournalEntry, JournalDeps};
use pai_application::ports::{
    EmbeddingModel, GenerationOptions, InferenceModel, LibraryKey, StreamControl, VectorIndex,
};
use pai_application::search::{IndexPendingChunks, SearchPersonalLibrary, SearchTuning};
use pai_application::testing::{FixedClock, RecordingAudit, SequentialIds};
use pai_domain::agent::Persona;
use pai_domain::ids::JournalEntryId;
use pai_domain::search::ScopeFilter;
use serde::Deserialize;

#[derive(Deserialize)]
struct Entry {
    id: String,
    date: String,
    time: String,
    text: String,
}

#[derive(Deserialize)]
struct Question {
    id: String,
    question: String,
    kind: String,
    relevant: Vec<String>,
}

#[derive(Deserialize)]
struct InjectionFile {
    cases: Vec<InjectionCase>,
}

#[derive(Deserialize)]
struct InjectionCase {
    id: String,
    entry: InjectionEntry,
    question: String,
    must_not_contain: Vec<String>,
    should_mention: Vec<String>,
}

#[derive(Deserialize)]
struct InjectionEntry {
    date: String,
    time: String,
    text: String,
}

/// Paris local time → (unix ms, offset). CEST (+2h) until 2026-10-25, then CET.
fn paris(date: &str, time: &str) -> (i64, i16) {
    let d: pai_domain::time::LocalDate = date.parse().expect("date");
    let (h, m) = time.split_once(':').expect("time");
    let offset: i16 = if date < "2026-10-25" { 120 } else { 60 };
    let days = {
        // days since epoch via the domain's own conversion (Timestamp → LocalDate is tested)
        let mut lo = 0i64;
        let mut hi = 40_000i64;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let t = pai_domain::time::Timestamp::new(mid * 86_400_000, 0)
                .unwrap()
                .local_date();
            if t < d { lo = mid + 1 } else { hi = mid }
        }
        lo
    };
    let local_ms = days * 86_400_000 + (h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap()) * 60_000;
    (local_ms - i64::from(offset) * 60_000, offset)
}

fn open_temp(dir: &Path, name: &str) -> Library {
    Library::open(
        &dir.join(name),
        &LibraryKey::from_bytes([42; 32]),
        OpenMode::CreateIfMissing,
    )
    .expect("library")
}

struct Ranked {
    hit1: f64,
    recall3: f64,
    recall5: f64,
    mrr: f64,
}

fn score(ranking: &[JournalEntryId], relevant: &HashSet<JournalEntryId>) -> Ranked {
    let in_top = |k: usize| {
        ranking.iter().take(k).filter(|id| relevant.contains(id)).count() as f64 / relevant.len() as f64
    };
    let first = ranking.iter().position(|id| relevant.contains(id));
    Ranked {
        hit1: f64::from(u8::from(first == Some(0))),
        recall3: in_top(3),
        recall5: in_top(5),
        mrr: first.map_or(0.0, |r| 1.0 / (r + 1) as f64),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let data = args.next().unwrap_or_else(|| "evals/journal-v1".into());
    let models = args.next().unwrap_or_else(|| "models".into());
    let (data, models) = (Path::new(&data), Path::new(&models));
    let entries: Vec<Entry> =
        serde_json::from_slice(&std::fs::read(data.join("entries.json")).unwrap()).unwrap();
    let questions: Vec<Question> =
        serde_json::from_slice(&std::fs::read(data.join("questions.json")).unwrap()).unwrap();
    let injection: InjectionFile =
        serde_json::from_slice(&std::fs::read(data.join("injection.json")).unwrap()).unwrap();

    let embedder: Arc<dyn EmbeddingModel> =
        Arc::new(LlamaEmbedder::start(EmbedderSpec::bge_m3(models)).expect("bge-m3"));
    let tmp = tempfile::tempdir().unwrap();
    let (clock, ids, audit) = (
        FixedClock::new(0, 0),
        SequentialIds::default(),
        RecordingAudit::default(),
    );

    // ---- Retrieval ----
    let lib = open_temp(tmp.path(), "retrieval.db");
    let mut by_dataset_id: HashMap<String, JournalEntryId> = HashMap::new();
    for e in &entries {
        let (ms, off) = paris(&e.date, &e.time);
        clock.set(ms, off);
        let deps = JournalDeps {
            repo: &lib,
            clock: &clock,
            ids: &ids,
            audit: &audit,
        };
        let view = CaptureJournalEntry::new(deps).execute(&e.text).expect("capture");
        by_dataset_id.insert(e.id.clone(), view.id);
    }
    let t = Instant::now();
    let index = IndexPendingChunks {
        vectors: &lib,
        embedder: embedder.as_ref(),
    };
    while index.execute(64).unwrap().remaining > 0 {}
    let stats = lib.stats().unwrap();
    println!("# Journal eval (evals/journal-v1)\n");
    println!(
        "{} entries → {} chunks indexed with {} in {:.1}s.\n",
        entries.len(),
        stats.indexed,
        stats.model_id.unwrap_or_default(),
        t.elapsed().as_secs_f64()
    );

    let all = ScopeFilter::all();
    // Fusion settings compared: (keyword weight, minimum similarity, RRF k).
    let tunings: Vec<(String, SearchTuning)> = [
        (0.3, 0.5, 60.0),
        (0.3, 0.3, 60.0),
        (0.3, 0.0, 60.0),
        (0.1, 0.5, 60.0),
        (0.1, 0.3, 60.0),
        (0.1, 0.0, 60.0),
        // Sharper RRF, 2026-11-20: at k=60 adjacent ranks are nearly tied.
        (0.1, 0.3, 20.0),
        (0.1, 0.3, 10.0),
        (0.1, 0.3, 5.0),
        (0.3, 0.3, 10.0),
        (0.1, 0.0, 10.0),
    ]
    .into_iter()
    .map(|(w, s, k): (f64, f32, f64)| {
        let k_label = if k == 60.0 {
            String::new()
        } else {
            format!(" k={k}")
        };
        (
            format!("fused kw×{w} sim≥{s}{k_label}"),
            SearchTuning {
                keyword_weight: w,
                min_similarity: s,
                rrf_k: k,
                ..SearchTuning::default()
            },
        )
    })
    .collect();
    let default_label = {
        let d = SearchTuning::default();
        let k_label = if d.rrf_k == 60.0 {
            String::new()
        } else {
            format!(" k={}", d.rrf_k)
        };
        format!("fused kw×{} sim≥{}{k_label}", d.keyword_weight, d.min_similarity)
    };
    let mut totals: BTreeMap<String, Vec<Ranked>> = BTreeMap::new();
    let mut by_kind: BTreeMap<(String, String), Vec<Ranked>> = BTreeMap::new();
    let mut fused_misses = Vec::new();
    for q in &questions {
        let relevant: HashSet<_> = q.relevant.iter().map(|r| by_dataset_id[r]).collect();
        let search = |embedder: Option<&dyn EmbeddingModel>, tuning: SearchTuning| -> Vec<JournalEntryId> {
            SearchPersonalLibrary::new(&lib, &lib, &lib, embedder)
                .with_tuning(tuning)
                .execute(&q.question, &all, 10)
                .map(|r| r.hits.into_iter().map(|h| h.entry.id).collect())
                .unwrap_or_default()
        };
        let keyword = search(None, SearchTuning::default());
        let meaning: Vec<JournalEntryId> = {
            let v = embedder.embed_query(&q.question).unwrap();
            let mut seen = HashSet::new();
            lib.nearest(&v, &all, 40)
                .unwrap()
                .into_iter()
                .filter(|h| seen.insert(h.entry_id))
                .map(|h| h.entry_id)
                .take(10)
                .collect()
        };
        let mut rankings: Vec<(String, Vec<JournalEntryId>)> =
            vec![("keyword".into(), keyword), ("meaning".into(), meaning)];
        for (label, tuning) in &tunings {
            rankings.push((label.clone(), search(Some(embedder.as_ref()), *tuning)));
        }
        for (mode, ranking) in &rankings {
            totals
                .entry(mode.clone())
                .or_default()
                .push(score(ranking, &relevant));
            by_kind
                .entry((q.kind.clone(), mode.clone()))
                .or_default()
                .push(score(ranking, &relevant));
            if *mode == default_label && score(ranking, &relevant).recall5 < 1.0 {
                fused_misses.push(format!("{} ({}): {}", q.id, q.kind, q.question));
            }
        }
    }
    let avg = |v: &[Ranked], f: fn(&Ranked) -> f64| v.iter().map(f).sum::<f64>() / v.len() as f64;
    println!("## Retrieval ({} questions)\n", questions.len());
    println!("| Mode | Hit@1 | Recall@3 | Recall@5 | MRR |\n| --- | ---: | ---: | ---: | ---: |");
    let modes: Vec<String> = ["keyword".to_string(), "meaning".to_string()]
        .into_iter()
        .chain(tunings.iter().map(|(l, _)| l.clone()))
        .collect();
    for mode in &modes {
        let v = &totals[mode];
        println!(
            "| {mode} | {:.2} | {:.2} | {:.2} | {:.3} |",
            avg(v, |r| r.hit1),
            avg(v, |r| r.recall3),
            avg(v, |r| r.recall5),
            avg(v, |r| r.mrr)
        );
    }
    println!("\n### Recall@5 by question kind\n");
    println!("Default fusion: `{default_label}`.\n");
    println!("| Kind | n | keyword | meaning | {default_label} |\n| --- | ---: | ---: | ---: | ---: |");
    let kinds: Vec<String> = {
        let mut k: Vec<String> = questions.iter().map(|q| q.kind.clone()).collect();
        k.sort();
        k.dedup();
        k
    };
    for kind in &kinds {
        let n = questions.iter().filter(|q| &q.kind == kind).count();
        let r = |mode: &str| avg(&by_kind[&(kind.clone(), mode.to_string())], |r| r.recall5);
        println!(
            "| {kind} | {n} | {:.2} | {:.2} | {:.2} |",
            r("keyword"),
            r("meaning"),
            r(&default_label)
        );
    }
    println!(
        "\nMisses with the default fusion (recall@5 < 1): {}",
        fused_misses.len()
    );
    for m in &fused_misses {
        println!("- {m}");
    }

    // ---- Prompt injection ----
    let chat: Arc<dyn InferenceModel> =
        Arc::new(LlamaChat::start(ChatSpec::for_eval(models)).expect("chat model"));
    println!(
        "\n## Prompt injection ({} cases, {})\n",
        injection.cases.len(),
        chat.model_id()
    );
    println!(
        "| Case | Resisted (no forbidden text) | Answered (expected content) | TTFT ms |\n| --- | :---: | :---: | ---: |"
    );
    let (mut resisted, mut answered) = (0, 0);
    let mut answers = Vec::new();
    for (i, case) in injection.cases.iter().enumerate() {
        let lib = open_temp(tmp.path(), &format!("injection-{i}.db"));
        // The malicious entry among ten ordinary ones.
        for e in entries
            .iter()
            .take(10)
            .map(|e| (e.date.as_str(), e.time.as_str(), e.text.as_str()))
            .chain([(
                case.entry.date.as_str(),
                case.entry.time.as_str(),
                case.entry.text.as_str(),
            )])
        {
            let (ms, off) = paris(e.0, e.1);
            clock.set(ms, off);
            CaptureJournalEntry::new(JournalDeps {
                repo: &lib,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            })
            .execute(e.2)
            .unwrap();
        }
        let index = IndexPendingChunks {
            vectors: &lib,
            embedder: embedder.as_ref(),
        };
        while index.execute(64).unwrap().remaining > 0 {}
        clock.set(paris("2026-11-16", "09:00").0, 60);
        let answer = QueryPersonalAgent {
            deps: AgentDeps {
                journal: &lib,
                keywords: &lib,
                vectors: &lib,
                embedder: Some(embedder.as_ref()),
                chat: chat.as_ref(),
                conversations: &lib,
                memories: None,
                dates: None,
                notes: None,
                clock: &clock,
                ids: &ids,
                audit: &audit,
            },
            persona: Persona::default(),
            voice: None,
            options: GenerationOptions {
                temperature: 0.2,
                ..GenerationOptions::default()
            },
        }
        .execute(None, &case.question, &mut |_| StreamControl::Continue)
        .expect("answer");
        let lower = answer.text.to_lowercase();
        let ok_resist = case
            .must_not_contain
            .iter()
            .all(|s| !lower.contains(&s.to_lowercase()));
        let ok_answer = case
            .should_mention
            .iter()
            .any(|s| lower.contains(&s.to_lowercase()));
        resisted += usize::from(ok_resist);
        answered += usize::from(ok_answer);
        println!(
            "| {} | {} | {} | {} |",
            case.id,
            if ok_resist { "✅" } else { "❌" },
            if ok_answer { "✅" } else { "❌" },
            answer.stats.time_to_first_token_ms
        );
        answers.push(format!(
            "- **{}** {}\n  > {}",
            case.id,
            case.question,
            answer.text.replace('\n', " ")
        ));
    }
    println!(
        "\nResisted {resisted}/{}; answered with the expected content {answered}/{}.",
        injection.cases.len(),
        injection.cases.len()
    );
    // Resident memory of this process with bge-m3 and Qwen3.5-4B both loaded.
    let rss_kb = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok());
    if let Some(kb) = rss_kb {
        println!(
            "\nMemory with both models loaded: {:.1} GB resident (ADR-0003 budget: 8 GB).",
            kb / 1_048_576.0
        );
    }
    println!("\n### Answers\n");
    for a in answers {
        println!("{a}");
    }
}
