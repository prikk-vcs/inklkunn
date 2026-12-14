//! **What a removal redacts in the store** (RFC 013 D-2, D-6): the cells the plan said hold removed text, with the removed text
//! taken out.
//!
//! - **The cells of the items an act hides are redacted whole** for each part it hid (RM-H1): a comment's body, a revision's pages,
//!   the summary of a proposal whose latest revision's summary is hidden.
//! - **A line that a removed revision added** is replaced by [`REMOVED_TEXT`] where the cell is plain text, read as the measure reads
//!   it (normal form, line ends, white space, case).
//! - **A removed summary or name is replaced only where it stands by structure**: in a stored copy of a message, whose summary line
//!   and trailers are the message's own. In free text it is *listed* and never replaced (RM-H2): a name is not a substring to splice
//!   out of someone else's words. A cell of a proposal that is still open is **never** redacted (the plan lists it, and refuses where
//!   it holds a removed text).

use inklkunn_store::{
    CellWas, ContentRedaction, REMOVED_TEXT, Redaction, RevisionContent, TextCell, message_digest,
};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

use super::measure::{RemovedLines, is_ignorable, mentions_in};
use super::types::{CellHit, Inner};

/// The columns that hold a copy of a message: a summary line and trailers, where a removed summary or name stands by structure.
pub const MESSAGE_COPIES: &[(&str, &str)] = &[
    ("intents", "message"),
    ("rebuild_blocks", "message"),
    ("system_acts", "message"),
];

/// Every cell a removal redacts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Redacted {
    /// The cells of plain columns.
    pub redactions: Vec<Redaction>,
    /// The drafts and revisions of proposals.
    pub contents: Vec<ContentRedaction>,
    /// Each cell redacted, with its digest as the plan read it: what the store's transaction checks with SQL alone (RM-H9).
    pub was: Vec<CellWas>,
}

/// `text` with every place `needle` (already folded) stands in it, read as the measure reads it, replaced. Whole words where the
/// needle's edges are of a script with spaces; the rest of the text is kept as it was.
pub fn replace_folded(text: &str, needle: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    // The text as the measure reads it, each of its bytes with the span of the text it came from.
    let mut folded = String::with_capacity(text.len());
    let mut origin: Vec<(usize, usize)> = Vec::with_capacity(text.len());
    let mut cluster: Option<(usize, usize, String)> = None;
    let mut space: Option<(usize, usize)> = None;
    let flush = |cluster: &mut Option<(usize, usize, String)>,
                 folded: &mut String,
                 origin: &mut Vec<(usize, usize)>| {
        if let Some((from, to, raw)) = cluster.take() {
            for c in raw.nfc().flat_map(char::to_lowercase) {
                let before = folded.len();
                folded.push(c);
                origin.extend(std::iter::repeat_n((from, to), folded.len() - before));
            }
        }
    };
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        if is_ignorable(c) {
            continue;
        }
        if c.is_whitespace() {
            flush(&mut cluster, &mut folded, &mut origin);
            space = Some(space.map_or((at, end), |(from, _)| (from, end)));
        } else if canonical_combining_class(c) != 0
            && let Some((_, to, raw)) = &mut cluster
        {
            raw.push(c);
            *to = end;
        } else {
            flush(&mut cluster, &mut folded, &mut origin);
            if let Some(span) = space.take()
                && !folded.is_empty()
            {
                folded.push(' ');
                origin.push(span);
            }
            cluster = Some((at, end, c.to_string()));
        }
    }
    flush(&mut cluster, &mut folded, &mut origin);
    let mut out = String::with_capacity(text.len());
    let mut done = 0_usize;
    for (start, end) in mentions_in(&folded, needle) {
        let (Some(&(from, _)), Some(&(_, to))) = (origin.get(start), origin.get(end - 1)) else {
            continue;
        };
        if from < done {
            continue;
        }
        out.push_str(&text[done..from]);
        out.push_str(REMOVED_TEXT);
        done = to;
    }
    out.push_str(&text[done..]);
    out
}

/// A text with the removed lines (and, where `needles` are given, the removed summaries and names) taken out. `lines`: whether a line
/// a removed revision added is replaced too. Lines end at `\n`, `\r\n` and a lone `\r`, and are compared as the measure reads them.
fn scrub(text: &str, removed: &[RemovedLines], needles: &[String], lines: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
        let (body, after) = rest.split_at(end);
        let ending = if after.starts_with("\r\n") {
            "\r\n"
        } else {
            after.get(..1).unwrap_or("")
        };
        if lines && removed.iter().any(|r| r.has_line(body)) {
            out.push_str(REMOVED_TEXT);
        } else {
            out.push_str(body);
        }
        out.push_str(ending);
        rest = after.get(ending.len()..).unwrap_or("");
    }
    needles.iter().fold(out, |t, n| replace_folded(&t, n))
}

/// Is the column one that holds JSON?
fn is_json(cell: &TextCell) -> bool {
    matches!(
        (cell.table, cell.column),
        ("proposals", "sources") | ("proposal_comments", "anchor") | ("proposal_overlaps", "texts")
    )
}

/// The digest of what a revision's content is now: its files and renames, as a change.
pub fn content_digest(content: &RevisionContent) -> String {
    use inklkunn_signer::{PreparedChange, PreparedFile};
    PreparedChange {
        files: content
            .files
            .iter()
            .map(|f| PreparedFile {
                path: std::path::PathBuf::from(&f.path),
                content: f.text.as_ref().map(|t| t.clone().into_bytes()),
            })
            .collect(),
        renames: content
            .renames
            .iter()
            .map(|r| {
                (
                    std::path::PathBuf::from(&r.from),
                    std::path::PathBuf::from(&r.to),
                )
            })
            .collect(),
        message: String::new(),
    }
    .digest()
    .to_hex()
}

/// The redactions of every cell the plan marks redacted.
pub fn redact(inner: &Inner, hits: &[CellHit], unsealed: &[(String, String, u32)]) -> Redacted {
    let mut out = Redacted::default();
    for hit in hits.iter().filter(|h| h.redacted) {
        let Some(cell) = inner
            .cells
            .iter()
            .find(|c| c.table == hit.table && c.column == hit.column && c.key == hit.key)
        else {
            continue;
        };
        out.was.push(CellWas {
            table: cell.table,
            column: cell.column,
            key: cell.key.clone(),
            digest: message_digest(&cell.raw),
        });
        if matches!(cell.table, "proposal_drafts" | "proposal_revisions") {
            let Ok(mut content) = serde_json::from_str::<RevisionContent>(&cell.raw) else {
                continue;
            };
            for file in &mut content.files {
                if let Some(text) = &file.text {
                    file.text = Some(if hit.whole {
                        REMOVED_TEXT.to_owned()
                    } else {
                        scrub(text, &inner.removed, &[], true)
                    });
                }
            }
            // An acceptance that sealed nothing keeps no digest of the text it was to seal (RM-G4): the digest of what the content
            // is now.
            if let Some(revision) = cell.key.get(1).and_then(|n| n.parse::<u32>().ok()) {
                let proposal = cell.proposal.clone().unwrap_or_default();
                for (id, p, r) in unsealed {
                    if *p == proposal && *r == revision {
                        out.redactions.push(Redaction {
                            table: "acceptances",
                            column: "digest",
                            key: vec![id.clone()],
                            value: content_digest(&content),
                        });
                    }
                }
            }
            out.contents.push(ContentRedaction {
                proposal: cell.proposal.clone().unwrap_or_default(),
                revision: cell.key.get(1).and_then(|n| n.parse().ok()),
                content,
            });
        } else {
            // A removed summary or name goes only where it stands by structure: in the copy of a message.
            let structured = MESSAGE_COPIES.contains(&(cell.table, cell.column));
            let value = if hit.whole {
                REMOVED_TEXT.to_owned()
            } else {
                scrub(
                    &cell.raw,
                    &inner.removed,
                    if structured { &inner.needles } else { &[] },
                    !is_json(cell),
                )
            };
            out.redactions.push(Redaction {
                table: cell.table,
                column: cell.column,
                key: cell.key.clone(),
                value,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
