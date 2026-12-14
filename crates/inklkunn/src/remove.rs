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

use std::sync::Arc;

use inklkunn_core::recovery::needs_recovery;
use inklkunn_core::removal::{
    ActRow, AppealStanding, PlanInputs, digest, list_acts, plan, report, sealed_blocks,
};
use inklkunn_core::{Signer, SignerConfig, StoreActs};
use inklkunn_prikk::{Point, Storage};
use inklkunn_store::{HiddenItemKind, HiddenParts, WikiRecord};

use crate::admin::{environment, existing_store};
use crate::backup::archive::utc;
use crate::config::Settings;
use crate::keys::find_wiki;

/// The usage text.
pub(crate) const USAGE: &str = "usage: inklkunn [--dev-unconfined] wiki remove <wiki> --list\n       \
inklkunn [--dev-unconfined] wiki remove <wiki> --plan --act <id> [--act <id>]...\n       \
inklkunn [--dev-unconfined] wiki remove <wiki> --act <id> [--act <id>]... --plan-digest <digest>\n       \
inklkunn [--dev-unconfined] wiki remove <wiki> --abandon | --finish\n\
<wiki> is the wiki's slug or id. `--list` prints every hide act in force: its id, the kind of item, the item's id, the views, the parts, the reason's category, the date and how the appeals against it stand (never content, a path or a name). `--plan` reads everything and writes nothing: it says what the removal of the named acts would do, what it refuses and why, what it lists for you to judge, how long the wiki would take no changes, and what removal does not reach; it ends with the digest the run needs. The run (`--plan-digest`) refuses if anything the plan covered has changed.";

/// A command line that was not understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Usage(pub String);

/// What was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// `--list`.
    List { wiki: String },
    /// `--plan --act <id>...`.
    Plan { wiki: String, acts: Vec<String> },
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
        [] => {
            return Err(usage(
                "say what to do: --list, --plan, --abandon or --finish",
            ));
        }
        _ => {}
    }
    let mut plan = false;
    let mut acts: Vec<String> = Vec::new();
    let mut it = flags.iter();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--plan" => plan = true,
            "--act" => {
                let id = it.next().ok_or_else(|| usage("--act takes an act id"))?;
                if !acts.contains(id) {
                    acts.push(id.clone());
                }
            }
            other => {
                return Err(usage(&format!(
                    "`{other}` is not a flag of `wiki remove` here"
                )));
            }
        }
    }
    match (plan, acts.is_empty()) {
        (true, false) => Ok(Command::Plan {
            wiki: wiki.clone(),
            acts,
        }),
        (true, true) => Err(usage("--plan takes the acts to remove: --act <id>")),
        (false, _) => Err(usage("that is not a form of `wiki remove`")),
    }
}

/// Run a parsed command; the process's exit status.
pub(crate) fn execute(
    command: &Command,
    settings: &Settings,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let result = match command {
        Command::List { wiki } => list(settings, wiki, out, err),
        Command::Plan { wiki, acts } => plan_command(settings, wiki, acts, out, err),
    };
    let _ = now;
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

/// One line of the list.
fn row_line(row: &ActRow, views: Option<&Vec<String>>) -> String {
    let views = match (row.kind, views) {
        (HiddenItemKind::PageRevision, Some(v)) if !v.is_empty() => v.join(", "),
        (HiddenItemKind::PageRevision, Some(_)) => "none (not in any view)".to_owned(),
        (HiddenItemKind::PageRevision, None) => "not read".to_owned(),
        _ => "-".to_owned(),
    };
    format!(
        "act {}  {}  item {}  views {}  parts {}  hides {}  reason {}  hidden {}  appeal {}",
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
        }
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
    for row in &rows {
        let _ = writeln!(
            out,
            "{}",
            row_line(row, views.as_ref().and_then(|v| v.get(&row.item)))
        );
    }
    Ok(())
}

/// The format a prikk makes a new repository in when it makes one only (before 0.62.0, which can be asked for another).
fn made_format(version: (u64, u64, u64)) -> Option<u64> {
    match version {
        v if v < (0, 57, 0) => Some(7),
        v if v < (0, 61, 0) => Some(8),
        v if v < (0, 62, 0) => Some(9),
        _ => None,
    }
}

/// The repository's format as its marker says.
fn format_of(repo: &std::path::Path) -> Option<u64> {
    std::fs::read_to_string(repo.join(".prikk/FORMAT"))
        .ok()?
        .trim()
        .parse()
        .ok()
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

/// `--plan`: reads everything, writes nothing, applies nothing.
fn plan_command(
    settings: &Settings,
    wiki: &str,
    acts: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let store = Arc::new(existing_store(settings)?);
    let record = find_wiki(&store, wiki)?;
    let env = environment(settings, err)?;
    let repo = env.layout.repo_dir(&record.id);
    let ledger = Arc::new(inklkunn_core::StoreLedger::new(
        store.clone(),
        store.clone(),
    ));
    let signer = Signer::open(
        SignerConfig::new(
            settings.prikk.clone(),
            env.sandbox.clone(),
            env.layout.clone(),
            &settings.key_dir,
            &settings.secret_file,
            &settings.seed_dir,
        ),
        ledger,
    )
    .map_err(|e| format!("the signer could not be opened: {e}"))?;
    let unfinished_retirement = signer
        .unfinished_retirement(&record.id)
        .map_err(|e| format!("the key record could not be read: {e}"))?
        .is_some();
    let flagged = !needs_recovery(&*store, &*store, &record.id, None)
        .map_err(|e| format!("whether the wiki needs recovery could not be read ({e})"))?
        .is_empty();
    let version = inklkunn_prikk::parse_version(env.storage.version());
    let records = StoreActs::new(store.clone(), store.clone());
    let sealed = sealed_blocks(&records, &record.id).map_err(|e| e.to_string())?;
    let inputs = PlanInputs {
        wiki: &record,
        repo: &repo,
        storage: &env.storage,
        gov: &*store,
        proposals: &*store,
        removals: &*store,
        sealed: &sealed,
        flagged,
        unfinished_retirement,
        prikk: env.storage.version().to_owned(),
        repository_format: format_of(&repo),
        made_format: version.and_then(made_format),
    };
    let made = plan(&inputs, acts).map_err(|e| e.to_string())?;
    let token = if made.is_runnable() {
        let key = random_key()?;
        let mac = digest(&key, &made);
        Some(format!("{key}.{mac}"))
    } else {
        None
    };
    for line in report(&made, &record.slug.to_string(), &utc, token.as_deref()) {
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
