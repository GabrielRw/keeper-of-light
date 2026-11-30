//! `EmbeddingModel` on llama.cpp (ADR-0003).
//!
//! The model and its context live on one dedicated worker thread (the
//! "inference actor"): llama.cpp contexts are not shareable across threads,
//! and the crate warns that parallel context creation is unsound. Callers send
//! requests over a channel and block on the reply.

use std::io::Read;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::thread;

use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use pai_application::ports::{EmbeddingModel, ModelError};
use sha2::{Digest, Sha256};

/// Everything needed to load and use one embedding model.
#[derive(Debug, Clone)]
pub struct EmbedderSpec {
    pub path: PathBuf,
    /// Expected SHA-256 of the file. Loading refuses a mismatch (PRIVACY §7).
    pub sha256: Option<String>,
    /// Stored with every vector; changing it triggers a re-index.
    pub model_id: String,
    /// Text put in front of search queries (instruction-tuned models).
    pub query_prefix: String,
    /// Longer inputs are truncated to this many tokens.
    pub max_tokens: u32,
}

impl EmbedderSpec {
    /// Qwen3-Embedding-0.6B Q8_0 (Apache-2.0). Last-token pooling; queries
    /// carry an instruction, documents do not (model card convention).
    pub fn qwen3_embedding_0_6b(models_dir: &Path) -> Self {
        Self {
            path: models_dir.join("Qwen3-Embedding-0.6B-Q8_0.gguf"),
            sha256: Some("06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439".into()),
            model_id: "qwen3-embedding-0.6b-q8_0".into(),
            query_prefix:
                "Instruct: Given a question about the user's own life, retrieve the journal passages that answer it\nQuery: "
                    .into(),
            max_tokens: 2048,
        }
    }

    /// bge-m3 Q8_0 (MIT). CLS pooling; no query instruction.
    pub fn bge_m3(models_dir: &Path) -> Self {
        Self {
            path: models_dir.join("bge-m3-Q8_0.gguf"),
            sha256: Some("950f4a8e5e19477a6d3c26d2f162233c20002c601f75e4b002e3239997821167".into()),
            model_id: "bge-m3-q8_0".into(),
            query_prefix: String::new(),
            max_tokens: 2048,
        }
    }
}

/// llama.cpp may only be initialised once per process.
pub(crate) fn backend() -> Result<&'static LlamaBackend, ModelError> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut b = LlamaBackend::init().map_err(|e| e.to_string())?;
            if std::env::var_os("PAI_LLAMA_LOGS").is_none() {
                b.void_logs();
            }
            Ok(b)
        })
        .as_ref()
        .map_err(|e| ModelError::Unavailable(format!("llama.cpp backend: {e}")))
}

/// Check the model file against its pinned SHA-256.
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), ModelError> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| ModelError::Unavailable(format!("cannot open {}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| ModelError::Unavailable(format!("cannot read {}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual == expected {
        Ok(())
    } else {
        Err(ModelError::Unavailable(format!(
            "{} does not match its pinned checksum; refusing to load it",
            path.display()
        )))
    }
}

type Reply = mpsc::Sender<Result<Vec<f32>, ModelError>>;

struct Job {
    text: String,
    reply: Reply,
}

/// A loaded embedding model served by its own worker thread.
pub struct LlamaEmbedder {
    /// `Option` so `Drop` can close the channel before joining the worker.
    jobs: Option<mpsc::Sender<Job>>,
    worker: Option<thread::JoinHandle<()>>,
    model_id: String,
    query_prefix: String,
    dimensions: usize,
}

impl std::fmt::Debug for LlamaEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlamaEmbedder")
            .field("model_id", &self.model_id)
            .field("dimensions", &self.dimensions)
            .finish_non_exhaustive()
    }
}

impl LlamaEmbedder {
    /// Verify, load and warm up the model. Blocks until it is ready.
    pub fn start(spec: EmbedderSpec) -> Result<Self, ModelError> {
        if !spec.path.is_file() {
            return Err(ModelError::Unavailable(format!(
                "embedding model not found at {}",
                spec.path.display()
            )));
        }
        if let Some(expected) = &spec.sha256 {
            verify_sha256(&spec.path, expected)?;
        }
        let backend = backend()?;
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<usize, ModelError>>();
        let worker_spec = spec.clone();

        let worker = thread::Builder::new()
            .name("pai-embedder".into())
            .spawn(move || worker(backend, worker_spec, inbox, ready_tx))
            .map_err(|e| ModelError::Unavailable(format!("cannot start embedder thread: {e}")))?;

        let dimensions = ready_rx
            .recv()
            .map_err(|_| ModelError::Unavailable("embedder thread stopped while loading".into()))??;
        Ok(Self {
            jobs: Some(jobs),
            worker: Some(worker),
            model_id: spec.model_id,
            query_prefix: spec.query_prefix,
            dimensions,
        })
    }

    fn embed(&self, text: String) -> Result<Vec<f32>, ModelError> {
        let (reply, answer) = mpsc::channel();
        self.jobs
            .as_ref()
            .expect("sender lives until drop")
            .send(Job { text, reply })
            .map_err(|_| ModelError::Unavailable("embedder thread is not running".into()))?;
        answer
            .recv()
            .map_err(|_| ModelError::Unavailable("embedder thread stopped".into()))?
    }
}

impl Drop for LlamaEmbedder {
    /// Stop the worker and wait until it has freed the model and context.
    /// Exiting the process while Metal buffers are alive trips a ggml
    /// assertion and crashes the app on quit.
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl EmbeddingModel for LlamaEmbedder {
    fn model_id(&self) -> &str {
        &self.model_id
    }
    fn dimensions(&self) -> usize {
        self.dimensions
    }
    fn embed_document(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        self.embed(text.to_owned())
    }
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        self.embed(format!("{}{text}", self.query_prefix))
    }
}

fn worker(
    backend: &'static LlamaBackend,
    spec: EmbedderSpec,
    inbox: mpsc::Receiver<Job>,
    ready: mpsc::Sender<Result<usize, ModelError>>,
) {
    let unavailable = |what: &str, e: &dyn std::fmt::Display| ModelError::Unavailable(format!("{what}: {e}"));
    let model = match LlamaModel::load_from_file(
        backend,
        &spec.path,
        &LlamaModelParams::default().with_n_gpu_layers(999),
    ) {
        Ok(m) => m,
        Err(e) => {
            let _ = ready.send(Err(unavailable("loading the embedding model", &e)));
            return;
        }
    };
    let n = spec.max_tokens.max(512);
    let params = LlamaContextParams::default()
        .with_embeddings(true)
        .with_n_ctx(NonZeroU32::new(n))
        .with_n_batch(n)
        .with_n_ubatch(n)
        .with_n_seq_max(1)
        // The model's own pooling: last token for Qwen3-Embedding, CLS for bge-m3.
        .with_pooling_type(LlamaPoolingType::Unspecified);
    let mut ctx = match model.new_context(backend, params) {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(unavailable("creating the embedding context", &e)));
            return;
        }
    };

    let mut run = |text: &str| -> Result<Vec<f32>, ModelError> {
        let failed = |what: &str, e: &dyn std::fmt::Display| ModelError::Failed(format!("{what}: {e}"));
        let vocab = model.vocab();
        // add_special: BOS/EOS as the model expects (Qwen3-Embedding appends EOS).
        let mut tokens = vocab.tokenize(text.as_bytes(), true, false);
        if tokens.is_empty() {
            return Err(ModelError::Failed("nothing to embed".into()));
        }
        // Keep the model's trailing special token (EOS/SEP) when truncating:
        // pooling depends on it.
        let last = *tokens.last().expect("non-empty");
        if tokens.len() > n as usize {
            tokens.truncate(n as usize);
            if vocab.is_eog(last) || vocab.is_control(last) {
                *tokens.last_mut().expect("non-empty") = last;
            }
        }
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        batch
            .add_sequence(&tokens, 0, false)
            .map_err(|e| failed("batching", &e))?;
        ctx.clear_kv_cache();
        ctx.decode(&mut batch).map_err(|e| failed("decoding", &e))?;
        let v = ctx
            .embeddings_seq_ith(0)
            .map_err(|e| failed("reading the embedding", &e))?;
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
        Ok(v.iter().map(|x| x / norm).collect())
    };

    // Warm-up compiles the Metal pipelines once (S1: ~5 s on a fresh binary).
    match run("warm-up") {
        Ok(v) => {
            if ready.send(Ok(v.len())).is_err() {
                return;
            }
        }
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    }
    for job in inbox {
        let _ = job.reply.send(run(&job.text));
    }
}
