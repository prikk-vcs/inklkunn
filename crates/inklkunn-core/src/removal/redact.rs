//! **What a removal redacts in the store** (RFC 013 D-2, D-6): the cells the plan said hold removed text, with the removed text
//! taken out. A line that a removed revision added is replaced by [`REMOVED_TEXT`] where the cell is plain text; a removed summary or
//! name is replaced wherever it stands, compared without case. A cell of a proposal that is still open is **never** redacted (the plan
//! lists it, and refuses where it holds a removed text).

use inklkunn_store::{
    CellWas, ContentRedaction, REMOVED_TEXT, Redaction, RevisionContent, TextCell, message_digest,
};

use super::measure::RemovedLines;
use super::types::{CellHit, Inner};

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

/// `text` with every occurrence of `needle` (already folded: trimmed, lower case) replaced, found without regard to case.
pub fn replace_folded(text: &str, needle: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    // The folded text, each of its bytes with the original character it came from.
    let mut folded = String::with_capacity(text.len());
    let mut origin: Vec<(usize, usize)> = Vec::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        for lc in c.to_lowercase() {
            let before = folded.len();
            folded.push(lc);
            origin.extend(std::iter::repeat_n((at, end), folded.len() - before));
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut done = 0_usize;
    for (start, found) in folded.match_indices(needle) {
        let (Some(&(from, _)), Some(&(_, to))) =
            (origin.get(start), origin.get(start + found.len() - 1))
        else {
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

/// A text with the removed lines and strings taken out (`lines`: whether a line a removed revision added is replaced too).
fn scrub(text: &str, removed: &[RemovedLines], needles: &[String], lines: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let hit = lines && removed.iter().any(|r| r.has_line(body.trim()));
        if hit {
            out.push_str(REMOVED_TEXT);
            if line.ends_with('\n') {
                out.push('\n');
            }
        } else {
            out.push_str(line);
        }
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
                    file.text = Some(scrub(text, &inner.removed, &inner.needles, true));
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
            out.redactions.push(Redaction {
                table: cell.table,
                column: cell.column,
                key: cell.key.clone(),
                value: scrub(&cell.raw, &inner.removed, &inner.needles, !is_json(cell)),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
