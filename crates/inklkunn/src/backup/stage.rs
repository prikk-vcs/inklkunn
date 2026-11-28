//! The staging directory of a backup (RFC 012 D-1; threat model C-19a): `<data dir>/.backup-<random>/`, mode `0700`, made for one
//! backup and removed when it ends, on any failure, and at the next start of `serve` or `backup` if the process was killed.
//!
//! **Why staging.** The leases are held only for a local copy: every repository is copied here file by file under its wiki's
//! lease, the lease is released at once, and the archive (which may go to a slow disk, a pipe or a network) is written afterwards
//! from what was copied. Nothing leaves the data directory unencrypted by this module, and a stalled reader of the archive holds no
//! lease. **The copy is hashed as it is read**, so the manifest's SHA-256 is of the bytes the repository held under its lease, and
//! the archive is checked against it as it is written.
//!
//! **What may be copied.** Directories and regular files. A symbolic link, a device, a fifo or a socket is refused, naming it: a
//! repository has none, and a copy that followed or dropped one would not be the wiki. A file is opened without following a link.
//! File modes and modification times are kept (the archive's headers say them); a directory is kept `0700` here and its recorded
//! mode is the source's.
//!
//! **A live staging directory is told from a dead one by its lock**: `<stage>/.lock` is `flock`ed for the life of the backup, and
//! the kernel drops the lock with a killed process, so [`sweep_stale`] removes exactly the directories nobody holds.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::{FlockOperation, OFlags, flock};
use sha2::{Digest, Sha256};

use super::archive::{self, Kind};

/// The prefix of a staging directory's name.
pub(crate) const PREFIX: &str = ".backup-";
/// The lock file a live staging directory holds.
const LOCK: &str = ".lock";
/// A staging directory with no lock file yet is a directory being made; it is stale only when this old.
const MAKING_GRACE_SECS: i64 = 60;

/// One staged entry, as the archive will say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Staged {
    /// File or directory.
    pub(crate) kind: Kind,
    /// The source's permission bits.
    pub(crate) mode: u32,
    /// A file's size.
    pub(crate) size: u64,
    /// A file's SHA-256 of the bytes as they were read from the source.
    pub(crate) sha256: Option<String>,
    /// The source's modification time (Unix seconds).
    pub(crate) mtime: i64,
}

/// Why something could not be copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CopyFault {
    /// Not a directory or a regular file: the entry (relative to the data directory) and what it is.
    NotPlain {
        /// Where, **already shown safely** ([`archive::shown`]): a hostile name cannot shape the line it is in.
        path: String,
        /// What it is.
        what: &'static str,
    },
    /// A file operation failed: what was being done (never a content) and the kind of failure.
    Io {
        /// What was being done.
        what: &'static str,
        /// The failure.
        kind: std::io::ErrorKind,
    },
}

impl std::fmt::Display for CopyFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CopyFault::NotPlain { path, what } => write!(
                f,
                "{path} is {what}: a wiki's repository holds only files and directories, so nothing was backed up"
            ),
            CopyFault::Io { what, kind } => write!(f, "{what} ({kind})"),
        }
    }
}

impl CopyFault {
    /// `rel` is not a plain entry: named safely.
    pub(crate) fn not_plain(rel: impl AsRef<str>, what: &'static str) -> CopyFault {
        CopyFault::NotPlain {
            path: archive::shown(rel.as_ref().as_bytes()),
            what,
        }
    }
}

/// The name of the child `name` of the entry `rel`, **as it is and no other**: a name that is not UTF-8 is refused (it would be
/// renamed by a lossy conversion and the archive could not name it), and so is any name the restore's own judge ([`archive::entry_path`])
/// would refuse, for directories as for files.
fn child_of(rel: &str, name: &std::ffi::OsStr) -> Result<String, CopyFault> {
    use std::os::unix::ffi::OsStrExt;
    let mut bytes = rel.as_bytes().to_vec();
    bytes.push(b'/');
    bytes.extend_from_slice(name.as_bytes());
    let Some(text) = name.to_str() else {
        return Err(CopyFault::NotPlain {
            path: archive::shown(&bytes),
            what: "a name that is not plain text",
        });
    };
    let joined = format!("{rel}/{text}");
    if archive::entry_path(joined.as_bytes()).is_err() {
        return Err(CopyFault::not_plain(&joined, "a name a backup cannot keep"));
    }
    Ok(joined)
}

fn io_fault(what: &'static str) -> impl Fn(std::io::Error) -> CopyFault {
    move |e| CopyFault::Io {
        what,
        kind: e.kind(),
    }
}

fn what_is(file_type: fs::FileType) -> &'static str {
    use std::os::unix::fs::FileTypeExt;
    if file_type.is_symlink() {
        "a symbolic link"
    } else if file_type.is_fifo() {
        "a fifo"
    } else if file_type.is_socket() {
        "a socket"
    } else if file_type.is_block_device() || file_type.is_char_device() {
        "a device"
    } else {
        "not a plain file or directory"
    }
}

/// The bits of a mode a backup keeps: the permissions, never a set-id or sticky bit.
pub(crate) fn kept_mode(mode: u32) -> u32 {
    mode & 0o777
}

/// A staging directory, held. Dropping it removes it.
pub(crate) struct Stage {
    root: PathBuf,
    /// The lock: held while the backup lives.
    _lock: File,
    entries: BTreeMap<String, Staged>,
}

impl std::fmt::Debug for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stage({})", self.root.display())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn random_word() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Seeded by the operating system, once per call: no two calls give one word, and nothing depends on it being secret.
    format!(
        "{:016x}",
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    )
}

impl Stage {
    /// Make a staging directory in `data_dir` (`.backup-<random>`, `0700`), and lock it.
    pub(crate) fn create(data_dir: &Path) -> std::io::Result<Stage> {
        let mut last = None;
        for _ in 0..8 {
            let root = data_dir.join(format!("{PREFIX}{}", random_word()));
            match fs::DirBuilder::new().mode(0o700).create(&root) {
                Ok(()) => {
                    let lock = open_lock(&root)?;
                    return Ok(Stage {
                        root,
                        _lock: lock,
                        entries: BTreeMap::new(),
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| std::io::Error::other("no staging name was free")))
    }

    /// The directory.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Where the entry `rel` is (or will be) staged.
    pub(crate) fn path_of(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// What is staged, by archive path.
    pub(crate) fn entries(&self) -> &BTreeMap<String, Staged> {
        &self.entries
    }

    /// Stage a directory `rel` (the parent exists). Its recorded mode is `mode`; the staged directory is `0700`.
    pub(crate) fn make_dir(&mut self, rel: &str, mode: u32, mtime: i64) -> Result<(), CopyFault> {
        if !self.entries.contains_key(rel) {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(self.path_of(rel))
                .map_err(io_fault("a directory could not be staged"))?;
        }
        self.entries.insert(
            rel.to_owned(),
            Staged {
                kind: Kind::Dir,
                mode: kept_mode(mode),
                size: 0,
                sha256: None,
                mtime,
            },
        );
        Ok(())
    }

    /// Stage a directory `rel` like `from` (its mode and time), unless it is staged already.
    pub(crate) fn make_dir_like(&mut self, rel: &str, from: &Path) -> Result<(), CopyFault> {
        if self.entries.contains_key(rel) {
            return Ok(());
        }
        let meta = fs::symlink_metadata(from).map_err(io_fault("a directory could not be read"))?;
        if !meta.is_dir() {
            return Err(CopyFault::not_plain(
                rel.to_owned(),
                what_is(meta.file_type()),
            ));
        }
        self.make_dir(rel, meta.mode(), meta.mtime())
    }

    /// Record a file already written under the staging directory (the store's snapshot, which SQLite wrote there): its size and
    /// SHA-256 are read back from it.
    pub(crate) fn adopt_file(&mut self, rel: &str) -> Result<(), CopyFault> {
        let path = self.path_of(rel);
        let mut file = open_nofollow(&path).map_err(io_fault("a staged file could not be read"))?;
        let meta = file
            .metadata()
            .map_err(io_fault("a staged file could not be read"))?;
        let (size, sha256) =
            hash_reader(&mut file).map_err(io_fault("a staged file could not be read"))?;
        self.entries.insert(
            rel.to_owned(),
            Staged {
                kind: Kind::File,
                mode: kept_mode(meta.mode()),
                size,
                sha256: Some(sha256),
                mtime: meta.mtime(),
            },
        );
        Ok(())
    }

    /// Copy the regular file `from` to `rel`, hashing it as it is read. Refused when `from` is anything else.
    pub(crate) fn copy_file(&mut self, from: &Path, rel: &str) -> Result<(), CopyFault> {
        let linked = fs::symlink_metadata(from).map_err(io_fault("a file could not be read"))?;
        if !linked.is_file() {
            return Err(CopyFault::not_plain(
                rel.to_owned(),
                what_is(linked.file_type()),
            ));
        }
        // Opened without following a link: a file swapped for one between the check and here is refused too.
        let mut source = open_nofollow(from).map_err(io_fault("a file could not be read"))?;
        let meta = source
            .metadata()
            .map_err(io_fault("a file could not be read"))?;
        if !meta.is_file() {
            return Err(CopyFault::not_plain(
                rel.to_owned(),
                what_is(meta.file_type()),
            ));
        }
        let mut target = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.path_of(rel))
            .map_err(io_fault("a file could not be staged"))?;
        let (size, sha256) = copy_hashing(&mut source, &mut target)
            .map_err(io_fault("a file could not be copied"))?;
        target
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(io_fault("a file could not be staged"))?;
        self.entries.insert(
            rel.to_owned(),
            Staged {
                kind: Kind::File,
                mode: kept_mode(meta.mode()),
                size,
                sha256: Some(sha256),
                mtime: meta.mtime(),
            },
        );
        Ok(())
    }

    /// Copy the directory `from` and everything under it to `rel` (whose parent is staged): directories made, regular files
    /// copied, **anything else refused, naming it**. A depth beyond what an archive allows is refused.
    pub(crate) fn copy_tree(&mut self, from: &Path, rel: &str) -> Result<(), CopyFault> {
        self.copy_tree_at(from, rel, 1)
    }

    fn copy_tree_at(&mut self, from: &Path, rel: &str, depth: usize) -> Result<(), CopyFault> {
        if depth > archive::MAX_DEPTH {
            return Err(CopyFault::not_plain(
                rel.to_owned(),
                "nested deeper than a backup keeps",
            ));
        }
        self.make_dir_like(rel, from)?;
        let mut children: Vec<(String, PathBuf)> = Vec::new();
        for child in fs::read_dir(from).map_err(io_fault("a directory could not be listed"))? {
            let child = child.map_err(io_fault("a directory could not be listed"))?;
            children.push((child_of(rel, &child.file_name())?, child.path()));
        }
        children.sort();
        for (child_rel, path) in children {
            let meta =
                fs::symlink_metadata(&path).map_err(io_fault("an entry could not be read"))?;
            if meta.is_dir() {
                self.copy_tree_at(&path, &child_rel, depth + 1)?;
            } else if meta.is_file() {
                self.copy_file(&path, &child_rel)?;
            } else {
                return Err(CopyFault::not_plain(child_rel, what_is(meta.file_type())));
            }
        }
        Ok(())
    }

    /// Remove the staging directory now. (Dropping does the same, without saying how it went.)
    pub(crate) fn remove(self) -> std::io::Result<()> {
        let result = fs::remove_dir_all(&self.root);
        // Already removed: `Drop` finds nothing to do.
        result
    }
}

/// The size of everything under `from`: directories and regular files only, anything else refused naming it. For the free-space
/// check, made before any lease is taken.
pub(crate) fn tree_size(from: &Path, rel: &str) -> Result<u64, CopyFault> {
    let mut total = 0_u64;
    let mut pending = vec![(from.to_path_buf(), rel.to_owned(), 1_usize)];
    while let Some((dir, dir_rel, depth)) = pending.pop() {
        if depth > archive::MAX_DEPTH {
            return Err(CopyFault::not_plain(
                dir_rel,
                "nested deeper than a backup keeps",
            ));
        }
        for child in fs::read_dir(&dir).map_err(io_fault("a directory could not be listed"))? {
            let child = child.map_err(io_fault("a directory could not be listed"))?;
            let child_rel = child_of(&dir_rel, &child.file_name())?;
            let meta = fs::symlink_metadata(child.path())
                .map_err(io_fault("an entry could not be read"))?;
            if meta.is_dir() {
                pending.push((child.path(), child_rel, depth + 1));
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else {
                return Err(CopyFault::not_plain(child_rel, what_is(meta.file_type())));
            }
        }
    }
    Ok(total)
}

fn open_nofollow(path: &Path) -> std::io::Result<File> {
    let nofollow = i32::try_from(OFlags::NOFOLLOW.bits()).unwrap_or(0);
    OpenOptions::new()
        .read(true)
        .custom_flags(nofollow)
        .open(path)
}

fn open_lock(root: &Path) -> std::io::Result<File> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(root.join(LOCK))?;
    flock(&file, FlockOperation::NonBlockingLockExclusive).map_err(std::io::Error::from)?;
    Ok(file)
}

/// Copy `from` to `to`, hashing what is read: the count of bytes and their SHA-256 in hex.
pub(crate) fn copy_hashing(
    from: &mut impl Read,
    to: &mut impl Write,
) -> std::io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut total = 0_u64;
    loop {
        let n = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let chunk = buffer.get(..n).unwrap_or_default();
        hasher.update(chunk);
        to.write_all(chunk)?;
        total += n as u64;
    }
    Ok((total, archive::hex(&hasher.finalize())))
}

/// The size and SHA-256 of what `from` holds.
pub(crate) fn hash_reader(from: &mut impl Read) -> std::io::Result<(u64, String)> {
    copy_hashing(from, &mut std::io::sink())
}

/// Remove the staging directories no backup holds (`.backup-*` in `data_dir`): a backup that was killed leaves one, and it holds
/// a copy of the store. A directory whose lock is held is a backup running now and is left alone. Returns the names removed.
pub(crate) fn sweep_stale(data_dir: &Path, now: i64) -> Vec<String> {
    let mut removed = Vec::new();
    let Ok(entries) = fs::read_dir(data_dir) else {
        return removed;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(PREFIX) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        // Only a real directory, never what a link points at.
        if !meta.is_dir() {
            continue;
        }
        let stale = match OpenOptions::new().write(true).open(path.join(LOCK)) {
            Ok(lock) => flock(&lock, FlockOperation::NonBlockingLockExclusive).is_ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                now.saturating_sub(meta.mtime()) > MAKING_GRACE_SECS
            }
            Err(_) => false,
        };
        if stale && fs::remove_dir_all(&path).is_ok() {
            removed.push(name);
        }
    }
    removed.sort();
    removed
}

#[cfg(test)]
mod tests;
