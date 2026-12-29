//! **What a removal redacts in the store** (RFC 013 D-2, D-6): the cells the plan said hold removed text, with the removed text
//! taken out.
//!
//! - **The cells of the items an act hides are redacted whole** for each part it hid (RM-H1): a comment's body, a revision's pages,
//!   the summary of a proposal whose latest revision's summary is hidden.
//! - **A cell that holds JSON** (a proposal's sources, a comment's anchor, an overlap's texts) is read as the shape the store writes
//!   it in, and the texts in it are redacted as plain cells are (RM-I1); a cell that cannot be read so is **refused by the plan**,
//!   never counted as redacted. An anchor's page and block id are no one's words and stay; its quote goes with its comment's body.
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
use unicode_normalization::char::{canonical_combining_class, compose};

use super::measure::{Probe, RemovedLines, is_ignorable, is_line_end, mentions_in};
use super::types::{CellHit, Inner};

/// The columns that hold a copy of a message: a summary line and trailers, where a removed summary or name stands by structure.
pub const MESSAGE_COPIES: &[(&str, &str)] = &[
    ("intents", "message"),
    ("rebuild_blocks", "message"),
    ("system_acts", "message"),
];

/// What a stored copy of a message becomes under a removal (RM-R2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyAfter {
    /// Nothing of the removal is in it, or the removal does not reach it: the copy is as it was.
    Same,
    /// The copy as the rebuild would seal it: by structure, and only what the removal takes out of **this** change.
    Taken(String),
    /// The copy cannot be read as a message, or says nothing to rebuild it from.
    Unreadable,
}

/// **A stored copy of a message, changed only by structure and only for the change it is of** (RM-R2). The copy is read as the message it is
/// and made again as the rebuild makes a change's message, by **the same builder** ([`super::rebuilt::Removal::of_message`], RM-S2: the
/// quoted summary of a rollback goes here as it goes there) and the same function ([`crate::message::Message::rebuilt`]): the summary goes
/// where **this** change's own is removed, the author where the reader masks it (RM-S3: **proposal-wide**, so a failed attempt of another
/// revision of the proposal loses the name the accepted one does), and a deleted account's name or an imported author's goes where the copy
/// names that account by id or carries that name. A copy of **another** change's message is not changed for a summary or a hidden author,
/// whatever words it holds: it is listed. Never a splice of a word in a text: a name that is a word of a summary (*Rose*, in *Fix the Rose
/// garden*) stays where it is a word.
///
/// **A copy is changed when its rebuilt content differs** (RM-S1): the actors, the summary and the source, with `Base:` and `Rebuilt-From:`
/// left out of the comparison, and not when its `Removed:` set grows, which for a second name removal it does not (a copy that already says
/// `Removed: name` still names the second person).
///
/// **For a copy of no change** (a failed attempt of a proposal that sealed nothing) `Rebuilt-From:` names the copy's own `Base:`: a statement
/// about the text, which no reader takes as the event (recovery reads a copy only for an unfinished act, and attribution uses
/// `of_change`). The other way, taking the whole copy out, would make every later deletion in that wiki refuse with `UnreadableCopy` (RM-S4).
///
/// A copy the rewrite replaces with the rebuilt message (`cell.replaced`) is the rebuilt message's: it is not read here.
pub fn copy_after(
    cell: &TextCell,
    removal: &super::rebuilt::Removal,
    quoted: &[String],
) -> CopyAfter {
    use inklkunn_signer::message::BlockId;
    let Ok(message) = crate::message::Message::parse(&cell.raw) else {
        return CopyAfter::Unreadable;
    };
    let of = cell.of_change.as_deref();
    let author = of.is_some_and(|b| removal.author_changes.contains(b))
        || cell
            .of_proposal
            .as_deref()
            .is_some_and(|p| removal.author_proposals.contains(p));
    let by = removal.of_message(
        &message,
        quoted,
        false,
        of.is_some_and(|b| removal.summary.contains(b)),
        author,
    );
    // What the copy is rebuilt *from*: the block it already was rebuilt from, the change it is of, or the block it names as its base.
    let from = message
        .rebuilt_from()
        .cloned()
        .or_else(|| of.and_then(|b| BlockId::new(b).ok()))
        .or_else(|| message.base().cloned());
    let Some(from) = from else {
        // A copy that no block can be said to be of: a failed attempt of a proposal that sealed nothing, naming what is removed, cannot be
        // rebuilt, and is said so; one that holds nothing of it is as it was.
        return if names_what_is_removed(&message, removal) {
            CopyAfter::Unreadable
        } else {
            CopyAfter::Same
        };
    };
    match message.rebuilt(&by, from, message.base().cloned()) {
        Ok(out) if rebuilt_content(&out) != rebuilt_content(&message) => {
            CopyAfter::Taken(out.to_text())
        }
        Ok(_) => CopyAfter::Same,
        Err(_) => CopyAfter::Unreadable,
    }
}

/// A message's text without the two trailer lines a rebuild writes whatever it takes out (`Base:`, `Rebuilt-From:`): what a removal
/// changes of a message is the rest.
///
/// Only the **trailer block** is filtered (RM-U1): the summary is the first line and is kept as it is, so a person's summary that reads
/// `Base: fix` (which `Summary::new` accepts) is compared like any other, not dropped from both sides.
fn rebuilt_content(message: &crate::message::Message) -> String {
    let text = message.to_text();
    // The text is `summary`, an empty line, then the trailers (`Message::to_text`); the summary has no line break.
    let Some((summary, trailers)) = text.split_once("\n\n") else {
        return text;
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(summary);
    out.push_str("\n\n");
    out.extend(
        trailers
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("Base: ") && !line.starts_with("Rebuilt-From: ")),
    );
    out
}

/// Does the message name the deleted account by id, or carry the imported name?
fn names_what_is_removed(
    message: &crate::message::Message,
    removal: &super::rebuilt::Removal,
) -> bool {
    removal
        .deleted
        .as_ref()
        .is_some_and(|id| super::selection::names_account(message, id))
        || removal
            .imported_name
            .as_ref()
            .is_some_and(|n| super::selection::carries_imported_name(message, n))
}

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

/// `text` with every place `needle` (already folded: [`super::measure::fold_name`]) stands in it, read as the measure reads it,
/// replaced. Whole words where the needle's edges are of a script with spaces; the rest of the text is kept as it was.
///
/// The text is composed **as the fold composes it** (RM-I13): in compatibility form, across a cluster of a letter and the marks that
/// attach to it or compose with it (a Hangul syllable written as its jamo is one cluster), so that what the fold finds is what is
/// replaced.
pub fn replace_folded(text: &str, needle: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    // The text as the measure reads it, each of its bytes with the span of the text it came from.
    let mut folded = String::with_capacity(text.len());
    let mut origin: Vec<(usize, usize)> = Vec::with_capacity(text.len());
    let mut cluster: Option<(usize, usize, String, char)> = None;
    let mut space: Option<(usize, usize)> = None;
    let flush = |cluster: &mut Option<(usize, usize, String, char)>,
                 space: &mut Option<(usize, usize)>,
                 folded: &mut String,
                 origin: &mut Vec<(usize, usize)>| {
        let Some((from, to, raw, _)) = cluster.take() else {
            return;
        };
        for c in raw.nfkc() {
            if c.is_whitespace() {
                *space = Some(space.map_or((from, to), |(f, _)| (f, to)));
                continue;
            }
            if let Some(span) = space.take()
                && !folded.is_empty()
            {
                folded.push(' ');
                origin.push(span);
            }
            for lower in c.to_lowercase() {
                let before = folded.len();
                folded.push(lower);
                origin.extend(std::iter::repeat_n((from, to), folded.len() - before));
            }
        }
    };
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        if is_ignorable(c) {
            continue;
        }
        // What the cluster has composed to so far is what the next character composes with: a Hangul syllable written as its jamo
        // is (leading + vowel) and then (that + trailing), and the second step needs the first one's result.
        let joined = cluster.as_ref().and_then(|(_, _, _, last)| {
            if canonical_combining_class(c) != 0 {
                Some(*last)
            } else {
                compose(*last, c)
            }
        });
        if let Some(next) = joined
            && let Some((_, to, raw, last)) = &mut cluster
        {
            raw.push(c);
            *to = end;
            *last = next;
        } else {
            flush(&mut cluster, &mut space, &mut folded, &mut origin);
            cluster = Some((at, end, c.to_string(), c));
        }
    }
    flush(&mut cluster, &mut space, &mut folded, &mut origin);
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
/// a removed revision added is replaced too. Lines end at every line end the measure knows ([`is_line_end`]; `\r\n` is one), and are
/// compared as the measure reads them.
fn scrub(text: &str, removed: &[RemovedLines], needles: &[String], lines: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(is_line_end).unwrap_or(rest.len());
        let (body, after) = rest.split_at(end);
        let ending_len = match after.chars().next() {
            None => 0,
            Some('\r') if after.starts_with("\r\n") => 2,
            Some(c) => c.len_utf8(),
        };
        let (ending, tail) = after.split_at(ending_len);
        if lines && removed.iter().any(|r| r.has_line(body)) {
            out.push_str(REMOVED_TEXT);
        } else {
            out.push_str(body);
        }
        out.push_str(ending);
        rest = tail;
    }
    needles.iter().fold(out, |t, n| replace_folded(&t, n))
}

/// A text of a cell that holds JSON, redacted: replaced whole, or by line.
fn scrub_one(text: &str, removed: &[RemovedLines], whole: bool) -> String {
    if whole {
        REMOVED_TEXT.to_owned()
    } else {
        cleaned(text, removed, &[])
    }
}

/// Is anything of the removed text still in `text`: a line whole, a run of words or letters of one, a paragraph set again?
fn still_found(text: &str, removed: &[RemovedLines]) -> bool {
    let probe = Probe::new(text);
    removed.iter().any(|r| probe.compare(r).is_any())
}

/// **A text redacted, and measured again** (RM-J1): [`scrub`] replaces the removed lines it finds whole, and a text that has the
/// removed text in another shape (a paragraph quoted on one line or set at another width, a near copy) comes out of it as it was.
/// Whatever of the removed text the scrubbed text still has, **the text is replaced whole**: what is written is never a value the
/// measure still finds the removed text in, whatever the plan counted.
fn cleaned(text: &str, removed: &[RemovedLines], needles: &[String]) -> String {
    let out = scrub(text, removed, needles, true);
    if still_found(&out, removed) {
        REMOVED_TEXT.to_owned()
    } else {
        out
    }
}

/// The JSON of a cell, read as the shape the store writes it in, with the texts in it redacted (`whole`: every text of it, the
/// quote of an anchor). `None` where the cell is not that shape: **it cannot be rewritten, and is refused, never counted**.
fn rewrite_json(
    table: &str,
    column: &str,
    raw: &str,
    removed: &[RemovedLines],
    whole: bool,
) -> Option<String> {
    use serde_json::Value;
    let mut value: Value = serde_json::from_str(raw).ok()?;
    match (table, column) {
        ("proposals", "sources") => {
            for item in value.as_array_mut()? {
                let Value::String(text) = item else {
                    return None;
                };
                *text = scrub_one(text, removed, whole);
            }
        }
        ("proposal_comments", "anchor") => {
            // The page and the block's id are no one's words; the quote is a piece of the page.
            let anchor = value.as_object_mut()?;
            match anchor.get_mut("quote") {
                None | Some(Value::Null) => {}
                Some(Value::Object(quote)) => {
                    for key in ["exact", "prefix", "suffix"] {
                        match quote.get_mut(key) {
                            Some(Value::String(text)) => *text = scrub_one(text, removed, whole),
                            Some(Value::Null) | None => {}
                            Some(_) => return None,
                        }
                    }
                }
                Some(_) => return None,
            }
        }
        ("proposal_overlaps", "texts") => {
            for item in value.as_array_mut()? {
                let entry = item.as_object_mut()?;
                for key in ["base", "theirs", "ours"] {
                    match entry.get_mut(key) {
                        Some(Value::String(text)) => *text = scrub_one(text, removed, whole),
                        Some(Value::Null) | None => {}
                        Some(_) => return None,
                    }
                }
            }
        }
        _ => return None,
    }
    serde_json::to_string(&value).ok()
}

/// **Can the run rewrite this cell?** A plain cell always; a JSON cell where it is the shape the store writes it in. The plan asks
/// before it marks a cell redacted: a cell the run cannot rewrite is refused, never counted (RM-I1, RM-I11).
pub fn can_rewrite(cell: &TextCell) -> bool {
    if matches!(cell.table, "proposal_drafts" | "proposal_revisions") {
        return serde_json::from_str::<RevisionContent>(&cell.raw).is_ok();
    }
    if is_json(cell) {
        return rewrite_json(cell.table, cell.column, &cell.raw, &[], false).is_some();
    }
    true
}

/// **Would redacting this cell whole change nothing?** (RM-K1) An act's own cell may already be as a removal leaves it: an earlier
/// removal redacted it (a comment a page revision's removal redacted, and then hidden itself), or it never had a text to take out (a
/// revision that only deleted or renamed pages). The plan lists such a cell as already removed and does not count it redacted, and
/// the store, which refuses a redaction that changes nothing, is never asked for one.
pub fn already_whole(cell: &TextCell) -> bool {
    if matches!(cell.table, "proposal_drafts" | "proposal_revisions") {
        return serde_json::from_str::<RevisionContent>(&cell.raw).is_ok_and(|content| {
            content
                .files
                .iter()
                .all(|f| f.text.as_deref().is_none_or(|t| t == REMOVED_TEXT))
        });
    }
    if is_json(cell) {
        let Some(whole) = rewrite_json(cell.table, cell.column, &cell.raw, &[], true) else {
            return false;
        };
        return match (
            serde_json::from_str::<serde_json::Value>(&cell.raw),
            serde_json::from_str::<serde_json::Value>(&whole),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
    }
    cell.raw == REMOVED_TEXT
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
    let quoted = super::build::removed_summaries(&inner.whole, &inner.removal);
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
                out.was.pop();
                continue;
            };
            for file in &mut content.files {
                if let Some(text) = &file.text {
                    file.text = Some(if hit.whole {
                        REMOVED_TEXT.to_owned()
                    } else {
                        cleaned(text, &inner.removed, &[])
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
            let structured = MESSAGE_COPIES.contains(&(cell.table, cell.column)) && !cell.replaced;
            let value = if is_json(cell) {
                // The plan refused a cell it could not rewrite (`CellUnreadable`), and the run makes the plan again, with the same digest,
                // before it begins to rewrite: a cell that still cannot be read here is not one the plan read. It is left, with no
                // `was` entry and no redaction, so that nothing counts it as redacted.
                let Some(value) = rewrite_json(
                    cell.table,
                    cell.column,
                    &cell.raw,
                    &inner.removed,
                    hit.whole,
                ) else {
                    out.was.pop();
                    continue;
                };
                value
            } else if hit.whole {
                REMOVED_TEXT.to_owned()
            } else {
                // A copy of a message is made again by structure first (RM-R2), the removed lines taken out of what is left.
                let start = match structured.then(|| copy_after(cell, &inner.removal, &quoted)) {
                    Some(CopyAfter::Taken(text)) => text,
                    _ => cell.raw.clone(),
                };
                cleaned(&start, &inner.removed, &[])
            };
            // The digest of a message that was never sealed follows it (RM-R2): a failed attempt's `message_digest` commits to the text it holds.
            if structured && value != cell.raw {
                let digest_column = match cell.table {
                    "intents" | "system_acts" => Some("message_digest"),
                    _ => None,
                };
                if let Some(column) = digest_column {
                    out.redactions.push(Redaction {
                        table: cell.table,
                        column,
                        key: cell.key.clone(),
                        value: message_digest(&value),
                    });
                }
            }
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
