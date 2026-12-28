//! Choosing where the app keeps its files, and moving them there (ADR 0020).
//!
//! Two folders move: the encrypted library (journal, memories, writing
//! samples, recordings: everything personal is inside `library.db`) and the
//! models. Rules:
//!
//! - A picked folder must already exist; a missing drive is refused, never
//!   created. The app makes its own sub-folder in it
//!   (`Keeper of Light AI/library`, or `library-dev` for development builds,
//!   and `Keeper of Light AI/models`), unless the folder already holds a
//!   library or a models manifest, which is then used as it is.
//! - Files are copied to a `.moving` name, hashed on the way, read back and
//!   compared, then renamed. The copied library is opened with its key before
//!   anything is switched.
//! - The source is never deleted by the move itself. The settings record the
//!   old copies, and the next start deletes them only once the library has
//!   opened from its new folder.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use pai_adapters_model::install::{CATALOG, MANIFEST};
use sha2::{Digest, Sha256};

use crate::settings::MovedFile;

/// The app's own folder inside a folder the owner picks.
pub const APP_FOLDER: &str = "Keeper of Light AI";
/// The library file and its WAL (no `-shm`: the library uses exclusive locking).
pub(crate) const LIBRARY_FILES: [&str; 2] = ["library.db", "library.db-wal"];
const MODELS_FOLDER: &str = "models";
const PARTIAL_SUFFIX: &str = ".moving";

/// Where one kind of files should live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// The app data folder on this Mac.
    Default,
    /// A folder the owner picked (it must exist).
    Folder(PathBuf),
}

/// What happens to one folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveAction {
    /// Already there.
    Stay,
    /// Copy the files, verify them, then switch.
    Copy,
    /// The target already holds a library: switch to it, copy nothing. The
    /// current library is kept as it is.
    UseExisting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFolder {
    pub current: PathBuf,
    pub target: PathBuf,
    pub action: MoveAction,
    /// Bytes to copy.
    pub bytes: u64,
    /// The target is on another volume than the system disk (an external drive).
    pub external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoragePlan {
    pub data: PlannedFolder,
    pub models: PlannedFolder,
}

impl StoragePlan {
    pub fn changes_anything(&self) -> bool {
        self.data.action != MoveAction::Stay || self.models.action != MoveAction::Stay
    }
}

/// Progress of a move: bytes copied plus bytes read back to verify.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveProgress {
    pub done: u64,
    pub total: u64,
    /// File being copied (a name, never content).
    pub file: String,
}

/// One file to copy.
#[derive(Debug, Clone)]
pub(crate) struct CopyJob {
    pub from: PathBuf,
    pub to: PathBuf,
    pub size: u64,
}

/// The folder a choice points to. `sub` is the app's sub-folder name and
/// `marker` the file that shows a folder is already one of ours.
pub(crate) fn resolve(
    choice: &Location,
    default_dir: &Path,
    sub: &str,
    marker: &str,
) -> Result<PathBuf, String> {
    match choice {
        Location::Default => Ok(default_dir.to_path_buf()),
        Location::Folder(picked) => {
            if !picked.is_absolute() {
                return Err("choose a full folder path".into());
            }
            if !picked.is_dir() {
                return Err(format!(
                    "{} is not reachable (is its drive connected?)",
                    picked.display()
                ));
            }
            if picked.join(marker).is_file() {
                Ok(picked.clone())
            } else {
                Ok(picked.join(APP_FOLDER).join(sub))
            }
        }
    }
}

pub(crate) fn resolve_data(
    choice: &Location,
    default_dir: &Path,
    library_folder: &str,
) -> Result<PathBuf, String> {
    resolve(choice, default_dir, library_folder, LIBRARY_FILES[0])
}

pub(crate) fn resolve_models(choice: &Location, default_dir: &Path) -> Result<PathBuf, String> {
    resolve(choice, default_dir, MODELS_FOLDER, MANIFEST)
}

/// Same folder, even if spelled differently (symlinks, `..`).
pub(crate) fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// On a volume other than the system disk (macOS mounts those in `/Volumes`).
pub(crate) fn is_external(path: &Path) -> bool {
    let mut probe = path;
    loop {
        if let Ok(real) = probe.canonicalize() {
            return real.starts_with("/Volumes/");
        }
        match probe.parent() {
            Some(parent) => probe = parent,
            None => return false,
        }
    }
}

fn file_size(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
}

/// The library files present in `dir`.
pub(crate) fn library_jobs(from: &Path, to: &Path) -> Vec<CopyJob> {
    LIBRARY_FILES
        .iter()
        .filter_map(|name| {
            file_size(&from.join(name)).map(|size| CopyJob {
                from: from.join(name),
                to: to.join(name),
                size,
            })
        })
        .collect()
}

/// The model files the app owns (catalog files and the manifest) that are in
/// `from` and not already at `to` with the same size. Other files in the
/// folder are not the app's and are left alone. Partial downloads stay too.
pub(crate) fn model_jobs(from: &Path, to: &Path) -> Vec<CopyJob> {
    let mut names: Vec<&str> = CATALOG.iter().flat_map(|m| m.files().map(|f| f.file)).collect();
    names.sort_unstable();
    names.dedup();
    let mut jobs: Vec<CopyJob> = names
        .into_iter()
        .filter_map(|name| {
            let size = file_size(&from.join(name))?;
            (file_size(&to.join(name)) != Some(size)).then(|| CopyJob {
                from: from.join(name),
                to: to.join(name),
                size,
            })
        })
        .collect();
    // The manifest only goes to a folder without one: it vouches for the
    // copied files (same size and time), and a manifest already there keeps
    // vouching for its own. Files it does not list are hashed once on use.
    if let Some(size) = file_size(&from.join(MANIFEST))
        && !to.join(MANIFEST).exists()
    {
        jobs.push(CopyJob {
            from: from.join(MANIFEST),
            to: to.join(MANIFEST),
            size,
        });
    }
    jobs
}

fn partial_path(to: &Path) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(PARTIAL_SUFFIX);
    to.with_file_name(name)
}

const CHUNK: usize = 1 << 20;

/// Copy one file and prove the copy: hash the source while copying, flush,
/// read the copy back and compare, then rename it into place. Keeps the
/// modification time (the models manifest trusts size + time). A symlinked
/// model (development) is copied as a link to the same file.
pub(crate) fn copy_verified(job: &CopyJob, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
    if let Some(parent) = job.to.parent() {
        fs::create_dir_all(parent)?;
    }
    let link = fs::symlink_metadata(&job.from)?;
    if link.file_type().is_symlink() {
        let mut target = fs::read_link(&job.from)?;
        if target.is_relative() {
            target = job.from.parent().unwrap_or(Path::new("/")).join(target);
        }
        // Made under the partial name and renamed into place, so a file
        // already at the target is only replaced once the link exists.
        let partial = partial_path(&job.to);
        let _ = fs::remove_file(&partial);
        std::os::unix::fs::symlink(&target, &partial)?;
        if let Err(e) = fs::rename(&partial, &job.to) {
            let _ = fs::remove_file(&partial);
            return Err(e);
        }
        progress(job.size * 2);
        return Ok(());
    }

    let partial = partial_path(&job.to);
    let result = (|| {
        let mut source = File::open(&job.from)?;
        let mut out = File::create(&partial)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; CHUNK];
        let mut copied = 0u64;
        loop {
            let n = source.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            copied += n as u64;
            progress(n as u64);
        }
        if let Ok(modified) = source.metadata().and_then(|m| m.modified()) {
            out.set_modified(modified)?;
        }
        out.sync_all()?;
        drop(out);
        let expected = hasher.finalize();

        let mut back = File::open(&partial)?;
        let mut hasher = Sha256::new();
        let mut read = 0u64;
        loop {
            let n = back.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            read += n as u64;
            progress(n as u64);
        }
        if read != copied || hasher.finalize() != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the copy does not match the original",
            ));
        }
        fs::rename(&partial, &job.to)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

/// Copy every job, or none: on a failure, the copies already made are
/// removed and the sources are untouched.
pub(crate) fn copy_all(jobs: &[CopyJob], progress: &mut dyn FnMut(MoveProgress)) -> Result<(), String> {
    let total: u64 = jobs.iter().map(|j| j.size * 2).sum();
    let mut done = 0u64;
    let mut made: Vec<&Path> = Vec::new();
    for job in jobs {
        let file = job
            .from
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        progress(MoveProgress {
            done,
            total,
            file: file.clone(),
        });
        let mut last_report = done;
        let result = copy_verified(job, &mut |n| {
            done += n;
            if done - last_report >= 64 * CHUNK as u64 {
                last_report = done;
                progress(MoveProgress {
                    done,
                    total,
                    file: file.clone(),
                });
            }
        });
        if let Err(e) = result {
            for copy in made {
                let _ = fs::remove_file(copy);
            }
            return Err(format!("could not copy {file}: {e}. Nothing was changed"));
        }
        made.push(&job.to);
    }
    progress(MoveProgress {
        done: total,
        total,
        file: String::new(),
    });
    Ok(())
}

pub(crate) fn moved_files(jobs: &[CopyJob]) -> Vec<MovedFile> {
    jobs.iter()
        .map(|j| MovedFile {
            from: j.from.clone(),
            to: j.to.clone(),
            size: j.size,
        })
        .collect()
}

/// Delete the old copies of a finished move. A source is deleted only when
/// its copy is still there (and, for a model, the same size), and never when
/// the two are the same file. Returns the entries to try again next start.
pub(crate) fn clean_up(pending: &[MovedFile], in_use: &[&Path]) -> Vec<MovedFile> {
    let mut keep = Vec::new();
    let mut emptied: Vec<PathBuf> = Vec::new();
    for moved in pending {
        if !moved.from.exists() && fs::symlink_metadata(&moved.from).is_err() {
            continue;
        }
        let from_dir = moved.from.parent().unwrap_or(Path::new("/"));
        let still_in_use = in_use.iter().any(|dir| same_dir(dir, from_dir));
        let is_library = LIBRARY_FILES
            .iter()
            .any(|n| moved.to.file_name().is_some_and(|f| f == *n));
        let copy_ok = match fs::metadata(&moved.to) {
            // The library changes once in use: its presence is enough (it
            // opened before this runs). Models must keep their size.
            Ok(meta) => is_library || meta.len() == moved.size,
            Err(_) => false,
        };
        if still_in_use || same_dir(&moved.from, &moved.to) {
            continue;
        }
        if !copy_ok {
            keep.push(moved.clone());
            continue;
        }
        if fs::remove_file(&moved.from).is_err() {
            keep.push(moved.clone());
            continue;
        }
        emptied.push(from_dir.to_path_buf());
    }
    // Tidy the app's own folders left empty (never any other folder: remove_dir
    // only removes empty ones, and only ours are named like this).
    for dir in emptied {
        let ours = dir
            .file_name()
            .is_some_and(|n| n == MODELS_FOLDER || n.to_string_lossy().starts_with("library"));
        if ours
            && fs::remove_dir(&dir).is_ok()
            && let Some(parent) = dir.parent()
            && parent.file_name().is_some_and(|n| n == APP_FOLDER)
        {
            let _ = fs::remove_dir(parent);
        }
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(from: &Path, to: &Path) -> CopyJob {
        CopyJob {
            from: from.into(),
            to: to.into(),
            size: fs::metadata(from).unwrap().len(),
        }
    }

    #[test]
    fn a_copy_keeps_bytes_and_time_and_leaves_no_partial_file() {
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("a.gguf");
        let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        fs::write(&from, &bytes).unwrap();
        let to = tmp.path().join("dest/sub/a.gguf");
        let mut seen = 0;
        copy_verified(&job(&from, &to), &mut |n| seen += n).unwrap();
        assert_eq!(fs::read(&to).unwrap(), bytes);
        assert_eq!(seen, bytes.len() as u64 * 2, "copy and read-back both counted");
        assert_eq!(
            fs::metadata(&to).unwrap().modified().unwrap(),
            fs::metadata(&from).unwrap().modified().unwrap()
        );
        assert!(!partial_path(&to).exists());
        assert!(from.is_file(), "the source is never removed by a copy");
    }

    #[test]
    fn a_failed_copy_removes_what_it_made_and_keeps_the_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        fs::write(&a, b"first").unwrap();
        let b = tmp.path().join("b");
        fs::write(&b, b"second").unwrap();
        let jobs = vec![
            job(&a, &tmp.path().join("out/a")),
            CopyJob {
                from: tmp.path().join("gone"),
                to: tmp.path().join("out/gone"),
                size: 1,
            },
        ];
        let err = copy_all(&jobs, &mut |_| {}).unwrap_err();
        assert!(err.contains("Nothing was changed"), "{err}");
        assert!(!tmp.path().join("out/a").exists(), "earlier copy removed");
        assert_eq!(fs::read(&a).unwrap(), b"first");
        assert_eq!(fs::read(&b).unwrap(), b"second");
    }

    #[test]
    fn a_picked_folder_gets_the_app_folder_unless_it_already_holds_a_library() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("Drive");
        fs::create_dir(&drive).unwrap();
        let default = tmp.path().join("default");
        assert_eq!(
            resolve_data(&Location::Folder(drive.clone()), &default, "library-dev").unwrap(),
            drive.join(APP_FOLDER).join("library-dev")
        );
        assert_eq!(
            resolve_models(&Location::Folder(drive.clone()), &default).unwrap(),
            drive.join(APP_FOLDER).join("models")
        );
        fs::write(drive.join("library.db"), b"x").unwrap();
        assert_eq!(
            resolve_data(&Location::Folder(drive.clone()), &default, "library-dev").unwrap(),
            drive
        );
        assert_eq!(
            resolve_data(&Location::Default, &default, "library").unwrap(),
            default
        );
    }

    #[test]
    fn a_missing_drive_is_refused_and_not_created() {
        let tmp = tempfile::tempdir().unwrap();
        let unplugged = tmp.path().join("Volumes/Unplugged");
        let err = resolve_data(&Location::Folder(unplugged.clone()), tmp.path(), "library").unwrap_err();
        assert!(err.contains("not reachable"), "{err}");
        assert!(!unplugged.exists());
        assert!(resolve_models(&Location::Folder("relative/path".into()), tmp.path()).is_err());
    }

    #[test]
    fn only_the_apps_model_files_move() {
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("from");
        let to = tmp.path().join("to");
        fs::create_dir_all(&from).unwrap();
        let known = CATALOG[0].file;
        fs::write(from.join(known), b"weights").unwrap();
        fs::write(from.join(MANIFEST), b"{}").unwrap();
        fs::write(from.join("notes.txt"), b"not ours").unwrap();
        let names: Vec<_> = model_jobs(&from, &to)
            .iter()
            .map(|j| j.to.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![known.to_string(), MANIFEST.to_string()]);

        // Already there with the same size, and a manifest of its own: nothing to copy.
        fs::create_dir_all(&to).unwrap();
        fs::write(to.join(known), b"weights").unwrap();
        fs::write(to.join(MANIFEST), b"{}").unwrap();
        assert!(model_jobs(&from, &to).is_empty());
    }

    #[test]
    fn clean_up_deletes_only_verified_sources_outside_the_folders_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("old/models");
        let new = tmp.path().join("new/models");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        for name in ["a", "b", "c"] {
            fs::write(old.join(name), b"1234").unwrap();
        }
        fs::write(new.join("a"), b"1234").unwrap();
        fs::write(new.join("b"), b"12").unwrap(); // damaged since
        // "c" was never copied
        let pending: Vec<MovedFile> = ["a", "b", "c"]
            .iter()
            .map(|n| MovedFile {
                from: old.join(n),
                to: new.join(n),
                size: 4,
            })
            .collect();
        let kept = clean_up(&pending, &[&new]);
        assert!(!old.join("a").exists());
        assert!(old.join("b").exists() && old.join("c").exists());
        assert_eq!(kept.len(), 2);

        // A source in a folder still in use is never deleted.
        // Moved back: the old folder is in use again, so nothing there is deleted.
        let kept = clean_up(&kept, &[&old]);
        assert!(old.join("b").exists() && old.join("c").exists());
        assert!(kept.is_empty(), "entries for a folder in use are dropped");
    }
}
