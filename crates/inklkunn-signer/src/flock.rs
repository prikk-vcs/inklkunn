//! Advisory file locks (`flock(2)`), the one way this crate makes two *processes* take turns: the key store's
//! creation (a lock file in the key directory), the per-wiki write lock (a lock file in inklkunn's data
//! directory, never inside `.prikk/`, INT-10), and the per-call seed directories' liveness. The core's scratch
//! extracts hold a lock of this kind too (K55): the module is public for that, and for nothing about keys.
//!
//! A lock belongs to an open file description and the kernel drops it when the last descriptor closes, which
//! includes the death of the process that held it: a killed holder never leaves a stale lock, and nothing here
//! needs a timeout to be safe. The lock file also carries its holder's process id (written after the lock is
//! taken) so that a refused caller can say whom it waits for; the id is a courtesy for the operator, never the
//! lock: a lock file whose recorded holder is dead and whose lock is free is simply taken.
//!
//! The lock file is opened without following a link (`O_NOFOLLOW`) and created mode 0600.
//!
//! **What the record says.** The holder's process id and, for a holder that is a *backup* (RFC 012 D-1), the word
//! [`BACKUP_LABEL`] after it (`4242 backup`), so that whoever is refused the lock can say *this wiki is being backed up* and not a
//! general *busy*. The word is a value in the record's text and never a column of anything; a holder that names none writes the
//! id alone, as it always did, and a reader that knows only the id reads the first word.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, Instant};

use rustix::fs::{FlockOperation, OFlags, flock};
use rustix::io::Errno;

/// The word a backup writes after its process id in the lock file's record (RFC 012 D-1): the holder is a backup, and whoever is
/// refused the lock says so.
pub const BACKUP_LABEL: &str = "backup";

/// The word a permanent removal writes after its process id (RFC 013 D-11): the holder is rebuilding the wiki, and the lock is held from
/// the run's first step to the end of its phase 5.
pub const REMOVAL_LABEL: &str = "removal";

/// A held exclusive lock. Dropping it (or the process dying) releases it.
#[derive(Debug)]
pub struct FileLock {
    file: File,
}

impl FileLock {
    /// Make the locked file durable (its existence, for a mark that must survive a crash of the machine).
    pub fn sync(&self) -> std::io::Result<()> {
        self.file.sync_all()
    }

    /// Is the file at `path` the very file this lock is on? A holder that removes its lock file while it holds the
    /// lock (a sweep) leaves a file that a later opener of the same path creates anew: the lock this holder won then
    /// protects nothing, and it asks this before it relies on it. `false` when the path is gone.
    pub fn is_at(&self, path: &Path) -> std::io::Result<bool> {
        use std::os::unix::fs::MetadataExt;
        let held = self.file.metadata()?;
        match std::fs::symlink_metadata(path) {
            Ok(there) => Ok(there.dev() == held.dev() && there.ino() == held.ino()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// The outcome of asking for a lock without waiting.
#[derive(Debug)]
pub enum Acquired {
    /// The lock is held.
    Held(FileLock),
    /// Another open file description holds it; `holder` is the process id it recorded, when it could be read.
    Busy {
        /// The recorded holder.
        holder: Option<u32>,
    },
}

/// Open what a lock is taken on: the lock file (made if absent), or **a directory** (opened for reading: a directory can be locked, and
/// holds no record). The creations' pause is taken on the wikis' root itself, so that no file of its own is left in it.
fn open(path: &Path) -> std::io::Result<File> {
    if std::fs::metadata(path).is_ok_and(|m| m.is_dir()) {
        return File::open(path);
    }
    let nofollow = i32::try_from(OFlags::NOFOLLOW.bits()).unwrap_or(0);
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(nofollow)
        .open(path)
}

/// What a lock file's record says: the holder's process id and, when it wrote one, its label (see the module's notes).
fn read_record(file: &File) -> (Option<u32>, Option<String>) {
    let mut buf = [0_u8; 64];
    let text = file
        .read_at(&mut buf, 0)
        .ok()
        .and_then(|n| buf.get(..n))
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or("");
    let mut words = text.split_whitespace();
    let holder = words.next().and_then(|w| w.parse::<u32>().ok());
    let label = words.next().map(str::to_owned);
    (holder, label)
}

/// The label the lock file at `path` records for its holder, if the file exists and records one: [`BACKUP_LABEL`] for a backup. A
/// courtesy to the one that was refused (the lock itself is the kernel's), read without making the file and without following a
/// link.
pub fn recorded_label(path: &Path) -> Option<String> {
    let nofollow = i32::try_from(OFlags::NOFOLLOW.bits()).unwrap_or(0);
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(nofollow)
        .open(path)
        .ok()?;
    read_record(&file).1
}

/// Take the exclusive lock on `path` (made if absent) **without waiting**.
pub fn try_exclusive(path: &Path) -> std::io::Result<Acquired> {
    try_exclusive_labelled(path, None)
}

/// [`try_exclusive`], the holder's record carrying `label` after the process id when one is given ([`BACKUP_LABEL`]).
pub fn try_exclusive_labelled(path: &Path, label: Option<&str>) -> std::io::Result<Acquired> {
    let file = open(path)?;
    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => {
            // The holder's id (and label), for whoever is refused next. A failure to record it does not undo the lock.
            let record = match label {
                Some(label) => format!("{} {label}", std::process::id()),
                None => std::process::id().to_string(),
            };
            if file.metadata().is_ok_and(|m| m.is_file()) {
                let _ = file.set_len(0);
                let _ = file.write_all_at(record.as_bytes(), 0);
            }
            Ok(Acquired::Held(FileLock { file }))
        }
        Err(Errno::WOULDBLOCK) => Ok(Acquired::Busy {
            holder: read_record(&file).0,
        }),
        Err(e) => Err(e.into()),
    }
}

/// Take a **shared** lock on `path` (made if absent) without waiting: any number of shared holders at once, none while the
/// exclusive lock is held, and no exclusive lock while one is. The record is not touched (a shared holder is nobody's to name);
/// `Busy` carries the exclusive holder's id, when it could be read.
pub fn try_shared(path: &Path) -> std::io::Result<Acquired> {
    let file = open(path)?;
    match flock(&file, FlockOperation::NonBlockingLockShared) {
        Ok(()) => Ok(Acquired::Held(FileLock { file })),
        Err(Errno::WOULDBLOCK) => Ok(Acquired::Busy {
            holder: read_record(&file).0,
        }),
        Err(e) => Err(e.into()),
    }
}

/// [`try_shared`], polling for at most `wait` (the grace of [`exclusive_within`]: a sibling thread's `fork` may hold a copy of an
/// exclusive holder's descriptor a moment after it is released).
pub fn shared_within(path: &Path, wait: Duration) -> std::io::Result<Acquired> {
    let started = Instant::now();
    loop {
        match try_shared(path)? {
            held @ Acquired::Held(_) => return Ok(held),
            busy @ Acquired::Busy { .. } if started.elapsed() >= wait => return Ok(busy),
            Acquired::Busy { .. } => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// Take the exclusive lock on `path`, polling for at most `wait`: [`Acquired::Busy`] (with the holder the lock
/// file names) if it stayed busy. A short grace and not a wait: it rides out the moment a sibling thread's
/// `fork` holds a copy of a descriptor just released (the child closes it at `exec`), and a store's creation
/// is a few file operations. Nothing here waits for another process's work.
pub fn exclusive_within(path: &Path, wait: Duration) -> std::io::Result<Acquired> {
    exclusive_within_labelled(path, wait, None)
}

/// [`exclusive_within`], the holder's record carrying `label` ([`try_exclusive_labelled`]).
pub fn exclusive_within_labelled(
    path: &Path,
    wait: Duration,
    label: Option<&str>,
) -> std::io::Result<Acquired> {
    let started = Instant::now();
    loop {
        match try_exclusive_labelled(path, label)? {
            held @ Acquired::Held(_) => return Ok(held),
            busy @ Acquired::Busy { .. } if started.elapsed() >= wait => return Ok(busy),
            Acquired::Busy { .. } => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

#[cfg(test)]
mod label_tests;
#[cfg(test)]
mod tests;
