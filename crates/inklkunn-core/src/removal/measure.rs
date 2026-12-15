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
//! - **A removed paragraph that stands whole in a text, set again at another width, is held** (RM-I6): the paragraph's lines joined
//!   by single spaces are found in the text's lines joined the same way (as whole words where the script has them), and count as
//!   present. Only a paragraph of at least [`NEAR_WORDS`] words, or [`NEAR_CHARS`] characters of a script without spaces, is read so.
//! - A text that has **some** of the lines is *shared*; one that has **a run of eight words in a row** from a removed paragraph
//!   without the whole line is a *near copy*. **The words are read across line breaks**, so a paragraph wrapped again is found. In a
//!   script written without spaces, where a line is one word, **a run of [`NEAR_CHARS`] (20) letters in a row** is the same
//!   (spaces and punctuation between them do not count). Both are **listed**, with the line numbers in the removed revision, and
//!   the claim excludes them by name.
//! - A name or a summary is found as **whole words** in a script that separates its words by spaces, and as a substring in one that
//!   does not (Han, kana, Thai, Lao, Khmer, Myanmar, Tibetan, and half-width katakana and Hangul, whose names run together in
//!   practice): *Kim* is not in *skim* or *Kimono*. Names and summaries are read in compatibility form (NFKC): a full-width *Ｋｉｍ*
//!   is *Kim*. They are only listed (and replaced in a stored copy of a message), never cut out of free text.
//! - A file that is not text is matched by the digest of its bytes.
//!
//! The answers carry line numbers and counts, **never a line**.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// How many words in a row make a near copy.
pub const NEAR_WORDS: usize = 8;

/// How many letters in a row make a near copy in a script that is written without spaces (a line there is one "word", so a text
/// set again at another width has neither a whole line nor eight words in common with the first).
pub const NEAR_CHARS: usize = 20;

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
    fold_in(line, false)
}

/// A name or a summary as the measure reads it: as [`fold`], in compatibility form (NFKC), so that a full-width, half-width or
/// ligature form of it is the same word. Used where a text is only *listed* (never where it is cut out).
pub fn fold_name(text: &str) -> String {
    fold_in(text, true)
}

fn fold_in(line: &str, compat: bool) -> String {
    let kept = line.chars().filter(|c| !is_ignorable(*c));
    let composed: String = if compat {
        kept.nfkc().collect()
    } else {
        kept.nfc().collect()
    };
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

/// Does `c` end a line? `\n`, `\r`, vertical tab, form feed, NEL, and the line and paragraph separators (RM-I6).
pub(super) fn is_line_end(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// The lines of a text as the measure reads them: `\r\n` is one line end, and every other line end ends a line ([`is_line_end`]).
fn lines_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if is_line_end(c) {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push(fold(&line));
            line.clear();
        } else {
            line.push(c);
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

/// A paragraph a removed revision added: consecutive added lines.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Paragraph {
    /// Its lines (as the measure reads them), joined by single spaces.
    joined: String,
    /// Its distinct lines.
    lines: Vec<String>,
    /// Is it long enough to be found by its joined text: [`NEAR_WORDS`] words, or [`NEAR_CHARS`] letters of a script without spaces?
    substantial: bool,
}

/// Where a run of words (or letters) of a removed paragraph stands in the removed revision.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Run {
    /// The numbers of the lines it spans.
    lines: BTreeSet<u32>,
    /// The paragraphs it is in.
    paragraphs: BTreeSet<usize>,
}

/// The lines a removed revision added, by line number in the revision (from 1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemovedLines {
    /// Each distinct added line (as the measure reads it) with the numbers of the lines it is, in the removed revision.
    lines: BTreeMap<String, Vec<u32>>,
    /// The paragraphs of added lines, in order.
    paragraphs: Vec<Paragraph>,
    /// Every run of [`NEAR_WORDS`] words, and every run of [`NEAR_CHARS`] letters of a script without spaces, of an added paragraph
    /// (read across its line breaks), by hash.
    runs: HashMap<u64, Run>,
}

/// The letters of a script written without spaces in a text, in runs: spaces and punctuation between letters of one do not end a
/// run, a letter of another kind does.
fn letter_runs(text: &str) -> Vec<Vec<char>> {
    let mut out: Vec<Vec<char>> = Vec::new();
    let mut run: Vec<char> = Vec::new();
    for c in text.chars() {
        if is_unspaced(c) && c.is_alphanumeric() {
            run.push(c);
        } else if c.is_alphanumeric() && !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

/// Does a line break next to `c` need no space: a letter of a script written without spaces, or the punctuation and full-width forms
/// that go with it?
fn runs_on(c: char) -> bool {
    is_unspaced(c) || matches!(c, '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FFEF}')
}

/// Lines joined as a person reads a paragraph set at any width: by a single space, **except between two characters of a script written
/// without spaces** ([`runs_on`]), where a line break is no space (a paragraph there has none wherever it is wrapped).
fn join_lines<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let mut out = String::new();
    for line in lines {
        if let (Some(last), Some(first)) = (out.chars().next_back(), line.chars().next())
            && !(runs_on(last) && runs_on(first))
        {
            out.push(' ');
        }
        out.push_str(line);
    }
    out
}

/// A run of letters, as a number.
fn letters_hash(letters: &[char]) -> u64 {
    letters.iter().fold(0x1405_7b7e_f767_814f_u64, |h, c| {
        (h ^ u64::from(u32::from(*c))).wrapping_mul(0x0100_0000_01b3)
    })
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
        // The paragraph being read: each word with the number of the line it is in, and its lines.
        let mut paragraph: Vec<(u64, u32)> = Vec::new();
        let mut para_lines: Vec<(String, u32)> = Vec::new();
        for (at, line) in lines_of(text).into_iter().enumerate() {
            let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
            if line.is_empty() || before.contains(&line) {
                out.end_paragraph(&mut paragraph, &mut para_lines);
                continue;
            }
            paragraph.extend(line.split(' ').map(|w| (word_hash(w), number)));
            para_lines.push((line.clone(), number));
            out.lines.entry(line).or_default().push(number);
        }
        out.end_paragraph(&mut paragraph, &mut para_lines);
        out
    }

    /// Take the runs and the text of a paragraph, and begin another.
    fn end_paragraph(&mut self, words: &mut Vec<(u64, u32)>, lines: &mut Vec<(String, u32)>) {
        if lines.is_empty() {
            words.clear();
            return;
        }
        let index = self.paragraphs.len();
        for window in words.windows(NEAR_WORDS) {
            let hashes: Vec<u64> = window.iter().map(|(w, _)| *w).collect();
            let run = self.runs.entry(run_hash(&hashes)).or_default();
            run.lines.extend(window.iter().map(|(_, n)| *n));
            run.paragraphs.insert(index);
        }
        // The letters of a script without spaces: a run of NEAR_CHARS in a row, across the paragraph's line breaks.
        let mut letters_total = 0_usize;
        let mut stream: Vec<(char, u32)> = Vec::new();
        for (line, number) in lines.iter() {
            for c in line.chars() {
                stream.push((c, *number));
            }
        }
        {
            let mut run: Vec<(char, u32)> = Vec::new();
            let mut flush = |run: &mut Vec<(char, u32)>, this: &mut Self| {
                letters_total += run.len();
                for window in run.windows(NEAR_CHARS) {
                    let letters: Vec<char> = window.iter().map(|(c, _)| *c).collect();
                    let r = this.runs.entry(letters_hash(&letters)).or_default();
                    r.lines.extend(window.iter().map(|(_, n)| *n));
                    r.paragraphs.insert(index);
                }
                run.clear();
            };
            for (c, n) in stream {
                if is_unspaced(c) && c.is_alphanumeric() {
                    run.push((c, n));
                } else if c.is_alphanumeric() {
                    flush(&mut run, self);
                }
            }
            flush(&mut run, self);
        }
        let joined = join_lines(lines.iter().map(|(l, _)| l.as_str()));
        let mut distinct: Vec<String> = Vec::new();
        for (line, _) in lines.iter() {
            if !distinct.contains(line) {
                distinct.push(line.clone());
            }
        }
        self.paragraphs.push(Paragraph {
            substantial: words.len() >= NEAR_WORDS || letters_total >= NEAR_CHARS,
            joined,
            lines: distinct,
        });
        words.clear();
        lines.clear();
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
    /// The numbers of the removed lines of which it holds a run of [`NEAR_WORDS`] words (or [`NEAR_CHARS`] letters), without the
    /// whole line.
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
    /// The numbers of every run of [`NEAR_CHARS`] letters of a script without spaces.
    letters: Vec<u64>,
    /// The text's lines joined by single spaces, blank lines gone: where a paragraph set again is found whole.
    joined: String,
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
        // Cheap test first: most texts have no letter of a script without spaces.
        let letters = if lines.iter().any(|l| l.chars().any(is_unspaced)) {
            letter_runs(&lines.join("\n"))
                .iter()
                .flat_map(|run| run.windows(NEAR_CHARS).map(letters_hash))
                .collect()
        } else {
            Vec::new()
        };
        let joined = join_lines(lines.iter().filter(|l| !l.is_empty()).map(String::as_str));
        Probe {
            present: lines.into_iter().collect(),
            words,
            letters,
            joined,
        }
    }

    /// What the text has of `removed`.
    pub fn compare(&self, removed: &RemovedLines) -> Found {
        if removed.is_empty() {
            return Found::default();
        }
        let mut present: BTreeSet<&str> = BTreeSet::new();
        for line in removed.lines.keys() {
            if self.present.contains(line) {
                present.insert(line.as_str());
            }
        }
        let mut near: BTreeSet<u32> = BTreeSet::new();
        let mut hit_paragraphs: BTreeSet<usize> = BTreeSet::new();
        if !removed.runs.is_empty() {
            let mut see = |run: &Run| {
                near.extend(run.lines.iter().copied());
                hit_paragraphs.extend(run.paragraphs.iter().copied());
            };
            for window in self.words.windows(NEAR_WORDS) {
                if let Some(run) = removed.runs.get(&run_hash(window)) {
                    see(run);
                }
            }
            for hash in &self.letters {
                if let Some(run) = removed.runs.get(hash) {
                    see(run);
                }
            }
        }
        // **A paragraph that stands whole, set again at another width** (RM-I6): found by its joined text, only where a run of it was
        // found at all (the cheap test first), and only a paragraph long enough for a run.
        for index in hit_paragraphs {
            let Some(paragraph) = removed.paragraphs.get(index) else {
                continue;
            };
            if paragraph.substantial && !mentions_in(&self.joined, &paragraph.joined).is_empty() {
                present.extend(paragraph.lines.iter().map(String::as_str));
            }
        }
        let mut shared: BTreeSet<u32> = BTreeSet::new();
        for line in &present {
            if let Some(numbers) = removed.lines.get(*line) {
                shared.extend(numbers.iter().copied());
            }
        }
        // A removed line the text has whole is shared, not a near copy.
        near.retain(|n| !shared.contains(n));
        let count = present.len();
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

/// Is `c` of a script that writes its words without spaces between them? (And half-width katakana and Hangul, whose names run
/// together in practice, so a name is found in them as a substring.)
fn is_unspaced(c: char) -> bool {
    matches!(c,
        '\u{0E00}'..='\u{0EFF}' | '\u{0F00}'..='\u{0FFF}' | '\u{1000}'..='\u{109F}' | '\u{1100}'..='\u{11FF}'
        | '\u{1780}'..='\u{17FF}' | '\u{2E80}'..='\u{2FDF}' | '\u{3005}'..='\u{3007}' | '\u{3040}'..='\u{30FF}'
        | '\u{3130}'..='\u{318F}' | '\u{31F0}'..='\u{31FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}'
        | '\u{A960}'..='\u{A97F}' | '\u{AC00}'..='\u{D7FF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF66}'..='\u{FF9F}'
        | '\u{FFA0}'..='\u{FFDC}' | '\u{20000}'..='\u{3FFFF}')
}

/// Where in `text` (already folded) `needle` (folded) stands as a name or a summary does: whole words where its edge is of a
/// script with spaces, any place where it is not. The byte ranges, in order, not overlapping (**overlapping places are one range**:
/// a needle that stands twice, the second beginning inside the first, is found).
pub fn mentions_in(text: &str, needle: &str) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let (Some(first), Some(last)) = (needle.chars().next(), needle.chars().next_back()) else {
        return Vec::new();
    };
    let word = |c: char| c.is_alphanumeric() && !is_unspaced(c);
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut from = 0_usize;
    while let Some(found) = text.get(from..).and_then(|rest| rest.find(needle)) {
        let start = from + found;
        let end = start + needle.len();
        // The next candidate may begin inside this one.
        from = start + first.len_utf8();
        let before = text.get(..start).and_then(|t| t.chars().next_back());
        let after = text.get(end..).and_then(|t| t.chars().next());
        if (word(first) && before.is_some_and(word)) || (word(last) && after.is_some_and(word)) {
            continue;
        }
        match out.last_mut() {
            Some((_, e)) if start < *e => *e = (*e).max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

/// Does `text` hold `needle` (already folded; an empty one is nowhere)? `text` is read the way a person reads it (all of it as one
/// line), and the needle is found as whole words (see [`mentions_in`]).
pub fn has_folded(text: &str, needle: &str) -> bool {
    !mentions_in(&fold_name(text), needle).is_empty()
}

#[cfg(test)]
mod tests;
