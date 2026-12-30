//! What prikk's `error: unsupported format version: N` means (maintenance M11, M17).
//!
//! The sentence is prikk's whole answer when it cannot open a repository by the number in `.prikk/FORMAT`. Two things
//! can be behind it, and only one of them is a case for the operator's mismatch:
//!
//! * **A mismatch**: the running prikk is *known* not to read format N, because it is older than the first prikk that
//!   does. The repository was made by a newer prikk and nothing else is implied.
//! * **A damaged or unknown marker**: anything else. A prikk that reads N and still says so is looking at a marker that
//!   is not what the repository was made with (`8` written without its newline was measured on 0.57.0, which reads
//!   format 8); a number no table here knows (`99`, say) is a marker this build cannot judge. Nothing in the repository can be
//!   called sound then.
//!
//! The driver and the signer ask the same classifier with the same conditions, so a surface cannot be told one thing by
//! one and another by the other.

use crate::storage::{unreadable_format_marker, unsupported_format_version};

/// A prikk version, `(major, minor, patch)`.
pub type Version = (u64, u64, u64);

/// The first prikk that reads each format whose first reader is known: **the one table**. Format 8 (a repository made
/// under prikk 0.57.0) is read from 0.57.0 on; prikk 0.55.0 and 0.56.0 refuse it. Format 9 (a repository made under
/// prikk 0.61.0, which makes every new one in it) is read from 0.61.0 on; prikk 0.54.0 to 0.60.0 refuse it with
/// `unsupported format version: 9`, which is the operator's mismatch (W-2). Format 10 (prikk 0.63.0's, which makes
/// every new repository in it unless asked an earlier one) is read from 0.63.0 on; 0.62.0 refuses it with
/// `unsupported format version: 10` (M0-7, ledger PK-55). Format 11 (prikk 0.69.0's, **only by `format upgrade --to 11`**: `init` still makes 10 and refuses `--repository-format 11`) is read from 0.69.0 on; 0.68.0 refuses it with `unsupported format version: 11` (P69-2, ledger PK-63). Format 12 (prikk 0.72.0's, **only by `format upgrade --to 12`**; 0.71.0 refuses it with `unsupported format version: 12`, the `unsupported-repository-format` id) is read from 0.72.0 on (P72-2, ledger PK-67). A format that is not listed is one this
/// build knows nothing about, and a refusal of it is never taken for a mismatch. **A row is added when a prikk that
/// reads the format has been released and measured**, never for a format that is only planned.
const FIRST_READER: &[(u64, Version)] = &[
    (8, (0, 57, 0)),
    (9, (0, 61, 0)),
    (10, (0, 63, 0)),
    (11, (0, 69, 0)),
    (12, (0, 72, 0)),
];

/// The first prikk whose plain `log` is **not** the list of positions (ledger PK-68): from 0.73.0 on, plain `prikk log` lists the
/// history under `log-report-v2` (no position fields), and `prikk log --positions` lists what `log` listed up to 0.72.0, under
/// `log-report-v1`, byte for byte. inklkunn reads the positions (the state map, the recovery windows, acceptance's tip), so from this
/// version on every `log` call it makes carries `--positions` ([`crate::log_arguments`]). **Transitional:** the branch for a prikk
/// below this version goes when the floor reaches it (the 0.8.0 list, beside the floor move).
pub const FIRST_POSITIONS: Version = (0, 73, 0);

/// The first prikk that reads `format`, when the table knows it.
pub fn first_reader(format: u64) -> Option<Version> {
    FIRST_READER
        .iter()
        .find(|(f, _)| *f == format)
        .map(|(_, v)| *v)
}

/// What an `unsupported format version: N` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatError {
    /// The running prikk is known not to read format `format`: an operator's mismatch, not damage.
    Mismatch {
        /// The format prikk named.
        format: u64,
    },
    /// The format marker is damaged or unknown: the running prikk should read `format` or cannot be shown to refuse
    /// it, or prikk could not read the marker as a number at all. The repository is flagged and nothing is called
    /// intact.
    Marker {
        /// The format prikk named; `None` for prikk's own integrity error about a marker that is not a format number
        /// (`8\r\n`, ` 8\n`, `x\n`, an empty file; M20).
        format: Option<u64>,
    },
}

/// Whether a failed run of prikk is its `unsupported format version: N` or its integrity error for a marker that is not
/// a format number ([`unreadable_format_marker`]), and what that is.
///
/// The conditions are the same for every caller: the exit code is 1, and `stderr` is, whole, prikk's sentence with a
/// decimal number of at most nine digits and no leading zero ([`unsupported_format_version`]), or one of the marker
/// sentences ([`unreadable_format_marker`]) whole. **A `refusal-v1` document on stdout** (prikk 0.60.0 prints one for
/// every refusing command with a JSON form, the marker's refusals included, always beside the same prose on stderr) **is
/// read, and must agree**: its `message` is, whole, the sentence stderr holds (prikk's own `message` is the prose
/// without `error: `). **The document's `refusal` id is not looked at.** prikk 0.60.0 gives `refused` for `unsupported
/// format version` and the killed `init`, and `damaged-repository` for the integrity errors, but the id set is prikk's
/// and open: an id a later prikk has not used before, on a document whose `message` is the sentence, must not turn a
/// damaged marker into an ordinary refusal (which would drop the flag). The sentence classifies; a document whose
/// `message` says something else, whatever its id, is a refusal about the thing asked and is not this.
/// A document that is not JSON, that is of another schema, or whose shape is not a refusal's, is not a refusal report and
/// decides nothing (the sentence stands, as it did on every prikk before 0.60.0). `prikk` is the running prikk's
/// version when it is known; **an unknown version is never read as one that refuses**. The integrity error is a damaged
/// marker on every prikk: it names no format that another could read.
pub fn classify_format_error(
    code: Option<i32>,
    stdout: &[u8],
    stderr: &str,
    prikk: Option<Version>,
) -> Option<FormatError> {
    if code != Some(1) || !refusal_document_agrees(stdout, stderr) {
        return None;
    }
    let Some(format) = unsupported_format_version(stderr) else {
        return unreadable_format_marker(stderr).then_some(FormatError::Marker { format: None });
    };
    let refuses = match (prikk, first_reader(format)) {
        (Some(running), Some(first)) => running < first,
        _ => false,
    };
    Some(if refuses {
        FormatError::Mismatch { format }
    } else {
        FormatError::Marker {
            format: Some(format),
        }
    })
}

/// Is `stdout` free of a `refusal-v1` report that says something other than `stderr` does? No report: yes. A report
/// with no message (or an empty one): that part is not held against it, stderr is all there is to read. A report whose
/// `message` is `stderr`'s sentence, whole and without its `error: ` prefix: yes, **whatever its id** (the id is prikk's
/// open set and decides nothing). Any other report: no.
fn refusal_document_agrees(stdout: &[u8], stderr: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Head {
        schema_version: String,
        #[serde(default)]
        message: Option<String>,
    }
    let Ok(head) = serde_json::from_slice::<Head>(stdout) else {
        return true;
    };
    if head.schema_version != "refusal-v1" {
        return true;
    }
    let said = stderr.trim();
    let said = said.strip_prefix("error:").map_or(said, str::trim);
    head.message
        .as_deref()
        .map(str::trim)
        .is_none_or(|m| m.is_empty() || m == said)
}

/// What an operator is told of a repository a prikk that is known not to read it was asked to open. It names the
/// version prikk gave and the first prikk that reads it.
pub fn unsupported_format_sentence(format: u64) -> String {
    let first = match first_reader(format) {
        Some((major, minor, patch)) => {
            format!(" (prikk {major}.{minor}.{patch} is the first that does)")
        }
        None => String::new(),
    };
    format!(
        "it is format {format}, which this prikk does not read{first}; run the prikk that made it, or restore the wiki from a backup made before"
    )
}

/// What an operator is told of a format marker that is damaged or unknown. It names the version prikk gave, and claims
/// nothing about the rest of the repository.
pub fn format_marker_sentence(format: u64) -> String {
    format!(
        "prikk says the repository is format {format} and will not open it, but this prikk is not known to refuse that format: the format marker (`.prikk/FORMAT`) may be damaged, or may be one this build does not know; compare it with a backup, and do not take the rest of the repository to be intact"
    )
}

/// What an operator is told of a format marker prikk could not read as a number (M20), or from 0.59.0 says is lost
/// (M69: absent, empty, or what a killed `init` leaves). It says what prikk said, names the file, and claims nothing
/// about the rest of the repository; the marker's text is not repeated (it is the repository's file).
pub fn unreadable_marker_sentence() -> String {
    "prikk says the format marker (`.prikk/FORMAT`) holds something that is not a format number it reads, or is lost, and will not open the repository: the marker is damaged (a stray character, an empty file) or gone; compare it with a backup, and do not take the rest of the repository to be intact".to_owned()
}

/// What an operator is told of a damaged or unknown marker, by what prikk named (`None`: no number).
pub fn marker_sentence(format: Option<u64>) -> String {
    match format {
        Some(format) => format_marker_sentence(format),
        None => unreadable_marker_sentence(),
    }
}

#[cfg(test)]
mod tests;
