//! # pai-adapters-model
//!
//! Local model adapters (ADR-0003): llama.cpp in-process via `llama-cpp-2`
//! with Metal. Each loaded model is served by one worker thread.
//!
//! Embeddings ([`LlamaEmbedder`], M2) and chat ([`LlamaChat`], M3).

#![forbid(unsafe_code)]

mod chat;
mod embedder;
mod extractor;
pub mod install;

pub use chat::{ChatSpec, LlamaChat};
pub use embedder::{EmbedderSpec, LlamaEmbedder, verify_sha256};
pub use extractor::{LlamaMemoryExtractor, PROMPT_VERSION, Proposal};
