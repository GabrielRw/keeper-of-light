//! # pai-adapters-plugins
//!
//! Third-party plugins (ADR 0018): [`PluginFolder`] reads and verifies signed
//! `.kolplugin` packages and keeps the installed copies; [`WasmSandbox`] runs
//! plugin logic with no files, no network and bounded time and memory;
//! [`codec`] is the JSON form of host API 1. This crate has no network code.

#![forbid(unsafe_code)]

pub mod codec;
pub mod package;
pub mod runtime;

pub use package::PluginFolder;
pub use runtime::WasmSandbox;
