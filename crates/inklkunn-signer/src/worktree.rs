//! Putting a prepared change into a wiki's worktree, and taking it back (RFC 002 D-4; threat model T-4,
//! C-4a): the signer is the only writer of a wiki's files, and it writes only what it has **checked**.
//!
//! - **[`Plan::new`] validates everything before a byte is written.** Each path is ASCII, relative, under
//!   one of the bundle's roots (or is the manifest), and obeys prikk's own path rules (so prikk's refusal at
//!   `commit` is the second line of defence and never the first); renames and writes do not collide; the
//!   change is bounded. A change that fails validation touches nothing.
//! - **Writes are atomic and never follow a link.** A file is written to a temporary name beside its
//!   destination (created exclusively) and renamed over it; every existing parent directory is checked to be
//!   a real directory, and an existing destination that is a link is refused.
//! - **Everything done is recorded to be undone.** Before a file is overwritten or removed its bytes are
//!   kept; [`Applied::undo`] puts the worktree back (the caller undoes renames with prikk, which cancels a
//!   declaration moved back: ledger PK-29). A change that fails before `commit` leaves the worktree as it
//!   was found, or says plainly that it could not.
//! - **A file written never keeps the size and time of the file it replaces** (maintenance M0-14; see
//!   [`keep_apart`]), so that prikk's `commit` cannot take it for unchanged.

use std::collections::HashSet;
use std::fs::{File, Metadata};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::accept::PreparedChange;

/// The directories of a wiki bundle a change may write under (RFC 001 D-5).
pub(crate) const ROOTS: &[&str] = &["pages", "attachments", "knowledge", "governance"];
/// The one file at the root of a bundle a change may write.
pub(crate) const MANIFEST: &str = "wiki-bundle.yaml";
/// Most files one change may carry: a bound against a runaway, generous for any import batch.
pub(crate) const MAX_FILES: usize = 10_000;
/// Most bytes one change may carry (a bound against a runaway; the policy limits are core's).
pub(crate) const MAX_TOTAL_BYTES: u64 = 512 << 20;

/// prikk's longest repository path, and longest component (`reference/path-safety.md`, RFC 125 §3).
const MAX_PATH: usize = 1024;
const MAX_COMPONENT: usize = 255;

const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The `/`-separated form of a path a change may write, or the rule it broke. The rule never repeats the
/// path.
pub(crate) fn repo_path(p: &Path) -> Result<String, &'static str> {
    repo_path_for(p, false)
}

/// The one path outside the four roots a wiki's first change writes by itself (the bundle's `.prikkignore`): a **rebuild** writes it
/// again, as the history wrote it (RFC 013 D-4); an acceptance never may.
const IGNORE_FILE: &str = ".prikkignore";

/// [`repo_path`]; `rebuild` also lets through [`IGNORE_FILE`].
pub(crate) fn repo_path_for(p: &Path, rebuild: bool) -> Result<String, &'static str> {
    let mut parts: Vec<&str> = Vec::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str().ok_or("a path is not UTF-8")?),
            _ => return Err("a path is relative and has no `.` or `..` component"),
        }
    }
    if parts.is_empty() {
        return Err("a path is empty");
    }
    let joined = parts.join("/");
    // `Path` quietly drops a `.` or a doubled or trailing `/`; the path that is written must be the path that
    // was asked for, so only the plain spelling is accepted.
    if p.to_str() != Some(joined.as_str()) {
        return Err("a path is written plainly: no `.` component and no repeated or trailing `/`");
    }
    if joined.len() > MAX_PATH {
        return Err("a path is longer than prikk's 1024 bytes");
    }
    for part in &parts {
        if part.is_empty() || part.len() > MAX_COMPONENT {
            return Err("a path component is empty or longer than prikk's 255 bytes");
        }
        if !part.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
            return Err("a path is ASCII (a title is percent-encoded before it becomes a path)");
        }
        if part.contains(['\\', ':']) {
            return Err("a path has no backslash or colon");
        }
        if part.ends_with([' ', '.']) {
            return Err("a path component does not end in a space or a dot");
        }
        if part.starts_with('.') && *part != ".keep" && !(rebuild && joined == IGNORE_FILE) {
            return Err("a path component does not start with a dot (but `.keep`)");
        }
        let stem = part.split('.').next().unwrap_or(part);
        if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
            return Err("a path component is a name Windows reserves");
        }
    }
    let first = parts.first().copied().unwrap_or("");
    let allowed = (ROOTS.contains(&first) && parts.len() >= 2)
        || joined == MANIFEST
        || (rebuild && joined == IGNORE_FILE);
    if !allowed {
        return Err(
            "a path is under pages/, attachments/, knowledge/ or governance/, or is the manifest",
        );
    }
    Ok(joined)
}

/// A validated change, ready to apply.
#[derive(Debug)]
pub(crate) struct Plan {
    /// `(from, to)`, in the order given.
    pub(crate) renames: Vec<(String, String)>,
    /// `(path, bytes)` to write.
    pub(crate) writes: Vec<(String, Vec<u8>)>,
    /// Paths to remove.
    pub(crate) deletes: Vec<String>,
}

impl Plan {
    /// The bytes of the files this change writes: what `commit` and `seal` read whole, so what their memory
    /// ceiling is sized by.
    pub(crate) fn change_bytes(&self) -> u64 {
        self.writes.iter().fold(0_u64, |sum, (_, bytes)| {
            sum.saturating_add(bytes.len() as u64)
        })
    }

    /// Validate `change`'s files and renames. Nothing is read from or written to disk.
    pub(crate) fn new(change: &PreparedChange) -> Result<Plan, &'static str> {
        Plan::build(change, false)
    }

    /// [`Plan::new`] for a **rebuild**: a change the history already holds is written again, so what bounds an acceptance (the
    /// number of files, their bytes) does not bound it, and the first change's `.prikkignore` is allowed (RFC 013 D-4).
    pub(crate) fn for_rebuild(change: &PreparedChange) -> Result<Plan, &'static str> {
        Plan::build(change, true)
    }

    fn build(change: &PreparedChange, rebuild: bool) -> Result<Plan, &'static str> {
        if change.files.is_empty() && change.renames.is_empty() {
            return Err("the change names no file");
        }
        if !rebuild && (change.files.len() > MAX_FILES || change.renames.len() > MAX_FILES) {
            return Err("the change names more files than one acceptance may carry");
        }
        let mut seen: HashSet<String> = HashSet::new();
        let mut writes = Vec::new();
        let mut deletes = Vec::new();
        let mut total: u64 = 0;
        for f in &change.files {
            let path = repo_path_for(&f.path, rebuild)?;
            if !seen.insert(path.clone()) {
                return Err("a path appears twice in the change");
            }
            match &f.content {
                Some(bytes) => {
                    total = total.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
                    writes.push((path, bytes.clone()));
                }
                None => deletes.push(path),
            }
        }
        if !rebuild && total > MAX_TOTAL_BYTES {
            return Err("the change carries more bytes than one acceptance may");
        }
        let mut renames = Vec::new();
        let mut targets: HashSet<String> = HashSet::new();
        let mut sources: HashSet<String> = HashSet::new();
        for (from, to) in &change.renames {
            let (from, to) = (repo_path_for(from, rebuild)?, repo_path_for(to, rebuild)?);
            if from == to {
                return Err("a rename moves a page to another path");
            }
            if from == MANIFEST || to == MANIFEST {
                return Err("the manifest is not renamed");
            }
            if seen.contains(&from) {
                return Err("a renamed path is not also written or removed under its old name");
            }
            if !targets.insert(to.clone()) || !sources.insert(from.clone()) {
                return Err("a path is renamed twice");
            }
            renames.push((from, to));
        }
        if renames
            .iter()
            .any(|(from, to)| targets.contains(from) || sources.contains(to))
        {
            return Err("renames do not chain; send the final move");
        }
        Ok(Plan {
            renames,
            writes,
            deletes,
        })
    }
}

/// What has been done to a worktree, so that it can be undone.
#[derive(Debug, Default)]
pub(crate) struct Applied {
    /// What was written or removed, in the order it was done, so that it is undone in the opposite order.
    done: Vec<Done>,
    /// Directories this change created, outermost first.
    made_dirs: Vec<PathBuf>,
    /// In a test, the time every file written gets, as a filesystem whose clock has not moved would give it.
    #[cfg(test)]
    pub(crate) clock_stands_at: Option<SystemTime>,
}

/// A file's size and modification time.
type Stamp = (u64, SystemTime);

fn stamp(m: &Metadata) -> Option<Stamp> {
    m.modified().ok().map(|time| (m.len(), time))
}

/// How much earlier [`keep_apart`] sets a time: past a filesystem that keeps whole seconds, or two.
const KEPT_APART: Duration = Duration::from_secs(2);

/// `written` has just taken the place of a file that had `replaced`: if it has the same size and time, its time is set
/// [`KEPT_APART`] earlier (never later: a time in the future reads to other tools as a skewed clock).
///
/// **Why** (prikk's letter of 2026-12-05; measured on 0.54.0 to 0.63.0, maintenance M0-11): prikk's `commit` takes a
/// file whose size and modification time are the ones it last saw for unchanged, and leaves the edit out of the commit.
/// A write within one tick of the filesystem's clock, or on a filesystem that keeps whole seconds, can have both. **prikk
/// 0.64.0 fixes it** (maintenance M0-24): its commit index also records each file's change time and identity, so the same
/// rewrite is recorded (measured by the architect, and by the dev team's test on 0.64.0, which signs the whole change);
/// **it does not fix a file system that keeps no change time**, which prikk names as one it cannot tell apart. So this stays,
/// as it must while the floor is below 0.64.0: it costs a `stat`.
fn keep_apart(written: &File, replaced: Option<Stamp>) -> std::io::Result<()> {
    if let Some((len, time)) = replaced
        && stamp(&written.metadata()?) == Some((len, time))
        && let Some(earlier) = time.checked_sub(KEPT_APART)
    {
        written.set_modified(earlier)?;
    }
    Ok(())
}

/// One thing done to a worktree.
#[derive(Debug)]
enum Done {
    /// A file written or removed, with the bytes it held (`None`: it did not exist).
    File(PathBuf, Option<Vec<u8>>),
    /// A directory taken away because the removal of its last file left it empty.
    EmptiedDir(PathBuf),
}

fn io_text(what: &'static str, e: &std::io::Error) -> String {
    format!("{what} ({})", e.kind())
}

/// Check that every existing directory on the way to `dest` (below `root`) is a real directory and that
/// `dest` itself, if it exists, is a regular file.
fn check_route(root: &Path, dest: &Path) -> Result<(), String> {
    let mut at = root.to_path_buf();
    let rel = dest
        .strip_prefix(root)
        .map_err(|_| "a path left the worktree".to_owned())?;
    let comps: Vec<_> = rel.components().collect();
    for (i, c) in comps.iter().enumerate() {
        at.push(c);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if i + 1 < comps.len() => {
                if !m.is_dir() {
                    return Err("a path runs through something that is not a directory".to_owned());
                }
            }
            Ok(m) => {
                if !m.is_file() {
                    return Err("a path names something that is not a regular file".to_owned());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(io_text("a path could not be read", &e)),
        }
    }
    Ok(())
}

/// A kill test's hold (behind `test-knobs`, which a product crate never enables): when `INKLKUNN_TEST_HOLD_AFTER_TEMP` names a
/// file, the file is made and the write waits here, **after the temporary file is complete and before it is renamed**, for the
/// parent to kill the process (maintenance M0-26).
#[cfg(feature = "test-knobs")]
fn hold_for_a_test_after_the_temporary_file() {
    if let Some(marker) = std::env::var_os("INKLKUNN_TEST_HOLD_AFTER_TEMP") {
        let _ = std::fs::write(marker, "");
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// The marker in the name of the temporary file [`Applied::write`] makes beside a destination.
const TEMP_MARK: &str = ".inklkunn-tmp-";

/// Is `name` **exactly** the name of a temporary file of [`Applied::write`], `.<name>.inklkunn-tmp-<digits>` (maintenance
/// M0-26)? `<name>` is not empty and `<digits>` is one or more ASCII digits (the writer's process id). Nothing near it is:
/// `.Home.md.inklkunn-tmp-x`, `.Home.md.tmp-1` and `..inklkunn-tmp-1` are other dot paths, and stay refused.
pub(crate) fn is_own_temp_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('.') else {
        return false;
    };
    let Some((stem, pid)) = rest.rsplit_once(TEMP_MARK) else {
        return false;
    };
    !stem.is_empty() && !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit())
}

/// Remove every temporary file of [`Applied::write`] in the worktree below `root` (never inside `.prikk`; no link is followed
/// and only a regular file is removed), as a writer killed between writing it and renaming it leaves it. Returns the paths it
/// removed, relative to `root`, in order. **The caller has decided that the writer is gone** (recovery under its lease).
///
/// The whole worktree is read first, and the files found are removed only after that has succeeded: a directory or an entry
/// that cannot be read stops it with **nothing removed**, so a removal is never lost from what the caller records (maintenance
/// M0-27). If a removal itself fails, the error names the paths already removed.
pub(crate) fn remove_own_temps(root: &Path) -> Result<Vec<String>, String> {
    fn walk(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
        let entries = std::fs::read_dir(dir)
            .map_err(|e| io_text("a directory of the worktree could not be read", &e))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|e| io_text("a directory of the worktree could not be read", &e))?;
            names.push(entry.path());
        }
        names.sort();
        for path in names {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let kind = std::fs::symlink_metadata(&path)
                .map_err(|e| io_text("a path of the worktree could not be read", &e))?;
            if kind.is_dir() {
                if dir == root && name == ".prikk" {
                    continue;
                }
                walk(root, &path, found)?;
            } else if kind.is_file() && is_own_temp_name(name) {
                found.push(path);
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(root, root, &mut found)?;
    let mut removed = Vec::new();
    for path in found {
        if let Err(e) = std::fs::remove_file(&path) {
            let said = io_text("a temporary file could not be removed", &e);
            return Err(if removed.is_empty() {
                said
            } else {
                format!("{said}; already removed: {}", removed.join(", "))
            });
        }
        if let Ok(rel) = path.strip_prefix(root) {
            removed.push(rel.to_string_lossy().into_owned());
        }
    }
    Ok(removed)
}

impl Applied {
    /// Write `bytes` to `rel` below `root`: parents created (and noted), the file made beside its
    /// destination and renamed over it.
    pub(crate) fn write(&mut self, root: &Path, rel: &str, bytes: &[u8]) -> Result<(), String> {
        let dest = root.join(rel);
        check_route(root, &dest)?;
        let before = match std::fs::read(&dest) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                return Err(io_text(
                    "a file could not be read before it was replaced",
                    &e,
                ));
            }
        };
        if let Some(parent) = dest.parent() {
            self.make_dirs(root, parent)?;
        }
        let replaced = std::fs::symlink_metadata(&dest)
            .ok()
            .as_ref()
            .and_then(stamp);
        let tmp = dest.with_file_name(format!(
            ".{}{TEMP_MARK}{}",
            dest.file_name().and_then(|n| n.to_str()).unwrap_or("f"),
            std::process::id()
        ));
        let result = (|| -> std::io::Result<()> {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o644)
                .open(&tmp)?;
            f.write_all(bytes)?;
            #[cfg(test)]
            if let Some(now) = self.clock_stands_at {
                f.set_modified(now)?;
            }
            keep_apart(&f, replaced)?;
            f.sync_all()?;
            #[cfg(feature = "test-knobs")]
            hold_for_a_test_after_the_temporary_file();
            std::fs::rename(&tmp, &dest)
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_file(&tmp);
            return Err(io_text("a file could not be written", &e));
        }
        self.done.push(Done::File(dest, before));
        Ok(())
    }

    /// Make sure the directory `rel` will live in exists (a rename into a new directory), noting what was made.
    pub(crate) fn ensure_parent(&mut self, root: &Path, rel: &str) -> Result<(), String> {
        let dest = root.join(rel);
        check_route(root, &dest)?;
        match dest.parent() {
            Some(parent) => self.make_dirs(root, parent),
            None => Ok(()),
        }
    }

    /// Remove `rel` below `root` (it must be a regular file). **A directory the removal leaves empty is taken away too**,
    /// up to (and not including) a directory of the bundle's roots (`pages/`, `governance/` ...): prikk keeps files and no
    /// directories, and what stood where a file belongs is a directory made of nothing but the files below it, so that the
    /// file can be written at that path afterwards (handoff G-T1 correction D-1: a repair removes what is below
    /// `governance/policy.yaml` and writes the file).
    pub(crate) fn delete(&mut self, root: &Path, rel: &str) -> Result<(), String> {
        let dest = root.join(rel);
        check_route(root, &dest)?;
        let before =
            std::fs::read(&dest).map_err(|e| io_text("a file to remove could not be read", &e))?;
        std::fs::remove_file(&dest).map_err(|e| io_text("a file could not be removed", &e))?;
        self.done.push(Done::File(dest.clone(), Some(before)));
        let mut at = dest.parent().map(Path::to_path_buf);
        while let Some(dir) = at {
            // Never a root of the bundle, and never the worktree itself: only a directory below one.
            let depth = dir.strip_prefix(root).map_or(0, |r| r.components().count());
            if depth < 2 || std::fs::remove_dir(&dir).is_err() {
                break;
            }
            at = dir.parent().map(Path::to_path_buf);
            self.done.push(Done::EmptiedDir(dir));
        }
        Ok(())
    }

    fn make_dirs(&mut self, root: &Path, dir: &Path) -> Result<(), String> {
        let rel = dir
            .strip_prefix(root)
            .map_err(|_| "a path left the worktree".to_owned())?;
        let mut at = root.to_path_buf();
        for c in rel.components() {
            at.push(c);
            match std::fs::symlink_metadata(&at) {
                Ok(m) if m.is_dir() => {}
                Ok(_) => {
                    return Err("a path runs through something that is not a directory".to_owned());
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    std::fs::create_dir(&at)
                        .map_err(|e| io_text("a directory could not be made", &e))?;
                    let _ = std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755));
                    self.made_dirs.push(at.clone());
                }
                Err(e) => return Err(io_text("a path could not be read", &e)),
            }
        }
        Ok(())
    }

    /// Put back what this change wrote and removed, newest first, and take away the directories it made.
    /// `false` if anything could not be restored (the caller then says recovery is needed).
    pub(crate) fn undo(self) -> bool {
        let mut ok = true;
        #[cfg(test)]
        let clock_stands_at = self.clock_stands_at;
        for done in self.done.into_iter().rev() {
            let r = match done {
                Done::File(path, Some(bytes)) => {
                    let replaced = std::fs::symlink_metadata(&path)
                        .ok()
                        .as_ref()
                        .and_then(stamp);
                    File::create(&path).and_then(|mut f| {
                        f.write_all(&bytes)?;
                        #[cfg(test)]
                        if let Some(now) = clock_stands_at {
                            f.set_modified(now)?;
                        }
                        keep_apart(&f, replaced)
                    })
                }
                Done::File(path, None) => match std::fs::remove_file(&path) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    other => other,
                },
                Done::EmptiedDir(dir) => std::fs::create_dir(&dir).and_then(|()| {
                    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
                }),
            };
            if r.is_err() {
                ok = false;
            }
        }
        for dir in self.made_dirs.into_iter().rev() {
            // Only an empty directory is removed; one that holds anything else is not ours to take.
            let _ = std::fs::remove_dir(&dir);
        }
        ok
    }
}

#[cfg(test)]
mod tests;
