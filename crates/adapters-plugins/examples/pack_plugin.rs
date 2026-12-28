//! Build and sign a `.kolplugin` package from a plugin folder (ADR 0018).
//!
//! ```text
//! cargo run -p pai-adapters-plugins --example pack_plugin -- keygen <name>
//!     writes <name>.key (secret, keep it out of git) and <name>.pub
//! cargo run -p pai-adapters-plugins --example pack_plugin -- pack <folder> <name>.key <out>.kolplugin
//! ```
//!
//! `pack` compiles every `*.wat` file to `*.wasm`, sets the `key` field of
//! `plugin.json` to the signer's public key, lists every file's SHA-256 in
//! `SHA256SUMS`, signs that listing and zips it all. Hidden files are left
//! out. The SDK repository will ship this as a standalone tool.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

pub fn keygen(name: &Path) -> Res<String> {
    let kp = minisign::KeyPair::generate_unencrypted_keypair()?;
    let key_path = name.with_extension("key");
    // The raw secret key, hex-encoded and unencrypted: keep the file private.
    fs::write(&key_path, hex::encode(kp.sk.to_bytes()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600))?;
    }
    fs::write(name.with_extension("pub"), kp.pk.to_box()?.into_string())?;
    Ok(kp.pk.to_base64())
}

fn collect(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> Res<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect(root, &path, out)?;
            continue;
        }
        let rel = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
        if let Some(stem) = rel.strip_suffix(".wat") {
            out.insert(format!("{stem}.wasm"), wat::parse_file(&path)?);
        } else {
            out.insert(rel, fs::read(&path)?);
        }
    }
    Ok(())
}

/// The package bytes for `folder`, signed with `sk`.
pub fn pack_with(folder: &Path, sk: &minisign::SecretKey) -> Res<Vec<u8>> {
    let pk = minisign::PublicKey::from_secret_key(sk)?;
    let mut files = BTreeMap::new();
    collect(folder, folder, &mut files)?;
    files.remove("SHA256SUMS");
    files.remove("SHA256SUMS.minisig");

    let manifest = files.get("plugin.json").ok_or("plugin.json is missing")?;
    let mut json: serde_json::Value = serde_json::from_slice(manifest)?;
    json["key"] = serde_json::Value::String(pk.to_base64());
    files.insert("plugin.json".into(), serde_json::to_vec_pretty(&json)?);

    let mut sums = String::new();
    for (name, bytes) in &files {
        sums.push_str(&format!("{}  {name}\n", hex::encode(Sha256::digest(bytes))));
    }
    let sig = minisign::sign(Some(&pk), sk, Cursor::new(sums.as_bytes()), None, None)?.into_string();

    let mut out = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut out);
        let opts =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in files.iter().chain([
            (&"SHA256SUMS".to_owned(), &sums.into_bytes()),
            (&"SHA256SUMS.minisig".to_owned(), &sig.into_bytes()),
        ]) {
            zip.start_file(name.as_str(), opts)?;
            zip.write_all(bytes)?;
        }
        zip.finish()?;
    }
    Ok(out.into_inner())
}

pub fn pack(folder: &Path, key_file: &Path, out: &Path) -> Res<()> {
    let hex_key = fs::read_to_string(key_file)?;
    let sk = minisign::SecretKey::from_bytes(&hex::decode(hex_key.trim())?)?;
    fs::write(out, pack_with(folder, &sk)?)?;
    Ok(())
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["keygen", name] => {
            let pk = keygen(&PathBuf::from(name))?;
            println!("public key: {pk}\nKeep {name}.key secret and out of any repository.");
        }
        ["pack", folder, key, out] => {
            pack(Path::new(folder), Path::new(key), Path::new(out))?;
            println!("wrote {out}");
        }
        _ => {
            eprintln!("usage: pack_plugin keygen <name> | pack <folder> <name>.key <out>.kolplugin");
            std::process::exit(2);
        }
    }
    Ok(())
}
