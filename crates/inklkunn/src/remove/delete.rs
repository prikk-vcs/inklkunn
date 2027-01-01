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

use inklkunn_core::removal::{NOT_REACHED, Plan, Selection, digest_of_facts, report};
use inklkunn_store::{
    Account, AccountDeleteStep, AccountId, AppealState, AuditOutcome, AuditSink, GovernanceStore,
    ProposalFilter, ProposalState, ProposalStore, Role, RoleStore, SqliteStore, WikiRecord,
    WikiStore,
};

use super::run;
use super::world::World;
use crate::account::{ID_FORM, find_account};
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
    /// Whether this wiki refuses the deletion, and why. **Once the account is deleted nothing refuses it** (RM-N15): step 1 is done, a wiki
    /// whose history cannot be rebuilt is named by the run and the others go on, and *the account is not deleted while…* would be false.
    fn refusals(&self, marked: bool) -> Vec<String> {
        let slug = &self.record.slug;
        let mut out = Vec::new();
        if marked {
            return out;
        }
        if self.last_admin {
            out.push(format!(
                "wiki {slug}: the account is the last administrator who can sign in. Give another account the admin role first: `inklkunn account grant <login | account id> admin {slug}`, then plan again."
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

/// **Who may read each open proposal of the account** among those who held it (RM-O8), asked of core's authorizer, which is the one the
/// notifier asks before every event: the store tells only these, and never decides by a copy of its rung.
fn readers_of(
    settings: &Settings,
    account: &AccountId,
    accept_from: inklkunn_store::access::Role,
) -> Result<inklkunn_store::Readers, String> {
    use std::sync::Arc;
    let shared = Arc::new(existing_store(settings)?);
    let candidates = shared
        .holders_of_open_proposals(account, accept_from)
        .map_err(|e| format!("the people who held the proposals could not be read ({e})"))?;
    let authorizer = inklkunn_core::Authorizer::new(
        Arc::new(
            inklkunn_core::StoreAuthz::new(shared.clone(), shared.clone())
                .with_restrictions(shared.clone()),
        ),
        shared.clone() as Arc<dyn inklkunn_store::AuditSink>,
    );
    let mut readers = inklkunn_store::Readers::new();
    for (wiki, proposal, holders) in candidates {
        for who in holders {
            if authorizer.account_may_read_proposal(&who, &wiki, &proposal) {
                readers.insert((proposal.clone(), who));
            }
        }
    }
    Ok(readers)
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
        // D-9's one rule, the store's (RM-N6): the account is the last administrator who can sign in, and step 1 asks the same.
        let last_admin = store
            .is_last_administrator(&account.id, &record.id)
            .map_err(|e| format!("the administrators could not be read ({e})"))?;
        let history = if done.contains(&record.id) {
            History::Done
        } else {
            match World::open(settings, record.id.as_str(), err)
                .and_then(|world| world.plan(&selection, None))
            {
                Ok(plan) if plan.holds_no_name() => History::NotNamed,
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

/// The facts the run's digest covers: the account, and for each wiki what it holds (**ids and counts**: its role, its open proposals and
/// appeals, whether it is the last administrator, whether the wiki is done). **Not each wiki's plan** (RM-N2): the operator approved the
/// account and what it held, and each wiki is planned again under its own lease when its turn comes, so that a change accepted in a
/// wiki meanwhile is taken out as well and does not stop the run.
fn facts_of(account: &Account, marked: bool, wikis: &[WikiFacts]) -> Vec<String> {
    let mut facts = vec![format!("account {} marked {marked}", account.id)];
    for w in wikis {
        facts.push(format!(
            "wiki {} role {:?} proposals {} appeals {} last-admin {} done {}",
            w.record.id,
            w.role,
            w.proposals.join(","),
            w.appeals.join(","),
            w.last_admin,
            matches!(w.history, History::Done)
        ));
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
    // **The account the text named, by both its words**: an id and the sign-in name it has, so that the operator sees which account it
    // is before they run it (a sign-in name is never written like an id, and the plan says what it resolved).
    let _ = writeln!(
        out,
        "Deleting account {}{}",
        account.id,
        account
            .local
            .as_ref()
            .map_or_else(String::new, |l| format!(" (sign-in name {})", l.login))
    );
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
                plan.people.changes(),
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
        refusals.extend(w.refusals(deletion.is_some()));
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Step 1, at once, in the store: the account is disabled; its sessions and tokens end; its login, password, linked identities, watches, inbox, token labels, drafts and display name are cleared; it is marked deleted; its roles are taken away (each recorded as the operator's decision); its open proposals are withdrawn (recorded as the operator's act, with the word *account deleted*, and the people who hold a say in each are told). It is **one transaction**: it is refused whole, naming the wiki, if the account is then the last administrator who can sign in of a wiki. Its open appeals stay open, to be decided as any other."
    );
    let _ = writeln!(
        out,
        "Step 2, each wiki in turn, under the wiki's own hold: it is planned again after step 1 and rebuilt from **that** plan (as `wiki remove` rebuilds it), with the account's name taken out of `Proposed-By` and `Accepted-By` and its id kept; every surface then shows it as a former member, never as a name. A change accepted meanwhile is taken out as well (the run says which wikis differ from what this plan read); a wiki that cannot be rebuilt is named and the others go on."
    );
    for line in NOT_REACHED {
        let _ = writeln!(out, "  - {line}");
    }
    let _ = writeln!(
        out,
        "  - The audit trail is append-only: the lines of `account link` hold the issuer and the subject of an identity that was linked to the account (`issuer … subject …`), and they stay."
    );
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
    let mac = digest_of_facts(&key, &facts_of(&account, deletion.is_some(), &wikis));
    let _ = writeln!(out, "The digest the run needs: {key}.{mac}");
    let _ = writeln!(
        out,
        "Run: inklkunn account delete {ID_FORM}{} --plan-digest {key}.{mac}",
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
    // **A run that goes on after step 1 names the account by its id in every word that stops it** (RM-O11): the sign-in name is gone then.
    let resumed = deletion.is_some();
    let by_id = |why: String| -> String {
        if resumed {
            format!(
                "{why}. The account is deleted in the store and its sign-in name is gone: name it as {ID_FORM}{id} (`inklkunn account delete {ID_FORM}{id} --plan`)",
                id = account.id
            )
        } else {
            why
        }
    };
    let wikis = read_wikis(settings, &store, &account, &done, err).map_err(by_id)?;
    let refusals: Vec<String> = wikis
        .iter()
        .flat_map(|w| w.refusals(deletion.is_some()))
        .collect();
    if !refusals.is_empty() {
        for line in &refusals {
            let _ = writeln!(out, "{line}");
        }
        return Err(by_id(
            "the deletion is refused; the plan says why".to_owned(),
        ));
    }
    if digest_of_facts(key, &facts_of(&account, deletion.is_some(), &wikis)) != mac {
        return Err(by_id("what the plan covered has changed since it was made: nothing was done; make a new plan".to_owned()));
    }
    let resource = format!("account:{}", account.id);
    let trail = Trail::new(&store as &dyn AuditSink, now);
    trail.begin(ACTION, &resource, "begun")?;

    // ---- step 1: at once, in the store, one transaction ----
    // What the operator was shown, wiki by wiki: how many changes of the history named the account.
    let approved: std::collections::BTreeMap<_, usize> = wikis
        .iter()
        .map(|w| {
            let named = match &w.history {
                History::Planned(plan) => plan.people.changes(),
                _ => 0,
            };
            (w.record.id.clone(), named)
        })
        .collect();
    // The window in which what a wiki holds can change under a run (RM-M2): a test's own act can be made here.
    if run::killed("before-step-1") {
        return Err(run::kill_words("before-step-1"));
    }
    // The open proposals left because an acceptance of each is under way or sealed (RM-O2): never withdrawn under it.
    let mut kept: Vec<(inklkunn_store::WikiId, inklkunn_store::ProposalId)> = Vec::new();
    let accept_from = inklkunn_core::Action::Accept.minimum_role();
    if deletion.is_none() {
        let readers = readers_of(settings, &account.id, accept_from)?;
        match store.delete_account(&account.id, now, accept_from, &readers) {
            Ok(AccountDeleteStep::Done(step)) => {
                let _ = writeln!(
                    out,
                    "step 1 of 2, in one transaction: the account is disabled, its private data is cleared, and it is marked deleted; {} role(s) taken away, {} open proposal(s) withdrawn, {} person(s) told; its open appeals stay open",
                    step.roles.len(),
                    step.withdrawn.len(),
                    step.told
                );
                kept = step.kept;
            }
            Ok(AccountDeleteStep::LastAdministrator(wiki)) => {
                let slug = wikis
                    .iter()
                    .find(|w| w.record.id == wiki)
                    .map_or_else(|| wiki.to_string(), |w| w.record.slug.to_string());
                trail.finish(
                    ACTION,
                    &resource,
                    AuditOutcome::Failed,
                    "refused: the last administrator",
                )?;
                return Err(format!(
                    "nothing was changed: the account is now the last administrator who can sign in of wiki {slug}. Give another account the admin role first: `inklkunn account grant <login | account id> admin {slug}`, then plan again"
                ));
            }
            Err(e) => {
                trail.finish(ACTION, &resource, AuditOutcome::Failed, "step 1 failed")?;
                return Err(format!("the account could not be deleted ({e})"));
            }
        }
    }
    // **From here the account is deleted**: every way out finishes the trail and names the way forward by the account's id (RM-N15).
    let stopped = |why: String| -> String {
        let _ = trail.finish(
            ACTION,
            &resource,
            AuditOutcome::Failed,
            "stopped after step 1",
        );
        format!(
            "{why}. The account is deleted in the store; go on from where it stopped: `inklkunn account delete {ID_FORM}{id} --plan`, then run what it prints (`inklkunn wiki remove <wiki> --finish` first, if a removal there is unfinished). The sign-in name is gone: name the account as {ID_FORM}{id}",
            id = account.id
        )
    };
    if run::killed("deleted") {
        return Err(run::kill_words("deleted"));
    }
    // A run that goes on from step 1 withdraws, now, the proposals whose acceptance has ended without a seal since.
    if deletion.is_some() {
        let readers = readers_of(settings, &account.id, accept_from).map_err(stopped)?;
        match store.withdraw_open_after_deletion(&account.id, now, accept_from, &readers) {
            Ok((withdrawn, still_kept, told)) => {
                if !withdrawn.is_empty() {
                    let _ = writeln!(
                        out,
                        "{} open proposal(s) of the account withdrawn now (the acceptance of each ended without a seal); {told} person(s) told",
                        withdrawn.len()
                    );
                }
                kept = still_kept;
            }
            Err(e) => {
                return Err(stopped(format!(
                    "the account's open proposals could not be withdrawn ({e})"
                )));
            }
        }
    }
    for (wiki, proposal) in &kept {
        let slug = wikis
            .iter()
            .find(|w| &w.record.id == wiki)
            .map_or_else(|| wiki.to_string(), |w| w.record.slug.to_string());
        let _ = writeln!(
            out,
            "wiki {slug}: proposal {proposal} of the account is not withdrawn: an acceptance of it is under way or sealed"
        );
    }

    // ---- step 2: each wiki, in turn, planned and rebuilt under its own lease (RM-N2) ----
    // What step 1 changed and what arrived since the plan are in each wiki's own plan; the account is the same one and so is what is taken
    // out: its name. The wikis are listed again: one made since the plan is a wiki too.
    let marked = store
        .account_deletion(&account.id)
        .map_err(|e| stopped(format!("the deletion mark could not be read ({e})")))?;
    let done: BTreeSet<_> = marked
        .as_ref()
        .map(|d| d.wikis.iter().cloned().collect())
        .unwrap_or_default();
    let mut records = store
        .list()
        .map_err(|e| stopped(format!("the wikis could not be read ({e})")))?;
    records.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
    let _ = writeln!(
        out,
        "step 2 of 2: each wiki's history is planned again after step 1, under the wiki's own hold, and rebuilt from that plan"
    );
    let mut still: Vec<String> = Vec::new();
    for record in &records {
        if done.contains(&record.id) {
            continue;
        }
        let selection = Selection {
            deleted: Some(account.id.clone()),
            ..Selection::default()
        };
        // Recorded as done under the wiki's lease, by the run itself, once the wiki is as it was meant to be.
        let record_done = || {
            store
                .record_deletion_wiki(&account.id, &record.id, now)
                .map_err(|e| format!("the wiki could not be recorded as done ({e})"))
        };
        match run::run_with(
            settings,
            record.id.as_str(),
            &selection,
            &run::Token::Own,
            now,
            out,
            err,
            &record_done,
        ) {
            Ok(ended) => {
                let (named, then) = match ended {
                    run::RunEnd::Rebuilt { named } => {
                        (named, "its history no longer carries the account's name")
                    }
                    run::RunEnd::NothingNamed => (0, "no change of its history names the account"),
                };
                let meant = approved.get(&record.id).copied().unwrap_or(0);
                if meant != named {
                    let _ = writeln!(
                        out,
                        "wiki {}: {named} change(s) of its history name the account now; the plan the run was made from said {meant}",
                        record.slug
                    );
                }
                let _ = writeln!(out, "wiki {}: done; {then}", record.slug);
            }
            // **A wiki that stops is named and the others go on**: one wiki that cannot be rebuilt does not hold back the rest.
            Err(why) => {
                let _ = writeln!(
                    out,
                    "wiki {}: not rebuilt ({why}); its history may still carry the account's name",
                    record.slug
                );
                still.push(record.slug.to_string());
            }
        }
        if run::killed("between-wikis") {
            return Err(run::kill_words("between-wikis"));
        }
    }
    match what_is_left(&still, kept.len()) {
        None => {
            trail
                .finish(ACTION, &resource, AuditOutcome::Allowed, "done")
                .map_err(|e| {
                    stopped(format!(
                        "the end of the deletion could not be recorded ({e})"
                    ))
                })?;
            // What makes the store due is the deletion's first step, in the store's own rows; the sentence is read back from there, so
            // `status` and this outcome say one thing (R7-10).
            let due = store.compaction_due().ok().flatten();
            let _ = writeln!(
                out,
                "The account {} is deleted. {}",
                account.id,
                due.map_or_else(
                    || "The store is due for compaction: stop `serve` and run `inklkunn compact`."
                        .to_owned(),
                    |(since, by)| super::compact::due_sentence(since, &by)
                )
            );
            super::compact::not_reached(out, now);
            Ok(())
        }
        Some(why) => Err(stopped(why)),
    }
}

/// **Is the deletion finished?** (RM-O2) `None` when no wiki is left that may still carry the account's name **and** no open proposal of the
/// account is left whose acceptance is under way or sealed: either one, alone, and it is not reported finished, and the words say which.
fn what_is_left(still: &[String], kept: usize) -> Option<String> {
    let mut why = Vec::new();
    if !still.is_empty() {
        why.push(format!(
            "the history of wiki(s) {} may still carry the account's name",
            still.join(", ")
        ));
    }
    if kept > 0 {
        why.push(format!(
            "{kept} open proposal(s) of the account have an acceptance under way (a retried acceptance of the proposal settles one that sealed, and `inklkunn wiki recover <wiki>` ends one that did not, also where the server's own flag was not written; the proposal is withdrawn when it ended without a seal, and its wiki is rebuilt when it sealed)"
        ));
    }
    (!why.is_empty()).then(|| why.join("; and "))
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod finish_tests {
    use super::what_is_left;

    /// **RM-O2: the deletion is finished only when nothing is left, and each thing left says so alone.**
    #[test]
    fn the_deletion_is_not_finished_while_a_wiki_or_a_proposal_is_left() {
        assert_eq!(what_is_left(&[], 0), None);
        let wiki = what_is_left(&["handbook".to_owned()], 0).expect("a wiki is left");
        assert!(
            wiki.contains("wiki(s) handbook") && !wiki.contains("acceptance"),
            "{wiki}"
        );
        let proposal = what_is_left(&[], 2).expect("proposals are left");
        assert!(
            proposal.contains("2 open proposal(s)")
                && proposal.contains("inklkunn wiki recover <wiki>")
                && !proposal.contains("server's recovery")
                && !proposal.contains("wiki(s)"),
            "{proposal}"
        );
        let both = what_is_left(&["a".to_owned()], 1).expect("both");
        assert!(both.contains("; and "), "{both}");
    }
}
