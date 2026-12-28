//! RFC 012 D-9 / O-T6: the operator's guide, the book's operator part (`docs/src/operator-*.md`), says who it is for in its first
//! lines and cannot drift from the program. **What a test holds here:** the first lines as D-9 gives them, word for word; that every
//! page is in the summary and every link and anchor between the pages leads somewhere; that every `INKLKUNN_*` setting the guide
//! names is a setting (in the settings table and in the list the configuration file is read against); that every command and flag
//! the guide names is one the command line has; that the sentences it quotes of the program are the program's; and that the
//! sentences a deployment must not lose (the content host's query, the restore's extra warning) are there.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::PathBuf;

/// D-9's first lines, word for word.
const FIRST_LINES: &str = "This guide is for evaluation and private deployments; a public deployment waits for 0.7.0's removal procedure, the assistive-technology test and an external security review.";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn book() -> PathBuf {
    root().join("../../docs/src")
}

/// The guide's pages, by file name, in the order of the summary.
fn pages() -> Vec<(String, String)> {
    let summary = read(book().join("SUMMARY.md"));
    let mut names = Vec::new();
    for line in summary.lines() {
        if let Some(rest) = line.split("](").nth(1)
            && let Some(file) = rest.split(')').next()
            && file.starts_with("operator-")
        {
            names.push(file.to_owned());
        }
    }
    names
        .into_iter()
        .map(|n| {
            let text = read(book().join(&n));
            (n, text)
        })
        .collect()
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first paragraph after the title.
fn first_paragraph(page: &str) -> String {
    let mut lines = page
        .lines()
        .skip_while(|l| l.trim().is_empty() || l.starts_with('#'));
    let mut para = String::new();
    for line in lines.by_ref() {
        if line.trim().is_empty() {
            break;
        }
        para.push_str(line);
        para.push(' ');
    }
    collapse(&para)
}

#[test]
fn the_first_lines_are_as_d9_says() {
    let pages = pages();
    let (name, first) = pages.first().expect("the summary lists the guide");
    assert_eq!(name, "operator-guide.md", "the guide's first page");
    assert_eq!(first_paragraph(first), FIRST_LINES);
    // The summary names the guide's first page before any other of its pages, and the book says it is English only.
    assert!(
        collapse(first).contains("This guide is in English only."),
        "the first page says the guide is not translated"
    );
}

#[test]
fn every_page_is_in_the_summary() {
    let listed: BTreeSet<String> = pages().into_iter().map(|(n, _)| n).collect();
    let mut on_disk = BTreeSet::new();
    for entry in std::fs::read_dir(book()).expect("the book's directory") {
        let name = entry
            .expect("an entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        if name.starts_with("operator-") {
            on_disk.insert(name);
        }
    }
    assert_eq!(
        listed, on_disk,
        "the summary and the operator pages on disk"
    );
    assert!(listed.len() >= 5, "the guide's pages: {listed:?}");
}

/// mdBook's id for a heading: letters, digits, `-` and `_` kept (lower case), spaces and `-` become `-`, the rest dropped.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .chars()
        .filter_map(|c| match c {
            ' ' | '-' => Some('-'),
            '_' => Some('_'),
            c if c.is_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

fn anchors(page: &str) -> BTreeSet<String> {
    let mut fenced = false;
    let mut out = BTreeSet::new();
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.starts_with('#') {
            out.insert(slug(line.trim_start_matches('#')));
        }
    }
    out
}

/// Every `](target)` of a page.
fn link_targets(page: &str) -> Vec<String> {
    page.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_link_between_the_pages_leads_somewhere() {
    let mut checked = 0;
    for (name, text) in pages() {
        for target in link_targets(&text) {
            if target.starts_with("https://") {
                continue;
            }
            let (file, anchor) = match target.split_once('#') {
                Some((f, a)) => (if f.is_empty() { name.as_str() } else { f }, Some(a)),
                None => (target.as_str(), None),
            };
            let path = book().join(file);
            assert!(
                path.is_file(),
                "{name}: the link `{target}` leads to no file"
            );
            if let Some(anchor) = anchor {
                let wanted = anchors(&read(path));
                assert!(
                    wanted.contains(anchor),
                    "{name}: the link `{target}` leads to no heading (there are {wanted:?})"
                );
            }
            checked += 1;
        }
    }
    assert!(
        checked >= 10,
        "the pages link to each other ({checked} links)"
    );
}

/// Every `INKLKUNN_` name in `text` (the bare prefix, as in `INKLKUNN_…`, is no name).
fn setting_names(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("INKLKUNN_") {
        let tail = rest.get(at..).unwrap_or_default();
        let end = tail
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .unwrap_or(tail.len());
        let name = tail.get(..end).unwrap_or_default();
        if name != "INKLKUNN_" {
            out.insert(name.to_owned());
        }
        rest = tail.get(end..).unwrap_or_default();
    }
    out
}

#[test]
fn every_setting_the_guide_names_is_a_setting() {
    let config = read(root().join("src/config.rs"));
    // The settings table at the top of the file: `//! | `NAME` | …`.
    let table: BTreeSet<String> = config
        .lines()
        .filter_map(|l| l.strip_prefix("//! | `"))
        .filter_map(|l| l.split('`').next())
        .map(str::to_owned)
        .collect();
    // The list the configuration file is read against.
    let known: BTreeSet<String> = {
        let start = config.find("pub const KNOWN").expect("KNOWN");
        let body = config.get(start..).unwrap_or_default();
        let body = body
            .get(..body.find("];").expect("the end of KNOWN"))
            .unwrap_or_default();
        body.split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    assert!(
        table.contains("INKLKUNN_TRUSTED_PROXIES") && known.contains("INKLKUNN_TRUSTED_PROXIES")
    );
    let mut named = BTreeSet::new();
    for (name, text) in pages() {
        for setting in setting_names(&text) {
            assert!(
                table.contains(&setting),
                "{name} names {setting}: not in the settings table"
            );
            assert!(
                known.contains(&setting),
                "{name} names {setting}: not in the configuration file's list"
            );
            named.insert(setting);
        }
    }
    for needed in [
        "INKLKUNN_DATA_DIR",
        "INKLKUNN_SECRET_FILE",
        "INKLKUNN_APP_ORIGIN",
        "INKLKUNN_CONTENT_ORIGIN",
        "INKLKUNN_TRUSTED_PROXIES",
    ] {
        assert!(named.contains(needed), "the guide must name {needed}");
    }
}

/// What the command line is made of, as source text.
fn command_sources() -> String {
    [
        "cli.rs",
        "admin.rs",
        "account.rs",
        "backup.rs",
        "restore.rs",
        "keys.rs",
        "audit.rs",
        "remove.rs",
    ]
    .iter()
    .map(|f| read(root().join("src").join(f)))
    .collect::<Vec<_>>()
    .join("\n")
}

/// A page's commands joined over their continuation lines (a trailing backslash).
fn statements(page: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in page.lines() {
        match line.strip_suffix('\\') {
            Some(head) => {
                current.push_str(head);
                current.push(' ');
            }
            None => {
                current.push_str(line);
                out.push(std::mem::take(&mut current));
            }
        }
    }
    out
}

#[test]
fn every_command_and_flag_the_guide_names_is_the_programs() {
    let source = command_sources();
    let quoted = |word: &str| source.contains(&format!("\"{word}\""));
    let mut commands = 0;
    for (name, text) in pages() {
        for statement in statements(&text) {
            let mut rest = statement.as_str();
            // Every `inklkunn <verb>` of the statement; a flag is read up to the next one or the end.
            while let Some(at) = rest.find("inklkunn ") {
                let after = rest.get(at + "inklkunn ".len()..).unwrap_or_default();
                rest = after;
                let mut words = after.split_whitespace();
                let verb = words
                    .next()
                    .unwrap_or_default()
                    .trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
                if ![
                    "serve", "backup", "restore", "account", "wiki", "audit", "status",
                ]
                .contains(&verb)
                {
                    continue;
                }
                // `status` is O-T4's, merged beside this guide: it is held to the program once the program has it.
                if verb == "status" && !quoted("status") {
                    continue;
                }
                assert!(quoted(verb), "{name}: `inklkunn {verb}` is no command");
                commands += 1;
                // The second word of `account`, `wiki` and `audit`.
                if ["account", "wiki", "audit"].contains(&verb) {
                    let second = words
                        .next()
                        .unwrap_or_default()
                        .trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
                    assert!(
                        quoted(second),
                        "{name}: `inklkunn {verb} {second}` is no command"
                    );
                }
                let end = after.find("inklkunn ").unwrap_or(after.len());
                for flag in after
                    .get(..end)
                    .unwrap_or_default()
                    .split_whitespace()
                    .filter(|w| w.starts_with("--") && w.len() > 2)
                {
                    let flag = flag.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
                    assert!(
                        quoted(flag),
                        "{name}: `inklkunn {verb} … {flag}` is no flag"
                    );
                }
            }
        }
    }
    assert!(commands >= 10, "the guide names the commands ({commands})");
}

#[test]
fn what_the_guide_quotes_of_the_program_is_the_programs() {
    let restore = read(root().join("src/restore.rs"));
    let backup = read(root().join("src/backup.rs"));
    let all: String = pages()
        .into_iter()
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join("\n");
    let all = collapse(&all);
    // The restore's refusal, and the last sentence of its summary, word for word.
    for sentence in [
        "this backup was not made with this server's secret file, or it was changed after it was made",
        "everyone signs in again; API tokens must be issued again; an account disabled or a password changed since the backup's time is as it was then: check them.",
        // N-8: the architect's words after it, a program constant the guide quotes whole.
        "Moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's time: a hide or a restriction made since is gone, a grant taken away since is back, and an invitation used since can be used again until it expires. A removal made since (`wiki remove`, `account delete`) is undone too: what it took out is back, with the old ids, and it must be run again. Check them.",
    ] {
        assert!(
            restore.contains(sentence),
            "the program no longer says: {sentence}"
        );
        assert!(
            all.contains(sentence),
            "the guide no longer quotes: {sentence}"
        );
    }
    // The restore's unfinished-restore refusal.
    assert!(restore.contains("a restore did not finish: run `inklkunn restore` again"));
    assert!(all.contains("a restore did not finish: run `inklkunn restore` again"));
    // The backup's own one line, which the guide says is said.
    assert!(backup.contains("inklkunn does not encrypt backups"));
    assert!(all.contains(
        "backed up 1 wiki(s), 51 file(s) and 26 directories (810 KiB), store schema 19, to "
    ));
    assert!(backup.contains(
        "backed up {} wiki(s), {} file(s) and {} directories ({}), store schema {}, to {to}"
    ));
    // N-9: the backup's id, on the backup's last line and in the restore's summary, and the guide's example lines show both.
    assert!(backup.contains("\"\\nbackup id: {}\""));
    assert!(restore.contains("(backup id: {})"));
    let example_id = "backup id: 896c7f3e245c6ab310f8220bd2ce7d16";
    assert!(
        all.contains(&format!(
            "to /srv/backups/inklkunn-2026-12-01.tar {example_id}"
        )),
        "the guide's backup example ends with the id line"
    );
    assert!(
        all.contains("UTC (backup id: 896c7f3e245c6ab310f8220bd2ce7d16) into /var/lib/inklkunn"),
        "the guide's restore example shows the id beside the time"
    );
    // What a write meets while a backup holds its lease.
    assert!(all.contains("is told *this wiki is being backed up*"));
}

#[test]
fn the_sentences_a_deployment_must_not_lose_are_there() {
    let pages = pages();
    let text = |name: &str| collapse(&pages.iter().find(|(n, _)| n == name).expect("the page").1);
    let proxy = text("operator-hosts-and-proxy.md");
    for needed in [
        "the proxy must not log the query of the content host",
        "?sig=…&exp=…",
        "INKLKUNN_TRUSTED_PROXIES=127.0.0.1",
        "siblings",
        "same-site",
        "at least two labels",
    ] {
        assert!(proxy.contains(needed), "the proxy page must say: {needed}");
    }
    let backup = text("operator-backup-and-restore.md");
    for needed in [
        "Moderation hides, restrictions and protections",
        "Role grants",
        "an invitation that was used since can be used again until it expires",
        "Without it inklkunn cannot restore a backup",
        "Its repositories stay readable with prikk alone",
        "Back up first, with the new binary",
        "import-report.txt",
        "age -d",
    ] {
        assert!(
            backup.contains(needed),
            "the backup page must say: {needed}"
        );
    }
}

/// N-13 and N-16: the guide's account of the log is the program's. **Every `start.*` event the program has is in the guide's table
/// and every one the table names is the program's**, and the request line the guide shows has the fields the program writes, in its
/// order.
#[test]
fn the_log_the_guide_describes_is_the_programs() {
    let vocabulary = read(root().join("../inklkunn-web/src/logline/vocabulary.rs"));
    let logline = read(root().join("../inklkunn-web/src/logline.rs"));
    let pages = pages();
    let watching = collapse(
        &pages
            .iter()
            .find(|(n, _)| n == "operator-watching.md")
            .expect("the page")
            .1,
    );
    // The events of the start, from the vocabulary: `pub const NAME: &str = "start.what";`.
    let program: BTreeSet<String> = vocabulary
        .lines()
        .filter_map(|l| l.split("= \"start.").nth(1))
        .filter_map(|rest| rest.split('"').next())
        .map(|name| format!("start.{name}"))
        .collect();
    assert!(
        program.len() >= 20,
        "the vocabulary's start events: {program:?}"
    );
    for event in &program {
        assert!(
            watching.contains(&format!("`{event}`")),
            "the guide's table lacks `{event}`"
        );
    }
    // The guide names no event the program does not have.
    for part in watching.split("`start.").skip(1) {
        let name = part.split('`').next().unwrap_or_default();
        assert!(
            program.contains(&format!("start.{name}")),
            "the guide names `start.{name}`, which the program does not say"
        );
    }
    // The request line: the fields in the order `request_line` writes them.
    assert!(
        logline.contains(".word(vocabulary::field::METHOD, method)")
            && logline.contains(".word(\"route\", route)")
            && logline.contains(".count(\"status\", u64::from(status))")
            && logline.contains(".count(\"ms\", millis)"),
        "the request line's fields are not the ones the guide shows"
    );
    assert!(
        watching.contains("event=request request=")
            && watching.contains(" method=GET route=/{slug}/{*title} status=200 ms=45"),
        "the guide shows the request line"
    );
    for word in [
        "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other",
    ] {
        assert!(
            vocabulary.contains(&format!("= \"{word}\";"))
                && watching.contains(&format!("`{word}`")),
            "the method word {word} is in the program and the guide"
        );
    }
    // The first line a start writes has the fields the guide shows.
    let serve = read(root().join("src/serve.rs"));
    for field in [
        "VERSION", "BIND", "CONFINED", "SIGNING", "FLOOR", "PRIKK", "WIKIS",
    ] {
        assert!(
            serve.contains(&format!("field::{field}")),
            "the start's line no longer has {field}"
        );
    }
    for shown in [
        "version=",
        "bind=",
        "confined=",
        "signing=",
        "floor=",
        "prikk=",
        "wikis=",
    ] {
        assert!(
            watching.contains(shown),
            "the guide's start line lacks {shown}"
        );
    }
}

/// RFC 013 D-12, acceptance criterion 6: the removal page begins with what a removal does not reach, in the program's words, and the
/// same list is the plan's, the outcome's and SECURITY.md's. **A test holds its first lines.**
const REMOVAL_FIRST_LINES: &str = "A removal cannot reach everything, and you are to know what before you begin. This is what it does not reach:";

#[test]
fn the_removal_page_begins_with_what_it_does_not_reach_in_the_programs_words() {
    use inklkunn_core::removal::NOT_REACHED;
    let page = read(book().join("operator-removal.md"));
    assert!(
        pages().iter().any(|(n, _)| n == "operator-removal.md"),
        "the page is in the summary"
    );
    assert_eq!(first_paragraph(&page), REMOVAL_FIRST_LINES);
    // The list follows at once, line for line, in the plan's order, and nothing else comes between the first paragraph and it.
    let after: Vec<&str> = page
        .lines()
        .skip_while(|l| l.trim().is_empty() || l.starts_with('#'))
        .skip_while(|l| !l.trim().is_empty())
        .skip_while(|l| l.trim().is_empty())
        .take_while(|l| l.starts_with("- "))
        .collect();
    assert_eq!(after.len(), NOT_REACHED.len(), "{after:?}");
    for (line, expected) in after.iter().zip(NOT_REACHED) {
        assert_eq!(line.trim_start_matches("- "), *expected);
    }
    // The claim, said once, in the words the RFC gives.
    assert!(collapse(&page).contains(
        "no line of what you remove survives whole anywhere inklkunn reads or writes, except where the plan lists it."
    ));
    // SECURITY.md has the same list.
    let security = read(root().join("../../SECURITY.md"));
    for line in NOT_REACHED {
        assert!(
            security.contains(&format!("- {line}")),
            "SECURITY.md lacks: {line}"
        );
    }
}
