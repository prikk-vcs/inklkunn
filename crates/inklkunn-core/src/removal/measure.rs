//! **What survives next door** (RFC 013 D-2), measured on text and never shown: moderation's measure (`read/holders.rs`),
//! without its bounds.
//!
//! - **Text is read the way a person reads it** (RM-H5): in Unicode normal form C, `\r\n` and a lone `\r` as line ends, the
//!   default-ignorable code points (zero-width spaces and joiners, the byte order mark, soft hyphens, bidirectional controls)
//!   dropped, a run of white space as one space, without regard to case. A copy that differs in any of these is the same copy.
//! - **The lines a change added** are the distinct lines of its text at a path, so read, that are not blank and that its parent
//!   did not have at the path (so read too).
//! - A text **holds** the change's text when strictly more than half of those lines are present in it, whole (`2 * present >
//!   added`): that **refuses** the run unless the holder is hidden by an act the run names.
//! - A text that has **some** of the lines is *shared*; one that has **a run of eight words in a row** from a removed paragraph
//!   without the whole line is a *near copy*. **The words are read across line breaks**, so a paragraph wrapped again is found. Both
//!   are **listed**, with the line numbers in the removed revision, and the claim excludes them by name.
//! - A name or a summary is found as **whole words** in a script that separates its words by spaces, and as a substring in one that
//!   does not (Han, kana, Thai, Lao, Khmer, Myanmar, Tibetan): *Kim* is not in *skim* or *Kimono*.
//! - A file that is not text is matched by the digest of its bytes.
//!
//! The answers carry line numbers and counts, **never a line**.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// How many words in a row make a near copy.
pub const NEAR_WORDS: usize = 8;

/// Is `c` a code point that is not seen: it takes no place in what a person reads?
pub(super) fn is_ignorable(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
        | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}'
        | '\u{E0000}'..='\u{E0FFF}')
}

/// One line as the measure reads it: ignorable code points gone, normal form C, white space as single spaces, lower case,
/// trimmed.
pub fn fold(line: &str) -> String {
    let composed: String = line.chars().filter(|c| !is_ignorable(*c)).nfc().collect();
    let mut out = String::with_capacity(composed.len());
    let mut space = false;
    for c in composed.chars() {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.extend(c.to_lowercase());
    }
    out
}

/// The lines of a text as the measure reads them: `\r\n`, `\n` and a lone `\r` end a line.
fn lines_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(fold(&line));
                line.clear();
            }
            '\n' => {
                out.push(fold(&line));
                line.clear();
            }
            c => line.push(c),
        }
    }
    if !line.is_empty() {
        out.push(fold(&line));
    }
    out
}

/// A word, as a number (FNV-1a): the near copies are compared by the numbers of their words, so no text is held for them.
fn word_hash(word: &str) -> u64 {
    word.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A run of words, as a number.
fn run_hash(words: &[u64]) -> u64 {
    words.iter().fold(0x9e37_79b9_7f4a_7c15_u64, |h, w| {
        (h.rotate_left(7) ^ w).wrapping_mul(0x0100_0000_01b3)
    })
}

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
    /// Each distinct added line (as the measure reads it) with the numbers of the lines it is, in the removed revision.
    lines: BTreeMap<String, Vec<u32>>,
    /// Every run of [`NEAR_WORDS`] words of an added paragraph (the words of consecutive added lines, read as one), with the
    /// numbers of the lines it spans.
    runs: HashMap<u64, BTreeSet<u32>>,
}

impl RemovedLines {
    /// The lines `text` added against `parent` (`None`: nothing before it).
    pub fn added(text: &str, parent: Option<&str>) -> Self {
        let before: HashSet<String> = parent
            .map(lines_of)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut out = RemovedLines::default();
        // The words of the paragraph being read: each with the number of the line it is in.
        let mut paragraph: Vec<(u64, u32)> = Vec::new();
        for (at, line) in lines_of(text).into_iter().enumerate() {
            let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
            if line.is_empty() || before.contains(&line) {
                out.runs_of(&mut paragraph);
                continue;
            }
            paragraph.extend(line.split(' ').map(|w| (word_hash(w), number)));
            out.lines.entry(line).or_default().push(number);
        }
        out.runs_of(&mut paragraph);
        out
    }

    /// Take the runs of a paragraph, and begin another.
    fn runs_of(&mut self, paragraph: &mut Vec<(u64, u32)>) {
        for window in paragraph.windows(NEAR_WORDS) {
            let words: Vec<u64> = window.iter().map(|(w, _)| *w).collect();
            self.runs
                .entry(run_hash(&words))
                .or_default()
                .extend(window.iter().map(|(_, n)| *n));
        }
        paragraph.clear();
    }

    /// Is `line` one of the lines the change added (read as the measure reads it)?
    pub fn has_line(&self, line: &str) -> bool {
        self.lines.contains_key(&fold(line))
    }

    /// Did the change add no line at all?
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// How many distinct lines it added.
    pub fn count(&self) -> usize {
        self.lines.len()
    }

    /// Every line of the text, as the measure reads it, for a search of the store.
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

/// A text prepared to be compared with several removed revisions: its lines, as the measure reads them, and the numbers of its
/// words in order (the whole text as one run of words, so a paragraph set again is read the same).
#[derive(Debug)]
pub struct Probe {
    present: HashSet<String>,
    words: Vec<u64>,
}

impl Probe {
    /// Prepare `text`.
    pub fn new(text: &str) -> Self {
        let lines = lines_of(text);
        let words = lines
            .iter()
            .flat_map(|l| l.split(' '))
            .filter(|w| !w.is_empty())
            .map(word_hash)
            .collect();
        Probe {
            present: lines.into_iter().collect(),
            words,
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
            if self.present.contains(line) {
                count += 1;
                shared.extend(numbers.iter().copied());
            }
        }
        let mut near: BTreeSet<u32> = BTreeSet::new();
        if !removed.runs.is_empty() {
            for window in self.words.windows(NEAR_WORDS) {
                if let Some(numbers) = removed.runs.get(&run_hash(window)) {
                    near.extend(numbers.iter().copied());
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

/// Is `c` of a script that writes its words without spaces between them?
fn is_unspaced(c: char) -> bool {
    matches!(c,
        '\u{0E00}'..='\u{0EFF}' | '\u{0F00}'..='\u{0FFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}'
        | '\u{2E80}'..='\u{2FDF}' | '\u{3005}'..='\u{3007}' | '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}'
        | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{3FFFF}')
}

/// Where in `text` (already folded) `needle` (folded) stands as a name or a summary does: whole words where its edge is of a
/// script with spaces, any place where it is not. The byte ranges, in order, not overlapping.
pub fn mentions_in(text: &str, needle: &str) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let (Some(first), Some(last)) = (needle.chars().next(), needle.chars().next_back()) else {
        return Vec::new();
    };
    let word = |c: char| c.is_alphanumeric() && !is_unspaced(c);
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (start, found) in text.match_indices(needle) {
        let end = start + found.len();
        if out.last().is_some_and(|(_, e)| start < *e) {
            continue;
        }
        let before = text.get(..start).and_then(|t| t.chars().next_back());
        let after = text.get(end..).and_then(|t| t.chars().next());
        if (word(first) && before.is_some_and(word)) || (word(last) && after.is_some_and(word)) {
            continue;
        }
        out.push((start, end));
    }
    out
}

/// Does `text` hold `needle` (already folded; an empty one is nowhere)? `text` is read the way a person reads it (all of it as one
/// line), and the needle is found as whole words (see [`mentions_in`]).
pub fn has_folded(text: &str, needle: &str) -> bool {
    !mentions_in(&fold(text), needle).is_empty()
}

#[cfg(test)]
mod tests;
