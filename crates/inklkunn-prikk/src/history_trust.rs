//! prikk 0.66.0's rule on history that a removed maintainer key signed (ledger PK-59; maintenance P66), and the prikk
//! that still writes such a wiki.
//!
//! **Transitional, deleted by 0.8.0's floor move (P-3).** inklkunn 0.7.0 retires a key the way prikk before 0.61.0 needs:
//! `trust maintainer remove`. prikk 0.66.0 and later write nothing on history such a key signed, so a wiki that retired
//! a key takes no change on them. 0.8.0 converts every such wiki with prikk's own retirement and moves the floor; this
//! module, its one bound and everything that names it go then.

use std::io::Read;
use std::path::Path;

use crate::format::{Version, first_reader};

/// The first prikk whose writers refuse to build on history that a maintainer key **removed** from the repository's trust
/// signed (`seal`, `branch create --from`, and prikk's other writers that build on history; measured on the published
/// 0.66.0, P66-0). A wiki that retired a key the way inklkunn 0.7.0 retires one takes no change on it. **Transitional,
/// deleted by 0.8.0's floor move (P-3).**
pub const REFUSES_REMOVED_KEY_HISTORY: Version = (0, 66, 0);

/// Does `running` (prikk's version; `None` when it could not be read) refuse to write on history a removed key signed?
/// **A version that could not be read is taken to refuse**: it is never assumed old.
pub fn refuses_removed_key_history(running: Option<Version>) -> bool {
    running.is_none_or(|v| v >= REFUSES_REMOVED_KEY_HISTORY)
}

/// The prikk versions that write a wiki whose repository is in `format` and whose history a removed key signed: from the
/// first prikk that reads the format to the last minor before [`REFUSES_REMOVED_KEY_HISTORY`], as `(first, (major,
/// minor))`. `None` when the format is not known, or when no prikk before the bound reads it. Formats 6 and 7 are read
/// by the floor; every later one by the first reader the one table names ([`first_reader`]).
pub fn writing_range(format: Option<u64>) -> Option<(Version, (u64, u64))> {
    let first = match format? {
        6 | 7 => crate::driver::FLOOR,
        other => first_reader(other)?,
    };
    let (major, minor, _) = REFUSES_REMOVED_KEY_HISTORY;
    let last = (major, minor.checked_sub(1)?);
    (first < REFUSES_REMOVED_KEY_HISTORY).then_some((first, last))
}

/// The prikk that writes such a wiki, in words: `prikk 0.54.0 to 0.65.x` for a wiki made on the floor (format 7),
/// `prikk 0.63.0 to 0.65.x` for one in format 10. Where the format is not known no range is guessed, and the sentence
/// says so.
pub fn writing_prikk(format: Option<u64>) -> String {
    let (bound_major, bound_minor, bound_patch) = REFUSES_REMOVED_KEY_HISTORY;
    match writing_range(format) {
        Some(((a, b, c), (major, minor))) => format!("prikk {a}.{b}.{c} to {major}.{minor}.x"),
        None => format!(
            "a prikk below {bound_major}.{bound_minor}.{bound_patch} that opens this wiki's repository (its format marker, `.prikk/FORMAT`, names no format this build knows, so no range is named)"
        ),
    }
}

/// Why **no prikk writes** a wiki in `format` whose history a removed key signed (P69-4), when that is so: the format is read only
/// from a prikk at or above [`REFUSES_REMOVED_KEY_HISTORY`] (format 11: prikk 0.69.0), and every such prikk refuses to write on
/// that history, so there is no range to name and none to run. `None` for a format with a range ([`writing_prikk`]) and for one
/// this build does not know (no claim is made of it). The words name both versions, and are a clause, not a sentence.
pub fn no_prikk_writes(format: Option<u64>) -> Option<String> {
    let format = format?;
    let (a, b, c) = first_reader(format).filter(|first| *first >= REFUSES_REMOVED_KEY_HISTORY)?;
    let (major, minor, patch) = REFUSES_REMOVED_KEY_HISTORY;
    Some(format!(
        "no prikk writes this wiki: its repository is in format {format}, which prikk reads only from {a}.{b}.{c} on, and every prikk from {major}.{minor}.{patch} on refuses to write on history a removed key signed"
    ))
}

/// The format number in `repo`'s marker, `.prikk/FORMAT`, read whole and bounded, as the operator's commands read it: a
/// short run of decimal digits, or `None`. Nothing else of the repository is read, and no lock is taken.
pub fn format_of(repo: &Path) -> Option<u64> {
    let mut text = String::new();
    std::fs::File::open(repo.join(".prikk").join("FORMAT"))
        .ok()?
        .take(16)
        .read_to_string(&mut text)
        .ok()?;
    let digits = text.trim();
    if digits.is_empty() || digits.len() > 9 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests;
