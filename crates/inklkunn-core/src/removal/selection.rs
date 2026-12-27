//! **What a removal is asked to take out besides the hide acts' parts** (RFC 013 D-9): a deleted account, and the name of an imported
//! author. Both are read from the messages of the history by what they say, never by a name the operator typed for an account: the
//! account is found **by id** (a person who changed their display name is found under every name they had), and the imported name is
//! compared exactly, as the message holds it.
//!
//! **The name is stored nowhere**: [`SecretName`] has no `Display`, no serialization and a `Debug` that says nothing, and nothing here
//! puts it in a fact, a digest or a line. The plan's digest covers the changes that carry it (their ids), not the name.

use std::fmt;

use inklkunn_store::AccountId;

use crate::message::{Actor, Message};

/// The largest name an operator can give: a name of an imported author is one line and bounded (as the message holds it).
pub const MAX_NAME_BYTES: usize = 512;

/// A name that is to be taken out of a history: held in memory for the plan and the run, and shown nowhere.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretName(String);

impl SecretName {
    /// A name from what was read (a line): one line, not empty, not longer than [`MAX_NAME_BYTES`], with no control character.
    /// A line end at its end is not part of the name.
    #[must_use]
    pub fn parse(read: &str) -> Option<SecretName> {
        let name = read
            .strip_suffix("\r\n")
            .or_else(|| read.strip_suffix('\n'))
            .unwrap_or(read);
        (!name.is_empty()
            && name.len() <= MAX_NAME_BYTES
            && !name.chars().any(char::is_control)
            && name.trim() == name)
            .then(|| SecretName(name.to_owned()))
    }

    /// The name, for comparing with what a message holds. Nothing prints it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretName(..)")
    }
}

/// What is asked to be removed: hide acts, a deleted account, an imported author's name. Any of them, or all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Selection {
    /// The hide acts to remove (their ids).
    pub acts: Vec<String>,
    /// The account whose name goes out of every message that names it (its id stays).
    pub deleted: Option<AccountId>,
    /// The imported author's name that goes out of every message that carries it (the kind stays).
    pub imported_name: Option<SecretName>,
}

impl Selection {
    /// Hide acts only.
    #[must_use]
    pub fn acts(acts: &[String]) -> Selection {
        Selection {
            acts: acts.to_vec(),
            ..Selection::default()
        }
    }

    /// Does it name a person (an account or an imported name), as against acts only?
    #[must_use]
    pub fn names_people(&self) -> bool {
        self.deleted.is_some() || self.imported_name.is_some()
    }
}

/// The names `account` has in this message: its name as proposer, and as acceptor, **by id**. Empty when the message does not name it
/// (or already says it was deleted).
#[must_use]
pub fn names_of_account(message: &Message, account: &AccountId) -> Vec<String> {
    let mut out = Vec::new();
    for actor in [message.proposed_by(), message.accepted_by()] {
        if let Actor::Account { id, name } = actor
            && id == account
        {
            out.push(name.as_str().to_owned());
        }
    }
    out
}

/// Does the message name `account` **with a name**, by id, whatever name it carries? (A message that says the account was deleted
/// already has no name to take out: the id stays.)
#[must_use]
pub fn names_account(message: &Message, account: &AccountId) -> bool {
    !names_of_account(message, account).is_empty()
}

/// Does the message's imported author carry exactly this name?
#[must_use]
pub fn carries_imported_name(message: &Message, name: &SecretName) -> bool {
    message
        .source()
        .and_then(|s| s.author())
        .and_then(|a| a.name())
        == Some(name.as_str())
}

/// What stands where a name was taken out of the import's report.
pub const NAME_REMOVED_IN_REPORT: &str = "(name removed)";

/// **What the report writes of a name** (`import::shown`): control characters, a quote, a backslash and a format character are escaped
/// as Rust's `escape_debug` writes them (`O'Brien` is `O\'Brien`; a soft hyphen is `\u{ad}`). This reads that back, so that an entry
/// is compared as the name it was written from.
fn unshown(entry: &str) -> String {
    let mut out = String::with_capacity(entry.len());
    let mut chars = entry.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('u') => {
                // `\u{hex}`.
                let rest: String = chars.clone().collect();
                if let Some(inner) = rest.strip_prefix('{')
                    && let Some(end) = inner.find('}')
                    && let Some(ch) = inner
                        .get(..end)
                        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                        .and_then(char::from_u32)
                {
                    out.push(ch);
                    // Skip `{`, the digits and `}`.
                    for _ in 0..end + 2 {
                        chars.next();
                    }
                } else {
                    out.push_str("\\u");
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Is this entry of the report's list the name (as the report writes it: escaped; or as it is: raw)?
fn is_the_name(entry: &str, name: &str, folded: &str) -> bool {
    entry == name || {
        let read = unshown(entry);
        read == name || (!folded.is_empty() && super::measure::fold_name(&read) == folded)
    }
}

/// Where a line of the report ends and what its list of names is: the entries, split at `, `, with the line's indent in front of
/// the first, and the tail (` … and N more`, the line end).
fn split_line(line: &str) -> (String, Vec<&str>, &str) {
    let content_end = line.trim_end_matches(['\n', '\r']).len();
    let (body, ending) = line.split_at(content_end);
    let (body, more) = match body.find(" … and ") {
        Some(at) if body.get(at..).is_some_and(|t| t.ends_with(" more")) => body.split_at(at),
        _ => (body, ""),
    };
    let indent_len = body.len() - body.trim_start().len();
    let (indent, list) = body.split_at(indent_len);
    // The tail: the "and more" and the line end, kept as they were.
    let tail = line.get(indent_len + list.len()..).unwrap_or(ending);
    let _ = more;
    (indent.to_owned(), list.split(", ").collect(), tail)
}

/// **The report an import kept beside the repository** (`<id>.import-report.txt`) lists the people the source named, as text. A
/// removal of an imported author's name takes it out of that list too: the entry that **is** the name (whole; never a part of another
/// name), **as the report writes it** (RM-M9: escaped, `O\'Brien`, `\u{ad}`) or as it is, and as the measure reads names (so that a
/// full-width or composed form of it is the same entry).
#[must_use]
pub fn scrub_report(text: &str, name: &SecretName) -> String {
    let name = name.as_str();
    let folded = super::measure::fold_name(name);
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (indent, entries, tail) = split_line(line);
        if !entries.iter().any(|e| is_the_name(e, name, &folded)) {
            out.push_str(line);
            continue;
        }
        out.push_str(&indent);
        let kept: Vec<&str> = entries
            .iter()
            .map(|e| {
                if is_the_name(e, name, &folded) {
                    NAME_REMOVED_IN_REPORT
                } else {
                    e
                }
            })
            .collect();
        out.push_str(&kept.join(", "));
        out.push_str(tail);
    }
    out
}

/// Does the report **still** list the name, after [`scrub_report`] (RM-M9)? A run that finds it so is refused before anything is
/// done: a name the scrub cannot find is a name it cannot promise to have taken out.
#[must_use]
pub fn report_lists(text: &str, name: &SecretName) -> bool {
    let name = name.as_str();
    let folded = super::measure::fold_name(name);
    text.split_inclusive('\n').any(|line| {
        split_line(line)
            .1
            .iter()
            .any(|e| is_the_name(e, name, &folded))
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_name_is_one_line_and_its_line_end_is_not_part_of_it() {
        assert!(SecretName::parse("Ann Example\n").is_some_and(|n| n.as_str() == "Ann Example"));
        assert!(SecretName::parse("Ann Example\r\n").is_some_and(|n| n.as_str() == "Ann Example"));
        assert!(SecretName::parse("Ann Example").is_some());
        for bad in [
            "",
            "\n",
            "two\nlines",
            " leading",
            "trailing ",
            "tab\tinside",
        ] {
            assert!(SecretName::parse(bad).is_none(), "{bad:?}");
        }
        assert!(SecretName::parse(&"x".repeat(MAX_NAME_BYTES + 1)).is_none());
    }

    #[test]
    fn a_name_is_taken_out_of_the_reports_list_where_it_stands_whole_and_never_from_another_name() {
        let name = SecretName::parse("Ann").unwrap();
        let said = "people named: 3\n  by kind: 3 person\n  Ann, Hannah, Ann Lee, Ann\nsummary: Ann wrote it\n";
        let scrubbed = scrub_report(said, &name);
        assert_eq!(
            scrubbed,
            "people named: 3\n  by kind: 3 person\n  (name removed), Hannah, Ann Lee, (name removed)\nsummary: Ann wrote it\n"
        );
        let more = scrub_report("  Bob, Ann … and 4 more\n", &name);
        assert_eq!(more, "  Bob, (name removed) … and 4 more\n");
        let whole = SecretName::parse("Ann Lee").unwrap();
        assert_eq!(
            scrub_report("  Ann, Ann Lee\r\n", &whole),
            "  Ann, (name removed)\r\n"
        );
        assert_eq!(scrub_report("nothing here\n", &name), "nothing here\n");
    }

    /// **RM-M9: the report writes a name escaped, and the scrub takes out what the report wrote.**
    #[test]
    fn a_name_the_report_writes_escaped_is_taken_out_as_it_is_written() {
        let report = |name: &str| format!("people named: 2\n  Ann, {}\n", name.escape_debug());
        for name in ["O'Brien", "Soft\u{ad}hyphen", "back\\slash"] {
            let secret = SecretName::parse(name).unwrap();
            let said = report(name);
            assert!(report_lists(&said, &secret), "{name}: {said}");
            let scrubbed = scrub_report(&said, &secret);
            assert_eq!(
                scrubbed, "people named: 2\n  Ann, (name removed)\n",
                "{name}"
            );
            assert!(!report_lists(&scrubbed, &secret), "{name}");
        }
        // The escape is read back, not guessed: a name that holds a backslash and an `n` is not a line feed.
        let plain = SecretName::parse("a\\nb").unwrap();
        assert_eq!(
            scrub_report("  a\\\\nb, Ann\n", &plain),
            "  (name removed), Ann\n"
        );
    }

    #[test]
    fn a_name_is_never_in_what_a_selection_prints() {
        let selection = Selection {
            imported_name: SecretName::parse("Ann Example"),
            ..Selection::default()
        };
        let shown = format!("{selection:?}");
        assert!(!shown.contains("Ann"), "{shown}");
        assert!(selection.names_people());
        assert!(!Selection::acts(&["a".to_owned()]).names_people());
    }
}
