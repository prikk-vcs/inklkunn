//! `inklkunn backup --to <file | ->` (RFC 012 D-1, D-2; threat model C-19a, T-19): **one archive of everything a server's state is,
//! taken at one moment, checked before it leaves, and written to a file or to standard output.**
//!
//! **What a server's state is:** the wikis' repositories, the service store, and the key records. The secret file is never in a
//! backup, nor is the server's own `status.json`, nor a staging directory.
//!
//! **The order, exactly as D-1 lists it** (and the one place each step is done):
//!
//! 1. *Free space.* The repositories' and the store's sizes against the data directory's free space; too little refuses, naming
//!    both. Nothing is held yet.
//! 2. *The creations are paused* (`inklkunn_core::CreationsPaused`, a lock in the wikis' root that every creation holds shared), so
//!    that no wiki is made while the wikis are listed and copied. It is let go once the copies are made: nothing after them needs it.
//! 3. *Every wiki's lease, in a fixed order* (the wiki id's byte order), **each within what is left of 30 seconds**. A lease
//!    that is not free in time releases every lease taken and refuses, naming the wiki and what holds it. The lease is the wiki's
//!    write lock, and its record says that its holder is a backup, so a write that meets it is refused with *this wiki is being
//!    backed up* and not with a general busy. Reads never stop.
//! 4. *The store* is copied with `VACUUM INTO` into the staging directory, and the key records are copied. **The wikis are listed
//!    from that snapshot**, never from an earlier read: the snapshot is the store the backup holds.
//! 5. *Each repository* is copied into staging, file by file (no link, device or fifo: refused, naming it; modes kept), and **its
//!    lease released at once.**
//! 6. *Then, with no lease held, `prikk verify` on each staged repository.* A copy that fails where the wiki's recorded state is
//!    sound refuses the whole backup: the copy is not the wiki. A wiki already flagged is backed up as it is, its findings in the
//!    manifest and the summary.
//! 7. *Only then the archive is written* ([`archive`]), from staging, and the staging directory removed: at the end, on any
//!    failure, and at the next start of `serve` or `backup` if the process was killed. **A reader that stalls holds no lease.**
//!
//! **The destination.** A file is made with `O_CREAT | O_EXCL` and mode `0600` (an existing file is refused, and so is a path
//! inside the data directory or the key directory, where the archive would be lost with what it protects), and removed again if the
//! backup fails. `--to -` is standard output, refused when it is a terminal. **One line on standard error says that inklkunn does
//! not encrypt backups** ([`WARNING`]), whether the destination is a file or a pipe.
//!
//! **Nothing here migrates the store, and nothing here writes the secret anywhere.** The secret is read only through
//! `INKLKUNN_SECRET_FILE`, by `inklkunn_core::BackupAuthenticator`, to tag the manifest.

pub(crate) mod archive;
pub(crate) mod stage;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use inklkunn_core::{BackupAuthenticator, CreationsPaused, LeaseRefusal, WriteLease, WriteLeases};
use inklkunn_prikk::sandbox::Sandbox;
use inklkunn_prikk::{Admission, Point, PrikkCli, Storage, StorageError};
use inklkunn_store::RootLayout;
use inklkunn_store::backup::{Facts, WikiFact};

use crate::config::{self, Settings, UNCONFINED_BANNER};
use archive::{Entry, Kind, Manifest, State, WikiEntry};
use stage::{CopyFault, Stage, Staged};

/// The usage line.
pub(crate) const USAGE: &str =
    "usage: inklkunn [--dev-unconfined] backup --to FILE | --to - [--config FILE]";

/// The one line on standard error (RFC 012 D-2), word for word.
pub(crate) const WARNING: &str = "inklkunn does not encrypt backups: this one holds people's names, password hashes and API token hashes, and what moderation hides; encrypt it before it leaves this machine.";

/// How long the whole taking of the leases may last (RFC 012 D-1, Q-2).
pub(crate) const LEASE_BOUND: Duration = Duration::from_secs(30);

/// A command line that is not understood.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Usage(pub(crate) String);

/// Where the archive goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Destination {
    /// A new file.
    File(PathBuf),
    /// Standard output.
    Stdout,
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Args {
    /// `--to`.
    pub(crate) to: Destination,
    /// `--config FILE`: the file `serve --config FILE` reads.
    pub(crate) config: Option<String>,
}

/// Parse `backup`'s arguments (after the word `backup`).
pub(crate) fn parse(rest: &[&str]) -> Result<Args, Usage> {
    let mut to = None;
    let mut config = None;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let value = |words: &mut std::slice::Iter<'_, &str>, name: &str| {
            words
                .next()
                .map(|v| (*v).to_owned())
                .ok_or_else(|| Usage(format!("{name} needs a value\n{USAGE}")))
        };
        match *word {
            "--to" => {
                if to.is_some() {
                    return Err(Usage(format!("--to is given once\n{USAGE}")));
                }
                to = Some(match value(&mut words, "--to")?.as_str() {
                    "-" => Destination::Stdout,
                    "" => return Err(Usage(format!("--to needs a file or `-`\n{USAGE}"))),
                    file => Destination::File(PathBuf::from(file)),
                });
            }
            "--config" => {
                if config.is_some() {
                    return Err(Usage(format!("--config is given once\n{USAGE}")));
                }
                config = Some(value(&mut words, "--config")?);
            }
            other => {
                return Err(Usage(format!("backup does not take `{other}`\n{USAGE}")));
            }
        }
    }
    let to = to.ok_or_else(|| Usage(format!("backup needs --to\n{USAGE}")))?;
    Ok(Args { to, config })
}

/// The steps of a backup, told to an observer (the tests', which stand in a server's write, a corrupting disk or a slow reader at
/// each).
#[derive(Debug, Clone, Copy)]
// The paths and names a step carries are for an observer (a test's), and the product has none.
#[allow(dead_code)]
pub(crate) enum Step<'a> {
    /// The destination and the secret were checked, the stale staging directories removed; nothing is held.
    Begun,
    /// The free space was enough.
    SpaceChecked,
    /// The creations are paused.
    CreationsPaused,
    /// Every wiki's lease is held, in order.
    LeasesTaken,
    /// The store and the key records are staged (the staging directory is given); every lease is still held.
    StoreCopied(&'a Path),
    /// One repository was copied and its lease released.
    WikiCopied(&'a inklkunn_store::WikiId),
    /// Every repository is staged and no lease is held (the staging directory is given); nothing is verified yet.
    Staged(&'a Path),
    /// Every staged repository was checked.
    Verified,
    /// The destination is open; nothing is written to it yet.
    ArchiveStarted,
}

/// What a run of the command is given beyond the settings: whether standard output is a terminal, an observer, and the bounds.
pub(crate) struct Run<'a> {
    /// Is standard output a terminal? (`--to -` is refused then.)
    pub(crate) out_is_terminal: bool,
    /// Told each [`Step`].
    pub(crate) observe: &'a dyn Fn(Step<'_>),
    /// How long the leases may take (a test shortens it).
    pub(crate) lease_bound: Duration,
    /// The free space, when a test says what it is.
    pub(crate) free_space: Option<u64>,
    /// The most entries the manifest may list ([`archive::MAX_ENTRIES`]; a test lowers it).
    pub(crate) max_entries: usize,
    /// Standard output, when it is a regular file (`inklkunn backup --to - > backup.tar`): see [`secure_stdout_file`].
    pub(crate) stdout_file: Option<StdoutFile>,
}

/// Standard output when it is a regular file: the file, and where it is when the system can say.
pub(crate) struct StdoutFile {
    /// Where the file is (`/proc/self/fd/1`), when that could be read.
    pub(crate) path: Option<PathBuf>,
    /// A handle on the same open file (a duplicate of descriptor 1): its mode is the output's.
    pub(crate) file: std::fs::File,
}

fn ignore(_: Step<'_>) {}

impl Run<'_> {
    /// The production run: nothing observed, the 30-second bound, the file system's own free space.
    pub(crate) fn production(out_is_terminal: bool) -> Run<'static> {
        Run {
            out_is_terminal,
            observe: &ignore,
            lease_bound: LEASE_BOUND,
            free_space: None,
            max_entries: archive::MAX_ENTRIES,
            stdout_file: None,
        }
    }

    /// This run, with what standard output is when it is a regular file.
    #[must_use]
    pub(crate) fn with_stdout_file(mut self, stdout_file: Option<StdoutFile>) -> Self {
        self.stdout_file = stdout_file;
        self
    }
}

/// **A redirect to a file is a destination too** (`--to - > backup.tar`): the shell made the file with the user's umask, which is
/// seldom owner-only, and may have made it anywhere. So a standard output that is a regular file inside the data directory or the
/// key directory is refused like `--to FILE` is (the archive would be lost with what it protects), and one whose mode lets anyone
/// but its owner read it is made `0600` before a byte is written, with a line on standard error saying so: a backup holds people's
/// names and password hashes, and the file is the backup's own. (Refusing instead would refuse every plain redirect; the file is
/// the one the person asked the archive to go to, and making it owner-only changes nothing they can need.)
fn secure_stdout_file(
    to: &Destination,
    settings: &Settings,
    run: &Run<'_>,
    err: &mut dyn Write,
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let (Destination::Stdout, Some(out)) = (to, &run.stdout_file) else {
        return Ok(());
    };
    if let Some(path) = &out.path {
        let at = resolve(path);
        for (outer, what) in [
            (&settings.data_dir, "the data directory"),
            (&settings.key_dir, "the key directory"),
        ] {
            if at.starts_with(resolve(outer)) {
                return Err(format!(
                    "standard output is a file inside {what} ({}): the archive would be lost with what it protects; redirect it elsewhere",
                    path.display()
                ));
            }
        }
    }
    let mode = out
        .file
        .metadata()
        .map_err(|e| format!("standard output could not be examined ({})", e.kind()))?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        out.file
            .set_permissions(std::fs::Permissions::from_mode(0o600))
            .map_err(|e| {
                format!(
                    "standard output is a file that others may read ({:o}) and could not be made owner-only ({})",
                    mode & 0o777,
                    e.kind()
                )
            })?;
        let _ = writeln!(
            err,
            "inklkunn: standard output is a file that others could read (mode {:o}); it was made owner-only (0600), as a backup is",
            mode & 0o777
        );
    }
    Ok(())
}

/// `path` as the file system has it: made absolute, `.` and `..` taken out, and every link followed as far as the path exists (the
/// part that does not exist yet is kept as written).
pub(crate) fn resolve(path: &Path) -> PathBuf {
    use std::path::Component;
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut clean = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other.as_os_str()),
        }
    }
    let mut missing = Vec::new();
    let mut existing = clean.clone();
    loop {
        if let Ok(real) = existing.canonicalize() {
            let mut out = real;
            out.extend(missing.iter().rev());
            return out;
        }
        match (
            existing.file_name().map(ToOwned::to_owned),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                missing.push(name);
                existing = parent.to_path_buf();
            }
            _ => return clean,
        }
    }
}

/// **Where the key directory may not be**: not the data directory, not above it, and not the data directory's own entries (`.restoring`,
/// `wikis`, the store, a staging directory of a backup), nor above or below them. A key directory there would be moved over, copied
/// into itself, or wiped with the leftover of a restore. Judged by `backup` and `restore` before anything is done.
pub(crate) fn check_key_dir(settings: &Settings) -> Result<(), String> {
    let data = resolve(&settings.data_dir);
    let keys = resolve(&settings.key_dir);
    let refuse = |what: &str| {
        Err(format!(
            "INKLKUNN_KEY_DIR ({}) {what}; keep the key records in a directory of their own, beside or inside the data directory",
            settings.key_dir.display()
        ))
    };
    if keys == data {
        return refuse("is the data directory itself");
    }
    if data.starts_with(&keys) {
        return refuse("holds the data directory");
    }
    let mut places = vec![
        (
            data.join(crate::restore::DIR),
            "the staging directory of a restore",
        ),
        (data.join(archive::WIKIS), "the wikis' directory"),
        (settings.store_path(), "the store"),
    ];
    for suffix in ["-wal", "-shm"] {
        places.push((
            PathBuf::from(format!("{}{suffix}", settings.store_path().display())),
            "the store's journal",
        ));
    }
    for (place, what) in places {
        let place = resolve(&place);
        if keys.starts_with(&place) || place.starts_with(&keys) {
            return refuse(&format!("is, holds or lies in {what}"));
        }
    }
    if let Ok(under) = keys.strip_prefix(&data)
        && under
            .components()
            .next()
            .is_some_and(|c| c.as_os_str().to_string_lossy().starts_with(stage::PREFIX))
    {
        return refuse("lies in the staging directory of a backup");
    }
    Ok(())
}

/// Does the manifest hold key records and no key store header? Then the records could not be opened, and a restore refuses.
pub(crate) fn keys_without_header(manifest: &Manifest) -> bool {
    let has = |wanted: &dyn Fn(&str) -> bool| manifest.entries.iter().any(|e| wanted(&e.path));
    has(&|p| p.starts_with("keys/") && p.ends_with(archive::KEY_SUFFIX))
        && !has(&|p| p == format!("{}/{}", archive::KEYS, archive::KEY_HEADER))
}

/// `backup` as the command line runs it: parse, read the settings (the file, then the environment over it), do it.
pub(crate) fn command(
    rest: &[&str],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    now: i64,
    run: &Run<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let args = match parse(rest) {
        Ok(a) => a,
        Err(Usage(why)) => {
            let _ = writeln!(err, "inklkunn: {why}");
            return 2;
        }
    };
    let file = match args.config.as_deref() {
        None => std::collections::HashMap::new(),
        Some(path) => match config::load_file(path) {
            Ok(f) => f,
            Err(e) => {
                let _ = writeln!(err, "inklkunn: {e}");
                return 1;
            }
        },
    };
    let get = config::layered(get_env, &file);
    let settings = match Settings::load(&get, dev_unconfined) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "inklkunn: {e}");
            return 1;
        }
    };
    execute(&args, &settings, now, run, out, err)
}

/// Run a backup. 0 when the archive is written; 1 when it is refused or fails (and nothing is left: the staging directory and a
/// file this command made are removed).
pub(crate) fn execute(
    args: &Args,
    settings: &Settings,
    now: i64,
    run: &Run<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    // The words first: they are true whatever happens next, and a pipe's reader sees them even when the backup is refused.
    let _ = writeln!(err, "{WARNING}");
    if settings.dev_unconfined {
        let _ = writeln!(err, "{UNCONFINED_BANNER}");
    }
    match backup(args, settings, now, run, out, err) {
        Ok(done) => {
            let _ = writeln!(err, "{}", done.summary());
            0
        }
        Err(why) => {
            let _ = writeln!(err, "inklkunn: {why}");
            1
        }
    }
}

/// What a finished backup says of itself.
struct Done {
    files: usize,
    dirs: usize,
    bytes: u64,
    schema_version: i64,
    backup_id: String,
    wikis: Vec<WikiEntry>,
    to: Destination,
}

impl Done {
    fn summary(&self) -> String {
        let to = match &self.to {
            Destination::File(path) => path.display().to_string(),
            Destination::Stdout => "standard output".to_owned(),
        };
        let mut text = format!(
            "backed up {} wiki(s), {} file(s) and {} directories ({}), store schema {}, to {to}",
            self.wikis.len(),
            self.files,
            self.dirs,
            human(self.bytes),
            self.schema_version,
        );
        for wiki in self.wikis.iter().filter(|w| w.state == State::Flagged) {
            text.push_str(&format!(
                "\nwiki `{}` ({}) is flagged and was backed up as it is: {}",
                wiki.slug,
                wiki.id,
                wiki.findings.join("; ")
            ));
        }
        // The last line: the backup's name, to keep beside the archive (the restore says it back).
        text.push_str(&format!("\nbackup id: {}", self.backup_id));
        text
    }
}

/// A size in the largest unit that keeps it a plain number.
pub(crate) fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 10_240 && unit + 1 < UNITS.len() {
        value /= 1024;
        unit += 1;
    }
    format!("{value} {}", UNITS.get(unit).unwrap_or(&"bytes"))
}

/// The directory a path is in, resolved (it must exist), joined with the file's own name: where a new file at `path` would be,
/// with every link on the way followed.
fn resolved(path: &Path) -> Result<PathBuf, String> {
    let absolute = std::path::absolute(path).map_err(|e| {
        format!(
            "the destination `{}` cannot be resolved ({})",
            path.display(),
            e.kind()
        )
    })?;
    let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(format!("`{}` is not a file name", path.display()));
    };
    let parent = parent.canonicalize().map_err(|e| {
        format!(
            "the directory of `{}` cannot be used ({}); make it first",
            path.display(),
            e.kind()
        )
    })?;
    Ok(parent.join(name))
}

/// Is `inner` under `outer` (both resolved as far as they exist)?
fn is_inside(inner: &Path, outer: &Path) -> bool {
    let outer = outer.canonicalize().unwrap_or_else(|_| outer.to_path_buf());
    inner.starts_with(outer)
}

/// The destination, judged before anything is done: a terminal, a file that exists, a path inside what the archive protects.
fn judge_destination(to: &Destination, settings: &Settings, run: &Run<'_>) -> Result<(), String> {
    match to {
        Destination::Stdout if run.out_is_terminal => Err(
            "standard output is a terminal, and a backup is not text: write it to a file with --to FILE, or pipe it into an encryptor with --to - | …"
                .to_owned(),
        ),
        Destination::Stdout => Ok(()),
        Destination::File(path) => {
            let target = resolved(path)?;
            for (outer, what) in [
                (&settings.data_dir, "the data directory"),
                (&settings.key_dir, "the key directory"),
            ] {
                if is_inside(&target, outer) {
                    return Err(format!(
                        "the destination `{}` is inside {what}: the archive would be lost with what it protects; choose a path elsewhere",
                        path.display()
                    ));
                }
            }
            if std::fs::symlink_metadata(&target).is_ok() {
                return Err(format!(
                    "`{}` exists already; a backup never replaces a file",
                    path.display()
                ));
            }
            Ok(())
        }
    }
}

/// The file `--to FILE` made, removed again unless the backup is done.
struct Made {
    path: PathBuf,
    file: std::fs::File,
    keep: bool,
}

impl Drop for Made {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Open the destination file: `O_CREAT | O_EXCL`, mode `0600`.
fn create_file(path: &Path) -> Result<Made, String> {
    let target = resolved(path)?;
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&target)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                format!(
                    "`{}` exists already; a backup never replaces a file",
                    path.display()
                )
            } else {
                format!("`{}` could not be made ({})", path.display(), e.kind())
            }
        })?;
    Ok(Made {
        path: target,
        file,
        keep: false,
    })
}

/// What a free-space check measures: the store (and its write-ahead log), the key records and every repository.
fn needed_bytes(settings: &Settings, layout: &RootLayout, facts: &Facts) -> Result<u64, String> {
    let mut total = 0_u64;
    let store = settings.store_path();
    for path in [
        store.clone(),
        PathBuf::from(format!("{}-wal", store.display())),
    ] {
        if let Ok(meta) = std::fs::metadata(&path) {
            total = total.saturating_add(meta.len());
        }
    }
    if settings.key_dir.is_dir() {
        total = total.saturating_add(
            stage::tree_size(&settings.key_dir, archive::KEYS).map_err(|e| e.to_string())?,
        );
    }
    for wiki in &facts.wikis {
        let size = stage::tree_size(&layout.repo_dir(&wiki.id), archive::WIKIS).map_err(|e| {
            match e {
                CopyFault::Io {
                    kind: std::io::ErrorKind::NotFound,
                    ..
                } => format!(
                    "the repository of wiki `{}` ({}) is missing from the data directory; nothing was backed up",
                    wiki.slug, wiki.id
                ),
                other => other.to_string(),
            }
        })?;
        total = total.saturating_add(size);
    }
    Ok(total)
}

/// Is the archive written to a file on the file system the data directory is on (the same device)? A destination that is standard
/// output is on none. When either device cannot be read the answer is *yes*: counting the archive is the safe way to be wrong.
fn archive_shares_file_system(to: &Destination, data_dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Destination::File(path) = to else {
        return false;
    };
    let device = |dir: &Path| std::fs::metadata(dir).ok().map(|m| m.dev());
    let target_dir = resolved(path)
        .ok()
        .and_then(|target| target.parent().map(Path::to_path_buf));
    match (target_dir.as_deref().and_then(device), device(data_dir)) {
        (Some(there), Some(here)) => there == here,
        _ => true,
    }
}

/// The free space of the file system `dir` is on.
fn free_bytes(dir: &Path) -> Result<u64, String> {
    let stat = rustix::fs::statvfs(dir)
        .map_err(|e| format!("the free space of the data directory could not be read ({e})"))?;
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
}

/// Who holds a wiki that was not free, in the words of a refusal.
fn holder_words(refusal: &LeaseRefusal, store: &Path, wiki: &WikiFact) -> String {
    let who = match refusal {
        LeaseRefusal::BackedUp { holder: Some(pid) } => format!("another backup (process {pid})"),
        LeaseRefusal::BackedUp { holder: None } => "another backup".to_owned(),
        LeaseRefusal::OtherProcess { holder: Some(pid) } => format!("process {pid}"),
        LeaseRefusal::OtherProcess { holder: None } => "another process".to_owned(),
        LeaseRefusal::ThisProcess => "another act of this process".to_owned(),
        LeaseRefusal::Removing { .. } => "a permanent removal".to_owned(),
        LeaseRefusal::Unavailable(why) => return why.clone(),
    };
    // The record the holder left in the store (a witness, not the lock): who it says it is and what it holds the wiki for.
    match inklkunn_store::backup::lease_record(store, &wiki.id) {
        Ok(Some((holder, purpose, _))) => {
            format!("{who}, whose lease record says `{holder}` for `{purpose}`")
        }
        _ => who,
    }
}

/// Take `wiki`'s lease for the backup, retrying until `deadline`.
fn take_lease(
    leases: &std::sync::Arc<WriteLeases>,
    store: &Path,
    wiki: &WikiFact,
    deadline: Instant,
    bound: Duration,
) -> Result<WriteLease, String> {
    loop {
        match leases.try_acquire_for_backup(&wiki.id) {
            Ok(lease) => return Ok(lease),
            Err(LeaseRefusal::Unavailable(why)) => {
                return Err(format!(
                    "wiki `{}` ({}): {why}; nothing was backed up",
                    wiki.slug, wiki.id
                ));
            }
            // A removal takes the wiki for minutes and its marker for longer: no wait, and no copy of a wiki in the middle of one.
            Err(LeaseRefusal::Removing { .. }) => {
                return Err(format!(
                    "wiki `{}` ({}) is under a permanent removal (`inklkunn wiki remove`); it is not backed up until the removal is finished, and nothing was backed up",
                    wiki.slug, wiki.id
                ));
            }
            Err(refusal) => {
                if Instant::now() >= deadline {
                    return Err(format!(
                        "wiki `{}` ({}) was not free within {} seconds: it is held by {}; every lease taken was released, and no wiki was changed",
                        wiki.slug,
                        wiki.id,
                        bound.as_secs(),
                        holder_words(&refusal, store, wiki)
                    ));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// A fixed word for a storage error: its kind, never prikk's text (which can name paths).
pub(crate) fn error_kind(e: &StorageError) -> &'static str {
    match e {
        StorageError::Refused { .. } => "prikk refused",
        StorageError::InvalidArgument { .. } => "a bad argument",
        StorageError::Unavailable { .. } => "prikk could not run to completion",
        StorageError::TooLarge { .. } => "the read does not fit the memory pool",
        StorageError::Damaged { .. } => "prikk's output could not be read",
        StorageError::UnsupportedSchema { .. } => "prikk is newer than this build knows",
        StorageError::UnsupportedVersion { .. } => "prikk is older than the floor",
        StorageError::UnsupportedFormat { .. } => {
            "the repository's format is newer than this prikk reads"
        }
        StorageError::FormatMarker { .. } => "the repository's format marker is damaged",
        _ => "an error of another kind",
    }
}

/// What prikk made of a staged repository.
pub(crate) enum CopyCheck {
    /// Every check holds.
    Passed {
        /// The default view's newest block, when it could be read.
        tip: Option<String>,
    },
    /// The report is a failing verdict: the conditions it names, by id.
    Failed {
        /// The failed conditions.
        conditions: Vec<String>,
        /// The default view's newest block, when it could be read.
        tip: Option<String>,
    },
    /// `verify` did not run to a verdict: why, in a fixed phrase.
    Unrun(&'static str),
}

/// Ask prikk about the repository at `repo`: its verdict, and its default view's tip.
pub(crate) fn check_copy(storage: &dyn Storage, repo: &Path, default_view: &str) -> CopyCheck {
    let tip = storage
        .history(repo, &Point::View(default_view.to_owned()), Some(1))
        .ok()
        .and_then(|h| h.blocks.into_iter().next())
        .map(|b| b.block_id);
    match storage.verify(repo) {
        Ok(v) if v.all_verified() => CopyCheck::Passed { tip },
        Ok(v) => {
            let mut conditions: Vec<String> = v
                .verdict
                .failed_conditions
                .iter()
                .filter_map(|c| c.get("id").and_then(serde_json::Value::as_str))
                .map(plain_word)
                .collect();
            // prikk 0.60.0 passes the verdict for received history signed by an unadopted key and lists it apart: the copy is
            // not verified all the same, and the condition says why (before 0.60.0 the verdict named `publication-trust`).
            // The word is there whenever the report lists such history, whatever the verdict says: a copy that fails for
            // another reason too names both, so that clearing the one cause is not taken for the whole. Once.
            const RECEIVED: &str = "received-history-not-verified";
            if v.received_history_is_unverified() && !conditions.iter().any(|c| c == RECEIVED) {
                conditions.push(RECEIVED.to_owned());
            }
            if conditions.is_empty() {
                conditions.push("verdict-failed".to_owned());
            }
            CopyCheck::Failed { conditions, tip }
        }
        Err(e) => CopyCheck::Unrun(error_kind(&e)),
    }
}

/// A word from prikk's report, kept to characters that cannot shape a line.
fn plain_word(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(64)
        .collect()
}

/// The sandbox and the driver a command that runs prikk uses.
pub(crate) fn open_prikk(settings: &Settings) -> Result<(PrikkCli, Sandbox), String> {
    let sandbox = settings.sandbox().map_err(|e| e.to_string())?;
    let admission = Admission::new(1024 << 20, 64 << 20, Duration::from_millis(2000));
    let storage = PrikkCli::open(&settings.prikk, sandbox.clone(), admission).map_err(|e| {
        format!(
            "prikk is not usable ({e}); install prikk {} or later",
            inklkunn_prikk::MIN_PRIKK_VERSION
        )
    })?;
    Ok((storage, sandbox))
}

fn backup(
    args: &Args,
    settings: &Settings,
    now: i64,
    run: &Run<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Done, String> {
    let observe = run.observe;
    // 0. What is judged before anything is done: the destination, the secret, a restore that did not finish, prikk.
    check_key_dir(settings)?;
    judge_destination(&args.to, settings, run)?;
    secure_stdout_file(&args.to, settings, run, err)?;
    let auth = BackupAuthenticator::open(&settings.secret_file).map_err(|e| e.to_string())?;
    crate::restore::refuse_unfinished(&settings.data_dir)?;
    if !settings.store_path().is_file() {
        return Err(format!(
            "there is no store at {}: this is not a server's data directory, and there is nothing to back up",
            settings.store_path().display()
        ));
    }
    let (storage, _sandbox) = open_prikk(settings)?;
    for name in stage::sweep_stale(&settings.data_dir, now) {
        let _ = writeln!(
            err,
            "inklkunn: removed a staging directory a backup that was killed left behind ({name})"
        );
    }
    observe(Step::Begun);

    // 1. Free space.
    let layout = RootLayout::new(settings.wikis_root());
    let live = settings.store_path();
    let first = inklkunn_store::backup::read_facts(&live).map_err(|e| e.to_string())?;
    let needed = needed_bytes(settings, &layout, &first)?;
    let free = match run.free_space {
        Some(free) => free,
        None => free_bytes(&settings.data_dir)?,
    };
    // The archive is as large as what is staged (a tar adds a block of header to each entry, which the figure leaves out). **When it is
    // written to a file on the data directory's file system, it takes its room from the same free space**, so the check counts it too.
    let archive_here = archive_shares_file_system(&args.to, &settings.data_dir);
    let required = if archive_here {
        needed.saturating_mul(2)
    } else {
        needed
    };
    if required > free {
        let words = if archive_here {
            format!(
                "a backup is staged in the data directory first, and the archive is written to a file on the same file system, so it needs about {} ({} staged and about as much for the archive)",
                human(required),
                human(needed)
            )
        } else {
            format!(
                "a backup is staged in the data directory first and needs about {}",
                human(needed)
            )
        };
        return Err(format!(
            "{words}, and {} are free there; nothing was held and nothing was backed up",
            human(free)
        ));
    }
    observe(Step::SpaceChecked);

    // 2. The creations are paused, until the copies are made. The 30 seconds of the leases begin here.
    let deadline = Instant::now() + run.lease_bound;
    let paused = CreationsPaused::begin(&layout, run.lease_bound).map_err(|e| e.to_string())?;
    observe(Step::CreationsPaused);

    // 3. Every wiki's lease, in the wiki id's byte order (the store lists them by id), each within what is left of the bound.
    let at_pause = inklkunn_store::backup::read_facts(&live).map_err(|e| e.to_string())?;
    let write_leases = WriteLeases::new(layout.clone());
    let mut held: BTreeMap<inklkunn_store::WikiId, WriteLease> = BTreeMap::new();
    for wiki in &at_pause.wikis {
        let lease = take_lease(&write_leases, &live, wiki, deadline, run.lease_bound)?;
        held.insert(wiki.id.clone(), lease);
    }
    observe(Step::LeasesTaken);
    // **A wiki whose removal rewrote the store and did not finish is not copied** (RM-I8): with every lease held, nothing changes it
    // while this asks.
    let half = inklkunn_store::backup::rewritten_and_open(&live).map_err(|e| e.to_string())?;
    if let Some(wiki) = at_pause.wikis.iter().find(|w| half.contains(&w.id)) {
        return Err(format!(
            "a permanent removal of wiki `{}` rewrote the store and is not finished: a copy now would be half old and half new; nothing was backed up. Run `inklkunn wiki remove {} --finish` first",
            wiki.slug, wiki.slug
        ));
    }

    // The staging directory, owner-only, in the data directory, removed at the end and on any failure (`Stage`'s drop).
    let mut stage = Stage::create(&settings.data_dir)
        .map_err(|e| format!("the staging directory could not be made ({})", e.kind()))?;

    // 4. The store, by one consistent snapshot; the key records. The wikis are listed from the snapshot.
    let snapshot_path = stage.path_of(archive::STORE);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&snapshot_path)
        .map_err(|e| format!("the store's snapshot could not be made ({})", e.kind()))?;
    inklkunn_store::backup::snapshot(&live, &snapshot_path).map_err(|e| e.to_string())?;
    stage
        .adopt_file(archive::STORE)
        .map_err(|e| e.to_string())?;
    let snapshot = inklkunn_store::backup::read_facts(&snapshot_path).map_err(|e| e.to_string())?;
    stage_keys(&mut stage, settings, &snapshot, err).map_err(|e| e.to_string())?;
    observe(Step::StoreCopied(stage.root()));

    // 5. Each repository, then its lease at once. A wiki the snapshot has and no lease was taken for gets its lease now.
    stage
        .make_dir_like(archive::WIKIS, layout.root())
        .map_err(|e| e.to_string())?;
    for wiki in &snapshot.wikis {
        if !held.contains_key(&wiki.id) {
            let lease = take_lease(&write_leases, &live, wiki, deadline, run.lease_bound)?;
            held.insert(wiki.id.clone(), lease);
        }
        let shard = format!("{}/{}", archive::WIKIS, wiki.id.shard());
        stage
            .make_dir_like(&shard, &layout.root().join(wiki.id.shard()))
            .map_err(|e| e.to_string())?;
        let repo = layout.repo_dir(&wiki.id);
        if !repo.is_dir() {
            return Err(format!(
                "the repository of wiki `{}` ({}) is missing from the data directory; nothing was backed up",
                wiki.slug, wiki.id
            ));
        }
        stage
            .copy_tree(&repo, &format!("{shard}/{}", wiki.id))
            .map_err(|e| e.to_string())?;
        held.remove(&wiki.id);
        observe(Step::WikiCopied(&wiki.id));
    }
    // Anything still held (a wiki the snapshot does not have) is let go: nothing is copied for it.
    drop(held);
    // Nothing after the copies needs the creations paused: the snapshot is fixed and every repository is copied.
    drop(paused);
    observe(Step::Staged(stage.root()));

    // 6. With no lease held: prikk verifies each staged copy.
    let mut wikis = Vec::new();
    for wiki in &snapshot.wikis {
        let staged = stage.path_of(&format!(
            "{}/{}/{}",
            archive::WIKIS,
            wiki.id.shard(),
            wiki.id
        ));
        wikis.push(verify_wiki(&storage, &staged, wiki)?);
    }
    observe(Step::Verified);

    // 7. The archive, from staging; the staging directory is removed after, and on every way out of here.
    let manifest = Manifest {
        format: archive::FORMAT.to_owned(),
        created_at: now,
        backup_id: archive::new_backup_id()?,
        inklkunn: env!("CARGO_PKG_VERSION").to_owned(),
        prikk: storage.version().to_owned(),
        schema_version: snapshot.schema_version,
        entries: manifest_entries(&stage),
        wikis,
    };
    // A backup that could not be restored is never made: the restore's own judge of a manifest is asked before a byte is written.
    archive::validate_manifest_within(&manifest, run.max_entries).map_err(|u| {
        format!(
            "the backup's own manifest would be refused by a restore ({} {}); nothing was backed up",
            u.of, u.why
        )
    })?;
    let manifest_bytes = archive::seal(manifest.clone(), &auth)?;
    let mut made: Option<Made> = match &args.to {
        Destination::File(path) => Some(create_file(path)?),
        Destination::Stdout => None,
    };
    let writer: &mut dyn Write = match made.as_mut() {
        Some(made) => &mut made.file,
        None => out,
    };
    observe(Step::ArchiveStarted);
    let mut buffered = std::io::BufWriter::with_capacity(256 * 1024, writer);
    write_archive(&mut buffered, &stage, &manifest, &manifest_bytes)?;
    buffered
        .flush()
        .map_err(|e| format!("the archive could not be written ({})", e.kind()))?;
    drop(buffered);
    if let Some(made) = made.as_mut() {
        made.file
            .sync_all()
            .map_err(|e| format!("the archive could not be made durable ({})", e.kind()))?;
        made.keep = true;
    }
    let _ = stage.remove();
    let files = manifest
        .entries
        .iter()
        .filter(|e| e.kind == Kind::File)
        .count();
    Ok(Done {
        files,
        dirs: manifest.entries.len() - files,
        bytes: manifest.entries.iter().map(|e| e.size).sum(),
        schema_version: manifest.schema_version,
        backup_id: manifest.backup_id,
        wikis: manifest.wikis,
        to: args.to.clone(),
    })
}

/// Stage the key directory's header and a record per wiki. A key directory that is not there, or a wiki with no record, is said
/// and does not stop the backup: the repositories are still the thing to keep, and what is missing is named (KEYS.md).
fn stage_keys(
    stage: &mut Stage,
    settings: &Settings,
    snapshot: &Facts,
    err: &mut dyn Write,
) -> Result<(), CopyFault> {
    let dir = &settings.key_dir;
    if !dir.is_dir() {
        if !snapshot.wikis.is_empty() {
            let _ = writeln!(
                err,
                "inklkunn: the key directory {} is not there: the backup holds the wikis' repositories without their keys (KEYS.md)",
                dir.display()
            );
        }
        return Ok(());
    }
    stage.make_dir_like(archive::KEYS, dir)?;
    let header = dir.join(archive::KEY_HEADER);
    if header.is_file() {
        stage.copy_file(
            &header,
            &format!("{}/{}", archive::KEYS, archive::KEY_HEADER),
        )?;
    } else if fs::read_dir(dir).is_ok_and(|mut d| {
        d.any(|e| {
            e.is_ok_and(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.ends_with(archive::KEY_SUFFIX))
            })
        })
    }) {
        // Records with no header cannot be opened (the header holds what the secret opens them with): said now, and the restore
        // refuses it until the header is back. The repositories are still what the backup keeps.
        let _ = writeln!(
            err,
            "inklkunn: the key store's header ({}) is missing from {}: the backup holds the key records without it, and a restore of it will be refused until the header is put back (KEYS.md)",
            archive::KEY_HEADER,
            dir.display()
        );
    }
    for wiki in &snapshot.wikis {
        let name = format!("{}{}", wiki.id, archive::KEY_SUFFIX);
        let record = dir.join(&name);
        if record.is_file() {
            stage.copy_file(&record, &format!("{}/{name}", archive::KEYS))?;
        } else {
            let _ = writeln!(
                err,
                "inklkunn: the key records of wiki `{}` ({}) are missing from {}: the backup holds its repository without them (KEYS.md)",
                wiki.slug,
                wiki.id,
                dir.display()
            );
        }
    }
    Ok(())
}

/// What the manifest says of the staged entries, in the archive's order.
fn manifest_entries(stage: &Stage) -> Vec<Entry> {
    archive_order(stage)
        .into_iter()
        .map(|(path, staged)| Entry {
            path,
            kind: staged.kind,
            mode: staged.mode,
            size: staged.size,
            sha256: staged.sha256.clone(),
        })
        .collect()
}

/// The staged entries in the fixed order: the store, the key records, the repositories, each by path.
fn archive_order(stage: &Stage) -> Vec<(String, &Staged)> {
    let mut ordered = Vec::new();
    for group in [archive::STORE, archive::KEYS, archive::WIKIS] {
        for (path, staged) in stage.entries() {
            let first = path.split('/').next().unwrap_or("");
            if first == group {
                ordered.push((path.clone(), staged));
            }
        }
    }
    ordered
}

/// Verify one staged repository against what the wiki's recorded state was.
fn verify_wiki(storage: &PrikkCli, staged: &Path, wiki: &WikiFact) -> Result<WikiEntry, String> {
    let mut findings = Vec::new();
    if wiki.verification == "failed" {
        findings.push("recorded: verification failed".to_owned());
    }
    if let Some(reason) = &wiki.recovery_flag {
        findings.push(format!("recorded: needs recovery ({})", plain_word(reason)));
    }
    let flagged = wiki.is_flagged();
    let tip = match check_copy(storage, staged, &wiki.default_view) {
        CopyCheck::Passed { tip } => {
            if flagged {
                findings.push("the copy verifies".to_owned());
            }
            tip
        }
        CopyCheck::Failed { conditions, tip } => {
            if !flagged {
                return Err(format!(
                    "the copy of wiki `{}` ({}) does not verify ({}), and the wiki was sound: the copy is not the wiki, so nothing was backed up",
                    wiki.slug,
                    wiki.id,
                    conditions.join(", ")
                ));
            }
            findings.push(format!(
                "the copy does not verify: {}",
                conditions.join(", ")
            ));
            tip
        }
        CopyCheck::Unrun(kind) => {
            if !flagged {
                return Err(format!(
                    "the copy of wiki `{}` ({}) could not be checked ({kind}), so nothing was backed up",
                    wiki.slug, wiki.id
                ));
            }
            findings.push(format!("the copy could not be checked: {kind}"));
            None
        }
    };
    Ok(WikiEntry {
        id: wiki.id.to_string(),
        slug: wiki.slug.clone(),
        format: wiki.format.clone(),
        tip,
        state: if flagged {
            State::Flagged
        } else {
            State::Verified
        },
        findings,
    })
}

/// Reads a staged file for the archive, hashing and counting it, so that what is written is checked against what was copied.
struct Checked<R> {
    inner: R,
    hasher: sha2::Sha256,
    count: u64,
}

impl<R: std::io::Read> std::io::Read for Checked<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use sha2::Digest;
        let n = self.inner.read(buf)?;
        self.hasher.update(buf.get(..n).unwrap_or_default());
        self.count += n as u64;
        Ok(n)
    }
}

/// Write the tar: the staged entries in order, the manifest last.
fn write_archive(
    to: &mut dyn Write,
    stage: &Stage,
    manifest: &Manifest,
    manifest_bytes: &[u8],
) -> Result<(), String> {
    use sha2::Digest;
    let io = |what: &'static str| move |e: std::io::Error| format!("{what} ({})", e.kind());
    let mut builder = tar::Builder::new(to);
    for (path, staged) in archive_order(stage) {
        let mut header = tar::Header::new_gnu();
        header.set_mode(staged.mode);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(u64::try_from(staged.mtime).unwrap_or(0));
        match staged.kind {
            Kind::Dir => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                builder
                    .append_data(&mut header, &path, std::io::empty())
                    .map_err(io("the archive could not be written"))?;
            }
            Kind::File => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_size(staged.size);
                let file = std::fs::File::open(stage.path_of(&path))
                    .map_err(io("a staged file could not be read"))?;
                let mut reader = Checked {
                    inner: std::io::Read::take(file, staged.size),
                    hasher: sha2::Sha256::new(),
                    count: 0,
                };
                builder
                    .append_data(&mut header, &path, &mut reader)
                    .map_err(io("the archive could not be written"))?;
                let digest = archive::hex(&reader.hasher.finalize());
                if reader.count != staged.size || staged.sha256.as_deref() != Some(digest.as_str())
                {
                    return Err(format!(
                        "a staged copy changed after it was copied ({path}): the backup is refused, and nothing is left of it"
                    ));
                }
            }
        }
    }
    let mut header = tar::Header::new_gnu();
    header.set_mode(0o600);
    header.set_entry_type(tar::EntryType::Regular);
    header.set_size(manifest_bytes.len() as u64);
    header.set_mtime(u64::try_from(manifest.created_at).unwrap_or(0));
    builder
        .append_data(&mut header, archive::MANIFEST, manifest_bytes)
        .map_err(io("the archive could not be written"))?;
    builder
        .finish()
        .map_err(io("the archive could not be finished"))?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
