//! `inklkunn wiki remove <wiki>`: permanent removal of what moderation hid (RFC 013; handoff 013 RM-T3, RM-T4).
//!
//! ```text
//! inklkunn wiki remove <wiki> --list
//! inklkunn wiki remove <wiki> --plan --act <id> [--act <id>]...
//! inklkunn wiki remove <wiki> --act <id> [--act <id>]... --plan-digest <digest>
//! inklkunn wiki remove <wiki> --abandon
//! inklkunn wiki remove <wiki> --finish
//! ```
//!
//! The operator's alone: nothing here runs from the web. **No line this command prints says a content, a path or a name**:
//! ids, counts, categories, dates and line numbers.

use std::io::Write;

pub(crate) mod compact;
pub(crate) mod delete;
pub(crate) mod run;
pub(crate) use run::{Settled, settle_on_start};
mod world;

use inklkunn_core::removal::selection::MAX_NAME_BYTES;
use inklkunn_core::removal::{
    ActRow, AppealStanding, SecretName, Selection, digest, list_acts, report,
};
use inklkunn_prikk::{Point, Storage};
use inklkunn_store::{HiddenItemKind, HiddenParts, RemovalStore, WikiRecord};

use crate::admin::{environment, existing_store};
use crate::backup::archive::utc;
use crate::config::Settings;
use crate::keys::find_wiki;
use world::World;

/// The usage text.
pub(crate) const USAGE: &str = "usage: inklkunn [--dev-unconfined] wiki remove <wiki> --list\n       \
inklkunn [--dev-unconfined] wiki remove <wiki> --plan [--all] --act <id> [--act <id>]...\n       \
inklkunn [--dev-unconfined] wiki remove <wiki> --act <id> [--act <id>]... --plan-digest <digest>\n       \
inklkunn [--dev-unconfined] wiki remove <wiki> --abandon | --finish\n\
<wiki> is the wiki's slug or id. `--list` prints every hide act in force: its id, the kind of item, the item's id, the views, the parts, the reason's category, the date and how the appeals against it stand (never content, a path or a name). `--plan` reads everything and writes nothing: it says what the removal of the named acts would do, what it refuses and why, what it lists for you to judge, how long the wiki would take no changes, and what removal does not reach; it prints at most 100 entries of each list, or every entry with `--all`, and ends with the digest the run needs. The run (`--plan-digest`) refuses if anything the plan covered has changed.";

/// A command line that was not understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Usage(pub String);

/// What was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// `--list`.
    List { wiki: String },
    /// `--plan --act <id>...`.
    Plan {
        wiki: String,
        acts: Vec<String>,
        /// `--all`: every entry of every list is printed.
        all: bool,
        /// `--imported-name -`: an imported author's name, read from standard input, is taken out too.
        imported_name: bool,
    },
    /// `--act <id>... --plan-digest <token>`: the removal.
    Run {
        wiki: String,
        acts: Vec<String>,
        token: String,
        /// `--imported-name -`, as in the plan.
        imported_name: bool,
    },
    /// `--abandon`.
    Abandon { wiki: String },
    /// `--finish`.
    Finish { wiki: String },
}

/// Read `wiki remove`'s arguments (what follows `wiki remove`).
pub(crate) fn parse(args: &[String]) -> Result<Command, Usage> {
    let usage = |why: &str| Usage(format!("{why}\n{USAGE}"));
    let Some((wiki, flags)) = args.split_first() else {
        return Err(usage("which wiki?"));
    };
    if wiki.starts_with("--") {
        return Err(usage("name the wiki first"));
    }
    match flags {
        [only] if only == "--list" => return Ok(Command::List { wiki: wiki.clone() }),
        [only] if only == "--abandon" => return Ok(Command::Abandon { wiki: wiki.clone() }),
        [only] if only == "--finish" => return Ok(Command::Finish { wiki: wiki.clone() }),
        [] => {
            return Err(usage(
                "say what to do: --list, --plan, --abandon or --finish",
            ));
        }
        _ => {}
    }
    let mut plan = false;
    let mut all = false;
    let mut token: Option<String> = None;
    let mut acts: Vec<String> = Vec::new();
    let mut imported_name = false;
    let mut it = flags.iter();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--plan" => plan = true,
            "--all" => all = true,
            "--act" => {
                let id = it.next().ok_or_else(|| usage("--act takes an act id"))?;
                if !acts.contains(id) {
                    acts.push(id.clone());
                }
            }
            "--imported-name" => {
                // **The name is never an argument** (a command line is in the process list and the shell's history): it is read from
                // standard input, one line.
                match it.next().map(String::as_str) {
                    Some("-") if !imported_name => imported_name = true,
                    Some("-") => return Err(usage("--imported-name is given once")),
                    _ => {
                        return Err(usage(
                            "--imported-name takes `-`: the name is read from standard input, one line, and is never an argument",
                        ));
                    }
                }
            }
            "--plan-digest" => {
                let t = it
                    .next()
                    .ok_or_else(|| usage("--plan-digest takes the digest a plan printed"))?;
                if token.replace(t.clone()).is_some() {
                    return Err(usage("--plan-digest is given once"));
                }
            }
            other => {
                return Err(usage(&format!(
                    "`{other}` is not a flag of `wiki remove` here"
                )));
            }
        }
    }
    if all && !plan {
        return Err(usage("--all goes with --plan"));
    }
    let nothing = acts.is_empty() && !imported_name;
    match (plan, nothing, token) {
        (true, false, None) => Ok(Command::Plan {
            wiki: wiki.clone(),
            acts,
            all,
            imported_name,
        }),
        (true, true, _) => Err(usage(
            "--plan takes what to remove: --act <id>, or --imported-name -",
        )),
        (true, false, Some(_)) => Err(usage(
            "--plan makes the digest; --plan-digest takes it to the run",
        )),
        (false, false, Some(token)) => Ok(Command::Run {
            wiki: wiki.clone(),
            acts,
            token,
            imported_name,
        }),
        (false, true, Some(_)) => Err(usage(
            "the run takes what the plan was made for: --act <id>, or --imported-name -",
        )),
        (false, _, None) => Err(usage(
            "the run needs the digest of a plan: --plan-digest <digest>",
        )),
    }
}

/// Run a parsed command; the process's exit status.
pub(crate) fn execute(
    command: &Command,
    settings: &Settings,
    now: i64,
    input: &mut dyn std::io::Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let result = match command {
        Command::List { wiki } => list(settings, wiki, out, err),
        Command::Plan {
            wiki,
            acts,
            all,
            imported_name,
        } => selection_of(acts, *imported_name, input)
            .and_then(|selection| plan_command(settings, wiki, &selection, *all, out, err)),
        Command::Run {
            wiki,
            acts,
            token,
            imported_name,
        } => selection_of(acts, *imported_name, input)
            .and_then(|selection| run::run(settings, wiki, &selection, token, now, out, err)),
        Command::Abandon { wiki } => run::abandon(settings, wiki, now, out, err),
        Command::Finish { wiki } => run::finish(settings, wiki, now, out, err),
    };
    match result {
        Ok(()) => 0,
        Err(why) => {
            let _ = writeln!(err, "inklkunn: {why}");
            1
        }
    }
}

/// The words of a kind of item.
fn kind_word(kind: HiddenItemKind) -> &'static str {
    match kind {
        HiddenItemKind::ProposalComment => "proposal comment",
        HiddenItemKind::ClaimComment => "claim comment",
        HiddenItemKind::ProposalRevision => "proposal revision",
        HiddenItemKind::PageRevision => "page revision",
    }
}

/// The parts a hide covers, as words.
fn parts_words(parts: HiddenParts) -> String {
    let mut words = Vec::new();
    if parts.content {
        words.push("content");
    }
    if parts.summary {
        words.push("summary");
    }
    if parts.author {
        words.push("author");
    }
    words.join(", ")
}

/// The views whose history holds the block, read from the repository; `None` where it could not be read.
fn views_of(
    env: &crate::admin::Env,
    record: &WikiRecord,
    wanted: &[&str],
) -> Option<std::collections::BTreeMap<String, Vec<String>>> {
    let repo = env.layout.repo_dir(&record.id);
    let views = env.storage.all_views(&repo).ok()?;
    let mut found: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for view in views.views {
        let history = env
            .storage
            .history(
                &repo,
                &Point::View(view.name.clone()),
                Some(u32::MAX.into()),
            )
            .ok()?;
        for block in history.blocks {
            if wanted.contains(&block.block_id.as_str()) {
                found
                    .entry(block.block_id)
                    .or_default()
                    .push(view.name.clone());
            }
        }
    }
    Some(found)
}

/// One line of the list. **A hide that a removal removed says so** (RM-R, ruling 5), as the tombstone does, whichever of its parts it hid
/// (the content, the summary, the author, or any of them together: RM-S5): the act stays in force, and a plan that names it says nothing is
/// left of it.
fn row_line(row: &ActRow, views: Option<&Vec<String>>, removed: Option<i64>) -> String {
    let views = match (row.kind, views) {
        (HiddenItemKind::PageRevision, Some(v)) if !v.is_empty() => v.join(", "),
        (HiddenItemKind::PageRevision, Some(_)) => "none (not in any view)".to_owned(),
        (HiddenItemKind::PageRevision, None) => "not read".to_owned(),
        _ => "-".to_owned(),
    };
    format!(
        "act {}  {}  item {}  views {}  parts {}  hides {}  reason {}  hidden {}  appeal {}{}",
        row.act,
        kind_word(row.kind),
        row.item,
        views,
        parts_words(row.parts),
        row.hides,
        row.category.as_str(),
        utc(row.at),
        match row.appeal {
            AppealStanding::None => "none",
            AppealStanding::Open => "open (decide it first)",
            AppealStanding::Upheld => "decided, the act stands",
        },
        removed.map_or_else(String::new, |at| format!("  removed {}", utc(at)))
    )
}

/// `--list`.
fn list(
    settings: &Settings,
    wiki: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let store = existing_store(settings)?;
    let record = find_wiki(&store, wiki)?;
    let rows = list_acts(&store, &record.id)
        .map_err(|e| format!("the moderation log could not be read ({e})"))?;
    let _ = writeln!(
        out,
        "{} hide act(s) in force in wiki {} ({})",
        rows.len(),
        record.slug,
        record.id
    );
    if rows.is_empty() {
        return Ok(());
    }
    let pages: Vec<&str> = rows
        .iter()
        .filter(|r| r.kind == HiddenItemKind::PageRevision)
        .map(|r| r.item.as_str())
        .collect();
    // The views are the repository's to say: where prikk cannot be asked, the list says so and goes on.
    let views = if pages.is_empty() {
        None
    } else {
        match environment(settings, err) {
            Ok(env) => views_of(&env, &record, &pages),
            Err(_) => None,
        }
    };
    let removed = store
        .removed_hides(&record.id)
        .map_err(|e| format!("the removals made could not be read ({e})"))?;
    for row in &rows {
        let _ = writeln!(
            out,
            "{}",
            row_line(
                row,
                views.as_ref().and_then(|v| v.get(&row.item)),
                removed.get(row.act.as_str()).copied()
            )
        );
    }
    Ok(())
}

/// A random key for a plan's digest: 16 bytes of the system's, in hex.
fn random_key() -> Result<String, String> {
    use std::io::Read;
    let mut bytes = [0_u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| format!("a random key could not be read ({})", e.kind()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// What the command line asks to remove: the acts, and the imported author's name read from standard input where `--imported-name -`
/// says so. **The name is read, compared and dropped: no message says it, and nothing here prints it.**
fn selection_of(
    acts: &[String],
    imported_name: bool,
    input: &mut dyn std::io::Read,
) -> Result<Selection, String> {
    let imported = if imported_name {
        let mut line = Vec::new();
        let limit = u64::try_from(MAX_NAME_BYTES).unwrap_or(512) + 2;
        std::io::Read::take(&mut *input, limit)
            .read_until_newline(&mut line)
            .map_err(|e| format!("standard input could not be read ({})", e.kind()))?;
        let text = String::from_utf8(line)
            .map_err(|_| "the name on standard input is not text".to_owned())?;
        Some(SecretName::parse(&text).ok_or(
            "standard input holds no name: one line, not empty, with no leading or trailing space, no control character and at most 512 bytes",
        )?)
    } else {
        None
    };
    Ok(Selection {
        acts: acts.to_vec(),
        deleted: None,
        imported_name: imported,
    })
}

/// Read one line from a reader, a byte at a time (a line end ends it, and stays in the line): nothing is read past it.
trait ReadLine {
    fn read_until_newline(&mut self, into: &mut Vec<u8>) -> std::io::Result<()>;
}

impl<R: std::io::Read> ReadLine for R {
    fn read_until_newline(&mut self, into: &mut Vec<u8>) -> std::io::Result<()> {
        let mut byte = [0_u8; 1];
        while self.read(&mut byte)? == 1 {
            let Some(&b) = byte.first() else { break };
            into.push(b);
            if b == b'\n' {
                break;
            }
        }
        Ok(())
    }
}

/// `--plan`: reads everything, writes nothing, applies nothing.
fn plan_command(
    settings: &Settings,
    wiki: &str,
    selection: &Selection,
    all: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let world = World::open(settings, wiki, err)?;
    let made = world.plan(selection, None)?;
    let token = if made.is_runnable() {
        let key = random_key()?;
        let mac = digest(&key, &made);
        Some(format!("{key}.{mac}"))
    } else {
        None
    };
    for line in report(
        &made,
        &world.record.slug.to_string(),
        &utc,
        token.as_deref(),
        all,
    ) {
        let _ = writeln!(out, "{line}");
    }
    // A plan that refuses is an answer, and the exit says so.
    if made.is_runnable() {
        Ok(())
    } else {
        Err("the removal is refused; the plan says why".to_owned())
    }
}

#[cfg(test)]
mod tests;
