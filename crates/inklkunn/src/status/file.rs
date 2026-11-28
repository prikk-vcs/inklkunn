//! **`<data>/status.json`** (RFC 012 D-8; threat model C-19c): what the running server counts, written every ten seconds for
//! `inklkunn status` to read. **No endpoint serves it**: a metrics endpoint is later, with its own access rule.
//!
//! **Atomic and owner-only.** The file is written to a temporary file in the data directory (`0600`, `fsync`ed), and moved into place
//! by a rename, so a reader sees the old file or the new one and never half of one. A temporary file a killed server left is removed
//! at the next start ([`remove_stale_temporary`]). The file holds counts and the ids of the wikis whose writes index is queued, and
//! nothing else: no name, no address, no path, no secret. It is not in a backup.
//!
//! **A file is only as current as it is old.** It carries the time it was written; a reader older than [`STALE_AFTER_SECS`] says that
//! the server may not be running, and shows no count as current ([`Age`]).

use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The file's name in the data directory.
pub(crate) const FILE: &str = "status.json";

/// The temporary file's name in the data directory: the same directory, so that the rename never crosses a file system.
pub(crate) const TEMPORARY: &str = ".status.json.tmp";

/// How often the server writes the file.
pub(crate) const INTERVAL: Duration = Duration::from_secs(10);

/// How old the file may be and still be the counters of a running server: the writing is every ten seconds, so a minute is six
/// missed ones.
pub(crate) const STALE_AFTER_SECS: i64 = 60;

/// The most the file is read as: the counts and the ids of the queued wikis are far less.
const MAX_BYTES: u64 = 1 << 20;

/// What the file's `format` says.
pub(crate) const FORMAT: &str = "inklkunn-status/1";

/// The acceptances this process has signed into a history. Counted where the acceptor is wrapped (`serve::keyed`).
static ACCEPTANCES: AtomicU64 = AtomicU64::new(0);

/// One acceptance was signed.
pub(crate) fn count_acceptance() {
    ACCEPTANCES.fetch_add(1, Ordering::Relaxed);
}

/// The acceptances counted so far.
pub(crate) fn acceptances() -> u64 {
    ACCEPTANCES.load(Ordering::Relaxed)
}

/// The refusals of the admission gate, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) struct Refusals {
    /// The pool stayed full for the gate's whole wait.
    pub(crate) busy: u64,
    /// The read costs more than its pool holds.
    pub(crate) too_large: u64,
}

/// What the server counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) struct Counters {
    /// Reads the admission gate let in.
    pub(crate) admissions: u64,
    /// Reads it refused, by kind.
    pub(crate) refusals: Refusals,
    /// Changes signed into a history.
    pub(crate) acceptances: u64,
    /// Wikis whose writes index waits to be built, or is being built, in the background.
    pub(crate) builder_queue: u64,
    /// prikk processes started.
    pub(crate) prikk_calls: u64,
}

/// The file's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    /// [`FORMAT`].
    pub(crate) format: String,
    /// When it was written, in Unix seconds.
    pub(crate) written_at: i64,
    /// The server's process id.
    pub(crate) pid: u32,
    /// The counters.
    pub(crate) counters: Counters,
    /// The ids of the wikis in the builder's queue.
    pub(crate) building: Vec<String>,
}

/// Where the numbers come from; the server's own, or a test's.
pub(crate) trait Sources: Send + 'static {
    /// The counters now, and the wikis in the builder's queue.
    fn read(&self) -> (Counters, Vec<String>);
}

/// The counters of the process: prikk's, the acceptances', and the builder's queue as `queue` says.
pub(crate) fn process_counters(queue: Vec<String>) -> (Counters, Vec<String>) {
    let prikk = inklkunn_prikk::counters::counts();
    (
        Counters {
            admissions: prikk.admitted,
            refusals: Refusals {
                busy: prikk.refused_busy,
                too_large: prikk.refused_too_large,
            },
            acceptances: acceptances(),
            builder_queue: u64::try_from(queue.len()).unwrap_or(u64::MAX),
            prikk_calls: prikk.calls,
        },
        queue,
    )
}

/// Write `snapshot` into `data_dir`: temporary file, `fsync`, rename; `0600`.
pub(crate) fn write(data_dir: &Path, snapshot: &Snapshot) -> std::io::Result<()> {
    let temporary = data_dir.join(TEMPORARY);
    // A leftover of a write that was cut short is not appended to and not trusted.
    let _ = std::fs::remove_file(&temporary);
    let text = serde_json::to_vec(snapshot).map_err(std::io::Error::other)?;
    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(&text)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    std::fs::rename(&temporary, data_dir.join(FILE)).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

/// Remove the temporary file a server that was killed in the middle of a write left behind.
pub(crate) fn remove_stale_temporary(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(TEMPORARY));
}

/// Why the file could not be read as a server's counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unreadable {
    /// The file could not be opened or read.
    Io,
    /// It is larger than a status file is.
    TooLarge,
    /// It is not JSON of the shape this build writes, or says another format.
    NotAStatusFile,
}

/// The file in `data_dir`: `Ok(None)` when there is none (the server has not written one, or stopped cleanly).
pub(crate) fn read(data_dir: &Path) -> Result<Option<Snapshot>, Unreadable> {
    let path = data_dir.join(FILE);
    let file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Unreadable::Io),
    };
    let mut text = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut text)
        .map_err(|_| Unreadable::Io)?;
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_BYTES {
        return Err(Unreadable::TooLarge);
    }
    let snapshot: Snapshot =
        serde_json::from_slice(&text).map_err(|_| Unreadable::NotAStatusFile)?;
    if snapshot.format != FORMAT {
        return Err(Unreadable::NotAStatusFile);
    }
    Ok(Some(snapshot))
}

/// How current a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Age {
    /// Written this many seconds ago: the counters of a running server.
    Current(i64),
    /// Written this many seconds ago, which is too long: the server may not be running, and none of it is current.
    Stale(i64),
}

/// How old `snapshot` is at `now`. A file written in the future (a clock that moved back) is as old as nothing, and no older: the
/// counters are still the server's.
pub(crate) fn age(snapshot: &Snapshot, now: i64) -> Age {
    let seconds = now.saturating_sub(snapshot.written_at).max(0);
    if seconds > STALE_AFTER_SECS {
        Age::Stale(seconds)
    } else {
        Age::Current(seconds)
    }
}

/// The thread that writes the file every [`INTERVAL`] while the server serves, and removes it when the server stops cleanly (a file
/// left behind is then a server that was killed, and its age says so).
pub(crate) struct Writer {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
    data_dir: PathBuf,
}

impl Writer {
    /// Start writing into `data_dir`, with the numbers `sources` gives, by the clock `now`. The first file is written at once.
    pub(crate) fn start(
        data_dir: PathBuf,
        sources: impl Sources,
        now: fn() -> i64,
        every: Duration,
    ) -> Self {
        remove_stale_temporary(&data_dir);
        let (stop, stopped) = channel::<()>();
        let dir = data_dir.clone();
        let thread = std::thread::Builder::new()
            .name("inklkunn-status".to_owned())
            .spawn(move || {
                loop {
                    let (counters, building) = sources.read();
                    let snapshot = Snapshot {
                        format: FORMAT.to_owned(),
                        written_at: now(),
                        pid: std::process::id(),
                        counters,
                        building,
                    };
                    // A write that fails is tried again at the next beat; the file's age tells a reader that it is not current.
                    let _ = write(&dir, &snapshot);
                    match stopped.recv_timeout(every) {
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .ok();
        Writer {
            stop: Some(stop),
            thread,
            data_dir,
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = std::fs::remove_file(self.data_dir.join(FILE));
        remove_stale_temporary(&self.data_dir);
    }
}

#[cfg(test)]
mod tests;
