//! `InferenceModel` on llama.cpp (ADR-0003): a chat model served by one
//! worker thread that owns the model and a reusable context.
//!
//! Prompts are built by rendering the GGUF's own `tokenizer.chat_template`
//! with minijinja. llama.cpp's built-in matcher silently mishandles some
//! models (S1: Gemma 4), so an unknown or broken template is an error, never a
//! silent fallback.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use pai_application::ports::{
    ChatMessage, ChatRole, GenerationOptions, GenerationStats, InferenceModel, ModelError, StreamControl,
};

use pai_domain::agent::MINISTRAL_3_8B_ID;

use crate::embedder::{backend, verify_sha256};

/// Prompt tokens decoded per batch.
const BATCH: usize = 1024;

#[derive(Debug, Clone)]
pub struct ChatSpec {
    pub path: PathBuf,
    /// Expected SHA-256; `None` skips the check (the model manager verified it).
    pub sha256: Option<String>,
    pub model_id: String,
    /// Context window (prompt + answer), in tokens.
    pub context_tokens: u32,
    /// Ask the template not to emit a reasoning block (Qwen3.5 thinks by default).
    pub disable_thinking: bool,
}

impl ChatSpec {
    /// Qwen3.5-4B Q4_K_M (Apache-2.0): the default chat model (ADR-0003).
    pub fn qwen3_5_4b(models_dir: &Path) -> Self {
        Self {
            path: models_dir.join("Qwen3.5-4B-Q4_K_M.gguf"),
            sha256: Some("00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4".into()),
            model_id: "qwen3.5-4b-q4_k_m".into(),
            context_tokens: 8192,
            disable_thinking: true,
        }
    }

    /// Qwen3.5-9B Q4_K_M (Apache-2.0): the optional "better answers, slower"
    /// chat model (S1: 10–13 tok/s, ~5.5 s to first token on the Air).
    pub fn qwen3_5_9b(models_dir: &Path) -> Self {
        Self {
            path: models_dir.join("Qwen3.5-9B-Q4_K_M.gguf"),
            sha256: Some(QWEN3_5_9B_SHA256.into()),
            model_id: "qwen3.5-9b-q4_k_m".into(),
            context_tokens: 8192,
            disable_thinking: true,
        }
    }

    /// Ministral 3 8B Instruct Q4_K_M (Apache-2.0): the optional chat model by
    /// Mistral. It answers with wording of its own (`AnswerWording`), chosen
    /// by this id (evals/chat-models-v1).
    pub fn ministral_3_8b(models_dir: &Path) -> Self {
        Self {
            path: models_dir.join("Ministral-3-8B-Instruct-2512-Q4_K_M.gguf"),
            sha256: Some(MINISTRAL_3_8B_SHA256.into()),
            model_id: MINISTRAL_3_8B_ID.into(),
            context_tokens: 8192,
            disable_thinking: true,
        }
    }

    /// Any chat model file in the models folder, for evals (not the catalog:
    /// the caller checked the file). The id is the file name in lower case.
    pub fn from_file(models_dir: &Path, file: &str) -> Self {
        Self {
            path: models_dir.join(file),
            sha256: None,
            model_id: file.trim_end_matches(".gguf").to_lowercase(),
            context_tokens: 8192,
            disable_thinking: true,
        }
    }

    /// The model an eval answers with: the file named by `CHAT_FILE`, or the
    /// app's default (Qwen3.5-4B).
    pub fn for_eval(models_dir: &Path) -> Self {
        std::env::var("CHAT_FILE").map_or_else(
            |_| Self::qwen3_5_4b(models_dir),
            |file| Self::from_file(models_dir, &file),
        )
    }

    /// The spec for a chat model of the catalog, by id.
    pub fn for_catalog(models_dir: &Path, id: &str) -> Option<Self> {
        match id {
            "qwen3.5-4b-q4_k_m" => Some(Self::qwen3_5_4b(models_dir)),
            "qwen3.5-9b-q4_k_m" => Some(Self::qwen3_5_9b(models_dir)),
            MINISTRAL_3_8B_ID => Some(Self::ministral_3_8b(models_dir)),
            _ => None,
        }
    }
}

/// Pinned SHA-256 of `Ministral-3-8B-Instruct-2512-Q4_K_M.gguf` (also in the install catalog).
pub(crate) const MINISTRAL_3_8B_SHA256: &str =
    "5dbc3647eb563b9f8d3c70ec3d906cce84b86bb35c5e0b8a36e7df3937ab7174";

/// Pinned SHA-256 of `Qwen3.5-9B-Q4_K_M.gguf` (also in the install catalog).
pub(crate) const QWEN3_5_9B_SHA256: &str = "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8";

/// Internal: the worker stopped reading a prompt because the call gave way.
const STOPPED_READING: &str = "stopped while reading the prompt";

enum Event {
    Text(String),
    Done(Result<GenerationStats, ModelError>),
}

struct Job {
    messages: Vec<ChatMessage>,
    options: GenerationOptions,
    cancel: Arc<AtomicBool>,
    events: mpsc::Sender<Event>,
}

/// A loaded chat model. Dropping it stops the worker and frees the model
/// (required before process exit: see the embedder's `Drop`).
pub struct LlamaChat {
    jobs: Option<mpsc::Sender<Job>>,
    worker: Option<thread::JoinHandle<()>>,
    model_id: String,
}

impl std::fmt::Debug for LlamaChat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlamaChat")
            .field("model_id", &self.model_id)
            .finish_non_exhaustive()
    }
}

impl LlamaChat {
    /// Verify, load and prepare the model. Blocks until it is ready.
    pub fn start(spec: ChatSpec) -> Result<Self, ModelError> {
        if !spec.path.is_file() {
            return Err(ModelError::Unavailable(format!(
                "chat model not found at {}",
                spec.path.display()
            )));
        }
        if let Some(expected) = &spec.sha256 {
            verify_sha256(&spec.path, expected)?;
        }
        let backend = backend()?;
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), ModelError>>();
        let model_id = spec.model_id.clone();
        let worker = thread::Builder::new()
            .name("pai-chat".into())
            .spawn(move || worker(backend, &spec, &inbox, &ready_tx))
            .map_err(|e| ModelError::Unavailable(format!("cannot start chat thread: {e}")))?;
        ready_rx
            .recv()
            .map_err(|_| ModelError::Unavailable("chat thread stopped while loading".into()))??;
        Ok(Self {
            jobs: Some(jobs),
            worker: Some(worker),
            model_id,
        })
    }
}

impl Drop for LlamaChat {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl InferenceModel for LlamaChat {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn generate(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
    ) -> Result<GenerationStats, ModelError> {
        self.run(messages, options, on_text, None)
    }

    fn generate_yielding(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
        give_way: &dyn Fn() -> bool,
    ) -> Result<GenerationStats, ModelError> {
        self.run(messages, options, on_text, Some(give_way))
    }
}

/// How often a call that must give way asks, while it waits its turn or the
/// prompt is read.
const GIVE_WAY_POLL: Duration = Duration::from_millis(50);

impl LlamaChat {
    fn run(
        &self,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        on_text: &mut dyn FnMut(&str) -> StreamControl,
        give_way: Option<&dyn Fn() -> bool>,
    ) -> Result<GenerationStats, ModelError> {
        let (events, inbox) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(give_way.is_some_and(|g| g())));
        self.jobs
            .as_ref()
            .expect("sender lives until drop")
            .send(Job {
                messages: messages.to_vec(),
                options: options.clone(),
                cancel: Arc::clone(&cancel),
                events,
            })
            .map_err(|_| ModelError::Unavailable("chat thread is not running".into()))?;
        loop {
            let event = match give_way {
                // Without a give-way check, wait for the next event.
                None => inbox.recv().ok(),
                Some(give_way) => match inbox.recv_timeout(GIVE_WAY_POLL) {
                    Ok(event) => Some(event),
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if give_way() {
                            cancel.store(true, Ordering::Relaxed);
                        }
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => None,
                },
            };
            match event {
                Some(Event::Text(text)) => {
                    if give_way.is_some_and(|g| g()) {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    if !cancel.load(Ordering::Relaxed) && on_text(&text) == StreamControl::Stop {
                        cancel.store(true, Ordering::Relaxed);
                    }
                }
                Some(Event::Done(result)) => return result,
                None => return Err(ModelError::Unavailable("chat thread stopped".into())),
            }
        }
    }
}

/// Render the conversation with the model's own chat template.
fn render_prompt(
    template: &str,
    messages: &[ChatMessage],
    bos: &str,
    eos: &str,
    disable_thinking: bool,
) -> Result<String, ModelError> {
    render(template, messages, bos, eos, disable_thinking, true)
}

/// The start of the prompt up to the last message's text: the part a later
/// call with the same first messages can reuse. Rendered with a marker in
/// place of the last message (some templates refuse a system message alone)
/// and cut there.
fn render_prefix(
    template: &str,
    messages: &[ChatMessage],
    bos: &str,
    eos: &str,
    disable_thinking: bool,
) -> Option<String> {
    const MARKER: &str = "\u{E000}PAI-PREFIX\u{E000}";
    let (last, first) = messages.split_last()?;
    if first.is_empty() {
        return None;
    }
    let mut marked = first.to_vec();
    marked.push(ChatMessage {
        role: last.role,
        content: MARKER.to_owned(),
    });
    let rendered = render(template, &marked, bos, eos, disable_thinking, true).ok()?;
    rendered.find(MARKER).map(|at| rendered[..at].to_owned())
}

fn render(
    template: &str,
    messages: &[ChatMessage],
    bos: &str,
    eos: &str,
    disable_thinking: bool,
    add_generation_prompt: bool,
) -> Result<String, ModelError> {
    let mut env = minijinja::Environment::new();
    // HF templates use Python string methods (.strip(), .startswith(), ...).
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    env.add_function(
        "raise_exception",
        |msg: String| -> Result<String, minijinja::Error> {
            Err(minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, msg))
        },
    );
    env.add_template("chat", template)
        .map_err(|e| ModelError::Unavailable(format!("unsupported chat template: {e}")))?;
    let msgs: Vec<_> = messages
        .iter()
        .map(|m| {
            minijinja::context! {
                role => match m.role {
                    ChatRole::System => "system",
                    ChatRole::User => "user",
                    ChatRole::Assistant => "assistant",
                },
                content => m.content.as_str(),
            }
        })
        .collect();
    let mut prompt = env
        .get_template("chat")
        .and_then(|t| {
            t.render(minijinja::context! {
                messages => msgs,
                add_generation_prompt => add_generation_prompt,
                enable_thinking => !disable_thinking,
                bos_token => bos,
                eos_token => eos,
            })
        })
        .map_err(|e| ModelError::Failed(format!("rendering the chat template: {e}")))?;
    // Templates without an `enable_thinking` switch: pre-fill an empty
    // reasoning block so the model answers directly (S1 gotcha 3).
    if add_generation_prompt
        && disable_thinking
        && template.contains("<think>")
        && !prompt.trim_end().ends_with("</think>")
    {
        prompt.push_str("<think>\n\n</think>\n\n");
    }
    Ok(prompt)
}

fn worker(
    backend: &'static LlamaBackend,
    spec: &ChatSpec,
    inbox: &mpsc::Receiver<Job>,
    ready: &mpsc::Sender<Result<(), ModelError>>,
) {
    let fail = |what: &str, e: &dyn std::fmt::Display| ModelError::Unavailable(format!("{what}: {e}"));
    let model = match LlamaModel::load_from_file(
        backend,
        &spec.path,
        &LlamaModelParams::default().with_n_gpu_layers(999),
    ) {
        Ok(m) => m,
        Err(e) => {
            let _ = ready.send(Err(fail("loading the chat model", &e)));
            return;
        }
    };
    let template = match model.meta_val_str("tokenizer.chat_template") {
        Ok(t) => t,
        Err(e) => {
            let _ = ready.send(Err(fail("the model has no chat template", &e)));
            return;
        }
    };
    let vocab = model.vocab();
    let piece = |t| String::from_utf8_lossy(&vocab.token_to_piece(t, true, None)).into_owned();
    let (bos, eos) = (piece(vocab.bos()), piece(vocab.eos()));
    // Fail at load, not at the first question, if the template can't render.
    if let Err(e) = render_prompt(
        &template,
        &[ChatMessage::user("ping")],
        &bos,
        &eos,
        spec.disable_thinking,
    ) {
        let _ = ready.send(Err(e));
        return;
    }
    let n_ctx = spec.context_tokens.max(1024);
    let mut ctx = match model.new_context(
        backend,
        LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n_ctx))
            .with_n_batch(BATCH as u32),
    ) {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(fail("creating the chat context", &e)));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }

    // The model's state after the last prompt prefix it read (every message
    // but the last). Qwen3.5 is a hybrid recurrent model, so the cache cannot
    // be cut back to a shared prefix; a snapshot restores it instead. Calls
    // that share their first messages (the memory check of one entry, every
    // extraction's system prompt) skip re-reading them.
    let mut prefix_cache: Option<(Vec<llama_cpp_2::token::LlamaToken>, llama_cpp_2::SeqState)> = None;

    for job in inbox {
        let started = Instant::now();
        let mut run = || -> Result<GenerationStats, ModelError> {
            let failed = |what: &str, e: &dyn std::fmt::Display| ModelError::Failed(format!("{what}: {e}"));
            let prompt = render_prompt(&template, &job.messages, &bos, &eos, spec.disable_thinking)?;
            // The template already contains any special tokens it needs.
            let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
            let budget = n_ctx as usize - (job.options.max_tokens as usize).min(n_ctx as usize / 2);
            if tokens.len() > budget {
                return Err(ModelError::TooLong(format!(
                    "the question and its context are too long ({} tokens, limit {budget})",
                    tokens.len()
                )));
            }
            // Where the reusable prefix ends, if it tokenizes as the start of the prompt.
            let prefix_len = render_prefix(&template, &job.messages, &bos, &eos, spec.disable_thinking)
                .filter(|p| prompt.starts_with(p.as_str()))
                .map(|p| vocab.tokenize(p.as_bytes(), false, true))
                .filter(|p| !p.is_empty() && p.len() < tokens.len() && tokens.starts_with(p))
                .map_or(0, |p| p.len());
            ctx.clear_kv_cache();
            let mut batch = LlamaBatch::new(BATCH.max(1), 1);
            let decode = |ctx: &mut llama_cpp_2::context::LlamaContext<'_>,
                          batch: &mut LlamaBatch,
                          from: usize,
                          to: usize,
                          logits_at_end: bool|
             -> Result<(), ModelError> {
                for start in (from..to).step_by(BATCH) {
                    // A call that gives way may be stopped while it reads.
                    if job.cancel.load(Ordering::Relaxed) {
                        return Err(ModelError::Failed(STOPPED_READING.into()));
                    }
                    let end = (start + BATCH).min(to);
                    batch.clear();
                    for (pos, t) in tokens.iter().enumerate().take(end).skip(start) {
                        let is_last = logits_at_end && pos == to - 1;
                        batch
                            .add(*t, pos as i32, &[0], is_last)
                            .map_err(|e| failed("batching", &e))?;
                    }
                    ctx.decode(batch).map_err(|e| failed("reading the prompt", &e))?;
                }
                Ok(())
            };
            let mut reused = 0;
            let restored = prefix_len > 0
                && prefix_cache.as_ref().is_some_and(|(cached, state)| {
                    cached[..] == tokens[..prefix_len] && ctx.state_seq_set(state, 0).is_ok()
                });
            if restored {
                reused = prefix_len;
            } else {
                ctx.clear_kv_cache();
                prefix_cache = None;
                if prefix_len > 0 {
                    decode(&mut ctx, &mut batch, 0, prefix_len, false)?;
                    if let Ok(state) = ctx.state_seq_get(0, llama_cpp_2::LlamaStateSeqFlags::default()) {
                        prefix_cache = Some((tokens[..prefix_len].to_vec(), state));
                    }
                }
            }
            decode(&mut ctx, &mut batch, prefix_len, tokens.len(), true)?;

            let mut samplers = Vec::with_capacity(5);
            // A grammar goes first: it masks every token the shape forbids.
            if let Some(grammar) = &job.options.grammar {
                samplers
                    .push(LlamaSampler::grammar(&model, grammar, "root").map_err(|e| failed("grammar", &e))?);
            }
            samplers.extend([
                LlamaSampler::top_k(20),
                LlamaSampler::top_p(0.8, 1),
                LlamaSampler::temp(job.options.temperature),
                LlamaSampler::dist(job.options.seed),
            ]);
            let mut sampler = LlamaSampler::chain_simple(samplers);
            let mut stats = GenerationStats {
                prompt_tokens: tokens.len() as u32,
                reused_prompt_tokens: reused as u32,
                ..GenerationStats::default()
            };
            let mut pending: Vec<u8> = Vec::new();
            for step in 0..job.options.max_tokens {
                // Position of the token generated at this step.
                let pos = tokens.len() as i32 + step as i32;
                if job.cancel.load(Ordering::Relaxed) {
                    stats.stopped = true;
                    break;
                }
                // `sample` also accepts the token into every sampler's state.
                // Accepting it again would advance a grammar twice (crash).
                let tok = sampler.sample(&ctx, batch.n_tokens() - 1);
                if vocab.is_eog(tok) {
                    break;
                }
                stats.generated_tokens += 1;
                // Emit only whole UTF-8 characters (a token can end mid-character).
                pending.extend(vocab.token_to_piece(tok, false, None));
                let valid = match std::str::from_utf8(&pending) {
                    Ok(s) => s.len(),
                    Err(e) => e.valid_up_to(),
                };
                if valid > 0 {
                    if stats.time_to_first_token_ms == 0 {
                        stats.time_to_first_token_ms = started.elapsed().as_millis().max(1) as u32;
                    }
                    let text = String::from_utf8(pending.drain(..valid).collect()).expect("validated UTF-8");
                    if job.events.send(Event::Text(text)).is_err() {
                        stats.stopped = true;
                        break;
                    }
                }
                batch.clear();
                batch
                    .add(tok, pos, &[0], true)
                    .map_err(|e| failed("batching", &e))?;
                ctx.decode(&mut batch).map_err(|e| failed("generating", &e))?;
            }
            stats.total_ms = started.elapsed().as_millis() as u32;
            Ok(stats)
        };
        // Stopped before it started, or while it read the prompt: nothing
        // was generated.
        let result = if job.cancel.load(Ordering::Relaxed) {
            Ok(GenerationStats {
                stopped: true,
                ..GenerationStats::default()
            })
        } else {
            match run() {
                Err(ModelError::Failed(m)) if m == STOPPED_READING => Ok(GenerationStats {
                    stopped: true,
                    total_ms: started.elapsed().as_millis() as u32,
                    ..GenerationStats::default()
                }),
                other => other,
            }
        };
        let _ = job.events.send(Event::Done(result));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHATML: &str = "{% for m in messages %}<|im_start|>{{ m.role }}\n{{ m.content.strip() }}<|im_end|>\n{% endfor %}{% if add_generation_prompt %}<|im_start|>assistant\n{% endif %}";

    #[test]
    fn renders_chatml_with_python_string_methods() {
        let p = render_prompt(
            CHATML,
            &[
                ChatMessage::system("Be brief."),
                ChatMessage::user("  Bonjour ! "),
            ],
            "",
            "",
            false,
        )
        .unwrap();
        assert_eq!(
            p,
            "<|im_start|>system\nBe brief.<|im_end|>\n<|im_start|>user\nBonjour !<|im_end|>\n<|im_start|>assistant\n"
        );
    }

    #[test]
    fn broken_templates_fail_loudly() {
        assert!(render_prompt("{% for %}", &[ChatMessage::user("x")], "", "", false).is_err());
        let raising = "{{ raise_exception('only user/assistant roles') }}";
        assert!(render_prompt(raising, &[ChatMessage::user("x")], "", "", false).is_err());
    }

    #[test]
    fn the_reusable_prefix_ends_where_the_last_message_starts() {
        let messages = [ChatMessage::system("Rules."), ChatMessage::user("Entry one.")];
        let full = render_prompt(CHATML, &messages, "", "", false).unwrap();
        let prefix = render_prefix(CHATML, &messages, "", "", false).unwrap();
        assert!(full.starts_with(&prefix));
        assert!(prefix.ends_with("<|im_start|>user\n"), "{prefix:?}");
        assert!(!prefix.contains("Entry one."));
        assert!(render_prefix(CHATML, &messages[1..], "", "", false).is_none());
    }
}
