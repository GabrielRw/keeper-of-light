//! Model files: the catalog of models the app uses, a manifest of verified
//! files, and explicit downloads (PRIVACY_AND_SECURITY.md §7, §9).
//!
//! - A file is verified by its pinned SHA-256 **once**, then recorded in
//!   `manifest.json` with its size and modification time. Later starts only
//!   compare size and mtime (the 2026-11-16 review: no full re-hash per start).
//! - Downloads happen only when the user asks, over HTTPS, into a `.part`
//!   file hashed while it arrives; a wrong size or hash is deleted, never used.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pai_application::ports::ModelError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::embedder::verify_sha256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelRole {
    /// Meaning-based search.
    Embedding,
    /// Answers in My Agent.
    Chat,
    /// Dictation in the journal (ADR 0013).
    Speech,
}

/// One pinned, downloadable file of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogFile {
    /// Path under the models folder (may include one sub-folder).
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
}

/// A model the app knows how to obtain and verify.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogModel {
    pub id: &'static str,
    pub name: &'static str,
    pub role: ModelRole,
    pub purpose: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
    pub licence: &'static str,
    /// Approximate memory while loaded (ADR-0003 budget).
    pub memory_gb: f32,
    /// Companion files installed and verified with the main `file` (a model
    /// made of several files, like the speech model). Usually empty.
    pub parts: &'static [CatalogFile],
}

impl CatalogModel {
    fn main_file(&self) -> CatalogFile {
        CatalogFile {
            file: self.file,
            url: self.url,
            sha256: self.sha256,
            size_bytes: self.size_bytes,
        }
    }

    /// Every file of the model: companions first, the main file last.
    pub fn files(&self) -> impl Iterator<Item = CatalogFile> + '_ {
        self.parts
            .iter()
            .copied()
            .chain(std::iter::once(self.main_file()))
    }

    /// Download size of all its files.
    pub fn total_bytes(&self) -> u64 {
        self.files().map(|f| f.size_bytes).sum()
    }

    /// What a speech model understands, for the mic's hint. `None` for others.
    pub fn languages(&self) -> Option<&'static str> {
        match (self.role, self.id) {
            (ModelRole::Speech, "parakeet-tdt-0.6b-v3-int8") => Some("French, English and more"),
            (ModelRole::Speech, _) => Some("English"),
            _ => None,
        }
    }
}

/// A file of the English Parakeet export, at a pinned repository revision.
macro_rules! parakeet_url {
    ($file:literal) => {
        concat!(
            "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx/resolve/",
            "0bbb45a3365852604aef28b538a8f066f4ccaa85/",
            $file
        )
    };
}

/// A file of the multilingual Parakeet export, at a pinned repository revision.
macro_rules! parakeet_v3_url {
    ($file:literal) => {
        concat!(
            "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/",
            "14bad591109f9512ad41f964d38c55b3c5d4a67e/",
            $file
        )
    };
}

/// Models used by the app (ADR-0003). URLs are fixed; integrity comes from
/// the pinned hash, not from trusting the server.
pub const CATALOG: &[CatalogModel] = &[
    CatalogModel {
        id: "bge-m3-q8_0",
        name: "bge-m3",
        role: ModelRole::Embedding,
        purpose: "Finds entries by meaning, in French and English.",
        file: "bge-m3-Q8_0.gguf",
        url: "https://huggingface.co/gpustack/bge-m3-GGUF/resolve/main/bge-m3-Q8_0.gguf",
        sha256: "950f4a8e5e19477a6d3c26d2f162233c20002c601f75e4b002e3239997821167",
        size_bytes: 634_553_760,
        licence: "MIT",
        memory_gb: 1.1,
        parts: &[],
    },
    CatalogModel {
        id: "qwen3.5-4b-q4_k_m",
        name: "Qwen3.5 4B",
        role: ModelRole::Chat,
        purpose: "Answers your questions about your journal. Fastest; the default.",
        file: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf",
        sha256: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        size_bytes: 2_740_937_888,
        licence: "Apache-2.0",
        memory_gb: 3.9,
        parts: &[],
    },
    // ADR 0013. NVIDIA's weights (CC-BY-4.0), int8 ONNX export by istupakov,
    // pinned to one repository revision.
    CatalogModel {
        id: "parakeet-tdt-0.6b-v2-int8",
        name: "Parakeet TDT 0.6B v2",
        role: ModelRole::Speech,
        purpose: "Turns what you say into journal text (English), on this Mac.",
        file: "parakeet-tdt-0.6b-v2-int8/encoder-model.int8.onnx",
        url: parakeet_url!("encoder-model.int8.onnx"),
        sha256: "3e0581fda6ab843888b51e56d7ee78b6d5bc3237ec113af1f732d1d5286aa155",
        size_bytes: 652_184_014,
        licence: "CC-BY-4.0",
        memory_gb: 1.0,
        parts: &[
            CatalogFile {
                file: "parakeet-tdt-0.6b-v2-int8/vocab.txt",
                url: parakeet_url!("vocab.txt"),
                sha256: "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d",
                size_bytes: 9_384,
            },
            CatalogFile {
                file: "parakeet-tdt-0.6b-v2-int8/decoder_joint-model.int8.onnx",
                url: parakeet_url!("decoder_joint-model.int8.onnx"),
                sha256: "a449f49acd68979d418651dd2dcb737cc0f1bf0225e009e29ee326354edbf7d3",
                size_bytes: 8_998_286,
            },
        ],
    },
    // Optional speech model for French (ADR 0013, amendment): it picks the
    // language itself, which can go wrong on clips of two or three words.
    CatalogModel {
        id: "parakeet-tdt-0.6b-v3-int8",
        name: "Parakeet TDT 0.6B v3",
        role: ModelRole::Speech,
        purpose: "Turns what you say into journal text, in French, English and 23 other European languages.",
        file: "parakeet-tdt-0.6b-v3-int8/encoder-model.int8.onnx",
        url: parakeet_v3_url!("encoder-model.int8.onnx"),
        sha256: "9aae7296cc0207f48dab8f983a8a359ec21cf7bdc224d0e70af1a817681cc441",
        size_bytes: 636_386_400,
        licence: "CC-BY-4.0",
        memory_gb: 1.0,
        parts: &[
            CatalogFile {
                file: "parakeet-tdt-0.6b-v3-int8/vocab.txt",
                url: parakeet_v3_url!("vocab.txt"),
                sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
                size_bytes: 93_939,
            },
            CatalogFile {
                file: "parakeet-tdt-0.6b-v3-int8/decoder_joint-model.int8.onnx",
                url: parakeet_v3_url!("decoder_joint-model.int8.onnx"),
                sha256: "4a4a463225c6fb65618ce2d26b4a38e825a372a170b7dcbc1cd23a3e6d6dc5b0",
                size_bytes: 23_543_873,
            },
        ],
    },
    CatalogModel {
        id: "qwen3.5-9b-q4_k_m",
        name: "Qwen3.5 9B",
        role: ModelRole::Chat,
        purpose: "Better answers, about half as fast as the 4B. Needs more memory.",
        file: "Qwen3.5-9B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf",
        sha256: crate::chat::QWEN3_5_9B_SHA256,
        size_bytes: 5_680_522_464,
        licence: "Apache-2.0",
        // S1 report: 6.21 GB resident while generating.
        memory_gb: 6.2,
        parts: &[],
    },
    // The only model here that is not picked for quality or speed: it does
    // about as well as the 4B with its own wording, and is slower
    // (evals/chat-models-v1). Pinned to one repository revision.
    CatalogModel {
        id: pai_domain::agent::MINISTRAL_3_8B_ID,
        name: "Ministral 3 8B",
        role: ModelRole::Chat,
        purpose: "By Mistral, in France. About as good as Qwen3.5 4B in our tests, but slower. Needs more memory.",
        file: "Ministral-3-8B-Instruct-2512-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Ministral-3-8B-Instruct-2512-GGUF/resolve/3731507ec3e867db16d620f73e14d689125758f4/Ministral-3-8B-Instruct-2512-Q4_K_M.gguf",
        sha256: crate::chat::MINISTRAL_3_8B_SHA256,
        size_bytes: 5_198_386_720,
        licence: "Apache-2.0",
        // Weights (5.2 GB) plus 1.35 GB of context and buffers, measured 2026-12-28.
        memory_gb: 6.6,
        parts: &[],
    },
];

pub fn catalog_model(id: &str) -> Option<&'static CatalogModel> {
    CATALOG.iter().find(|m| m.id == id)
}

/// Where a model stands on this Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallState {
    Missing,
    /// Present but not yet checked against its hash.
    Unverified,
    Verified,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Manifest {
    #[serde(default)]
    files: BTreeMap<String, ManifestEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestEntry {
    sha256: String,
    size: u64,
    modified_ms: u128,
    verified_at_ms: u128,
}

pub const MANIFEST: &str = "manifest.json";

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

/// Size and modification time of the file (following symlinks).
fn fingerprint(path: &Path) -> Option<(u64, u128)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis();
    Some((meta.len(), modified))
}

fn read_manifest(dir: &Path) -> Manifest {
    fs::read(dir.join(MANIFEST))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write_manifest(dir: &Path, manifest: &Manifest) -> Result<(), ModelError> {
    let io = |e: std::io::Error| ModelError::Unavailable(format!("cannot write the model manifest: {e}"));
    let tmp = dir.join(format!("{MANIFEST}.tmp"));
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(manifest).expect("manifest serializes"),
    )
    .map_err(io)?;
    fs::rename(&tmp, dir.join(MANIFEST)).map_err(io)
}

pub fn model_path(dir: &Path, model: &CatalogModel) -> PathBuf {
    dir.join(model.file)
}

fn file_state(dir: &Path, manifest: &Manifest, f: &CatalogFile) -> InstallState {
    let Some((size, modified)) = fingerprint(&dir.join(f.file)) else {
        return InstallState::Missing;
    };
    let verified = manifest
        .files
        .get(f.file)
        .is_some_and(|e| e.sha256 == f.sha256 && e.size == size && e.modified_ms == modified);
    if verified {
        InstallState::Verified
    } else {
        InstallState::Unverified
    }
}

/// Missing if any file is missing; verified only when every file is.
pub fn install_state(dir: &Path, model: &CatalogModel) -> InstallState {
    let manifest = read_manifest(dir);
    let states: Vec<_> = model.files().map(|f| file_state(dir, &manifest, &f)).collect();
    if states.contains(&InstallState::Missing) {
        InstallState::Missing
    } else if states.iter().all(|s| *s == InstallState::Verified) {
        InstallState::Verified
    } else {
        InstallState::Unverified
    }
}

/// Make sure every file is the pinned one: free if already verified,
/// otherwise hash it once and record it. Returns the main file's path.
pub fn ensure_verified(dir: &Path, model: &CatalogModel) -> Result<PathBuf, ModelError> {
    let manifest = read_manifest(dir);
    for f in model.files() {
        match file_state(dir, &manifest, &f) {
            InstallState::Verified => {}
            InstallState::Missing => {
                return Err(ModelError::Unavailable(format!(
                    "{} is not installed (Settings → Models)",
                    model.name
                )));
            }
            InstallState::Unverified => {
                verify_sha256(&dir.join(f.file), f.sha256)?;
                record_verified(dir, &f)?;
            }
        }
    }
    Ok(model_path(dir, model))
}

fn record_verified(dir: &Path, f: &CatalogFile) -> Result<(), ModelError> {
    let (size, modified) = fingerprint(&dir.join(f.file))
        .ok_or_else(|| ModelError::Unavailable(format!("{} disappeared", f.file)))?;
    let mut manifest = read_manifest(dir);
    manifest.files.insert(
        f.file.to_owned(),
        ManifestEntry {
            sha256: f.sha256.to_owned(),
            size,
            modified_ms: modified,
            verified_at_ms: now_ms(),
        },
    );
    write_manifest(dir, &manifest)
}

/// Delete every file of a model, and any unfinished download of them, and
/// forget their verification. A missing file is not an error. The caller
/// makes sure the model is not in use.
pub fn remove(dir: &Path, model: &CatalogModel) -> Result<(), ModelError> {
    for f in model.files() {
        match fs::remove_file(dir.join(f.file)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(ModelError::Unavailable(format!("cannot delete {}: {e}", f.file))),
        }
    }
    discard_partial(dir, model)?;
    let mut manifest = read_manifest(dir);
    let mut changed = false;
    for f in model.files() {
        changed |= manifest.files.remove(f.file).is_some();
    }
    if changed {
        write_manifest(dir, &manifest)?;
    }
    Ok(())
}

/// Progress callback: bytes done and total. Return `false` to cancel.
pub type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;

/// Download a catalog model (every file not yet verified) over HTTPS,
/// verify it and record it. Returns the main file's path.
pub fn download(
    dir: &Path,
    model: &CatalogModel,
    progress: &mut Progress<'_>,
) -> Result<PathBuf, ModelError> {
    if model.files().any(|f| !f.url.starts_with("https://")) {
        return Err(ModelError::Unavailable("model downloads must use HTTPS".into()));
    }
    download_with(dir, model, &|f| f.url.to_owned(), progress)
}

/// The `.part` file a download of `f` writes into until it is verified.
fn part_path(dir: &Path, f: &CatalogFile) -> PathBuf {
    dir.join(format!("{}.part", f.file))
}

/// Bytes of an unfinished download of one file kept for resuming (`None`
/// when there is nothing to resume).
fn file_partial_bytes(dir: &Path, f: &CatalogFile) -> Option<u64> {
    let len = fs::metadata(part_path(dir, f)).ok()?.len();
    (len > 0 && len < f.size_bytes).then_some(len)
}

/// Bytes of the model a resumed download starts from: the unfinished parts
/// kept on disk plus the files of the model already verified, so it compares
/// with `total_bytes()`. `None` when no file has an unfinished part.
pub fn partial_bytes(dir: &Path, model: &CatalogModel) -> Option<u64> {
    let parts: u64 = model.files().filter_map(|f| file_partial_bytes(dir, &f)).sum();
    if parts == 0 {
        return None;
    }
    let manifest = read_manifest(dir);
    let finished: u64 = model
        .files()
        .filter(|f| file_state(dir, &manifest, f) == InstallState::Verified)
        .map(|f| f.size_bytes)
        .sum();
    Some(parts + finished)
}

/// Delete the unfinished downloads of every file of the model. Nothing to
/// delete is not an error.
pub fn discard_partial(dir: &Path, model: &CatalogModel) -> Result<(), ModelError> {
    for f in model.files() {
        match fs::remove_file(part_path(dir, &f)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(ModelError::Unavailable(format!(
                    "cannot delete the unfinished download: {e}"
                )));
            }
        }
    }
    Ok(())
}

/// Message of the error returned when `progress` asks to stop. The partial
/// file is kept, so the next download resumes.
pub const PAUSED: &str = "download paused";

/// What went wrong, and whether the `.part` file is still worth resuming.
struct Failure {
    error: ModelError,
    keep_part: bool,
}

impl Failure {
    fn keep(error: ModelError) -> Self {
        Self {
            error,
            keep_part: true,
        }
    }
    fn discard(error: ModelError) -> Self {
        Self {
            error,
            keep_part: false,
        }
    }
}

/// Download every file not yet verified from `url_of(file)` (HTTPS in
/// production; tests use a local server). Each file downloads, resumes and is
/// verified on its own; progress is reported over the model's total size.
fn download_with(
    dir: &Path,
    model: &CatalogModel,
    url_of: &dyn Fn(&CatalogFile) -> String,
    progress: &mut Progress<'_>,
) -> Result<PathBuf, ModelError> {
    let total = model.total_bytes();
    let mut before: u64 = 0;
    for f in model.files() {
        if file_state(dir, &read_manifest(dir), &f) != InstallState::Verified {
            download_file(dir, &f, &url_of(&f), &mut |done, _| {
                progress(before + done, total)
            })?;
        }
        before += f.size_bytes;
    }
    Ok(model_path(dir, model))
}

/// Download one file from `url`, verify it and record it.
///
/// Resumes an earlier `.part` file with an HTTP `Range` request. Its bytes are
/// hashed again first, so the final check still covers the whole file; a
/// server that ignores the range sends everything and the download restarts.
/// Pausing or a dropped connection keeps the `.part` file; a file that is too
/// large or fails its checksum is deleted.
fn download_file(
    dir: &Path,
    f: &CatalogFile,
    url: &str,
    progress: &mut Progress<'_>,
) -> Result<(), ModelError> {
    let io = |what: &str, e: &dyn std::fmt::Display| ModelError::Unavailable(format!("{what}: {e}"));
    let final_path = dir.join(f.file);
    let folder = final_path.parent().unwrap_or(dir);
    fs::create_dir_all(folder).map_err(|e| io("cannot create the models folder", &e))?;
    let part = part_path(dir, f);

    let result = (|| -> Result<(), Failure> {
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut done: u64 = 0;

        // Hash what an earlier attempt left, if anything.
        let resume_from = file_partial_bytes(dir, f).unwrap_or(0);
        if resume_from == 0 {
            let _ = fs::remove_file(&part);
        } else {
            let mut existing = File::open(&part)
                .map_err(|e| Failure::discard(io("cannot read the unfinished download", &e)))?;
            loop {
                let n = existing
                    .read(&mut buf)
                    .map_err(|e| Failure::discard(io("cannot read the unfinished download", &e)))?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                done += n as u64;
            }
            if done != resume_from {
                return Err(Failure::discard(ModelError::Unavailable(
                    "the unfinished download changed while it was read".into(),
                )));
            }
            if !progress(done, f.size_bytes) {
                return Err(Failure::keep(ModelError::Failed(PAUSED.into())));
            }
        }

        let mut request = ureq::get(url);
        if resume_from > 0 {
            request = request.header("Range", format!("bytes={resume_from}-"));
        }
        let response = request
            .config()
            .http_status_as_error(false)
            .build()
            .call()
            .map_err(|e| Failure::keep(io("download failed", &e)))?;
        let status = response.status().as_u16();
        let mut out = match status {
            206 if resume_from > 0 => fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .map_err(|e| Failure::keep(io("cannot write the download", &e)))?,
            200 => {
                // Whole file: start over (also when the range was ignored).
                done = 0;
                hasher = Sha256::new();
                File::create(&part).map_err(|e| Failure::discard(io("cannot write the download", &e)))?
            }
            416 => {
                return Err(Failure::discard(ModelError::Unavailable(
                    "the server refused to resume; download again to start over".into(),
                )));
            }
            other => {
                return Err(Failure::keep(ModelError::Unavailable(format!(
                    "download failed: the server answered {other}"
                ))));
            }
        };
        let mut body = response.into_body().into_reader();
        loop {
            let n = body
                .read(&mut buf)
                .map_err(|e| Failure::keep(io("download interrupted", &e)))?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > f.size_bytes {
                return Err(Failure::discard(ModelError::Unavailable(
                    "the download is larger than expected".into(),
                )));
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])
                .map_err(|e| Failure::keep(io("cannot write the download", &e)))?;
            if !progress(done, f.size_bytes) {
                let _ = out.sync_all();
                return Err(Failure::keep(ModelError::Failed(PAUSED.into())));
            }
        }
        out.sync_all()
            .map_err(|e| Failure::keep(io("cannot write the download", &e)))?;
        if done != f.size_bytes {
            return Err(Failure::keep(ModelError::Unavailable(format!(
                "incomplete download ({done} of {} bytes); download again to resume",
                f.size_bytes
            ))));
        }
        let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if actual != f.sha256 {
            return Err(Failure::discard(ModelError::Unavailable(
                "the downloaded file does not match its pinned checksum; it was deleted".into(),
            )));
        }
        fs::rename(&part, &final_path).map_err(|e| Failure::keep(io("cannot install the model", &e)))?;
        Ok(())
    })();

    if let Err(failure) = result {
        if !failure.keep_part {
            let _ = fs::remove_file(&part);
        }
        return Err(failure.error);
    }
    record_verified(dir, f)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    use super::*;

    fn download_from(
        dir: &Path,
        model: &CatalogModel,
        url: &str,
        progress: &mut Progress<'_>,
    ) -> Result<PathBuf, ModelError> {
        download_with(dir, model, &|_| url.to_owned(), progress)
    }

    /// Serve `body` once over plain HTTP on localhost (tests only).
    fn serve_once(body: Vec<u8>) -> String {
        serve(body, true, None)
    }

    /// Serve one request. A `Range: bytes=N-` header gets a 206 with the rest
    /// when `ranges` is true (a 200 with everything otherwise). `cut_after`
    /// drops the connection after that many body bytes.
    fn serve(body: Vec<u8>, ranges: bool, cut_after: Option<usize>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            let mut from: Option<usize> = None;
            while reader.read_line(&mut line).unwrap() > 2 {
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    from = v.trim().trim_end_matches('-').parse().ok();
                }
                line.clear();
            }
            let (status, slice) = match from {
                Some(n) if ranges => ("206 Partial Content", &body[n..]),
                _ => ("200 OK", &body[..]),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                slice.len()
            );
            let sent = cut_after.map_or(slice.len(), |c| c.min(slice.len()));
            let _ = stream.write_all(&slice[..sent]);
        });
        format!("http://{addr}/model.gguf")
    }

    fn fake_model(body: &[u8]) -> CatalogModel {
        let sha: String = Sha256::digest(body).iter().map(|b| format!("{b:02x}")).collect();
        CatalogModel {
            id: "fake",
            name: "Fake",
            role: ModelRole::Embedding,
            purpose: "test",
            file: "fake.gguf",
            url: "https://example.invalid/fake.gguf",
            sha256: Box::leak(sha.into_boxed_str()),
            size_bytes: body.len() as u64,
            licence: "test",
            memory_gb: 0.0,
            parts: &[],
        }
    }

    #[test]
    fn download_verifies_records_and_reports_progress() {
        let tmp = tempfile::tempdir().unwrap();
        let body = b"pretend this is a gguf model".repeat(1000);
        let model = fake_model(&body);
        assert_eq!(install_state(tmp.path(), &model), InstallState::Missing);

        let mut last = (0, 0);
        let path = download_from(tmp.path(), &model, &serve_once(body.clone()), &mut |d, t| {
            last = (d, t);
            true
        })
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), body);
        assert_eq!(last, (body.len() as u64, body.len() as u64));
        assert_eq!(install_state(tmp.path(), &model), InstallState::Verified);
        assert!(!tmp.path().join("fake.gguf.part").exists());
    }

    #[test]
    fn wrong_bytes_are_deleted_never_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let model = fake_model(b"the real model");
        let err = download_from(
            tmp.path(),
            &model,
            &serve_once(b"tampered model".to_vec()),
            &mut |_, _| true,
        )
        .unwrap_err();
        assert!(err.to_string().contains("checksum"), "{err}");
        assert_eq!(install_state(tmp.path(), &model), InstallState::Missing);
        assert!(!tmp.path().join("fake.gguf.part").exists());
    }

    #[test]
    fn pausing_keeps_the_partial_file_and_the_next_download_resumes() {
        let tmp = tempfile::tempdir().unwrap();
        let body: Vec<u8> = (0..(3u32 << 20)).map(|i| (i % 251) as u8).collect();
        let model = fake_model(&body);
        let err = download_from(tmp.path(), &model, &serve_once(body.clone()), &mut |d, _| {
            d < (1 << 20)
        })
        .unwrap_err();
        assert!(err.to_string().contains(PAUSED), "{err}");
        let kept = partial_bytes(tmp.path(), &model).expect("partial kept");
        assert!(kept >= 1 << 20 && kept < body.len() as u64);
        assert_eq!(install_state(tmp.path(), &model), InstallState::Missing);

        let mut first = None;
        let path = download_from(
            tmp.path(),
            &model,
            &serve(body.clone(), true, None),
            &mut |d, _| {
                first.get_or_insert(d);
                true
            },
        )
        .unwrap();
        assert_eq!(first, Some(kept), "starts from the kept bytes");
        assert_eq!(fs::read(&path).unwrap(), body);
        assert_eq!(install_state(tmp.path(), &model), InstallState::Verified);
        assert_eq!(partial_bytes(tmp.path(), &model), None);
    }

    #[test]
    fn a_dropped_connection_keeps_the_partial_file() {
        let tmp = tempfile::tempdir().unwrap();
        let body = vec![3u8; 2 << 20];
        let model = fake_model(&body);
        assert!(
            download_from(
                tmp.path(),
                &model,
                &serve(body.clone(), true, Some(1000)),
                &mut |_, _| true
            )
            .is_err()
        );
        assert_eq!(partial_bytes(tmp.path(), &model), Some(1000));
        download_from(tmp.path(), &model, &serve_once(body), &mut |_, _| true).unwrap();
        assert_eq!(install_state(tmp.path(), &model), InstallState::Verified);
    }

    #[test]
    fn a_server_that_ignores_the_range_restarts_from_zero() {
        let tmp = tempfile::tempdir().unwrap();
        let body = b"0123456789abcdef".repeat(100);
        let model = fake_model(&body);
        fs::write(part_path(tmp.path(), &model.main_file()), &body[..500]).unwrap();
        let path = download_from(
            tmp.path(),
            &model,
            &serve(body.clone(), false, None),
            &mut |_, _| true,
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), body);
    }

    #[test]
    fn a_corrupt_partial_file_fails_the_checksum_and_is_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let body = b"0123456789abcdef".repeat(100);
        let model = fake_model(&body);
        fs::write(part_path(tmp.path(), &model.main_file()), vec![b'x'; 500]).unwrap();
        let err = download_from(tmp.path(), &model, &serve(body, true, None), &mut |_, _| true).unwrap_err();
        assert!(err.to_string().contains("checksum"), "{err}");
        assert_eq!(partial_bytes(tmp.path(), &model), None);
        assert_eq!(install_state(tmp.path(), &model), InstallState::Missing);
    }

    #[test]
    fn discarding_and_removing_delete_the_partial_file() {
        let tmp = tempfile::tempdir().unwrap();
        let model = fake_model(b"0123456789");
        fs::write(part_path(tmp.path(), &model.main_file()), b"01234").unwrap();
        assert_eq!(partial_bytes(tmp.path(), &model), Some(5));
        discard_partial(tmp.path(), &model).unwrap();
        assert_eq!(partial_bytes(tmp.path(), &model), None);
        discard_partial(tmp.path(), &model).unwrap();
        fs::write(part_path(tmp.path(), &model.main_file()), b"01234").unwrap();
        remove(tmp.path(), &model).unwrap();
        assert_eq!(partial_bytes(tmp.path(), &model), None);
    }

    #[test]
    fn each_file_of_a_model_resumes_on_its_own() {
        let tmp = tempfile::tempdir().unwrap();
        let vocab = b"vocab file".repeat(10);
        let main: Vec<u8> = (0..(3u32 << 20)).map(|i| (i % 241) as u8).collect();
        let vocab_sha: String = Sha256::digest(&vocab)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let part = CatalogFile {
            file: "m/vocab.txt",
            url: "https://example.invalid/vocab.txt",
            sha256: Box::leak(vocab_sha.into_boxed_str()),
            size_bytes: vocab.len() as u64,
        };
        let model = CatalogModel {
            file: "m/main.onnx",
            parts: Box::leak(vec![part].into_boxed_slice()),
            ..fake_model(&main)
        };
        let total = model.total_bytes();

        // The companion downloads, then the main file pauses part-way.
        let (vocab_url, main_url) = (serve_once(vocab.clone()), serve_once(main.clone()));
        let err = download_with(
            tmp.path(),
            &model,
            &|f| {
                if f.file == part.file {
                    vocab_url.clone()
                } else {
                    main_url.clone()
                }
            },
            &mut |d, t| {
                assert_eq!(t, total);
                d < vocab.len() as u64 + (1 << 20)
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains(PAUSED), "{err}");
        assert_eq!(
            file_state(tmp.path(), &read_manifest(tmp.path()), &part),
            InstallState::Verified
        );
        let kept = file_partial_bytes(tmp.path(), &model.main_file()).expect("partial kept");
        assert_eq!(partial_bytes(tmp.path(), &model), Some(vocab.len() as u64 + kept));

        // Only the main file is fetched again, from where it stopped.
        let mut first = None;
        let main_url = serve(main.clone(), true, None);
        download_with(tmp.path(), &model, &|_| main_url.clone(), &mut |d, _| {
            first.get_or_insert(d);
            true
        })
        .unwrap();
        assert_eq!(first, Some(vocab.len() as u64 + kept));
        assert_eq!(install_state(tmp.path(), &model), InstallState::Verified);
        assert_eq!(partial_bytes(tmp.path(), &model), None);

        remove(tmp.path(), &model).unwrap();
        assert_eq!(install_state(tmp.path(), &model), InstallState::Missing);
        assert!(read_manifest(tmp.path()).files.is_empty());
        assert!(!tmp.path().join("m/vocab.txt").exists());
    }

    #[test]
    fn a_present_file_is_hashed_once_then_trusted_until_it_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let body = b"model bytes";
        let model = fake_model(body);
        fs::write(model_path(tmp.path(), &model), body).unwrap();
        assert_eq!(install_state(tmp.path(), &model), InstallState::Unverified);
        ensure_verified(tmp.path(), &model).unwrap();
        assert_eq!(install_state(tmp.path(), &model), InstallState::Verified);

        // Replaced by something else: no longer trusted, and fails verification.
        std::thread::sleep(std::time::Duration::from_millis(5));
        fs::write(model_path(tmp.path(), &model), b"other bytes").unwrap();
        assert_eq!(install_state(tmp.path(), &model), InstallState::Unverified);
        assert!(ensure_verified(tmp.path(), &model).is_err());
    }

    #[test]
    fn removing_deletes_the_file_and_its_verification() {
        let tmp = tempfile::tempdir().unwrap();
        let body = b"model bytes";
        let model = fake_model(body);
        fs::write(model_path(tmp.path(), &model), body).unwrap();
        ensure_verified(tmp.path(), &model).unwrap();
        remove(tmp.path(), &model).unwrap();
        assert_eq!(install_state(tmp.path(), &model), InstallState::Missing);
        assert!(read_manifest(tmp.path()).files.is_empty());
        remove(tmp.path(), &model).unwrap();
    }

    #[test]
    fn every_catalog_chat_model_has_a_chat_spec_with_the_same_hash() {
        let dir = Path::new("/models");
        for m in CATALOG.iter().filter(|m| m.role == ModelRole::Chat) {
            let spec = crate::ChatSpec::for_catalog(dir, m.id).unwrap_or_else(|| panic!("{}", m.id));
            assert_eq!(spec.model_id, m.id);
            assert_eq!(spec.sha256.as_deref(), Some(m.sha256));
            assert_eq!(spec.path, model_path(dir, m));
        }
    }

    #[test]
    fn production_downloads_require_https() {
        let tmp = tempfile::tempdir().unwrap();
        let mut model = fake_model(b"x");
        model.url = "http://example.invalid/x.gguf";
        assert!(download(tmp.path(), &model, &mut |_, _| true).is_err());
        for m in CATALOG {
            for f in m.files() {
                assert!(f.url.starts_with("https://huggingface.co/"), "{}", f.file);
                assert_eq!(f.sha256.len(), 64);
            }
        }
    }
}

#[cfg(test)]
mod multi_file_tests {
    use super::*;

    const PART: CatalogFile = CatalogFile {
        file: "m/vocab.txt",
        url: "https://example.invalid/vocab.txt",
        sha256: "", // set per test
        size_bytes: 5,
    };

    fn model(main_sha: &'static str, main_len: u64) -> CatalogModel {
        CatalogModel {
            id: "multi",
            name: "Multi",
            role: ModelRole::Speech,
            purpose: "test",
            file: "m/main.onnx",
            url: "https://example.invalid/main.onnx",
            sha256: main_sha,
            size_bytes: main_len,
            licence: "test",
            memory_gb: 0.0,
            parts: &[PART],
        }
    }

    fn sha(bytes: &[u8]) -> &'static str {
        let s: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
        Box::leak(s.into_boxed_str())
    }

    #[test]
    fn every_file_must_be_present_and_verified() {
        let tmp = tempfile::tempdir().unwrap();
        let part = CatalogFile {
            sha256: sha(b"vocab"),
            ..PART
        };
        let parts: &'static [CatalogFile] = Box::leak(vec![part].into_boxed_slice());
        let m = CatalogModel {
            parts,
            ..model(sha(b"main"), 4)
        };
        assert_eq!(m.total_bytes(), 9);
        assert_eq!(install_state(tmp.path(), &m), InstallState::Missing);

        fs::create_dir_all(tmp.path().join("m")).unwrap();
        fs::write(tmp.path().join("m/main.onnx"), b"main").unwrap();
        // The companion is still missing: the model is missing.
        assert_eq!(install_state(tmp.path(), &m), InstallState::Missing);
        assert!(ensure_verified(tmp.path(), &m).is_err());

        fs::write(tmp.path().join("m/vocab.txt"), b"vocab").unwrap();
        assert_eq!(install_state(tmp.path(), &m), InstallState::Unverified);
        let path = ensure_verified(tmp.path(), &m).unwrap();
        assert_eq!(path, tmp.path().join("m/main.onnx"));
        assert_eq!(install_state(tmp.path(), &m), InstallState::Verified);

        // A tampered companion fails verification.
        std::thread::sleep(std::time::Duration::from_millis(5));
        fs::write(tmp.path().join("m/vocab.txt"), b"VOCAB").unwrap();
        assert_eq!(install_state(tmp.path(), &m), InstallState::Unverified);
        assert!(ensure_verified(tmp.path(), &m).is_err());
    }

    #[test]
    fn each_speech_model_is_a_pinned_folder_of_its_own() {
        for (id, revision, languages) in [
            ("parakeet-tdt-0.6b-v2-int8", "/resolve/0bbb45a", "English"),
            (
                "parakeet-tdt-0.6b-v3-int8",
                "/resolve/14bad59",
                "French, English and more",
            ),
        ] {
            let m = catalog_model(id).unwrap();
            assert_eq!(m.role, ModelRole::Speech);
            assert_eq!(m.languages(), Some(languages));
            assert_eq!(m.files().count(), 3);
            for f in m.files() {
                assert!(f.file.starts_with(&format!("{id}/")), "{}", f.file);
                assert!(f.url.contains(revision), "pinned revision: {}", f.url);
            }
        }
    }
}
