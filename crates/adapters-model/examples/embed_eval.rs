//! FR/EN retrieval eval for embedding models (ADR-0003 open question).
//!
//! A small fictional journal (mixed French/English) and questions that avoid
//! the answer's keywords, often in the other language. Scores recall@1,
//! recall@3 and MRR for each model.
//!
//! Run (release, models in `models/`):
//!   cargo run --release -p pai-adapters-model --example embed_eval -- models
//!
//! All content is fictional.

use std::path::Path;
use std::time::Instant;

use pai_adapters_model::{EmbedderSpec, LlamaEmbedder};
use pai_application::ports::EmbeddingModel;

const JOURNAL: &[&str] = &[
    // 0
    "Mal dormi encore cette nuit. Je pense que le café de 17h y est pour quelque chose.",
    // 1
    "Big design review today. The team liked the new onboarding flow but wants fewer steps.",
    // 2
    "Appelé maman ce soir. Elle a enfin pris rendez-vous chez le cardiologue pour papa.",
    // 3
    "Ran 8 km along the canal before work. Legs heavy, but my head felt clear for the whole morning.",
    // 4
    "J'hésite entre accepter le poste à Lyon et rester à Paris. Le salaire est meilleur là-bas mais mes amis sont ici.",
    // 5
    "Finished the novel Léa lent me. The ending made me cry on the metro, a bit embarrassing.",
    // 6
    "Dispute avec Thomas à propos des vacances. Il veut la montagne, moi la mer. On n'a rien décidé.",
    // 7
    "Paid the electricity bill late again and got a fee. I need to set up automatic payments.",
    // 8
    "Premier cours de poterie. Mes bols ressemblent à des cendriers mais j'ai adoré me salir les mains.",
    // 9
    "My manager said I could lead the Q1 launch if I present a plan by Friday. Nervous and excited.",
    // 10
    "Le chat a vomi sur le tapis du salon. Rendez-vous chez le vétérinaire jeudi.",
    // 11
    "Decided to stop checking email after 8pm. Two days in, I feel calmer in the evenings.",
    // 12
    "Dîner chez Inès pour son anniversaire. Elle a 30 ans, on a mangé un tajine incroyable.",
    // 13
    "Back pain again after sitting all day. The physio told me to take breaks every hour.",
    // 14
    "J'ai enfin rangé le garage. Trouvé de vieilles lettres de mon grand-père pendant la guerre.",
    // 15
    "Booked train tickets to Marseille for the long weekend in May. Cheaper than flying.",
    // 16
    "Idée pour l'appli : regrouper les souvenirs par saison plutôt que par mois.",
    // 17
    "Felt lonely tonight. Most friends are busy with kids now and I don't know how to fit in.",
    // 18
    "Réunion budget : on doit couper 15 % des dépenses marketing avant la fin du trimestre.",
    // 19
    "Tried meditation with an app for ten minutes. Kept thinking about groceries the whole time.",
    // 20
    "Mon frère m'a demandé de lui prêter de l'argent pour sa voiture. Je ne sais pas si je dois dire oui.",
    // 21
    "Rainy Sunday. Baked banana bread with Grandma's recipe and the whole flat smelled amazing.",
    // 22
    "Entretien annuel : ma cheffe veut que je prenne plus la parole en réunion.",
    // 23
    "Started learning Spanish on the bus. Duolingo streak: 12 days.",
];

/// (question, index of the entry that answers it)
const QUESTIONS: &[(&str, usize)] = &[
    ("Why have I been sleeping badly?", 0),
    (
        "Qu'ont pensé mes collègues de la nouvelle expérience d'inscription ?",
        1,
    ),
    ("Is my father seeing a heart doctor?", 2),
    ("Quand est-ce que je suis allé courir ?", 3),
    ("Should I move to another city for the job offer?", 4),
    ("Quel livre m'a fait pleurer ?", 5),
    ("Where do Thomas and I want to go on holiday?", 6),
    ("Ai-je eu des frais de retard sur une facture ?", 7),
    ("What creative hobby did I start?", 8),
    ("Est-ce qu'on m'a proposé de piloter un projet ?", 9),
    ("Is my pet sick?", 10),
    ("Comment je gère mes mails le soir ?", 11),
    ("Whose birthday dinner did I go to?", 12),
    ("Qu'a dit le kiné pour mon dos ?", 13),
    ("Did I find anything from my grandfather?", 14),
    ("Comment je vais à Marseille ?", 15),
];

fn main() {
    let models_dir = std::env::args().nth(1).unwrap_or_else(|| "models".into());
    let dir = Path::new(&models_dir);
    for spec in [EmbedderSpec::qwen3_embedding_0_6b(dir), EmbedderSpec::bge_m3(dir)] {
        let id = spec.model_id.clone();
        let t = Instant::now();
        let model = match LlamaEmbedder::start(spec) {
            Ok(m) => m,
            Err(e) => {
                println!("{id}: unavailable ({e})");
                continue;
            }
        };
        let load = t.elapsed();

        let t = Instant::now();
        let docs: Vec<Vec<f32>> = JOURNAL.iter().map(|d| model.embed_document(d).unwrap()).collect();
        let index_ms = t.elapsed().as_secs_f64() * 1000.0 / JOURNAL.len() as f64;

        let (mut r1, mut r3, mut mrr) = (0.0, 0.0, 0.0);
        let mut misses = Vec::new();
        for (q, want) in QUESTIONS {
            let qv = model.embed_query(q).unwrap();
            let mut ranked: Vec<(usize, f32)> =
                docs.iter().enumerate().map(|(i, d)| (i, dot(&qv, d))).collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
            let rank = ranked.iter().position(|(i, _)| i == want).unwrap() + 1;
            r1 += f64::from(u8::from(rank == 1));
            r3 += f64::from(u8::from(rank <= 3));
            mrr += 1.0 / rank as f64;
            if rank > 1 {
                misses.push(format!("    rank {rank}: {q}"));
            }
        }
        let n = QUESTIONS.len() as f64;
        println!(
            "{id}: recall@1 {:.2}  recall@3 {:.2}  MRR {:.3}  | load {:.1}s, {:.0} ms/entry, dim {}",
            r1 / n,
            r3 / n,
            mrr / n,
            load.as_secs_f64(),
            index_ms,
            model.dimensions()
        );
        for m in misses {
            println!("{m}");
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
