//! **What survives next door** (RFC 013 D-2), measured on text and never shown: moderation's measure (`read/holders.rs`),
//! without its bounds.
//!
//! - **The lines a change added** are the distinct lines of its text at a path, trimmed, that are not blank and that its parent
//!   did not have at the path (trimmed too).
//! - A text **holds** the change's text when strictly more than half of those lines are present in it, whole (`2 * present >
//!   added`): that **refuses** the run unless the holder is hidden by an act the run names.
//! - A text that has **some** of the lines is *shared*; one that has **a run of eight words in a row** from a removed line without
//!   the whole line is a *near copy*. Both are **listed**, with the line numbers in the removed revision, and the claim excludes
//!   them by name.
//! - A file that is not text is matched by the digest of its bytes.
//!
//! The answers carry line numbers and counts, **never a line**.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sha2::{Digest, Sha256};

/// How many words in a row make a near copy.
pub const NEAR_WORDS: usize = 8;

/// The SHA-256 of bytes, lower-case hex.
pub fn digest_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The text a removed revision added to a path, as the measure holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removed {
    /// A text: the lines it added.
    Text(RemovedLines),
    /// A file: the digest of its bytes.
    File(String),
}

/// The lines a removed revision added, by line number in the revision (from 1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemovedLines {
    /// Each distinct added line (trimmed) with the numbers of the lines it is, in the removed revision.
    lines: BTreeMap<String, Vec<u32>>,
    /// Every run of [`NEAR_WORDS`] words of an added line, with the numbers of the lines it is in.
    runs: HashMap<Vec<String>, BTreeSet<u32>>,
}

/// The words of a line, for the near copies.
fn words(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

impl RemovedLines {
    /// The lines `text` added against `parent` (`None`: nothing before it).
    pub fn added(text: &str, parent: Option<&str>) -> Self {
        let before: HashSet<&str> = parent
            .map(|p| p.lines().map(str::trim).collect())
            .unwrap_or_default();
        let mut out = RemovedLines::default();
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || before.contains(line) {
                continue;
            }
            let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
            out.lines.entry(line.to_owned()).or_default().push(number);
            let w = words(line);
            if w.len() >= NEAR_WORDS {
                for run in w.windows(NEAR_WORDS) {
                    out.runs
                        .entry(run.iter().map(|s| (*s).to_owned()).collect())
                        .or_default()
                        .insert(number);
                }
            }
        }
        out
    }

    /// Is `line` (trimmed) one of the lines the change added?
    pub fn has_line(&self, line: &str) -> bool {
        self.lines.contains_key(line)
    }

    /// Did the change add no line at all?
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// How many distinct lines it added.
    pub fn count(&self) -> usize {
        self.lines.len()
    }

    /// Every line of the text, trimmed, for a search of the store.
    pub fn each_line(&self) -> impl Iterator<Item = &str> {
        self.lines.keys().map(String::as_str)
    }
}

/// What a text has of a removed revision.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    /// More than half of the added lines are in it whole: **a holder**.
    pub holds: bool,
    /// How many of the added lines are in it.
    pub present: usize,
    /// The numbers (in the removed revision) of the lines it has whole.
    pub shared: Vec<u32>,
    /// The numbers of the removed lines of which it holds a run of [`NEAR_WORDS`] words, without the whole line.
    pub near: Vec<u32>,
}

impl Found {
    /// Has it anything of the removed text?
    pub fn is_any(&self) -> bool {
        !self.shared.is_empty() || !self.near.is_empty()
    }
}

/// A text prepared to be compared with several removed revisions: its lines (trimmed) and, for the near copies, the runs of
/// words of each of its lines, made once.
#[derive(Debug)]
pub struct Probe<'a> {
    present: HashSet<&'a str>,
    text: &'a str,
}

impl<'a> Probe<'a> {
    /// Prepare `text`.
    pub fn new(text: &'a str) -> Self {
        Probe {
            present: text.lines().map(str::trim).collect(),
            text,
        }
    }

    /// What the text has of `removed`.
    pub fn compare(&self, removed: &RemovedLines) -> Found {
        if removed.is_empty() {
            return Found::default();
        }
        let mut shared: BTreeSet<u32> = BTreeSet::new();
        let mut count: usize = 0;
        for (line, numbers) in &removed.lines {
            if self.present.contains(line.as_str()) {
                count += 1;
                shared.extend(numbers.iter().copied());
            }
        }
        let mut near: BTreeSet<u32> = BTreeSet::new();
        if !removed.runs.is_empty() {
            for line in self.text.lines() {
                let w = words(line);
                if w.len() < NEAR_WORDS {
                    continue;
                }
                for run in w.windows(NEAR_WORDS) {
                    let key: Vec<String> = run.iter().map(|s| (*s).to_owned()).collect();
                    if let Some(numbers) = removed.runs.get(&key) {
                        near.extend(numbers.iter().copied());
                    }
                }
            }
        }
        // A removed line the text has whole is shared, not a near copy.
        near.retain(|n| !shared.contains(n));
        Found {
            holds: count.saturating_mul(2) > removed.lines.len(),
            present: count,
            shared: shared.into_iter().collect(),
            near: near.into_iter().collect(),
        }
    }
}

/// What `text` has of `removed`.
pub fn compare(removed: &RemovedLines, text: &str) -> Found {
    Probe::new(text).compare(removed)
}

/// Does `text` hold `needle`, compared without case? `needle` is already folded; an empty one is nowhere.
pub fn has_folded(text: &str, needle: &str) -> bool {
    !needle.is_empty() && text.to_lowercase().contains(needle)
}

/// A string folded for the search.
pub fn fold(s: &str) -> String {
    s.trim().to_lowercase()
}

#[cfg(test)]
mod tests;
