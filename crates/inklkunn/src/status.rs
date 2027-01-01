//! `inklkunn [--dev-unconfined] status [--config FILE]`: the operator's view of the deployment (RFC 012 D-6; requirement OPS-6).
//!
//! **What it lists, for every wiki:** prikk's format as the repository's own marker says it (and as the store last recorded it),
//! the verification state, whether the wiki is flagged and why (in RECOVERY.md's words), whether its writes index is queued or
//! being built, and **whether its key records are present**. A wiki whose key store is missing says exactly that (plan refinement 4):
//! *the key records of wiki X are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet*.
//!
//! **What it reads, and how.** The store with a read-only connection, which writes nothing and migrates nothing. The repositories
//! **without a lease**: the one file it opens in each is prikk's format marker (`.prikk/FORMAT`), bounded; no prikk process is
//! started and no lock is taken, so it can run beside a server that is writing, and beside a backup. The key records by looking at
//! whether their files are there. The server's counters from `<data>/status.json` with their age (see [`mod@file`]): a file older than a
//! minute says that the server may not be running, and **no count is shown as current**.
//!
//! The words are English, the operator's, like the neighbouring commands'. Nothing here is a log line: it is what the operator asks to
//! be told, on their own terminal.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use inklkunn_store::backup::{WikiFact, read_facts_read_only};
use inklkunn_store::record::VerificationState;
use inklkunn_store::{RecoveryReason, RootLayout};

use crate::config::{self, Settings};
use crate::health::key_record_present;

pub(crate) mod file;

/// The usage line.
pub(crate) const USAGE: &str = "usage: inklkunn [--dev-unconfined] status [--config FILE]";

/// `status` as the command line runs it: parse, read the settings (the file, then the environment over it), report.
pub(crate) fn command(
    rest: &[&str],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let config_path = match rest {
        [] => None,
        ["--config", path] => Some(*path),
        _ => {
            let _ = writeln!(err, "inklkunn: status takes only --config FILE\n{USAGE}");
            return 2;
        }
    };
    let file = match config_path {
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
    match report(&settings, now, out) {
        Ok(()) => 0,
        Err(why) => {
            let _ = writeln!(err, "inklkunn: {why}");
            1
        }
    }
}

/// What prikk's format marker in a repository says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Marker {
    /// A format number.
    Number(String),
    /// The repository has no marker (or no repository is there).
    Absent,
    /// There is a file that is not a short run of digits, or could not be read.
    Unreadable,
}

/// The marker of the repository at `repo`: the file `.prikk/FORMAT`, read whole and bounded, nothing else of the repository, and
/// no lock.
pub(crate) fn marker_of(repo: &Path) -> Marker {
    let file = match std::fs::File::open(repo.join(".prikk").join("FORMAT")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Marker::Absent,
        Err(_) => return Marker::Unreadable,
    };
    let mut text = String::new();
    if file.take(16).read_to_string(&mut text).is_err() {
        return Marker::Unreadable;
    }
    let digits = text.trim();
    if !digits.is_empty() && digits.len() <= 9 && digits.bytes().all(|b| b.is_ascii_digit()) {
        Marker::Number(digits.to_owned())
    } else {
        Marker::Unreadable
    }
}

/// The reason a wiki is flagged, in RECOVERY.md's words, from the word the store keeps.
fn flag_words(reason: &str) -> &'static str {
    match RecoveryReason::parse(reason) {
        Some(RecoveryReason::Queued) => "a change was committed and not sealed (a patch is queued)",
        Some(RecoveryReason::SealedUnconfirmed) => {
            "a change was sealed and the seal could not be confirmed"
        }
        Some(RecoveryReason::WorktreeDirty) => "the worktree holds uncommitted changes",
        Some(RecoveryReason::Interrupted) => {
            "an earlier act never ended, or the format marker is damaged"
        }
        None => "a reason this build does not know",
    }
}

/// The operator's sentence for a wiki whose key records are missing (RFC 012 D-6), word for word.
pub(crate) fn keys_missing_sentence(slug: &str) -> String {
    format!(
        "the key records of wiki {slug} are missing: {}",
        inklkunn_web::logline::vocabulary::sentence::KEYS_MISSING_ACTION
    )
}

/// Write the report of the deployment `settings` names, at `now`.
pub(crate) fn report(settings: &Settings, now: i64, out: &mut dyn Write) -> Result<(), String> {
    // A restore that was killed leaves `.restoring/`, and the store may be in it, not in the data directory: say what every other
    // command says, and read nothing else (the check only looks at the directory; it removes nothing).
    if let Some(sentence) = crate::restore::unfinished_sentence(&settings.data_dir) {
        return Err(sentence);
    }
    let facts = read_facts_read_only(&settings.store_path()).map_err(|e| {
        format!(
            "the store at {} could not be read: {e}",
            settings.store_path().display()
        )
    })?;
    let write = |out: &mut dyn Write, line: String| {
        writeln!(out, "{line}")
            .map_err(|e| format!("the report could not be written ({})", e.kind()))
    };
    write(
        out,
        format!(
            "inklkunn status: {} wiki(s); the store's schema is version {}",
            facts.wikis.len(),
            facts.schema_version
        ),
    )?;
    // A removal that finished, or an account deletion, leaves the store due for compaction until `inklkunn compact` has run (RFC 013 D-10).
    if let Some((since, by)) = crate::remove::compact::due(settings) {
        write(
            out,
            format!(
                "store: {}",
                crate::remove::compact::due_sentence(since, &by)
            ),
        )?;
    }
    // The server's counters, with their age.
    let building = server_section(settings, now, out)?;
    let layout = RootLayout::new(settings.wikis_root());
    for wiki in &facts.wikis {
        wiki_section(settings, &layout, wiki, building.as_ref(), out)?;
    }
    Ok(())
}

/// The ids of the wikis the running server has queued for its writes index, when its status file is current; `None` when it is not
/// (nothing is known of the queue then).
type Building = Vec<String>;

/// Say what the status file says, as current or not, and return the queue when it is current.
fn server_section(
    settings: &Settings,
    now: i64,
    out: &mut dyn Write,
) -> Result<Option<Building>, String> {
    let said = |e: std::io::Error| format!("the report could not be written ({})", e.kind());
    match file::read(&settings.data_dir) {
        Ok(None) => {
            writeln!(
                out,
                "server: no counters. The server is not running, or has not written its status file yet ({}).",
                file::FILE
            )
            .map_err(said)?;
            Ok(None)
        }
        Err(why) => {
            let what = match why {
                file::Unreadable::Io => "could not be read",
                file::Unreadable::TooLarge => "is larger than a status file is",
                file::Unreadable::NotAStatusFile => "is not a status file of this version",
            };
            writeln!(
                out,
                "server: no counters. The status file ({}) {what}; no count is shown as current.",
                file::FILE
            )
            .map_err(said)?;
            Ok(None)
        }
        Ok(Some(snapshot)) => match file::age(&snapshot, now) {
            file::Age::Stale(seconds) => {
                writeln!(
                    out,
                    "server: no counters shown as current. The status file was written {seconds} s ago, which is more than {} s: the server may not be running.",
                    file::STALE_AFTER_SECS
                )
                .map_err(said)?;
                Ok(None)
            }
            file::Age::Current(seconds) => {
                let c = &snapshot.counters;
                writeln!(
                    out,
                    "server: counters written {seconds} s ago by process {}",
                    snapshot.pid
                )
                .map_err(said)?;
                writeln!(
                    out,
                    "  admissions {}; refusals: busy {}, too large {}; acceptances {}; builder queue {}; prikk calls {}",
                    c.admissions,
                    c.refusals.busy,
                    c.refusals.too_large,
                    c.acceptances,
                    c.builder_queue,
                    c.prikk_calls
                )
                .map_err(said)?;
                Ok(Some(snapshot.building))
            }
        },
    }
}

/// One wiki's lines.
fn wiki_section(
    settings: &Settings,
    layout: &RootLayout,
    wiki: &WikiFact,
    building: Option<&Building>,
    out: &mut dyn Write,
) -> Result<(), String> {
    let said = |e: std::io::Error| format!("the report could not be written ({})", e.kind());
    writeln!(out, "wiki {} ({})", wiki.slug, wiki.id).map_err(said)?;
    // The format: the repository's own marker, and what the store last recorded of it.
    let marker = match marker_of(&layout.repo_dir(&wiki.id)) {
        Marker::Number(n) => format!("{n} (the repository's marker)"),
        Marker::Absent => "no marker found in the repository (is the repository there?)".to_owned(),
        Marker::Unreadable => "the repository's marker is not a format number".to_owned(),
    };
    let recorded = wiki
        .format
        .as_deref()
        .map_or("none recorded".to_owned(), |f| format!("recorded {f}"));
    writeln!(out, "  prikk format: {marker}; {recorded}").map_err(said)?;
    writeln!(out, "  verification: {}", wiki.verification).map_err(said)?;
    // Flagged, and why.
    let failed = wiki.verification == VerificationState::Failed.as_str();
    let flagged = match (&wiki.recovery_flag, failed) {
        (Some(reason), _) => format!(
            "yes: needs recovery: {}; `inklkunn wiki recover {} --plan` says what it would do (docs/RECOVERY.md)",
            flag_words(reason),
            wiki.slug
        ),
        (None, true) => format!(
            "yes: the last check failed; `inklkunn wiki recover {} --plan` and docs/RECOVERY.md say what to do",
            wiki.slug
        ),
        (None, false) => "no".to_owned(),
    };
    writeln!(out, "  flagged: {flagged}").map_err(said)?;
    // A permanent removal's marker (RFC 013 D-11): the wiki takes no change until it is finished.
    match inklkunn_core::removal::swap::read_marker(layout, &wiki.id) {
        Ok(None) => {}
        Ok(Some(marker)) => writeln!(
            out,
            "  removal: under maintenance since {} (removal {}); `inklkunn wiki remove {} --finish` completes it, `--abandon` ends one the store was not rewritten for",
            crate::backup::archive::utc(marker.since),
            marker.act,
            wiki.slug
        )
        .map_err(said)?,
        Err(why) => writeln!(
            out,
            "  removal: a removal's marker stands and cannot be read ({why}); the wiki is left alone"
        )
        .map_err(said)?,
    }
    // The writes index: only the running server knows its queue.
    let index = match building {
        None => "not known (no current counters)",
        Some(ids) if ids.iter().any(|id| id == wiki.id.as_str()) => {
            "queued or being built in the background"
        }
        Some(_) => "nothing queued",
    };
    writeln!(out, "  writes index: {index}").map_err(said)?;
    // The keys.
    if key_record_present(&settings.key_dir, &wiki.id) {
        writeln!(out, "  key records: present").map_err(said)?;
    } else {
        writeln!(
            out,
            "  key records: MISSING. {}",
            keys_missing_sentence(&wiki.slug)
        )
        .map_err(said)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
