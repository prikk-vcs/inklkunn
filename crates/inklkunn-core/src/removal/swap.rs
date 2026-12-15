//! **The marker and the swap** of a removal (RFC 013 D-11).
//!
//! The marker `<wiki id>.removing` is written, durably, **before** the store is rewritten (phase 2) and removed only after the
//! checkpoint (phase 5). While it stands every write to the wiki answers that the wiki is under maintenance, recovery and backup
//! refuse it, reads of it pause, and `serve` does not start it before completing what the run did not (the swap), or refuses it.
//!
//! The swap is **the one sequence of renames** (live → `<id>.removed`, `<id>.rebuild` → live, the key record's staged reset in place,
//! `<id>.removed` deleted), and it can be run again from any point it was stopped at: each step looks at what is there.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use inklkunn_signer::Signer;
use inklkunn_store::{RootLayout, WikiId};

const MARKER_FORMAT: &str = "inklkunn-removal/1";

/// What the marker says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// The rebuild act.
    pub act: String,
    /// When the run reached phase 2 (Unix seconds).
    pub since: i64,
}

impl Marker {
    fn text(&self) -> String {
        format!("{MARKER_FORMAT}\nact {}\nsince {}\n", self.act, self.since)
    }

    fn parse(text: &str) -> Option<Marker> {
        let mut lines = text.lines();
        if lines.next()? != MARKER_FORMAT {
            return None;
        }
        let act = lines.next()?.strip_prefix("act ")?.to_owned();
        let since = lines.next()?.strip_prefix("since ")?.parse().ok()?;
        (lines.next().is_none()
            && !act.is_empty()
            && act.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then_some(Marker { act, since })
    }
}

/// Why the marker could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerError {
    /// The marker is there and says nothing this build understands: the wiki is left alone.
    Unreadable,
    /// The directory could not be read.
    Io(std::io::ErrorKind),
}

impl std::fmt::Display for MarkerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MarkerError::Unreadable => f.write_str("the removal marker of the wiki cannot be read"),
            MarkerError::Io(k) => write!(
                f,
                "the removal marker of the wiki could not be looked at ({k})"
            ),
        }
    }
}

impl std::error::Error for MarkerError {}

/// Is a removal's marker beside the wiki? **A marker that cannot be read counts as one**: a wiki is left alone when it is in doubt.
pub fn marker_stands(layout: &RootLayout, wiki: &WikiId) -> bool {
    !matches!(read_marker(layout, wiki), Ok(None))
}

/// The marker, if there is one.
///
/// # Errors
/// [`MarkerError`].
pub fn read_marker(layout: &RootLayout, wiki: &WikiId) -> Result<Option<Marker>, MarkerError> {
    let path = layout.removal_marker(wiki);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err(MarkerError::Unreadable),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(MarkerError::Io(e.kind())),
    }
    let text = fs::read_to_string(&path).map_err(|_| MarkerError::Unreadable)?;
    Marker::parse(&text)
        .map(Some)
        .ok_or(MarkerError::Unreadable)
}

fn sync_dir(dir: &Path) -> std::io::Result<()> {
    File::open(dir)?.sync_all()
}

/// Write the marker, durably: the file, its directory.
///
/// # Errors
/// What could not be written.
pub fn write_marker(layout: &RootLayout, wiki: &WikiId, marker: &Marker) -> Result<(), String> {
    let path = layout.removal_marker(wiki);
    let dir = path.parent().ok_or("the marker has no directory")?;
    let tmp = dir.join(format!("{}.removing.tmp", wiki.as_str()));
    let io = |what: &str, e: std::io::Error| format!("{what} ({})", e.kind());
    let _ = fs::remove_file(&tmp);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| io("the removal marker could not be made", e))?;
    file.write_all(marker.text().as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| io("the removal marker could not be written", e))?;
    fs::rename(&tmp, &path).map_err(|e| io("the removal marker could not be put in place", e))?;
    sync_dir(dir).map_err(|e| io("the removal marker could not be made durable", e))
}

/// Remove the marker (the end of phase 5, or of an abandoned run), durably. Nothing to do where there is none.
///
/// # Errors
/// What could not be removed.
pub fn remove_marker(layout: &RootLayout, wiki: &WikiId) -> Result<(), String> {
    let path = layout.removal_marker(wiki);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(format!(
                "the removal marker could not be removed ({})",
                e.kind()
            ));
        }
    }
    path.parent().map_or(Ok(()), sync_dir).map_err(|e| {
        format!(
            "the removal marker's removal could not be made durable ({})",
            e.kind()
        )
    })
}

/// What the swap found and did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swapped {
    /// The new repository is the wiki's now (every rename is done).
    pub in_place: bool,
}

/// **The swap**: the live repository aside, the new one in its place, the staged key record in place, the old one deleted. Each
/// step looks at what is there, so it can be run again after any stop.
///
/// # Errors
/// What was found that no stop of this sequence can leave (both directories gone, a directory that is not one), or could not be done.
pub fn complete_swap(
    layout: &RootLayout,
    signer: &Signer,
    wiki: &WikiId,
    key_act: &str,
    evidence: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<Swapped, String> {
    complete_swap_observed(layout, signer, wiki, key_act, evidence, &mut |_| false)
}

/// **The swap demands evidence** (RM-H8): where the new repository's directory is not there and the live one is, the swap is **not**
/// taken as done because of that. A new directory that is gone (deleted, or moved by hand) beside the *old* repository at the live
/// path is a wiki that is half old and half new: the store's rows are the new history's and the repository is the old one's.
/// `evidence` is asked about the live repository and must say it is **the one this removal built** (its views stand at states the
/// removal's rewrite gave); otherwise the swap refuses, naming what it found, and moves nothing. `key_act` is the id of the removal's act,
/// which the key record's reset entry carries: the key step is done only for **this** removal's reset.
///
/// [`complete_swap`], telling `stop` where it is (`aside`, `in-place`, `key`, `deleted`) after each step is done and durable: a `true`
/// answer stops the swap there, as a kill would (the kill matrix's).
///
/// # Errors
/// As [`complete_swap`]; and `stopped at <step>` when `stop` said so.
pub fn complete_swap_observed(
    layout: &RootLayout,
    signer: &Signer,
    wiki: &WikiId,
    key_act: &str,
    evidence: &dyn Fn(&Path) -> Result<(), String>,
    stop: &mut dyn FnMut(&'static str) -> bool,
) -> Result<Swapped, String> {
    let stopped = |at: &str| format!("stopped at {at}");
    let live = layout.repo_dir(wiki);
    let new = layout.rebuild_dir(wiki);
    let old = layout.removed_dir(wiki);
    let io = |what: &str, e: std::io::Error| format!("{what} ({})", e.kind());
    let exists = |p: &Path| fs::symlink_metadata(p).is_ok();
    let parent = live
        .parent()
        .ok_or("the wiki has no directory")?
        .to_path_buf();
    if exists(&new) {
        if exists(&live) {
            if exists(&old) {
                return Err("the live repository, the new one and the one set aside are all there: nothing was moved, and an operator must look".to_owned());
            }
            fs::rename(&live, &old)
                .map_err(|e| io("the live repository could not be set aside", e))?;
            sync_dir(&parent).map_err(|e| io("the move could not be made durable", e))?;
            if stop("aside") {
                return Err(stopped("aside"));
            }
        }
        fs::rename(&new, &live)
            .map_err(|e| io("the new repository could not be put in place", e))?;
        sync_dir(&parent).map_err(|e| io("the move could not be made durable", e))?;
        if stop("in-place") {
            return Err(stopped("in-place"));
        }
    } else if !exists(&live) {
        return Err("neither the live repository nor the new one is there".to_owned());
    } else {
        // The new directory is not there: either the swap's renames are done, or it was taken away. Only the live repository can say.
        evidence(&live).map_err(|found| {
            format!(
                "the new repository is not there, and the live one is not shown to be the one this removal built ({found}): nothing was moved, and an operator must look"
            )
        })?;
    }
    signer
        .commit_key_reset(wiki, key_act)
        .map_err(|e| format!("the key record's reset could not be put in place ({e})"))?;
    if stop("key") {
        return Err(stopped("key"));
    }
    if exists(&old) {
        fs::remove_dir_all(&old).map_err(|e| io("the old repository could not be deleted", e))?;
        sync_dir(&parent).map_err(|e| io("the deletion could not be made durable", e))?;
    }
    if stop("deleted") {
        return Err(stopped("deleted"));
    }
    Ok(Swapped { in_place: true })
}

/// Take away the new repository and the staged key record of a run that goes no further (before the store's rewrite).
///
/// # Errors
/// What could not be removed.
pub fn discard_build(layout: &RootLayout, signer: &Signer, wiki: &WikiId) -> Result<(), String> {
    let new = layout.rebuild_dir(wiki);
    match fs::remove_dir_all(&new) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(format!(
                "the new repository could not be removed ({})",
                e.kind()
            ));
        }
    }
    signer
        .discard_key_reset(wiki)
        .map(|_| ())
        .map_err(|e| format!("the staged key record could not be removed ({e})"))
}

#[cfg(test)]
mod tests;
