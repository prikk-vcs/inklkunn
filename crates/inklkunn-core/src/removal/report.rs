//! **What the plan says, and what it says it cannot reach** (RFC 013 D-3, D-10). The report is in D-3's order and ends with the
//! digest the run needs; **every sentence is ids, counts, categories, dates and line numbers**, and every refusal names its way
//! forward.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::history::Unreadable;
use super::types::{AuthorLink, Holder, Place, Plan, Refusal, StringPlace};
use inklkunn_store::{HiddenItemKind, HiddenParts};

/// **What a removal does not reach** (RFC 013 D-10): the one list, in the plan's words, the outcome's, SECURITY.md's and the
/// guide's. First, because it is what an operator most needs to know before they begin.
pub const NOT_REACHED: &[&str] = &[
    "Every backup, export and archive made before the run still holds the content, and a restore of one brings it back, with the old ids.",
    "Copies outside this server: clones, archives given away, another wiki that received this one's history.",
    "The disk's freed blocks (the old repository's files, the store's earlier file), filesystem snapshots and host backups.",
    "The store file's free pages, until `inklkunn compact` has run (with `serve` stopped).",
    "What this plan lists: shared lines, near copies and the strings found, each by place. An edited copy that shares neither a whole line nor eight words in a row (twenty characters in a row, in a script written without spaces) is not found.",
    "The author of a hidden proposal that is still open: the store keeps the link to the account (an id), because it is whose proposal this is; the text is redacted. Close the proposal and plan again to clear it.",
    "The moderation record keeps the account id of the person a hiding was about (`tombstones.affected`) and of the person who appealed (`appeals.appellant`). They are the record of a decision about that person, and how they see, on their own page, what was done to their writing: a hiding whose content was removed is shown there as removed, and nothing in them is a name.",
    "An imported change's source: `Imported-From`, `Imported-Rev` and `Imported-At` stay, and the source names its author.",
    "A name written in free text by someone else, and the same person under an imported history: inklkunn cannot tell them apart.",
    "The name of a hidden author in the person's other changes: one hide takes it out of one change; delete the account to take it out of all.",
    "Old block ids stay in `Rebuilt-From:` and the id map. They commit to the old history but say nothing without it.",
];

fn place(p: &Place) -> String {
    if p.block.is_empty() {
        "a stored copy of a message no change was made of".to_owned()
    } else if p.view.is_empty() {
        p.block.clone()
    } else {
        format!("{} (change {} of {})", p.block, p.number, p.view)
    }
}

fn parts(parts: HiddenParts) -> String {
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

fn kind(kind: HiddenItemKind) -> &'static str {
    match kind {
        HiddenItemKind::ProposalComment => "proposal comment",
        HiddenItemKind::ClaimComment => "claim comment",
        HiddenItemKind::ProposalRevision => "proposal revision",
        HiddenItemKind::PageRevision => "page revision",
    }
}

fn numbers(lines: &[u32]) -> String {
    lines
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Refusal {
    /// The sentence: what refuses, and the way forward.
    pub fn sentence(&self) -> String {
        match self {
            Refusal::NameNotFound => "no change of this wiki's history carries the imported author name that was given (it is compared as the change holds it, whole). Nothing is removed that was not found: check the name and try again.".to_owned(),
            Refusal::NoSuchAct(id) => format!(
                "act {id} is not in this wiki's moderation log. Name an act `inklkunn wiki remove <wiki> --list` prints."
            ),
            Refusal::NotInForce(id) => format!(
                "act {id} is not in force any more (an unhide ended it): there is nothing to remove. Leave act {id} out of the run (`--list` prints the acts in force)."
            ),
            Refusal::OpenAppeal(id) => format!(
                "act {id} has an appeal open against it, and an overturn would undo the act. Decide the appeal first, then plan again."
            ),
            Refusal::Received(view) => format!(
                "the repository holds history received from another wiki ({view}), which is not this wiki's to rebuild. Export the wiki (`inklkunn wiki export <wiki> --bundle <dir>`; what moderation hid stays out of an export) and import it as a new wiki (`inklkunn wiki import-bundle <new-wiki> <dir>`)."
            ),
            Refusal::NotInHistory { act, block } => format!(
                "the change {block} that act {act} hid is in no view of the repository, so there is no history to take it out of. Export the wiki and import it as a new wiki (`inklkunn wiki export`, `inklkunn wiki import-bundle`)."
            ),
            Refusal::UnreadableMessage(block) => format!(
                "the message of change {block} is not one this service's composer writes (an older build, or a change made by hand). The rebuild would sign it again as the wiki's own. Export the wiki and import it as a new wiki (`inklkunn wiki export`, `inklkunn wiki import-bundle`)."
            ),
            Refusal::UnreadableCopy(cell) => format!(
                "the store's copy of a message ({cell}) is not one this service's composer writes, so it cannot be searched for the account, which a copy names by id. Nothing is guessed: the copy is not read, and the deletion cannot be recorded as complete for this wiki. Run `inklkunn wiki recover <wiki> --plan` and `inklkunn status`, and look at the store's copy."
            ),
            Refusal::NotSealedHere(block) => format!(
                "change {block} is not one any record of this service explains (sealed outside inklkunn, or under an adopted key). The rebuild signs everything again with the wiki's key, so it would pass for the wiki's own. Export the wiki and import it as a new wiki (`inklkunn wiki export`, `inklkunn wiki import-bundle`)."
            ),
            Refusal::HistoryUnreadable(why) => match why {
                Unreadable::Storage(at) => format!(
                    "prikk could not answer for {at} (its own words are not printed): nothing is guessed. Run `inklkunn wiki recover <wiki> --plan` and `inklkunn status`, then plan again."
                ),
                Unreadable::TooLong(view) => format!(
                    "view {view} is longer than a removal reads. A removal of this wiki is not possible yet: the hide stays in force."
                ),
                Unreadable::Received(view) => Refusal::Received(view.clone()).sentence(),
                Unreadable::Untraced(block) => format!(
                    "change {block} made an operation that names no single path, so what it wrote cannot be told and nothing is guessed. Export the wiki and import it as a new wiki (`inklkunn wiki export`, `inklkunn wiki import-bundle`; what moderation hid stays out of an export). Until then the hide stays in force."
                ),
                Unreadable::NotATree(block) => format!(
                    "change {block} stands after two different changes in two views: the views are not one history. A removal of this wiki is not possible yet: the hide stays in force."
                ),
                Unreadable::Unrooted(block) => format!(
                    "change {block} begins a view and no view lists a change before it: the history before it is in no view and would never be read. A removal of this wiki is not possible yet: the hide stays in force."
                ),
            },
            Refusal::OpaqueChange(block) => format!(
                "change {block} made an operation inklkunn never writes (a permission change, a link), which a rebuild would leave out. Export the wiki and import it as a new wiki (`inklkunn wiki export`, `inklkunn wiki import-bundle`). Until then the hide stays in force."
            ),
            Refusal::HideNotWritten { act, block } => format!(
                "act {act} hides a file of change {block} that the change did not write, so the hide names nothing a removal can take out. Unhide it (moderation, in the web), hide the file the change wrote, then plan again."
            ),
            Refusal::RevisionMissing { act, block } => format!(
                "the file act {act} hides in change {block} reads as missing in the repository, so it is not shown to be gone and nothing is guessed. `inklkunn wiki recover <wiki> --plan` mends an interrupted write and says so when there is nothing for it to mend; it cannot bring a file back. If the file is lost, restore the wiki from a backup that has it (`inklkunn restore`), then plan again. The hide stays in force."
            ),
            Refusal::RevisionBaseUnreadable { act, revision } => format!(
                "the proposal revision {revision} that act {act} hides is measured against the revision before it, or against the page it was written on, and that could not be read (prikk could not answer, a revision is missing from the store, or the page is not text), so what it added is not known and nothing is guessed. Run `inklkunn wiki recover <wiki> --plan` and `inklkunn status`, then plan again. The hide stays in force."
            ),
            Refusal::RemovedUnreadable { act, block } => format!(
                "the file act {act} hides in change {block} could not be read (prikk could not answer, or it is larger than a removal reads), so it is not shown to be gone and nothing is guessed. Run `inklkunn wiki recover <wiki> --plan` and `inklkunn status`, then plan again. The hide stays in force."
            ),
            Refusal::CellUnreadable { table, column, key } => format!(
                "the store's {table}.{column} row {} holds removed text and is not in the shape this service writes it in, so the run cannot take the text out of it and does not count it as redacted. Restore the store from a backup taken before the row was damaged (`inklkunn restore`), then plan again. The hide stays in force.",
                key.join("/")
            ),
            Refusal::ItemNotFound { act, kind: k, item } => format!(
                "act {act} hides the {} {item}, of which this store holds no row (a store restored from another one?). There is nothing here to remove for it: leave act {act} out of the run. The hide stays in force.",
                kind(*k)
            ),
            Refusal::ViewLogs(Some(view)) => format!(
                "the log of view {view} is not one a rebuild can make again entry for entry (it holds ref updates the rebuild would not repeat), and every id that names a state moves by those entries. A removal of this wiki is not possible yet: the hide stays in force."
            ),
            Refusal::ViewLogs(None) => "the views are not a set a rebuild can walk (a view made from nothing the others list, or from itself). A removal of this wiki is not possible yet: the hide stays in force.".to_owned(),
            Refusal::Flagged => "the wiki is flagged for recovery. Run `inklkunn wiki recover <wiki>` first, then plan again.".to_owned(),
            Refusal::UnfinishedRetirement => "a key retirement of this wiki is unfinished. Finish it (`inklkunn wiki keys finish-retirement <wiki>`) or abandon it (`inklkunn wiki keys abandon-retirement <wiki> --confirm <slug>`), then plan again.".to_owned(),
            Refusal::UnfinishedRemoval(act) => format!(
                "removal act {act} of this wiki is not finished. Run `inklkunn wiki remove <wiki> --finish`, or `--abandon` while it has not reached the store's rewrite."
            ),
            Refusal::FormatUnknown => "the repository's format marker (`.prikk/FORMAT`) is missing or unreadable, and a new repository is never made in a format nobody told. Restore the wiki from a backup (`inklkunn restore`), or export it and import it as a new wiki (`inklkunn wiki export`, `inklkunn wiki import-bundle`).".to_owned(),
            Refusal::FormatNotMade { old } if *old > *super::plan::MADE_FORMATS.end() => format!(
                "the wiki's repository is in format {old}, which no prikk makes from scratch (`init` makes {first} to {last}; only `format upgrade` makes a later one), and a removal builds the new repository in the format of the old one. A removal cannot be run on this wiki.",
                first = super::plan::MADE_FORMATS.start(),
                last = super::plan::MADE_FORMATS.end(),
            ),
            Refusal::FormatNotMade { old } => format!(
                "the wiki's repository is in format {old}, which prikk 0.62.0 and later no longer make, so the running prikk cannot build the new repository in it. Run the removal with a prikk before 0.57.0 (INKLKUNN_PRIKK), which makes format 7."
            ),
            Refusal::Format { old, made } if *old < 8 => format!(
                "the running prikk makes repository format {made} and the wiki's is {old}; only a prikk before 0.57.0 makes format {old}, and prikk 0.62.0 and later cannot. Run the removal with a prikk before 0.57.0 (INKLKUNN_PRIKK)."
            ),
            Refusal::Format { old, made } => format!(
                "the running prikk makes repository format {made} and the wiki's is {old}; a prikk before 0.62.0 cannot make another one. Run the removal with prikk 0.62.0 or later (INKLKUNN_PRIKK), which is asked for the format."
            ),
            Refusal::Holder(Holder {
                removed,
                holder,
                hidden_by,
                at_open_tip,
                hidden_other,
            }) => {
                let tail = match (hidden_by, at_open_tip) {
                    (Some(act), _) => format!(
                        "It is hidden by act {act}, which this run does not name: name act {act} too (`--act {act}`), then plan again."
                    ),
                    (None, _) if *hidden_other => "It is hidden already, but not in a way that removes this text (a hide of another file of the change, or of its summary or author only): hide this file's content too (moderation, in the web), or name an act that does, then plan again.".to_owned(),
                    (None, true) => "It is the tip of a page in an open view, and a tip cannot be hidden: a proposal must change the tip first, then hide this revision and plan again.".to_owned(),
                    (None, false) => "Hide it too (moderation, in the web), or name the act that hides it, then plan again.".to_owned(),
                };
                format!(
                    "the revision {} holds the text that {} added (more than half of its lines, whole). {tail}",
                    place(holder),
                    place(removed)
                )
            }
            Refusal::Unchecked { place: at, why } => format!(
                "the revision {} could not be checked ({why}); the claim cannot rest on a place that was not checked. Make it readable (`inklkunn wiki recover <wiki> --plan`), or hide it and name the act that hides it (`--act`) so that it is removed with this run; then plan again.",
                place(at)
            ),
            Refusal::OpenProposal { proposal, removed } => format!(
                "open proposal {proposal} holds the text of {removed}. A moderator hides that revision, or the proposal is declined; then plan again."
            ),
        }
    }
}

/// The plan's digest, keyed with `key` (a random value the plan prints): over every fact the plan covers (D-3). A fact is
/// covered by its words and never by a content; nothing of one is in what is hashed that is not in the plan's own list.
pub fn digest(key: &str, plan: &Plan) -> String {
    digest_of_facts(key, &plan.facts)
}

/// The digest of a list of facts under a key: the plan's, and (over the plans of every wiki and what an account holds) an account
/// deletion's.
pub fn digest_of_facts(key: &str, facts: &[String]) -> String {
    let mut h = Sha256::new();
    h.update(b"inklkunn-removal-plan/1\0");
    h.update((key.len() as u64).to_be_bytes());
    h.update(key.as_bytes());
    for fact in facts {
        h.update((fact.len() as u64).to_be_bytes());
        h.update(fact.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// How long, in words.
fn duration(seconds: u64) -> String {
    if seconds < 90 {
        format!("{seconds} seconds")
    } else {
        format!("about {} minutes", seconds.div_ceil(60))
    }
}

/// The most places one list prints unless `--all` is given; the digest covers all of them.
const MOST_LISTED: usize = 100;

/// The plan, in D-3's order. `utc` says a moment; `token` is the digest line the run needs (`None` for a plan that refuses).
pub fn report(
    plan: &Plan,
    wiki_name: &str,
    utc: &dyn Fn(i64) -> String,
    token: Option<&str>,
    all: bool,
) -> Vec<String> {
    // `--all` prints every entry of every list.
    let most = if all { usize::MAX } else { MOST_LISTED };
    let more = if all {
        ""
    } else {
        "; `--all` prints every entry"
    };
    let mut out: Vec<String> = Vec::new();
    out.push(format!("removal plan for wiki {wiki_name} ({})", plan.wiki));
    out.push(String::new());
    // What the removal is not, first (D-10).
    out.push("What a removal does not reach:".to_owned());
    out.extend(NOT_REACHED.iter().map(|l| format!("  - {l}")));
    out.push(String::new());
    // What goes.
    if plan.people.account_changes > 0 {
        out.push(format!(
            "A deleted account's name: {} change(s) name it by id; the name goes out of each message, the id stays",
            plan.people.account_changes
        ));
    }
    if plan.people.copies > 0 {
        out.push(format!(
            "A deleted account's name: {} stored copy(ies) of a message that no change was made of (an acceptance that failed or did not finish) name it by id; the name goes out of each copy",
            plan.people.copies
        ));
    }
    if plan.people.imported_changes > 0 {
        out.push(format!(
            "An imported author's name: {} change(s) carry it; it goes out of each message, the kind stays (the name is not shown here)",
            plan.people.imported_changes
        ));
    }
    out.push(format!("Acts named: {}", plan.acts.len()));
    for a in &plan.acts {
        out.push(format!(
            "  act {}: {} {}, {} hide(s), parts {}, reason {}, hidden {}",
            a.act,
            kind(a.kind),
            a.item,
            a.hides,
            parts(a.parts),
            a.category.as_str(),
            utc(a.at)
        ));
        if !a.accepted_as.is_empty() {
            out.push(format!(
                "    accepted as {} change(s) of the history ({}): the hidden part is taken out of each, and the history is rebuilt",
                a.accepted_as.len(),
                a.accepted_as.join(", ")
            ));
        }
        // The author column of a store item is a link to an account (RFC 013 D-1, D-8).
        match a.author_link {
            AuthorLink::NotInQuestion => {}
            AuthorLink::Cleared => {
                out.push(
                    "    author: the link to the account is cleared in the store; the item reads as removed. What else of the item names the person is cleared with it: the steps they took in its log, the comments they wrote on it, the actor of its inbox events and the proposer of each acceptance of it; the events told to them about it (about a comment: those about replies to it) are deleted"
                        .to_owned(),
                );
                // **A store that was made before inbox events recorded their comment** (RM-P5) cannot say which events are about this comment.
                if matches!(
                    a.kind,
                    HiddenItemKind::ProposalComment | HiddenItemKind::ClaimComment
                ) {
                    out.push(
                        "    an event written before the store recorded the comment it is about cannot be told apart: where the store holds one for this person, every event of theirs of kind replied or mentioned about the proposal is deleted"
                            .to_owned(),
                    );
                }
            }
            AuthorLink::AlreadyClear => out.push(
                "    author: the link to the account is already clear (an earlier removal cleared it): already removed"
                    .to_owned(),
            ),
            AuthorLink::KeptOpen => out.push(
                "    author: the link to the account is kept, because the proposal is open; close it and plan again to clear the link"
                    .to_owned(),
            ),
        }
    }
    let mut by: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for a in &plan.acts {
        *by.entry((a.category.as_str(), kind(a.kind))).or_default() += 1;
    }
    if !by.is_empty() {
        out.push("What goes, by reason and kind:".to_owned());
        for ((category, k), n) in by {
            out.push(format!("  {category}: {n} {k} act(s)"));
        }
    }
    out.push(String::new());
    // What refuses.
    if plan.refusals.is_empty() {
        out.push("Nothing refuses this removal.".to_owned());
    } else {
        out.push(format!(
            "The removal is REFUSED, for {} reason(s):",
            plan.refusals.len()
        ));
        for r in &plan.refusals {
            out.push(format!("  - {}", r.sentence()));
        }
    }
    out.push(String::new());
    // What is listed, for the operator to judge.
    out.push("Listed, not refused (the claim excludes them; compare line numbers with *show hidden content*):".to_owned());
    let (shared, near): (Vec<_>, Vec<_>) = plan.partial.iter().partition(|p| !p.near);
    for (title, list) in [
        ("Shared whole lines", &shared),
        (
            "Near copies (a run of eight words, or of twenty characters in a script without spaces)",
            &near,
        ),
    ] {
        out.push(format!("  {title}: {}", list.len()));
        for p in list.iter().take(most) {
            out.push(format!(
                "    {} holds lines {} of {}",
                place(&p.holder),
                numbers(&p.lines),
                place(&p.removed)
            ));
        }
        if list.len() > most {
            out.push(format!(
                "    ... and {} more (the digest covers them{more})",
                list.len() - most
            ));
        }
    }
    out.push(format!(
        "  Removed summaries and names found as strings: {}",
        plan.strings.len()
    ));
    for s in plan.strings.iter().take(most) {
        let at = match &s.at {
            StringPlace::Message(p) => format!("in the message of {}", place(p)),
            StringPlace::Tip(p) => format!("in a page at the tip, written by {}", place(p)),
            StringPlace::Cell { table, column, key } => {
                format!("in the store, {table}.{column} row {}", key.join("/"))
            }
        };
        if s.what == "line" {
            // A removed line, not a summary or a name (RM-K4): it stands in a message the rebuild seals, and only its summary or
            // trailer can take it out.
            out.push(format!(
                "    a removed line of {} stands {at}: remove the summary too to take it out",
                place(&s.of)
            ));
            continue;
        }
        out.push(format!(
            "    the removed {} of {} {at}",
            s.what,
            place(&s.of)
        ));
    }
    if plan.strings.len() > most {
        out.push(format!(
            "    ... and {} more (the digest covers them{more})",
            plan.strings.len() - most
        ));
    }
    let redacted = plan.cells.iter().filter(|c| c.redacted).count();
    let already = plan.cells.iter().filter(|c| c.already).count();
    out.push(format!(
        "  The store's free text that holds it: {} cell(s) the run redacts, {} listed only",
        redacted,
        plan.cells.len() - redacted - already
    ));
    if already > 0 {
        out.push(format!(
            "  Already removed: {already} cell(s) of the items the acts hide hold nothing of them any more (an earlier removal took it out, or the item had no text); the run leaves them as they are"
        ));
    }
    out.push(String::new());
    // What the rebuild does.
    match &plan.rebuild {
        None => out.push(
            "The rebuild: none. Only the store holds what is removed: nothing is rebuilt and no id changes.".to_owned(),
        ),
        Some(r) => {
            out.push(format!(
                "The rebuild: every one of the {} change(s) keeps its place and its number and gets a new id; {} accepted change(s) have records whose ids move with it.",
                r.changes, r.proposals_touched
            ));
            out.push(format!("  Left with no effect: {} change(s)", r.no_effect.len()));
            for p in r.no_effect.iter().take(most) {
                out.push(format!("    {}", place(p)));
            }
            out.push(format!(
                "  The wiki takes no changes for {} (about 0.3 s a change, plus 0.04 s a change per 1,000 blocks, plus one `verify`); the new repository needs about {} MiB beside the old one.",
                duration(r.seconds),
                (r.bytes >> 20).max(1)
            ));
            out.push(format!(
                "  Repository format: {}, kept; prikk: {}",
                plan.format.map_or_else(|| "unknown".to_owned(), |f| f.to_string()),
                plan.prikk
            ));
            out.push("  Views, each made again with its fork point:".to_owned());
            for v in &r.views {
                out.push(format!(
                    "    {}: {} change(s){}{}",
                    v.name,
                    v.changes,
                    if v.closed {
                        "; closed, and closed again by this wiki's key once its own replay and every view made from it are done (it was closed outside inklkunn: who can close a branch is prikk's own matter)"
                    } else {
                        ""
                    },
                    if v.current { "; the current branch" } else { "" }
                ));
            }
            out.push("  The key record is reset: blocks once signed by earlier keys are signed by the current one, every superseded key is marked retired, and one entry says when.".to_owned());
        }
    }
    out.push(String::new());
    match token {
        Some(token) => {
            out.push(format!("plan digest: {token}"));
            out.push(
                "Run it with: inklkunn wiki remove <wiki> --act <id>... --plan-digest <the digest above>".to_owned(),
            );
        }
        None => out.push("There is no digest: a refused plan cannot be run.".to_owned()),
    }
    out
}
