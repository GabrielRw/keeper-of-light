//! `.kolplugin` packages: a zip archive holding the plugin's files, a
//! `SHA256SUMS` listing every one of them, and `SHA256SUMS.minisig`, the
//! author's minisign signature of that listing. The author's public key is
//! the `key` field of `plugin.json`, which the listing covers, and is pinned
//! at first install by the application layer.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use pai_application::ports::{PluginError, PluginPackage, PluginPackages};
use pai_domain::plugin::{PluginManifest, RawManifest, valid_package_path};
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const MANIFEST: &str = "plugin.json";
pub const SUMS: &str = "SHA256SUMS";
pub const SIGNATURE: &str = "SHA256SUMS.minisig";
pub const MAX_ARCHIVE_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_UNPACKED_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_FILES: usize = 2_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestJson {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    api: u32,
    #[serde(default)]
    permissions: Vec<String>,
    ui: Option<String>,
    logic: Option<String>,
    icon: Option<String>,
    key: String,
}

/// Parse and check `plugin.json`.
pub fn parse_manifest(bytes: &[u8]) -> Result<PluginManifest, PluginError> {
    let m: ManifestJson =
        serde_json::from_slice(bytes).map_err(|e| PluginError::BadPackage(format!("plugin.json: {e}")))?;
    PluginManifest::new(RawManifest {
        id: m.id,
        name: m.name,
        version: m.version,
        author: m.author,
        description: m.description,
        api: m.api,
        permissions: m.permissions,
        ui: m.ui,
        logic: m.logic,
        icon: m.icon,
        key: m.key,
    })
    .map_err(PluginError::InvalidManifest)
}

/// A read and verified archive: the manifest and every file's bytes.
struct Verified {
    manifest: PluginManifest,
    files: BTreeMap<String, Vec<u8>>,
    sha256: String,
}

fn bad(msg: impl Into<String>) -> PluginError {
    PluginError::BadPackage(msg.into())
}

fn verify(archive: &[u8]) -> Result<Verified, PluginError> {
    if archive.len() > MAX_ARCHIVE_BYTES {
        return Err(bad("the package is larger than 50 MB"));
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).map_err(|e| bad(e.to_string()))?;
    if zip.len() > MAX_FILES + 2 {
        return Err(bad("the package has too many files"));
    }
    let mut files = BTreeMap::new();
    // Paths as a case-insensitive disk (APFS, NTFS) sees them.
    let mut folded = std::collections::BTreeSet::new();
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
        if entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            return Err(bad("the package contains a link"));
        }
        let name = entry.name().to_owned();
        if !valid_package_path(&name) {
            return Err(bad(format!("bad path `{name}`")));
        }
        if !folded.insert(name.to_lowercase()) {
            return Err(bad(format!("`{name}` differs from another path only by case")));
        }
        // Read at most what is left of the budget, plus one byte to notice
        // an entry that lies about its size.
        let budget = MAX_UNPACKED_BYTES - total;
        let mut bytes = Vec::new();
        (&mut entry)
            .take(budget + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| bad(e.to_string()))?;
        total += bytes.len() as u64;
        if total > MAX_UNPACKED_BYTES {
            return Err(bad("the package unpacks to more than 100 MB"));
        }
        if files.insert(name.clone(), bytes).is_some() {
            return Err(bad(format!("`{name}` appears twice")));
        }
    }

    let sums = files.remove(SUMS).ok_or_else(|| bad("SHA256SUMS is missing"))?;
    let signature = files
        .remove(SIGNATURE)
        .ok_or_else(|| bad("the signature is missing"))?;
    let manifest = parse_manifest(files.get(MANIFEST).ok_or_else(|| bad("plugin.json is missing"))?)?;

    // The signature first: nothing in the listing is trusted before it.
    let key = minisign_verify::PublicKey::from_base64(&manifest.key)
        .map_err(|_| bad("the key in plugin.json is not a minisign public key"))?;
    let sig = std::str::from_utf8(&signature)
        .ok()
        .and_then(|s| minisign_verify::Signature::decode(s).ok())
        .ok_or_else(|| bad("the signature cannot be read"))?;
    key.verify(&sums, &sig, false)
        .map_err(|_| PluginError::BadSignature)?;

    // Then the listing must describe exactly the files present.
    let listed = parse_sums(&sums)?;
    if listed.len() != files.len() || listed.keys().ne(files.keys()) {
        return Err(PluginError::BadSignature);
    }
    for (name, bytes) in &files {
        if hex::encode(Sha256::digest(bytes)) != listed[name] {
            return Err(PluginError::BadSignature);
        }
    }
    for path in [&manifest.ui, &manifest.logic, &manifest.icon]
        .into_iter()
        .flatten()
    {
        if !files.contains_key(path) {
            return Err(bad(format!("`{path}` is named in plugin.json but missing")));
        }
    }
    Ok(Verified {
        manifest,
        files,
        sha256: hex::encode(Sha256::digest(archive)),
    })
}

/// `<sha256 hex>  <path>` per line, as `shasum -a 256` writes it.
fn parse_sums(sums: &[u8]) -> Result<BTreeMap<String, String>, PluginError> {
    let text = std::str::from_utf8(sums).map_err(|_| bad("SHA256SUMS is not text"))?;
    let mut out = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (hash, path) = line
            .split_once("  ")
            .ok_or_else(|| bad("SHA256SUMS line is malformed"))?;
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) || !valid_package_path(path) {
            return Err(bad("SHA256SUMS line is malformed"));
        }
        if out.insert(path.to_owned(), hash.to_ascii_lowercase()).is_some() {
            return Err(bad("SHA256SUMS lists a file twice"));
        }
    }
    Ok(out)
}

/// Installed plugins as folders: `<root>/<id>/…`, the verified files only.
pub struct PluginFolder {
    root: PathBuf,
}

impl PluginFolder {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn dir(&self, id: &str) -> Result<PathBuf, PluginError> {
        // Ids were checked by the manifest rules; refuse anything else here
        // too, since ids also arrive from the UI.
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
            || id.contains("..")
        {
            return Err(PluginError::NotFound);
        }
        Ok(self.root.join(id))
    }
}

fn io(e: std::io::Error) -> PluginError {
    PluginError::Io(e.kind().to_string())
}

impl PluginPackages for PluginFolder {
    fn inspect(&self, archive: &[u8]) -> Result<PluginPackage, PluginError> {
        let v = verify(archive)?;
        Ok(PluginPackage {
            files: v.files.len() as u32,
            unpacked_bytes: v.files.values().map(|b| b.len() as u64).sum(),
            sha256: v.sha256,
            manifest: v.manifest,
        })
    }

    fn unpack(&self, archive: &[u8]) -> Result<(), PluginError> {
        let v = verify(archive)?;
        fs::create_dir_all(&self.root).map_err(io)?;
        let staging = tempfile::Builder::new()
            .prefix(".incoming-")
            .tempdir_in(&self.root)
            .map_err(io)?;
        for (name, bytes) in &v.files {
            let path = staging.path().join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(io)?;
            }
            fs::write(&path, bytes).map_err(io)?;
        }
        let target = self.dir(&v.manifest.id)?;
        let old = self.root.join(format!(".old-{}", v.manifest.id));
        let _ = fs::remove_dir_all(&old);
        if target.exists() {
            fs::rename(&target, &old).map_err(io)?;
        }
        let staged = staging.keep();
        if let Err(e) = fs::rename(&staged, &target) {
            // Put the previous version back.
            if old.exists() {
                let _ = fs::rename(&old, &target);
            }
            let _ = fs::remove_dir_all(&staged);
            return Err(io(e));
        }
        let _ = fs::remove_dir_all(&old);
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), PluginError> {
        match fs::remove_dir_all(self.dir(id)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io(e)),
        }
    }

    fn manifest(&self, id: &str) -> Result<PluginManifest, PluginError> {
        let bytes = read_inside(&self.dir(id)?, MANIFEST)?;
        let manifest = parse_manifest(&bytes)?;
        if manifest.id != id {
            return Err(PluginError::NotFound);
        }
        Ok(manifest)
    }

    fn read_file(&self, id: &str, path: &str) -> Result<Vec<u8>, PluginError> {
        if !valid_package_path(path) || path == SUMS || path == SIGNATURE {
            return Err(PluginError::NotFound);
        }
        read_inside(&self.dir(id)?, path)
    }
}

/// Read `path` under `dir`, refusing anything that resolves outside it.
fn read_inside(dir: &Path, path: &str) -> Result<Vec<u8>, PluginError> {
    let base = dir.canonicalize().map_err(|_| PluginError::NotFound)?;
    let full = base
        .join(path)
        .canonicalize()
        .map_err(|_| PluginError::NotFound)?;
    if !full.starts_with(&base) || !full.is_file() {
        return Err(PluginError::NotFound);
    }
    fs::read(full).map_err(io)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use super::*;

    pub struct Author {
        pub pk: minisign::PublicKey,
        sk: minisign::SecretKey,
    }

    impl Author {
        pub fn new() -> Self {
            let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
            Self { pk: kp.pk, sk: kp.sk }
        }
        pub fn key(&self) -> String {
            self.pk.to_base64()
        }
    }

    pub fn manifest_json(key: &str, version: &str, extra: &str) -> String {
        format!(
            r#"{{"id":"com.example.notes","name":"Notes","version":"{version}","api":1,
               "permissions":["storage","ui.sidebar"],"ui":"ui/index.html","key":"{key}"{extra}}}"#
        )
    }

    /// Build a signed archive from `files`, optionally tampering with it.
    pub fn pack(
        author: &Author,
        files: &[(&str, &[u8])],
        tamper: impl FnOnce(&mut Vec<(String, Vec<u8>)>),
    ) -> Vec<u8> {
        let mut sums = String::new();
        for (name, bytes) in files {
            sums.push_str(&format!("{}  {name}\n", hex::encode(Sha256::digest(bytes))));
        }
        let sig = minisign::sign(
            Some(&author.pk),
            &author.sk,
            Cursor::new(sums.as_bytes()),
            None,
            None,
        )
        .unwrap()
        .into_string();
        let mut entries: Vec<(String, Vec<u8>)> =
            files.iter().map(|(n, b)| ((*n).to_owned(), b.to_vec())).collect();
        entries.push((SUMS.into(), sums.into_bytes()));
        entries.push((SIGNATURE.into(), sig.into_bytes()));
        tamper(&mut entries);
        let mut out = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut out);
            let opts = zip::write::SimpleFileOptions::default();
            for (name, bytes) in entries {
                zip.start_file(name, opts).unwrap();
                zip.write_all(&bytes).unwrap();
            }
            zip.finish().unwrap();
        }
        out.into_inner()
    }

    fn good(author: &Author, version: &str) -> Vec<u8> {
        let m = manifest_json(&author.key(), version, "");
        pack(
            author,
            &[(MANIFEST, m.as_bytes()), ("ui/index.html", b"<h1>hi</h1>")],
            |_| {},
        )
    }

    #[test]
    fn a_signed_package_installs_and_serves_its_files() {
        let author = Author::new();
        let dir = tempfile::tempdir().unwrap();
        let folder = PluginFolder::new(dir.path());
        let p = folder.inspect(&good(&author, "1.0.0")).unwrap();
        assert_eq!(p.manifest.id, "com.example.notes");
        assert_eq!(p.files, 2);
        folder.unpack(&good(&author, "1.0.0")).unwrap();
        assert_eq!(
            folder.read_file("com.example.notes", "ui/index.html").unwrap(),
            b"<h1>hi</h1>"
        );
        assert_eq!(folder.manifest("com.example.notes").unwrap().version, "1.0.0");
        folder.unpack(&good(&author, "1.1.0")).unwrap();
        assert_eq!(folder.manifest("com.example.notes").unwrap().version, "1.1.0");
        folder.remove("com.example.notes").unwrap();
        assert!(folder.manifest("com.example.notes").is_err());
    }

    #[test]
    fn tampering_is_caught() {
        let author = Author::new();
        let m = manifest_json(&author.key(), "1.0.0", "");
        let files: &[(&str, &[u8])] = &[(MANIFEST, m.as_bytes()), ("ui/index.html", b"<h1>hi</h1>")];
        let folder = PluginFolder::new(tempfile::tempdir().unwrap().path());

        // A changed file.
        let a = pack(&author, files, |e| e[1].1 = b"<script>evil()</script>".to_vec());
        assert_eq!(folder.inspect(&a), Err(PluginError::BadSignature));
        // An extra file not in the listing.
        let a = pack(&author, files, |e| e.push(("ui/extra.js".into(), b"x".to_vec())));
        assert_eq!(folder.inspect(&a), Err(PluginError::BadSignature));
        // Signed by someone else than the key in plugin.json.
        let other = Author::new();
        let a = pack(&other, files, |_| {});
        assert_eq!(folder.inspect(&a), Err(PluginError::BadSignature));
        // A path escaping the folder.
        let a = pack(&author, files, |e| e.push(("../evil".into(), b"x".to_vec())));
        assert!(matches!(folder.inspect(&a), Err(PluginError::BadPackage(_))));
        // Two paths one case-insensitive disk would write to the same file,
        // even when both are signed.
        let a = pack(
            &author,
            &[
                (MANIFEST, m.as_bytes()),
                ("ui/index.html", b"<h1>hi</h1>"),
                ("PLUGIN.json", b"{}"),
            ],
            |_| {},
        );
        assert!(matches!(folder.inspect(&a), Err(PluginError::BadPackage(_))));
        // Not a zip at all.
        assert!(matches!(
            folder.inspect(b"hello"),
            Err(PluginError::BadPackage(_))
        ));
    }

    #[test]
    fn a_bad_manifest_is_refused() {
        let author = Author::new();
        let m = manifest_json(&author.key(), "1.0.0", "").replace(
            r#""storage","ui.sidebar""#,
            r#""journal.read","network:x.example.com","ui.sidebar""#,
        );
        let a = pack(
            &author,
            &[(MANIFEST, m.as_bytes()), ("ui/index.html", b"x")],
            |_| {},
        );
        let folder = PluginFolder::new(tempfile::tempdir().unwrap().path());
        assert!(matches!(folder.inspect(&a), Err(PluginError::InvalidManifest(_))));
    }

    #[test]
    fn signature_files_and_odd_ids_are_not_served() {
        let author = Author::new();
        let dir = tempfile::tempdir().unwrap();
        let folder = PluginFolder::new(dir.path());
        folder.unpack(&good(&author, "1.0.0")).unwrap();
        assert!(folder.read_file("com.example.notes", SUMS).is_err());
        assert!(folder.read_file("com.example.notes", "../x").is_err());
        assert!(folder.manifest("../etc").is_err());
    }
}
