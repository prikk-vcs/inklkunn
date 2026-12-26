//! `inklkunn account delete <login | account id>` (RFC 013 D-9; handoff 013 RM-T6): the operator deletes an account.
//!
//! ```text
//! inklkunn account delete <account> --plan [--all]
//! inklkunn account delete <account> --plan-digest <digest>
//! ```
//!
//! **The plan** reads every wiki: the account's role, its open proposals and open appeals there, and (from the history, **by account
//! id**: a person who changed their display name is found under every name they had) what a rebuild without the account's name would
//! do, each wiki's D-3 plan. It is refused while the account is **the last administrator who can sign in** of any wiki (naming the
//! grant command for another account) and while a wiki **cannot be rebuilt** (named, with the reason). **The run** does step 1 at once
//! in the store and then step 2, each wiki in turn, as `wiki remove`'s run does it; the store's record of the wikis done lets a run
//! again go on from it (the operator makes a new plan: a wiki that was rebuilt is not what the first plan read).
//!
//! **No line printed here, no audit event and no record says a name.** Ids, counts, dates, roles and fixed words.

use std::collections::BTreeSet;
use std::io::Write;

use inklkunn_core::removal::{NOT_REACHED, Plan, Selection, digest, digest_of_facts, report};
use inklkunn_store::{
    Account, AccountId, AppealState, AuditOutcome, AuditSink, GovernanceStore, ProposalChange,
    ProposalFilter, ProposalOp, ProposalState, ProposalStore, ProposalTransition, Role, RoleStore,
    SqliteStore, WikiRecord, WikiStore,
};

use super::run;
use super::world::World;
use crate::account::{decide, find_account};
use crate::admin::{Trail, existing_store};
use crate::backup::archive::utc;
use crate::config::Settings;

/// The usage text.
pub(crate) const USAGE: &str = "usage: inklkunn [--dev-unconfined] account delete <login | account id> --plan [--all]\n       \
inklkunn [--dev-unconfined] account delete <login | account id> --plan-digest <digest>\n\
`--plan` reads every wiki and writes nothing: the account's roles, open proposals and open appeals, what each wiki's history says of it, what would be refused and why, and what deleting an account does not reach; it ends with the digest the run needs. The run does at once, in the store: the account is disabled, its sessions and tokens end, its private data is cleared, it is marked deleted, its roles are taken away, its open proposals are withdrawn (its open appeals stay open); then each wiki's history is rebuilt without its name, one wiki at a time.";

/// The words of the audit trail's action.
const ACTION: &str = "account-delete";

/// A command line that was not understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Usage(pub String);

/// What was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// `--plan`.
    Plan { who: String, all: bool },
    /// `--plan-digest <digest>`.
    Run { who: String, token: String },
}

/// Read `account delete`'s arguments (what follows `account delete`).
pub(crate) fn parse(args: &[String]) -> Result<Command, Usage> {
    let usage = |why: &str| Usage(format!("{why}\n{USAGE}"));
    match args {
        [who, flag] if flag == "--plan" && !who.starts_with("--") => Ok(Command::Plan {
            who: who.clone(),
            all: false,
        }),
        [who, plan, all] if plan == "--plan" && all == "--all" && !who.starts_with("--") => {
            Ok(Command::Plan {
                who: who.clone(),
                all: true,
            })
        }
        [who, flag, token] if flag == "--plan-digest" && !who.starts_with("--") => {
            Ok(Command::Run {
                who: who.clone(),
                token: token.clone(),
            })
        }
        [] => Err(usage("which account?")),
        [who, ..] if who.starts_with("--") => Err(usage("name the account first")),
        _ => Err(usage(
            "say what to do: --plan [--all], or --plan-digest <digest>",
        )),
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
        Command::Plan { who, all } => plan_command(settings, who, *all, out, err),
        Command::Run { who, token } => run_command(settings, who, token, now, out, err),
    };
    match result {
        Ok(()) => 0,
        Err(why) => {
            let _ = writeln!(err, "inklkunn: {why}");
            1
        }
    }
}

/// How a wiki's history stands as to the account.
enum History {
    /// The wiki's history was rebuilt without it already (the store's record of wikis done).
    Done,
    /// Nothing in the wiki's history names the account (by id): nothing to rebuild.
    NotNamed,
    /// The plan of the rebuild, which says what it would do and what refuses it.
    Planned(Box<Plan>),
    /// The wiki's history could not be planned at all.
    Unplanned(String),
}

/// What one wiki holds of the account.
struct WikiFacts {
    record: WikiRecord,
    role: Option<Role>,
    proposals: Vec<String>,
    appeals: Vec<String>,
    /// The account is the last administrator who can sign in.
    last_admin: bool,
    history: History,
}

impl WikiFacts {
    /// Whether this wiki refuses the deletion, and why.
    fn refusals(&self, who: &str) -> Vec<String> {
        let slug = &self.record.slug;
        let mut out = Vec::new();
        if self.last_admin {
            out.push(format!(
                "wiki {slug}: the account is the last administrator who can sign in. Give another account the admin role first: `inklkunn account grant <login | account id> admin {slug}`, then plan again ({who} is deleted after that)."
            ));
        }
        match &self.history {
            History::Planned(plan) if !plan.is_runnable() => out.push(format!(
                "wiki {slug}: the history cannot be rebuilt now; its plan says why (`inklkunn wiki remove {slug} --plan --act <id>` reads the same wiki). The account is not deleted while any wiki cannot be rebuilt."
            )),
            History::Unplanned(why) => out.push(format!(
                "wiki {slug}: the history could not be planned ({why})."
            )),
            _ => {}
        }
        out
    }
}

/// The proposals of the account that are open, in the wiki.
fn open_proposals(
    store: &SqliteStore,
    wiki: &inklkunn_store::WikiId,
    account: &AccountId,
) -> Result<Vec<inklkunn_store::ProposalRecord>, String> {
    let filter = ProposalFilter {
        states: Some(vec![
            ProposalState::Draft,
            ProposalState::HeldForReview,
            ProposalState::NeedsRevision,
        ]),
        author: Some(account.clone()),
    };
    store
        .proposals(wiki, &filter, Some(account))
        .map_err(|e| format!("the proposals could not be read ({e})"))
}

/// Is there another administrator of the wiki who can sign in?
fn others_can_administer(
    store: &SqliteStore,
    record: &WikiRecord,
    account: &AccountId,
) -> Result<bool, String> {
    for grant in store
        .grants_in(&record.id)
        .map_err(|e| format!("the roles could not be read ({e})"))?
    {
        if grant.role == Role::Admin
            && grant.account != *account
            && store
                .can_sign_in(&grant.account)
                .map_err(|e| format!("an account could not be read ({e})"))?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Everything the plan reads, wiki by wiki, in the wikis' id order.
fn read_wikis(
    settings: &Settings,
    store: &SqliteStore,
    account: &Account,
    done: &BTreeSet<inklkunn_store::WikiId>,
    err: &mut dyn Write,
) -> Result<Vec<WikiFacts>, String> {
    let mut wikis = store
        .list()
        .map_err(|e| format!("the wikis could not be read ({e})"))?;
    wikis.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
    let selection = Selection {
        deleted: Some(account.id.clone()),
        ..Selection::default()
    };
    let mut out = Vec::new();
    for record in wikis {
        let role = store
            .role(&account.id, &record.id)
            .map_err(|e| format!("a role could not be read ({e})"))?;
        let proposals = open_proposals(store, &record.id, &account.id)?
            .into_iter()
            .map(|p| p.id.to_string())
            .collect();
        let appeals = store
            .appeals_by(&record.id, &account.id)
            .map_err(|e| format!("the appeals could not be read ({e})"))?
            .into_iter()
            .filter(|a| a.state == AppealState::Open)
            .map(|a| a.id.to_string())
            .collect();
        let last_admin = role == Some(Role::Admin)
            && store
                .can_sign_in(&account.id)
                .map_err(|e| format!("an account could not be read ({e})"))?
            && !others_can_administer(store, &record, &account.id)?;
        let history = if done.contains(&record.id) {
            History::Done
        } else {
            match World::open(settings, record.id.as_str(), err)
                .and_then(|world| world.plan(&selection, None))
            {
                Ok(plan) if plan.people.read && plan.people.account_changes == 0 => {
                    History::NotNamed
                }
                Ok(plan) => History::Planned(Box::new(plan)),
                Err(why) => History::Unplanned(why),
            }
        };
        out.push(WikiFacts {
            record,
            role,
            proposals,
            appeals,
            last_admin,
            history,
        });
    }
    Ok(out)
}

/// The facts the run's digest covers: the account, and for each wiki what it holds and the digest of its plan.
fn facts_of(key: &str, account: &Account, marked: bool, wikis: &[WikiFacts]) -> Vec<String> {
    let mut facts = vec![format!("account {} marked {marked}", account.id)];
    for w in wikis {
        facts.push(format!(
            "wiki {} role {:?} proposals {} appeals {} last-admin {}",
            w.record.id,
            w.role,
            w.proposals.join(","),
            w.appeals.join(","),
            w.last_admin
        ));
        facts.push(match &w.history {
            History::Done => format!("wiki {} history done", w.record.id),
            History::NotNamed => format!("wiki {} history not named", w.record.id),
            History::Planned(plan) => {
                format!("wiki {} history {}", w.record.id, digest(key, plan))
            }
            History::Unplanned(_) => format!("wiki {} history unplanned", w.record.id),
        });
    }
    facts
}

/// The plan.
fn plan_command(
    settings: &Settings,
    who: &str,
    all: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let store = existing_store(settings)?;
    let account = find_account(&store, who)?;
    let deletion = store
        .account_deletion(&account.id)
        .map_err(|e| format!("the deletion mark could not be read ({e})"))?;
    let done: BTreeSet<_> = deletion
        .as_ref()
        .map(|d| d.wikis.iter().cloned().collect())
        .unwrap_or_default();
    let wikis = read_wikis(settings, &store, &account, &done, err)?;
    let _ = writeln!(out, "Deleting account {}", account.id);
    match &deletion {
        Some(d) => {
            let _ = writeln!(
                out,
                "  it is marked deleted since {}; the history of {} of {} wiki(s) is rebuilt without it already",
                utc(d.at),
                done.len(),
                wikis.len()
            );
        }
        None => {
            let _ = writeln!(
                out,
                "  it is {}; it holds a role in {} wiki(s)",
                if account.disabled {
                    "disabled"
                } else {
                    "enabled"
                },
                wikis.iter().filter(|w| w.role.is_some()).count()
            );
        }
    }
    let mut refusals = Vec::new();
    for w in &wikis {
        let named = match &w.history {
            History::Done => "its history is rebuilt without the account already".to_owned(),
            History::NotNamed => "no change of its history names the account".to_owned(),
            History::Planned(plan) => format!(
                "{} change(s) of its history name the account{}",
                plan.people.account_changes,
                if plan.is_runnable() {
                    ""
                } else {
                    "; the history CANNOT BE REBUILT now"
                }
            ),
            History::Unplanned(_) => "its history could not be planned".to_owned(),
        };
        let _ = writeln!(
            out,
            "  wiki {} ({}): role {}; {} open proposal(s); {} open appeal(s); {named}",
            w.record.slug,
            w.record.id,
            w.role.map_or("none", Role::as_str),
            w.proposals.len(),
            w.appeals.len()
        );
        refusals.extend(w.refusals(who));
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Step 1, at once, in the store: the account is disabled; its sessions and tokens end; its login, password, linked identities, watches, inbox, token labels, drafts and display name are cleared; it is marked deleted; its roles are taken away (each recorded as the operator's decision); its open proposals are withdrawn. Its open appeals stay open, to be decided as any other."
    );
    let _ = writeln!(
        out,
        "Step 2, each wiki whose history names it, in turn: the history is rebuilt (as `wiki remove` rebuilds it) with the account's name taken out of `Proposed-By` and `Accepted-By` and its id kept; every surface then shows it as a former member, never as a name."
    );
    let _ = writeln!(
        out,
        "What stays, attributed to the former member: its accepted changes, comments, decisions and moderation acts; the account row, its id, and the time it was made."
    );
    let _ = writeln!(out, "What this does not reach:");
    for line in NOT_REACHED {
        let _ = writeln!(out, "  - {line}");
    }
    let _ = writeln!(
        out,
        "  - A name written in a summary, a page or a comment is text, not a name this selects: `wiki remove --plan` lists where one is found, and a moderator hides it as text."
    );
    for w in &wikis {
        if let History::Planned(plan) = &w.history {
            let _ = writeln!(out);
            let _ = writeln!(out, "The plan of wiki {}:", w.record.slug);
            for line in report(plan, w.record.slug.as_str(), &utc, None, all) {
                let _ = writeln!(out, "  {line}");
            }
        }
    }
    let _ = writeln!(out);
    if !refusals.is_empty() {
        let _ = writeln!(out, "The deletion is refused:");
        for line in &refusals {
            let _ = writeln!(out, "  - {line}");
        }
        return Err("the deletion is refused; the plan says why".to_owned());
    }
    let key = super::random_key()?;
    let mac = digest_of_facts(&key, &facts_of(&key, &account, deletion.is_some(), &wikis));
    let _ = writeln!(out, "The digest the run needs: {key}.{mac}");
    let _ = writeln!(
        out,
        "Run: inklkunn account delete {} --plan-digest {key}.{mac}",
        account.id
    );
    Ok(())
}

/// The run.
fn run_command(
    settings: &Settings,
    who: &str,
    token: &str,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let (key, mac) = token
        .split_once('.')
        .filter(|(k, m)| !k.is_empty() && m.len() == 64)
        .ok_or("the plan digest is not one a plan printed (`<key>.<digest>`)")?;
    let store = existing_store(settings)?;
    let account = find_account(&store, who)?;
    let deletion = store
        .account_deletion(&account.id)
        .map_err(|e| format!("the deletion mark could not be read ({e})"))?;
    let done: BTreeSet<_> = deletion
        .as_ref()
        .map(|d| d.wikis.iter().cloned().collect())
        .unwrap_or_default();
    let wikis = read_wikis(settings, &store, &account, &done, err)?;
    let refusals: Vec<String> = wikis.iter().flat_map(|w| w.refusals(who)).collect();
    if !refusals.is_empty() {
        for line in &refusals {
            let _ = writeln!(out, "{line}");
        }
        return Err("the deletion is refused; the plan says why".to_owned());
    }
    if digest_of_facts(key, &facts_of(key, &account, deletion.is_some(), &wikis)) != mac {
        return Err("what the plan covered has changed since it was made: nothing was done; make a new plan".to_owned());
    }
    let resource = format!("account:{}", account.id);
    let trail = Trail::new(&store as &dyn AuditSink, now);
    trail.begin(ACTION, &resource, "begun")?;

    // ---- step 1: at once, in the store ----
    if deletion.is_none() {
        store
            .delete_account(&account.id, now)
            .map_err(|e| format!("the account could not be deleted ({e})"))?;
        let _ = writeln!(
            out,
            "step 1 of 2: the account is disabled, its private data is cleared, and it is marked deleted"
        );
    }
    if run::killed("deleted") {
        return Err(run::kill_words("deleted"));
    }
    for w in &wikis {
        if w.role.is_some() {
            decide(&store, &account.id, &w.record.id, None, now)
                .map_err(|e| format!("a role could not be taken away ({e})"))?;
        }
        for p in open_proposals(&store, &w.record.id, &account.id)? {
            store
                .change_proposal(&ProposalChange {
                    transition: ProposalTransition {
                        proposal: p.id.clone(),
                        op: ProposalOp::Withdraw,
                        from: Some(p.state),
                        to: ProposalState::Withdrawn,
                        actor: account.id.clone().into(),
                        reason: Some("the account was deleted".to_owned()),
                        at: now,
                    },
                    text: None,
                    revision: None,
                    superseded_by: None,
                })
                .map_err(|e| format!("a proposal could not be withdrawn ({e})"))?;
        }
    }
    let _ = writeln!(
        out,
        "step 1 of 2: its roles are taken away and its open proposals are withdrawn; its open appeals stay open"
    );

    // ---- step 2: each wiki, in turn ----
    let mut still = Vec::new();
    for w in &wikis {
        match &w.history {
            History::Done => continue,
            History::NotNamed => {}
            History::Planned(plan) => {
                let wiki_token = format!("{key}.{}", digest(key, plan));
                let selection = Selection {
                    deleted: Some(account.id.clone()),
                    ..Selection::default()
                };
                if let Err(why) = run::run(
                    settings,
                    w.record.id.as_str(),
                    &selection,
                    &wiki_token,
                    now,
                    out,
                    err,
                ) {
                    let _ = writeln!(
                        out,
                        "wiki {}: not rebuilt ({why}); its history still carries the account's name",
                        w.record.slug
                    );
                    still.push(w.record.slug.to_string());
                    // The wikis after it are not begun: one unfinished removal at a time.
                    break;
                }
            }
            History::Unplanned(_) => {
                still.push(w.record.slug.to_string());
                break;
            }
        }
        store
            .record_deletion_wiki(&account.id, &w.record.id, now)
            .map_err(|e| format!("the wiki could not be recorded as done ({e})"))?;
        let _ = writeln!(
            out,
            "wiki {}: done; its history no longer carries the account's name",
            w.record.slug
        );
        if run::killed("between-wikis") {
            return Err(run::kill_words("between-wikis"));
        }
    }
    if still.is_empty() {
        trail.finish(ACTION, &resource, AuditOutcome::Allowed, "done")?;
        let _ = writeln!(
            out,
            "The account {} is deleted. Backups, exports and archives made before now still hold what they held (see the plan's list); `inklkunn compact` is due (with `serve` stopped).",
            account.id
        );
        Ok(())
    } else {
        trail.finish(
            ACTION,
            &resource,
            AuditOutcome::Failed,
            "stopped: a wiki was not rebuilt",
        )?;
        Err(format!(
            "the account is deleted in the store, but the history of wiki(s) {} still carries its name; make a new plan and run again to go on from where it stopped (`inklkunn wiki remove <wiki> --finish` first, if a removal there is unfinished)",
            still.join(", ")
        ))
    }
}
