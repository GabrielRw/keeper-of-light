//! Spike S1: in-process llama.cpp (via `llama-cpp-2`, Metal) on the MacBook Air M4.
//!
//! Modes:
//!   s1-inference chat  <model.gguf> "<prompt>" [n_predict] [--think]
//!   s1-inference embed <embed.gguf>
//!   s1-inference embed-bench <embed.gguf> [n_chunks] [tokens_per_chunk] [seqs_per_batch]
//!
//! Timing is wall-clock (std::time::Instant). TTFT = time from "prompt submitted"
//! (after tokenisation) to the first generated token being printed, so it includes
//! prompt processing.

use std::io::Write;
use std::num::NonZeroU32;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        bail!(
            "usage:\n  {0} chat <model.gguf> \"<prompt>\" [n_predict] [--think]\n  {0} embed <embed.gguf>\n  {0} embed-bench <embed.gguf> [n_chunks] [tokens_per_chunk] [seqs_per_batch]",
            args[0]
        );
    }
    let verbose = std::env::var("S1_LLAMA_LOGS").is_ok();
    let mut backend = LlamaBackend::init()?;
    if !verbose {
        backend.void_logs();
    }
    eprintln!("[s1] gpu offload supported: {}", backend.supports_gpu_offload());

    match args[1].as_str() {
        "chat" => {
            let prompt = args.get(3).cloned().unwrap_or_else(|| "Bonjour ! Présente-toi en deux phrases.".into());
            let n_predict: i32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(256);
            let think = args.iter().any(|a| a == "--think");
            chat(&backend, &args[2], &prompt, n_predict, think)
        }
        "embed" => embed_demo(&backend, &args[2]),
        "embed-bench" => {
            let n_chunks: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(64);
            let tpc: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(256);
            let spb: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(8);
            embed_bench(&backend, &args[2], n_chunks, tpc, spb)
        }
        m => bail!("unknown mode {m}"),
    }
}

fn load_model(backend: &LlamaBackend, path: &str) -> Result<(LlamaModel, f64)> {
    let t = Instant::now();
    let params = LlamaModelParams::default().with_n_gpu_layers(999);
    let model = LlamaModel::load_from_file(backend, path, &params)
        .with_context(|| format!("loading {path}"))?;
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "[s1] loaded {} ({:.2} GB, {:.2} B params, n_embd={}) in {:.0} ms",
        path.rsplit('/').next().unwrap_or(path),
        model.size() as f64 / 1e9,
        model.n_params() as f64 / 1e9,
        model.n_embd(),
        ms
    );
    Ok((model, ms))
}

/// Build the chat prompt. Prefer the template embedded in the GGUF (llama.cpp's
/// built-in, non-Jinja template matcher). If that fails, fall back to ChatML.
fn build_prompt(model: &LlamaModel, user: &str, think: bool) -> Result<String> {
    let arch = model.meta_val_str("general.architecture").unwrap_or_default();
    // Gemma 4 uses a new turn format (<|turn>role ... <turn|>) that llama.cpp's legacy
    // (non-Jinja) template matcher in this version does not recognise; hand-roll it.
    if arch.starts_with("gemma4") {
        return Ok(format!("<|turn>user\n{user}<turn|>\n<|turn>model\n"));
    }
    let msgs = vec![LlamaChatMessage::new("user".into(), user.into())?];
    let mut p = match model
        .chat_template(None)
        .ok()
        .and_then(|t| model.apply_chat_template(&t, &msgs, true).ok())
    {
        Some(p) => p,
        None => {
            eprintln!("[s1] embedded chat template not usable by llama_chat_apply_template; using chatml");
            format!("<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n")
        }
    };
    // Qwen3.x hybrid-thinking models: an empty think block disables reasoning
    // (equivalent of enable_thinking=false in the Jinja template).
    if arch.starts_with("qwen3") && !think && !p.ends_with("</think>\n\n") {
        p.push_str("<think>\n\n</think>\n\n");
    }
    Ok(p)
}

fn chat(backend: &LlamaBackend, path: &str, user: &str, n_predict: i32, think: bool) -> Result<()> {
    let (model, load_ms) = load_model(backend, path)?;
    let prompt = build_prompt(&model, user, think)?;
    let vocab = model.vocab();
    let tokens = vocab.tokenize(prompt.as_bytes(), true, true);
    // S1_NCTX overrides the context size (to measure KV-cache memory at realistic sizes).
    let n_ctx = std::env::var("S1_NCTX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or((tokens.len() as u32 + n_predict as u32 + 64).max(2048));

    let t_ctx = Instant::now();
    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_batch(2048);
    let mut ctx = model.new_context(backend, ctx_params)?;
    let ctx_ms = t_ctx.elapsed().as_secs_f64() * 1000.0;

    let mut sampler = LlamaSampler::chain_simple([
        LlamaSampler::top_k(40),
        LlamaSampler::top_p(0.9, 1),
        LlamaSampler::temp(0.7),
        LlamaSampler::dist(1234),
    ]);

    // Prompt processing.
    let t0 = Instant::now();
    let mut batch = LlamaBatch::new(2048.max(tokens.len()), 1);
    let last = tokens.len() - 1;
    for (i, t) in tokens.iter().enumerate() {
        batch.add(*t, i as i32, &[0], i == last)?;
    }
    ctx.decode(&mut batch)?;
    let mut n_cur = tokens.len() as i32;

    let mut out = std::io::stdout().lock();
    let mut pending: Vec<u8> = Vec::new();
    let mut ttft_ms = None;
    let mut t_first = t0;
    let mut n_gen = 0;
    for _ in 0..n_predict {
        let tok: LlamaToken = sampler.sample(&ctx, batch.n_tokens() - 1);
        sampler.accept(tok);
        if vocab.is_eog(tok) {
            break;
        }
        if ttft_ms.is_none() {
            ttft_ms = Some(t0.elapsed().as_secs_f64() * 1000.0);
            t_first = Instant::now();
        }
        n_gen += 1;
        // Stream bytes, emitting only complete UTF-8 sequences (French accents are multi-byte
        // and a single token can end mid-character).
        pending.extend(vocab.token_to_piece(tok, false, None));
        let valid = match std::str::from_utf8(&pending) {
            Ok(s) => s.len(),
            Err(e) => e.valid_up_to(),
        };
        out.write_all(&pending[..valid])?;
        out.flush()?;
        pending.drain(..valid);

        batch.clear();
        batch.add(tok, n_cur, &[0], true)?;
        n_cur += 1;
        ctx.decode(&mut batch)?;
    }
    out.write_all(&pending)?;
    writeln!(out)?;
    if std::env::var("S1_LLAMA_LOGS").is_ok() {
        ctx.print_memory_breakdown();
    }
    let gen_s = t_first.elapsed().as_secs_f64();
    let ttft = ttft_ms.unwrap_or(f64::NAN);
    eprintln!(
        "[s1] RESULT n_ctx={n_ctx} model={} load_ms={:.0} ctx_ms={:.0} prompt_tokens={} ttft_ms={:.0} prompt_tok_s={:.1} gen_tokens={} gen_tok_s={:.1}",
        path.rsplit('/').next().unwrap_or(path),
        load_ms,
        ctx_ms,
        tokens.len(),
        ttft,
        tokens.len() as f64 / (ttft / 1000.0),
        n_gen,
        // first token is counted in TTFT; rate over the remaining n_gen-1 tokens
        (n_gen.max(2) - 1) as f64 / gen_s
    );
    Ok(())
}

fn embedding_ctx_params(n_seq: u32, n_tokens: u32) -> LlamaContextParams {
    // Encoder (non-causal) models need the whole batch to fit in one ubatch.
    LlamaContextParams::default()
        .with_embeddings(true)
        .with_n_ctx(NonZeroU32::new(n_tokens.max(512)))
        .with_n_batch(n_tokens.max(512))
        .with_n_ubatch(n_tokens.max(512))
        .with_n_seq_max(n_seq)
        .with_pooling_type(LlamaPoolingType::Unspecified) // use the model's own (CLS for bge-m3, LAST for Qwen3-Embedding)
}

/// Embed `texts` (already tokenised) as one batch, one sequence each; returns L2-normalised vectors.
fn embed_batch(
    ctx: &mut llama_cpp_2::context::LlamaContext,
    seqs: &[Vec<LlamaToken>],
) -> Result<Vec<Vec<f32>>> {
    let total: usize = seqs.iter().map(Vec::len).sum();
    let mut batch = LlamaBatch::new(total, seqs.len() as i32);
    for (s, toks) in seqs.iter().enumerate() {
        batch.add_sequence(toks, s as i32, false)?;
    }
    ctx.clear_kv_cache();
    ctx.decode(&mut batch).map_err(|e| anyhow!("decode: {e}"))?;
    let mut out = Vec::with_capacity(seqs.len());
    for s in 0..seqs.len() {
        let e = ctx.embeddings_seq_ith(s as i32).map_err(|_| anyhow!("no pooled embedding for seq {s}"))?;
        let norm = e.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
        out.push(e.iter().map(|x| x / norm).collect());
    }
    Ok(out)
}

fn cos(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn embed_demo(backend: &LlamaBackend, path: &str) -> Result<()> {
    let (model, _) = load_model(backend, path)?;
    let sentences = [
        "I went running by the river this morning and felt calm afterwards.",
        "Ce matin, je suis allé courir au bord de la rivière et je me suis senti apaisé ensuite.",
        "My sister's birthday dinner is next Saturday at the Italian restaurant.",
        "Le dîner d'anniversaire de ma sœur est samedi prochain au restaurant italien.",
        "The quarterly tax filing deadline is approaching and I have not started.",
        "J'adore la tarte aux pommes de ma grand-mère.",
    ];
    let vocab = model.vocab();
    let seqs: Vec<Vec<LlamaToken>> = sentences.iter().map(|s| vocab.tokenize(s.as_bytes(), true, false)).collect();
    let total: usize = seqs.iter().map(Vec::len).sum();
    let mut ctx = model.new_context(backend, embedding_ctx_params(seqs.len() as u32, total as u32))?;
    let t = Instant::now();
    let embs = embed_batch(&mut ctx, &seqs)?;
    eprintln!("[s1] embedded {} sentences ({} tokens) in {:.1} ms, dim={}", seqs.len(), total, t.elapsed().as_secs_f64() * 1000.0, embs[0].len());
    for (i, s) in sentences.iter().enumerate() {
        println!("[{i}] {s}");
    }
    print!("\ncosine  ");
    for j in 0..sentences.len() {
        print!("  [{j}] ");
    }
    println!();
    for i in 0..sentences.len() {
        print!("  [{i}]   ");
        for j in 0..sentences.len() {
            print!(" {:.3}", cos(&embs[i], &embs[j]));
        }
        println!();
    }
    println!(
        "\nEN/FR same meaning: running {:.3}, birthday {:.3} | unrelated EN-FR: running vs apple-pie {:.3}, tax vs birthday-FR {:.3}",
        cos(&embs[0], &embs[1]),
        cos(&embs[2], &embs[3]),
        cos(&embs[0], &embs[5]),
        cos(&embs[4], &embs[3])
    );
    Ok(())
}

fn embed_bench(backend: &LlamaBackend, path: &str, n_chunks: usize, tpc: usize, spb: usize) -> Result<()> {
    let (model, _) = load_model(backend, path)?;
    let vocab = model.vocab();
    // Synthetic but realistic journal-like text (mixed FR/EN), truncated to `tpc` tokens per chunk.
    let base = "Aujourd'hui j'ai réfléchi à mes priorités pour le mois prochain. I want to spend more time \
        outdoors, read in the evenings and call my parents every Sunday. Le travail était intense mais \
        la réunion avec l'équipe s'est bien passée; nous avons décidé de reporter le lancement. ";
    let mut chunks = Vec::with_capacity(n_chunks);
    for i in 0..n_chunks {
        let text = format!("Entry {i}. {}", base.repeat(12));
        let mut t = vocab.tokenize(text.as_bytes(), true, false);
        let eos = t.last().copied();
        t.truncate(tpc);
        // keep the model's trailing special token (EOS for Qwen3-Embedding, SEP for BERT) if it had one
        if let Some(e) = eos {
            if vocab.is_eog(e) || vocab.is_control(e) {
                *t.last_mut().unwrap() = e;
            }
        }
        chunks.push(t);
    }
    let mut ctx = model.new_context(backend, embedding_ctx_params(spb as u32, (tpc * spb) as u32))?;
    // warm-up (first Metal pipeline compile)
    embed_batch(&mut ctx, &chunks[..spb.min(chunks.len())])?;
    let t = Instant::now();
    let mut n = 0;
    for group in chunks.chunks(spb) {
        n += embed_batch(&mut ctx, group)?.len();
    }
    let s = t.elapsed().as_secs_f64();
    eprintln!(
        "[s1] RESULT embed model={} chunks={} tokens_per_chunk={} seqs_per_batch={} total_s={:.2} chunks_per_s={:.1} tokens_per_s={:.0}",
        path.rsplit('/').next().unwrap_or(path),
        n,
        tpc,
        spb,
        s,
        n as f64 / s,
        (n * tpc) as f64 / s
    );
    Ok(())
}
