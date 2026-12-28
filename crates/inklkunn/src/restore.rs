//! `inklkunn restore --from <file | ->` (RFC 012 D-3; threat model C-19b, C-19e): **a backup is brought back only if it can be
//! proved to be this server's, unchanged, and all of it or none of it.**
//!
//! It restores into **the data directory and the key directory `serve` is configured with** (`INKLKUNN_DATA_DIR`,
//! `INKLKUNN_KEY_DIR`), each empty or absent, so the keys land where `serve` looks. It needs the server's secret file, as every
//! command does.
//!
//! **The order:**
//!
//! 1. *The destination is judged:* empty or absent (a leftover `.restoring/` of a restore that did not finish is cleared first,
//!    with whatever that restore had moved into place), and on the file system the keys will be moved on. Nothing is written.
//! 2. *The archive is read to its end into `<data>/.restoring/`* (mode `0700`, a marker written first), as untrusted input
//!    ([`read`]): never the tar crate's `unpack`; a name that is absolute or holds `..`, a link, a device, a fifo, a duplicate, a name
//!    beyond the bound: refused, naming the entry. Sizes are bounded as they are read, by the room the data directory has.
//! 3. *The manifest's HMAC first.* A mismatch (another secret, a changed byte, a rewritten manifest) refuses with D-3's sentence and
//!    removes the staging. **Nothing outside `.restoring/` has been written.**
//! 4. *Every file the manifest names is there with its size and SHA-256, and no file is unnamed.*
//! 5. *The store*, opened with `trusted_schema` off: a newer schema is refused naming both versions; an older one is left as it
//!    is (`serve` migrates it).
//! 6. *In the staged store, in one transaction:* every session is removed, every API token not revoked is revoked at the restore's
//!    time, and the write-lease records are cleared. **That is all a restore does to access:** accounts, passwords, grants and
//!    invitations are as they were at the backup's time (the summary says to check them).
//! 7. *`prikk verify` on each staged repository:* a wiki the manifest names as flagged stays flagged (the store's flag is kept as
//!    the snapshot had it); any other failure refuses.
//! 8. *The move into place*, entry by entry from `.restoring/`, on the same file system (a rename each): the marker says which
//!    entries are moving, then the marker and `.restoring/` are removed.
//!
//! **A restore that is killed** leaves `.restoring/` (and, if it was killed while moving, what it had moved, which its marker
//! names). `serve` and `backup` refuse to start over a data directory holding `.restoring/`
//! ([`refuse_unfinished`]), and the next restore clears it first.

pub(crate) mod read;

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use inklkunn_core::BackupAuthenticator;
use inklkunn_store::WikiId;
use inklkunn_store::backup::{Facts, clear_access, read_facts};
use serde::{Deserialize, Serialize};

use crate::backup::archive::{self, Entry, Kind, Manifest, ManifestFault, State};
use crate::backup::{CopyCheck, check_copy, open_prikk};
use crate::config::{self, Settings, UNCONFINED_BANNER};

/// The usage line.
pub(crate) const USAGE: &str =
    "usage: inklkunn [--dev-unconfined] restore --from FILE | --from - [--config FILE]";

/// What a restore leaves of the room: at least this much, or a tenth of it, whichever is more.
const HEADROOM: u64 = 64 << 20;

/// The staging directory, in the data directory.
pub(crate) const DIR: &str = ".restoring";
/// The marker, the first file written in the staging directory.
const MARKER: &str = "RESTORING";
/// The marker of an earlier restore that did not finish, put aside while the next one is read (see [`take_leftover`]).
const PREVIOUS: &str = "RESTORING.previous";

/// D-3's refusal for an archive that is not this server's, word for word.
pub(crate) const NOT_AUTHENTIC: &str =
    "this backup was not made with this server's secret file, or it was changed after it was made";

/// D-3's last sentence, word for word.
pub(crate) const SUMMARY_SENTENCE: &str = "everyone signs in again; API tokens must be issued again; an account disabled or a password changed since the backup's time is as it was then: check them.";

/// The architect's words after D-3's sentence (N-8), word for word: what the store's restore brings back as it was, which the first
/// sentence does not say. The guide quotes it, and a test holds that the guide has it.
pub(crate) const ROLLBACK_SENTENCE: &str = "Moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's time: a hide or a restriction made since is gone, a grant taken away since is back, and an invitation used since can be used again until it expires. A removal made since (`wiki remove`, `account delete`) is undone too: what it took out is back, with the old ids, and it must be run again. Check them.";

/// A command line that is not understood.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Usage(pub(crate) String);

/// Where the archive comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    /// A file.
    File(PathBuf),
    /// Standard input.
    Stdin,
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Args {
    /// `--from`.
    pub(crate) from: Source,
    /// `--config FILE`.
    pub(crate) config: Option<String>,
}

/// Parse `restore`'s arguments (after the word `restore`).
pub(crate) fn parse(rest: &[&str]) -> Result<Args, Usage> {
    let mut from = None;
    let mut config = None;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let mut value = |name: &str| {
            words
                .next()
                .map(|v| (*v).to_owned())
                .ok_or_else(|| Usage(format!("{name} needs a value\n{USAGE}")))
        };
        match *word {
            "--from" => {
                if from.is_some() {
                    return Err(Usage(format!("--from is given once\n{USAGE}")));
                }
                from = Some(match value("--from")?.as_str() {
                    "-" => Source::Stdin,
                    "" => return Err(Usage(format!("--from needs a file or `-`\n{USAGE}"))),
                    file => Source::File(PathBuf::from(file)),
                });
            }
            "--config" => {
                if config.is_some() {
                    return Err(Usage(format!("--config is given once\n{USAGE}")));
                }
                config = Some(value("--config")?);
            }
            other => {
                return Err(Usage(format!("restore does not take `{other}`\n{USAGE}")));
            }
        }
    }
    let from = from.ok_or_else(|| Usage(format!("restore needs --from\n{USAGE}")))?;
    Ok(Args { from, config })
}

/// The steps of a restore, told to an observer; it may stop the restore at any of them, which is how the tests stand in a process
/// that is killed there (nothing after the step runs, and nothing is cleaned up).
#[derive(Debug, Clone, Copy)]
// The names a step carries are for an observer (a test's), and the product has none.
#[allow(dead_code)]
pub(crate) enum Step<'a> {
    /// The destination is judged and cleared; nothing is written.
    Begun,
    /// `.restoring/` and its marker exist.
    Marked,
    /// An entry of the archive is on disk, staged.
    EntryStaged(&'a str),
    /// The archive was read to its end.
    ArchiveRead,
    /// The manifest's tag verified.
    Authenticated,
    /// Every file is as the manifest names it.
    Checked,
    /// The store is read (its schema known).
    StoreChecked,
    /// The sessions, the tokens and the lease records are dealt with.
    AccessCleared,
    /// Every staged repository was checked.
    RepositoriesVerified,
    /// What an unfinished restore had moved was removed (only when there was one).
    LeftoverCleared,
    /// The marker says what is moving, and nothing has moved.
    MoveBegins,
    /// One entry was moved into place (its name).
    Moved(&'a str),
    /// Everything is in place; the marker and `.restoring/` are still there.
    AllMoved,
}

/// What a run is given beyond the settings: an observer and the free space a test fixes.
pub(crate) struct Run<'a> {
    /// Told each step; `Break` stops the restore there as a kill would.
    pub(crate) observe: &'a dyn Fn(Step<'_>) -> ControlFlow<()>,
    /// The room in the data directory, when a test says what it is.
    pub(crate) free_space: Option<u64>,
}

fn proceed(_: Step<'_>) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

impl Run<'static> {
    /// The production run.
    pub(crate) fn production() -> Run<'static> {
        Run {
            observe: &proceed,
            free_space: None,
        }
    }
}

/// Why a restore did not finish.
#[derive(Debug)]
enum Failure {
    /// Refused or failed, with the words for the operator; the staging is cleared.
    Refused(String),
    /// Stopped by the observer: nothing is cleared (a killed process clears nothing).
    Killed,
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Failure::Refused(why)
    }
}

/// What the marker says is moving, so that a restore that was killed while moving can be cleared by the next one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    version: u32,
    /// Names in the data directory (`store.sqlite`, `wikis`).
    data: Vec<String>,
    /// The key directory itself was made by a rename of the staged one.
    key_dir_whole: bool,
    /// Files moved into a key directory that was there (empty).
    key_files: Vec<String>,
    /// **Everything is in place**: written after the last rename. A restore that is stopped after this has lost nothing: what is left is
    /// the staging directory, which the next start (`serve`, `backup`, `restore`) only removes; what was moved is never taken back.
    #[serde(default)]
    complete: bool,
}

/// `restore` as the command line runs it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn command(
    rest: &[&str],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    now: i64,
    run: &Run<'_>,
    input: &mut dyn Read,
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
    execute(&args, &settings, now, run, input, out, err)
}

/// Run a restore. 0 when it is done; 1 when it is refused or fails; the directories are then as they were found.
pub(crate) fn execute(
    args: &Args,
    settings: &Settings,
    now: i64,
    run: &Run<'_>,
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if settings.dev_unconfined {
        let _ = writeln!(err, "{UNCONFINED_BANNER}");
    }
    match restore(args, settings, now, run, input) {
        Ok(done) => {
            let _ = writeln!(out, "{}", done.summary(&settings.data_dir));
            0
        }
        Err(Failure::Refused(why)) => {
            let _ = writeln!(err, "inklkunn: {why}");
            1
        }
        Err(Failure::Killed) => {
            let _ = writeln!(err, "inklkunn: the restore was stopped");
            1
        }
    }
}

/// What a finished restore says of itself.
struct Done {
    made_at: i64,
    backup_id: String,
    schema_version: i64,
    current_schema: i64,
    wikis: Vec<archive::WikiEntry>,
}

impl Done {
    /// D-3's summary: the backup's time, each flagged wiki, D-3's sentence and then [`ROLLBACK_SENTENCE`] (always the last line).
    fn summary(&self, data_dir: &Path) -> String {
        let mut text = format!(
            "restored the backup made at {} (backup id: {}) into {} ({} wiki(s), store schema {})",
            archive::utc(self.made_at),
            self.backup_id,
            data_dir.display(),
            self.wikis.len(),
            self.schema_version
        );
        if self.schema_version < self.current_schema {
            text.push_str(&format!(
                "; the store is of an older schema than this inklkunn's ({}), and `inklkunn serve` migrates it as an upgrade does",
                self.current_schema
            ));
        }
        text.push('.');
        for wiki in self.wikis.iter().filter(|w| w.state == State::Flagged) {
            text.push_str(&format!(
                "\nwiki `{}` ({}) was flagged when it was backed up, and is flagged still: {}",
                wiki.slug,
                wiki.id,
                wiki.findings.join("; ")
            ));
        }
        text.push('\n');
        text.push_str(SUMMARY_SENTENCE);
        text.push('\n');
        text.push_str(ROLLBACK_SENTENCE);
        text
    }
}

/// The sentence for a restore that did not finish and left `.restoring/` in `data_dir`, or none. **Reads only**: a staging directory
/// whose marker says everything was moved is a finished restore (only the staging is left), so it is not one that did not finish,
/// and it is not removed here (`settle_if_complete` removes it).
pub(crate) fn unfinished_sentence(data_dir: &Path) -> Option<String> {
    let staging = data_dir.join(DIR);
    if fs::symlink_metadata(&staging).is_err()
        || read_marker(&staging, MARKER).is_some_and(|m| m.complete)
    {
        return None;
    }
    Some(format!(
        "a restore did not finish: run `inklkunn restore` again ({} is what it left)",
        staging.display()
    ))
}

/// Is a restore that did not finish still in this data directory? `serve` and `backup` refuse to start over one.
pub(crate) fn refuse_unfinished(data_dir: &Path) -> Result<(), String> {
    // A restore that was stopped after its last rename is done: only its staging directory is left, and it is removed here.
    settle_if_complete(data_dir)?;
    unfinished_sentence(data_dir).map_or(Ok(()), Err)
}

fn io_text(what: &str, e: &std::io::Error) -> String {
    format!("{what} ({})", e.kind())
}

/// Remove `path` whatever it is (a directory with everything in it, a file, a link), and say nothing if it is not there.
fn remove_any(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Is this a name a marker may name in the data directory?
fn data_name_ok(name: &str) -> bool {
    name == archive::STORE || name == archive::WIKIS
}

/// Is this a name a marker may name in the key directory?
fn key_name_ok(name: &str) -> bool {
    name == archive::KEY_HEADER
        || name
            .strip_suffix(archive::KEY_SUFFIX)
            .is_some_and(|id| WikiId::parse(id).is_some())
}

/// The marker in `staging`, or none when it is absent or cannot be read (it then names nothing).
fn read_marker(staging: &Path, name: &str) -> Option<Marker> {
    fs::read(staging.join(name))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

/// If a restore left `.restoring/` **with a marker that says everything was moved**, remove it: the restore was complete, and the
/// staging directory is all there is to clean. `true` when it was.
pub(crate) fn settle_if_complete(data_dir: &Path) -> Result<bool, String> {
    let staging = data_dir.join(DIR);
    if !read_marker(&staging, MARKER).is_some_and(|m| m.complete) {
        return Ok(false);
    }
    remove_any(&staging).map_err(|e| {
        io_text(
            "the staging directory of a restore that is complete could not be removed",
            &e,
        )
    })?;
    Ok(true)
}

/// Remove what the marker says was moved into place (the data directory's entries, the key directory it made, the records it moved).
fn wipe_moved(data_dir: &Path, key_dir: &Path, marker: &Marker) -> Result<(), String> {
    let failed =
        |e: std::io::Error| io_text("what an unfinished restore moved could not be removed", &e);
    for name in marker.data.iter().filter(|n| data_name_ok(n)) {
        remove_any(&data_dir.join(name)).map_err(failed)?;
    }
    if marker.key_dir_whole && key_dir != data_dir && !data_dir.starts_with(key_dir) {
        remove_any(key_dir).map_err(failed)?;
    }
    for name in marker.key_files.iter().filter(|n| key_name_ok(n)) {
        remove_any(&key_dir.join(name)).map_err(failed)?;
    }
    Ok(())
}

/// Undo what **this** restore did: what its marker says it moved, then `.restoring/`. (A complete one is not undone: see
/// [`settle_if_complete`].)
fn clear_unfinished(data_dir: &Path, key_dir: &Path) -> Result<(), String> {
    let staging = data_dir.join(DIR);
    if fs::symlink_metadata(&staging).is_err() {
        return Ok(());
    }
    match read_marker(&staging, MARKER) {
        Some(marker) if marker.complete => {}
        Some(marker) => wipe_moved(data_dir, key_dir, &marker)?,
        None => {}
    }
    remove_any(&staging).map_err(|e| {
        io_text(
            "the leftover of an unfinished restore could not be removed",
            &e,
        )
    })
}

/// What an earlier restore left that **did not finish**, taken into account without being touched: the staging directory's contents are
/// removed (they are of no use), its marker is put aside as `RESTORING.previous`, and the entries it says it moved stay where they are
/// **until the archive being restored now has been read, authenticated and checked** (a restore that is refused leaves them, and the
/// unfinished restore's state, as they were). Returns that marker.
fn take_leftover(data_dir: &Path) -> Result<Option<Marker>, String> {
    let staging = data_dir.join(DIR);
    if fs::symlink_metadata(&staging).is_err() {
        return Ok(None);
    }
    if settle_if_complete(data_dir)? {
        return Ok(None);
    }
    if !fs::symlink_metadata(&staging).is_ok_and(|m| m.is_dir()) {
        // Not a directory of ours: removed (a link is removed, never followed).
        remove_any(&staging).map_err(|e| {
            io_text(
                "the leftover of an unfinished restore could not be removed",
                &e,
            )
        })?;
        return Ok(None);
    }
    // A `.previous` is an earlier attempt's list that was not wiped yet: this attempt moved nothing before wiping it, so it is the list.
    let marker = read_marker(&staging, PREVIOUS)
        .or_else(|| read_marker(&staging, MARKER))
        .unwrap_or_default();
    let keep = [PREVIOUS, MARKER];
    for entry in fs::read_dir(&staging)
        .map_err(|e| {
            io_text(
                "the leftover of an unfinished restore could not be read",
                &e,
            )
        })?
        .flatten()
    {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|n| keep.contains(&n))
        {
            continue;
        }
        remove_any(&entry.path()).map_err(|e| {
            io_text(
                "the leftover of an unfinished restore could not be removed",
                &e,
            )
        })?;
    }
    if !staging.join(PREVIOUS).exists() && staging.join(MARKER).exists() {
        fs::rename(staging.join(MARKER), staging.join(PREVIOUS)).map_err(|e| {
            io_text(
                "the leftover of an unfinished restore could not be set aside",
                &e,
            )
        })?;
    } else if staging.join(PREVIOUS).exists() {
        let _ = fs::remove_file(staging.join(MARKER));
    } else {
        write_marker_as(&staging, PREVIOUS, &marker)?;
    }
    Ok(Some(marker))
}

/// Put an unfinished restore's marker back where it was, after a refusal that left what it moved alone.
fn put_leftover_back(data_dir: &Path) -> Result<(), String> {
    let staging = data_dir.join(DIR);
    let _ = remove_any(&staging.join(MARKER));
    fs::rename(staging.join(PREVIOUS), staging.join(MARKER)).map_err(|e| {
        io_text(
            "the leftover of an unfinished restore could not be put back",
            &e,
        )
    })?;
    for entry in fs::read_dir(&staging).into_iter().flatten().flatten() {
        if entry.file_name().to_str() != Some(MARKER) {
            let _ = remove_any(&entry.path());
        }
    }
    Ok(())
}

/// The most entries a refusal for a directory that is not empty names.
const NAMED_AT_MOST: usize = 5;

/// The name of the directory a file system makes at its top when it is formatted (`fsck` puts what it finds there). Empty, it is the
/// file system's own and not the operator's: a volume that has just been made holds nothing else, and is not "not empty".
const FILE_SYSTEMS_OWN: &str = "lost+found";

/// Is `path` an empty directory named [`FILE_SYSTEMS_OWN`]? (A link, a file or a directory with anything in it is not.)
fn is_file_systems_own(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()) == Some(FILE_SYSTEMS_OWN) && is_empty_dir(path)
}

/// The entries of `dir` that make it not empty, by name in byte order: all but the restore's own `.restoring/`, what an unfinished
/// restore moved (`ignore`), an empty `lost+found`, and, when `key_dir` is one of them, the key directory while it is itself empty.
/// `None` when the directory is not there; an error when it cannot be read.
fn entries_that_fill(
    dir: &Path,
    what: &str,
    key_dir: Option<&Path>,
    ignore: &[PathBuf],
) -> Result<Option<Vec<OsString>>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(io_text(
                &format!("{what} {} could not be read", dir.display()),
                &e,
            ));
        }
    };
    let mut filling = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_str() == Some(DIR) || ignore.contains(&path) {
            continue;
        }
        if is_file_systems_own(&path) {
            continue;
        }
        if key_dir == Some(path.as_path())
            && matches!(entries_that_fill(&path, what, None, ignore), Ok(Some(f)) if f.is_empty())
        {
            continue;
        }
        filling.push(entry.file_name());
    }
    filling.sort_unstable();
    Ok(Some(filling))
}

/// A directory that is empty or absent. `key_dir` names what may be in it besides: what the restore itself is about to put there
/// (the key directory, when it lies inside, and is itself empty).
///
/// `ignore` names what an unfinished restore moved (see [`take_leftover`]): it is there and will be removed once the archive being
/// restored has been checked, so it does not make the directory not empty now. `.restoring/` is the restore's own. **An empty
/// `lost+found` at the top** is the file system's (a freshly made volume has one): it does not make a directory not empty, and it is
/// left where it is. A refusal names up to [`NAMED_AT_MOST`] of the entries that make the directory not empty, in byte order, each
/// escaped (a name is operator-visible only, on a terminal, and may hold anything a file name may), and how many more there are.
fn judge_empty(
    dir: &Path,
    what: &str,
    key_dir: Option<&Path>,
    ignore: &[PathBuf],
) -> Result<(), String> {
    let Some(filling) = entries_that_fill(dir, what, key_dir, ignore)? else {
        return Ok(());
    };
    if filling.is_empty() {
        return Ok(());
    }
    let named: Vec<String> = filling
        .iter()
        .take(NAMED_AT_MOST)
        .map(|n| archive::shown(n.as_bytes()))
        .collect();
    let more = filling.len().saturating_sub(NAMED_AT_MOST);
    let holds = match more {
        0 => named.join(", "),
        n => format!("{}, and {n} more", named.join(", ")),
    };
    Err(format!(
        "{what} {} is not empty (it holds {holds}): a restore goes only into a directory that is empty or absent, so that nothing is mixed with what is there",
        dir.display(),
    ))
}

/// Where an unfinished restore's marker says it moved things.
fn moved_paths(data_dir: &Path, key_dir: &Path, marker: &Marker) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = marker
        .data
        .iter()
        .filter(|n| data_name_ok(n))
        .map(|n| data_dir.join(n))
        .collect();
    if marker.key_dir_whole {
        out.push(key_dir.to_path_buf());
    }
    out.extend(
        marker
            .key_files
            .iter()
            .filter(|n| key_name_ok(n))
            .map(|n| key_dir.join(n)),
    );
    out
}

fn is_empty_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
        && fs::read_dir(path).is_ok_and(|mut d| d.next().is_none())
}

/// The file system an existing directory (or the nearest one of its parents that exists) is on.
fn device_of(path: &Path) -> Option<u64> {
    let mut current = Some(path);
    while let Some(p) = current {
        if let Ok(meta) = fs::metadata(p) {
            return Some(meta.dev());
        }
        current = p.parent();
    }
    None
}

/// The room in the file system `dir` is on, or the nearest parent that exists.
fn room(dir: &Path) -> Result<u64, String> {
    let mut current = Some(dir);
    while let Some(p) = current {
        if let Ok(stat) = rustix::fs::statvfs(p) {
            return Ok(stat.f_bavail.saturating_mul(stat.f_frsize));
        }
        current = p.parent();
    }
    Err("the free space of the data directory could not be read".to_owned())
}

fn restore(
    args: &Args,
    settings: &Settings,
    now: i64,
    run: &Run<'_>,
    input: &mut dyn Read,
) -> Result<Done, Failure> {
    let stop = |step: Step<'_>| -> Result<(), Failure> {
        match (run.observe)(step) {
            ControlFlow::Continue(()) => Ok(()),
            ControlFlow::Break(()) => Err(Failure::Killed),
        }
    };
    let data = &settings.data_dir;
    let keys = &settings.key_dir;
    // 0. What is judged before anything is written: the secret, the two directories.
    let auth = BackupAuthenticator::open(&settings.secret_file).map_err(|e| e.to_string())?;
    crate::backup::check_key_dir(settings)?;
    if data.exists() && !data.is_dir() {
        return Err(Failure::Refused(format!(
            "{} is not a directory",
            data.display()
        )));
    }
    let key_inside = keys.starts_with(data);
    let made_data = !data.exists();
    // An unfinished restore's leftover is set aside: what it moved stays until this archive has been checked (a refused restore leaves
    // it, and the state it was in, as it was).
    let leftover = take_leftover(data)?;
    let ignore = leftover
        .as_ref()
        .map(|m| moved_paths(data, keys, m))
        .unwrap_or_default();
    judge_empty(
        data,
        "the data directory",
        key_inside.then_some(keys.as_path()),
        &ignore,
    )?;
    if !key_inside {
        judge_empty(keys, "the key directory", None, &ignore)?;
        // The keys are moved by a rename: they must be on the file system the staging directory is.
        if made_data {
            fs::create_dir_all(data)
                .map_err(|e| io_text("the data directory could not be made", &e))?;
            fs::set_permissions(data, std::os::unix::fs::PermissionsExt::from_mode(0o700))
                .map_err(|e| io_text("the data directory could not be made private", &e))?;
        }
        if device_of(data) != device_of(keys) {
            if made_data {
                let _ = fs::remove_dir(data);
            }
            return Err(Failure::Refused(format!(
                "the key directory {} is on another file system than the data directory {}, and a restore moves the keys into place by a rename: put INKLKUNN_KEY_DIR on the data directory's file system (or inside it) first",
                keys.display(),
                data.display()
            )));
        }
    }
    let room = match run.free_space {
        Some(room) => room,
        None => room(data)?,
    };
    // Room is left over what the archive may fill: the file system keeps some for what else is written meanwhile (the store, the
    // marker, the repositories' own files), and a restore never takes the last of it.
    let room = room.saturating_sub((room / 10).max(HEADROOM));
    stop(Step::Begun)?;

    // 1. The staging directory, with its marker first.
    let created = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data);
    created.map_err(|e| io_text("the data directory could not be made", &e))?;
    let staging = data.join(DIR);
    if leftover.is_none() {
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&staging)
            .map_err(|e| io_text("the staging directory could not be made", &e))?;
    }
    let outcome = restore_into(
        args,
        settings,
        now,
        run,
        input,
        &auth,
        &staging,
        room,
        leftover.as_ref(),
    );
    match outcome {
        Ok(done) => Ok(done),
        Err(Failure::Killed) => Err(Failure::Killed),
        Err(Failure::Refused(why)) => {
            // Everything this restore did is undone: what it moved, the staging directory, a data directory it made. An earlier,
            // unfinished restore that has not been wiped yet is put back as it was.
            let cleared = if staging.join(PREVIOUS).exists() {
                put_leftover_back(data)
            } else {
                clear_unfinished(data, keys)
            };
            if made_data && cleared.is_ok() && leftover.is_none() && is_empty_dir(data) {
                let _ = fs::remove_dir(data);
            }
            match cleared {
                Ok(()) => Err(Failure::Refused(why)),
                Err(also) => Err(Failure::Refused(format!(
                    "{why}; and the staging directory could not be removed ({also}), so `serve` will refuse to start until `inklkunn restore` is run again"
                ))),
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn restore_into(
    args: &Args,
    settings: &Settings,
    now: i64,
    run: &Run<'_>,
    input: &mut dyn Read,
    auth: &BackupAuthenticator,
    staging: &Path,
    room: u64,
    leftover: Option<&Marker>,
) -> Result<Done, Failure> {
    let stop = |step: Step<'_>| -> Result<(), Failure> {
        match (run.observe)(step) {
            ControlFlow::Continue(()) => Ok(()),
            ControlFlow::Break(()) => Err(Failure::Killed),
        }
    };
    write_marker(staging, &Marker::default())?;
    stop(Step::Marked)?;

    // 2. The archive, read to its end into the staging directory.
    let mut file;
    let reader: &mut dyn Read = match &args.from {
        Source::File(path) => {
            file = fs::File::open(path).map_err(|e| {
                format!(
                    "the archive `{}` could not be opened ({})",
                    path.display(),
                    e.kind()
                )
            })?;
            &mut file
        }
        Source::Stdin => input,
    };
    let mut halted = false;
    let contents =
        read::read_archive(
            reader,
            staging,
            room,
            archive::MAX_ENTRIES,
            &mut |name| match (run.observe)(Step::EntryStaged(name)) {
                ControlFlow::Continue(()) => true,
                ControlFlow::Break(()) => {
                    halted = true;
                    false
                }
            },
        );
    let contents = match contents {
        Ok(c) => c,
        Err(read::Fault::Stopped) if halted => return Err(Failure::Killed),
        Err(fault) => return Err(Failure::Refused(fault.to_string())),
    };
    stop(Step::ArchiveRead)?;

    // 3. The manifest's tag, before anything in it is believed.
    let manifest_bytes = contents.manifest.as_deref().ok_or_else(|| {
        Failure::Refused(
            "the archive has no manifest: a backup cut short is not a backup, and nothing was restored".to_owned(),
        )
    })?;
    let manifest = match archive::open_signed(manifest_bytes, auth) {
        Ok(m) => m,
        Err(ManifestFault::NotAuthentic) => return Err(Failure::Refused(NOT_AUTHENTIC.to_owned())),
        Err(ManifestFault::Format(format)) => {
            return Err(Failure::Refused(format!(
                "this backup is of format `{}`, which this inklkunn does not read",
                archive::shown(format.as_bytes()).trim_matches('`')
            )));
        }
    };
    stop(Step::Authenticated)?;

    // 4. What the manifest names is what is there, and nothing else is.
    check_against_manifest(&manifest, &contents.entries)?;
    stop(Step::Checked)?;

    // 5. The store: its schema, its wikis.
    let store = staging.join(archive::STORE);
    let facts = read_facts(&store).map_err(|e| match e {
        inklkunn_store::StoreError::SchemaVersion { found, known } => format!(
            "this backup holds a store of schema {found}, and this inklkunn knows schema {known} at most: restore it with a newer inklkunn"
        ),
        other => format!("the backup's store could not be read: {other}"),
    })?;
    check_store(&manifest, &facts)?;
    stop(Step::StoreChecked)?;

    // 6. No session or API token survives the restore (nothing else that decides access is changed: see `SUMMARY_SENTENCE`). First the file is checked as the untrusted input it still is: SQLite's
    // own check, and that it holds no object (a trigger, a view, a table) that the schema of its version does not.
    inklkunn_store::backup::check_untrusted(&store)
        .map_err(|e| format!("the backup's store is not sound: {e}; nothing was restored"))?;
    clear_access(&store, now)
        .map_err(|e| format!("the restored store could not be cleaned of sessions: {e}"))?;
    fs::File::open(&store)
        .and_then(|f| f.sync_all())
        .map_err(|e| io_text("the restored store could not be made durable", &e))?;
    stop(Step::AccessCleared)?;

    // 7. prikk, on each repository.
    let (storage, _sandbox) = open_prikk(settings)?;
    for wiki in &manifest.wikis {
        let Some(id) = WikiId::parse(&wiki.id) else {
            continue;
        };
        let repo = staging.join(format!("{}/{}/{}", archive::WIKIS, id.shard(), id));
        let default_view = facts
            .wikis
            .iter()
            .find(|f| f.id == id)
            .map_or("heads/main", |f| f.default_view.as_str());
        match check_copy(&storage, &repo, default_view) {
            CopyCheck::Passed { tip } | CopyCheck::Failed { tip, .. }
                if tip.is_some() && wiki.tip.is_some() && tip != wiki.tip =>
            {
                return Err(Failure::Refused(format!(
                    "wiki `{}` ({}): its history's tip is not the one the backup recorded; nothing was restored",
                    wiki.slug, wiki.id
                )));
            }
            CopyCheck::Passed { .. } => {}
            // A wiki the backup names as flagged is as it was: its checks may fail, and it stays flagged.
            CopyCheck::Failed { .. } | CopyCheck::Unrun(_) if wiki.state == State::Flagged => {}
            CopyCheck::Failed { conditions, .. } => {
                return Err(Failure::Refused(format!(
                    "wiki `{}` ({}) does not verify after the restore ({}); nothing was restored",
                    wiki.slug,
                    wiki.id,
                    conditions.join(", ")
                )));
            }
            CopyCheck::Unrun(kind) => {
                return Err(Failure::Refused(format!(
                    "wiki `{}` ({}) could not be checked after the restore ({kind}); nothing was restored",
                    wiki.slug, wiki.id
                )));
            }
        }
    }
    stop(Step::RepositoriesVerified)?;

    // What an unfinished restore had moved goes now, and only now: this archive is the one that is restored. Then the destination must be
    // empty as a restore wants it, with nothing else among what was there.
    if let Some(left) = leftover {
        wipe_moved(&settings.data_dir, &settings.key_dir, left)?;
        let _ = fs::remove_file(staging.join(PREVIOUS));
        let key_inside = settings.key_dir.starts_with(&settings.data_dir);
        judge_empty(
            &settings.data_dir,
            "the data directory",
            key_inside.then_some(settings.key_dir.as_path()),
            &[],
        )?;
        if !key_inside {
            judge_empty(&settings.key_dir, "the key directory", None, &[])?;
        }
        stop(Step::LeftoverCleared)?;
    }

    // 8. The modes of the directories, then the move into place.
    set_directory_modes(staging, &manifest);
    move_into_place(settings, staging, &manifest, run)?;

    Ok(Done {
        made_at: manifest.created_at,
        backup_id: manifest.backup_id.clone(),
        schema_version: facts.schema_version,
        current_schema: inklkunn_store::sqlite::SCHEMA_VERSION,
        wikis: manifest.wikis,
    })
}

/// Write the marker (to a temporary name, then in place), durably.
fn write_marker(staging: &Path, marker: &Marker) -> Result<(), String> {
    write_marker_as(staging, MARKER, marker)
}

fn write_marker_as(staging: &Path, name: &str, marker: &Marker) -> Result<(), String> {
    let bytes =
        serde_json::to_vec(marker).map_err(|_| "the marker could not be written".to_owned())?;
    let temporary = staging.join(format!("{name}.new"));
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|e| io_text("the marker could not be written", &e))?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| io_text("the marker could not be written", &e))?;
    fs::rename(&temporary, staging.join(name))
        .map_err(|e| io_text("the marker could not be written", &e))?;
    if let Ok(dir) = fs::File::open(staging) {
        let _ = dir.sync_all();
    }
    Ok(())
}

/// The manifest and what was read agree: the same paths, kinds, modes, sizes and checksums. The first difference is named.
fn check_against_manifest(
    manifest: &Manifest,
    read: &std::collections::BTreeMap<String, read::Observed>,
) -> Result<(), Failure> {
    let refuse = |name: &str, why: &str| {
        Failure::Refused(format!(
            "{} {why}; nothing was restored",
            archive::shown(name.as_bytes())
        ))
    };
    // What the manifest alone says, judged by the one function the writer judges its own by (a backup this program makes passes it).
    archive::validate_manifest(manifest)
        .map_err(|u| Failure::Refused(format!("{} {}; nothing was restored", u.of, u.why)))?;
    if crate::backup::keys_without_header(manifest) {
        return Err(Failure::Refused(format!(
            "the backup holds key records and no key store header ({}): the records could not be opened with this server's secret, and a server restored so would not be able to write; nothing was restored",
            archive::KEY_HEADER
        )));
    }
    let mut listed = std::collections::BTreeSet::new();
    for entry in &manifest.entries {
        if archive::entry_path(entry.path.as_bytes()).is_err()
            || !archive::in_layout(&entry.path, entry.kind)
        {
            return Err(refuse(
                &entry.path,
                "is named by the manifest but is not part of what a backup holds",
            ));
        }
        if !listed.insert(entry.path.as_str()) {
            return Err(refuse(&entry.path, "is named twice by the manifest"));
        }
        let Some(seen) = read.get(&entry.path) else {
            return Err(refuse(
                &entry.path,
                "is named by the manifest and is not in the archive",
            ));
        };
        if seen.kind != entry.kind {
            return Err(refuse(
                &entry.path,
                "is not the kind of entry the manifest says",
            ));
        }
        if entry.kind == Kind::File && (seen.size != entry.size || seen.sha256 != entry.sha256) {
            return Err(refuse(
                &entry.path,
                "is not what the manifest says: its size or its checksum differs",
            ));
        }
        if seen.mode != entry.mode & 0o777 {
            return Err(refuse(
                &entry.path,
                "has a mode other than the manifest says",
            ));
        }
    }
    for name in read.keys() {
        if !listed.contains(name.as_str()) {
            return Err(refuse(
                name,
                "is in the archive and the manifest does not name it",
            ));
        }
    }
    // The wikis the manifest names are the repositories there are, each a directory of its own.
    let mut ids = std::collections::BTreeSet::new();
    for wiki in &manifest.wikis {
        let Some(id) = WikiId::parse(&wiki.id) else {
            return Err(refuse(&wiki.id, "is not a wiki id"));
        };
        if !ids.insert(id.clone()) {
            return Err(refuse(&wiki.id, "is named twice among the wikis"));
        }
        let dir = format!("{}/{}/{}", archive::WIKIS, id.shard(), id);
        if read.get(&dir).map(|o| o.kind) != Some(Kind::Dir) {
            return Err(refuse(
                &wiki.id,
                "is a wiki the manifest names and the archive has no repository for",
            ));
        }
    }
    for path in read.keys() {
        let parts: Vec<&str> = path.split('/').collect();
        if let [dir, _shard, id] = parts.as_slice()
            && *dir == archive::WIKIS
            && WikiId::parse(id).is_some_and(|id| !ids.contains(&id))
        {
            return Err(refuse(
                path,
                "is a repository the manifest names no wiki for",
            ));
        }
    }
    if !read.contains_key(archive::STORE) {
        return Err(Failure::Refused(
            "the archive holds no store; nothing was restored".to_owned(),
        ));
    }
    Ok(())
}

/// The store the archive holds is the one the manifest says: its schema, its wikis, and which of them are flagged.
fn check_store(manifest: &Manifest, facts: &Facts) -> Result<(), Failure> {
    if facts.schema_version != manifest.schema_version {
        return Err(Failure::Refused(
            "the store's schema is not the one the manifest says; nothing was restored".to_owned(),
        ));
    }
    let in_store: std::collections::BTreeSet<&str> =
        facts.wikis.iter().map(|w| w.id.as_str()).collect();
    let in_manifest: std::collections::BTreeSet<&str> =
        manifest.wikis.iter().map(|w| w.id.as_str()).collect();
    if in_store != in_manifest {
        return Err(Failure::Refused(
            "the wikis of the store are not the wikis of the manifest; nothing was restored"
                .to_owned(),
        ));
    }
    for wiki in &manifest.wikis {
        let flagged = facts
            .wikis
            .iter()
            .any(|f| f.id.as_str() == wiki.id && f.is_flagged());
        if flagged != (wiki.state == State::Flagged) {
            return Err(Failure::Refused(format!(
                "wiki `{}` ({}) is flagged in one of the store and the manifest and not in the other; nothing was restored",
                wiki.slug, wiki.id
            )));
        }
    }
    Ok(())
}

/// The modes the manifest records for directories, set from the deepest up, now that nothing more is written into them.
fn set_directory_modes(staging: &Path, manifest: &Manifest) {
    let mut dirs: Vec<&Entry> = manifest
        .entries
        .iter()
        .filter(|e| e.kind == Kind::Dir)
        .collect();
    dirs.sort_by(|a, b| b.path.cmp(&a.path));
    for dir in dirs {
        let _ = fs::set_permissions(
            staging.join(&dir.path),
            std::os::unix::fs::PermissionsExt::from_mode(dir.mode & 0o777),
        );
    }
}

/// Move what was restored from `.restoring/` into the data directory and the key directory: the marker first says what moves, then
/// a rename each, then the marker and the staging directory go.
fn move_into_place(
    settings: &Settings,
    staging: &Path,
    manifest: &Manifest,
    run: &Run<'_>,
) -> Result<(), Failure> {
    let stop = |step: Step<'_>| -> Result<(), Failure> {
        match (run.observe)(step) {
            ControlFlow::Continue(()) => Ok(()),
            ControlFlow::Break(()) => Err(Failure::Killed),
        }
    };
    let data = &settings.data_dir;
    let keys = &settings.key_dir;
    let has_keys = manifest.entries.iter().any(|e| e.path == archive::KEYS);
    let key_files: Vec<String> = manifest
        .entries
        .iter()
        .filter_map(|e| e.path.strip_prefix(&format!("{}/", archive::KEYS)))
        .map(str::to_owned)
        .collect();
    let key_dir_there = fs::symlink_metadata(keys).is_ok();
    let marker = Marker {
        version: 1,
        data: [archive::STORE, archive::WIKIS]
            .into_iter()
            .filter(|n| staging.join(n).exists())
            .map(str::to_owned)
            .collect(),
        key_dir_whole: has_keys && !key_dir_there,
        key_files: if has_keys && key_dir_there {
            key_files.clone()
        } else {
            Vec::new()
        },
        complete: false,
    };
    write_marker(staging, &marker)?;
    stop(Step::MoveBegins)?;

    let moved = |what: &str, e: &std::io::Error| {
        Failure::Refused(io_text(&format!("{what} could not be moved into place"), e))
    };
    // The keys first: they are what the wikis cannot be written without, and what a restore that stopped here can clear most simply.
    if has_keys {
        if key_dir_there {
            // An empty directory that is there (a mount point, say) is kept; the records go into it.
            for name in &key_files {
                fs::rename(staging.join(archive::KEYS).join(name), keys.join(name))
                    .map_err(|e| moved("a key record", &e))?;
                stop(Step::Moved(name))?;
            }
            let mode = manifest
                .entries
                .iter()
                .find(|e| e.path == archive::KEYS)
                .map_or(0o700, |e| e.mode);
            let _ = fs::set_permissions(
                keys,
                std::os::unix::fs::PermissionsExt::from_mode(mode & 0o777),
            );
        } else {
            if let Some(parent) = keys.parent() {
                fs::create_dir_all(parent).map_err(|e| moved("the key directory", &e))?;
            }
            fs::rename(staging.join(archive::KEYS), keys)
                .map_err(|e| moved("the key directory", &e))?;
            stop(Step::Moved(archive::KEYS))?;
        }
    }
    for name in &marker.data {
        fs::rename(staging.join(name), data.join(name))
            .map_err(|e| moved("the store or the repositories", &e))?;
        stop(Step::Moved(name))?;
    }
    // Everything is in place: said in the marker **before** the directories are made durable and before anything is removed, so that a
    // restore that is stopped from here on has lost nothing and the next start only finishes the cleaning (`settle_if_complete`).
    write_marker(
        staging,
        &Marker {
            complete: true,
            ..marker
        },
    )?;
    // The renames are in the directories they went into, and those are on disk: the data directory, and a key directory's parent.
    let sync = |dir: &Path| {
        fs::File::open(dir)
            .and_then(|d| d.sync_all())
            .map_err(|e| io_text("a directory could not be made durable", &e))
    };
    sync(data)?;
    if has_keys {
        if key_dir_there {
            sync(keys)?;
        } else if let Some(parent) = keys.parent()
            && parent != data.as_path()
        {
            sync(parent)?;
        }
    }
    stop(Step::AllMoved)?;
    // The marker, then the staging directory: the marker is what says an unfinished restore is unfinished.
    fs::remove_file(staging.join(MARKER))
        .map_err(|e| io_text("the marker could not be removed", &e))?;
    fs::remove_dir_all(staging)
        .map_err(|e| io_text("the staging directory could not be removed", &e))?;
    Ok(())
}

#[cfg(test)]
mod tests;
