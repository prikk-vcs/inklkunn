//! **The run of a permanent removal** (RFC 013 D-11): five phases, one marker, the wiki's write lease held from the first step to the
//! end of the fifth.
//!
//! 1. **Build.** The act is recorded (the run's first write), the new repository is made beside the live one, the key record's reset is
//!    staged, and the one `verify` passes. The live repository is not touched: a failure here is abandoned by the run itself.
//! 2. **Swap starting.** The marker is written (durably), then the phase is recorded; reads of the wiki pause.
//!    Just before phase 2 the plan is made again with prikk (an error there is its own refusal), and the new repository is asked to
//!    be the one that was built; both under the lease, before reads pause.
//! 3. **The store's transaction.** The plan digest is read again with the store's write lock held; the block ids move, the cells are
//!    redacted, the generation is raised. After it the old ids are gone from the store: the run only goes forward.
//! 4. **The swap.** The live repository is put aside, the new one in its place, the key record in place, the old one deleted.
//! 5. **Clean-up.** The log is checkpointed and the marker removed. **The search index is not merged here:** the store is *due* for
//!    `inklkunn compact` from phase 3 on, and a backup merges its own copy meanwhile.
//!
//! A run that stops anywhere is mended by running the command again with `--finish` (from phase 3), or ended with `--abandon` (before
//! it). `serve` completes every removal whose store was rewritten (with its marker or without it), removes the marker of an abandoned
//! one, and refuses any other wiki whose marker stands.

use std::io::Write;
use std::time::Duration;

use inklkunn_core::removal::AuthorLink;
use inklkunn_core::removal::build::{self, Source};
use inklkunn_core::removal::redact::redact;
use inklkunn_core::removal::swap::{self, Marker};
use inklkunn_core::removal::{Plan, Selection, digest, report};
use inklkunn_prikk::Storage as _;
use inklkunn_store::{
    AuthorUnlink, CleanUp, HiddenItemKind, RebuildAct, RebuildEnd, RebuildEntry, Rewrite, WikiId,
};

use super::world::World;
use crate::backup::archive::utc;
use crate::config::Settings;

/// The operator's trail (RFC 013: every act of a removal is on it, with ids and a few fixed words, never a content, a path or a name).
const PRINCIPAL: &str = "system:operator-cli";

/// A list of (id, id) pairs: the blocks' moves, the states' moves.
type Pairs = Vec<(String, String)>;

/// One event of the trail, for this wiki.
fn event(
    world: &World,
    now: i64,
    outcome: inklkunn_store::AuditOutcome,
    detail: &str,
) -> inklkunn_store::AuditEvent {
    inklkunn_store::AuditEvent::new(
        now,
        PRINCIPAL,
        "wiki-remove",
        &format!("wiki:{}", world.record.id),
        outcome,
        detail,
    )
}

/// Say that an act is **about to** be done. If the trail cannot take it nothing is begun.
fn begin(world: &World, now: i64, detail: &str) -> Result<(), String> {
    use inklkunn_store::AuditSink;
    world
        .store
        .record(&event(
            world,
            now,
            inklkunn_store::AuditOutcome::Allowed,
            detail,
        ))
        .map_err(|e| format!("the audit trail could not be written ({e}); nothing was done"))
}

/// Say how an act ended. The act has happened either way: a failure here is not hidden, it is said, and the exit is not 0.
fn ended(
    world: &World,
    now: i64,
    outcome: inklkunn_store::AuditOutcome,
    detail: &str,
) -> Result<(), String> {
    use inklkunn_store::AuditSink;
    world
        .store
        .record(&event(world, now, outcome, detail))
        .map_err(|e| {
            format!("the audit trail could not be written ({e}); the removal is as the report says")
        })
}

/// How long the checkpoint waits for readers to let the log go.
const CHECKPOINT_WAIT: Duration = Duration::from_secs(30);

#[cfg(test)]
thread_local! {
    /// The kill matrix's point: the run stops there as a killed process would, doing nothing more and cleaning nothing.
    pub(crate) static KILL_AT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// A test's act at a point of the run (a write by another wiki, say): called when the run reaches `point`, which goes on.
    #[allow(clippy::type_complexity)]
    pub(crate) static HOOK_AT: std::cell::RefCell<Vec<(&'static str, Box<dyn Fn()>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Does the kill matrix stop the run at `point`? Never in the product.
pub(super) fn killed(point: &'static str) -> bool {
    #[cfg(test)]
    {
        HOOK_AT.with(|h| {
            for (at, act) in h.borrow().iter() {
                if *at == point {
                    act();
                }
            }
        });
        KILL_AT.with(|k| k.get() == Some(point))
    }
    #[cfg(not(test))]
    {
        let _ = point;
        false
    }
}

/// What a killed run says.
pub(super) fn kill_words(point: &str) -> String {
    format!("killed at {point}")
}

/// A run that stopped: what it says, and whether the removal is still open.
fn open_run(what: &str, act: &str) -> String {
    format!(
        "{what}; the removal (act {act}) is not finished: `inklkunn wiki remove <wiki> --finish` mends it where it stopped"
    )
}

/// The wiki's unfinished rebuild act, if it has one.
fn unfinished(world: &World) -> Result<Option<RebuildEntry>, String> {
    use inklkunn_store::RemovalStore;
    Ok(world
        .store
        .rebuild_acts_of(&world.record.id)
        .map_err(|e| format!("the removal records could not be read ({e})"))?
        .into_iter()
        .find(|e| e.end.is_none()))
}

/// **Is the repository at `path` the one this removal built?** Its views stand at states the removal's rewrite gave (`new_states`),
/// and it has a view. Asked of the live repository before the swap is taken as done (RM-H8), and (RM-I9) of the new one just before
/// the store commits.
fn repository_is_the_built(
    world: &World,
    path: &std::path::Path,
    new_states: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    let views = world
        .env
        .storage
        .all_views(path)
        .map_err(|_| "its views could not be read".to_owned())?;
    let tips: Vec<&str> = views
        .views
        .iter()
        .filter(|v| !v.name.starts_with("remotes/"))
        .map(|v| v.state_id.as_str())
        .collect();
    if tips.is_empty() {
        return Err("it has no view".to_owned());
    }
    let foreign = tips.iter().filter(|s| !new_states.contains(**s)).count();
    if foreign == 0 {
        Ok(())
    } else {
        Err(format!(
            "{foreign} of its {} view(s) stand at a state the rewrite will not give",
            tips.len()
        ))
    }
}

/// **The new repository, asked just before the store commits** (RM-I9): it is there, and it is the one that was built.
fn built_repository_stands(world: &World, states: &Pairs, act: &str) -> Result<(), String> {
    let new_states: std::collections::BTreeSet<String> =
        states.iter().map(|(_, new)| new.clone()).collect();
    let path = world.env.layout.rebuild_dir(&world.record.id);
    if !path.is_dir() {
        return Err("it is not there".to_owned());
    }
    repository_is_the_built(world, &path, &new_states)?;
    // **And the key record staged beside the live one is there and is this act's** (RM-J3): the key step of phase 4 has nothing else to
    // put in place, and a store that committed without it would be held for good.
    if !world.signer.key_reset_staged_for(&world.record.id, act) {
        return Err("the staged key record is not there, or is not this removal's".to_owned());
    }
    Ok(())
}

/// What an abandoned act leaves beside the wiki, cleared (RM-I7): the new repository (and the staged key record), then the marker.
/// Used by every way an abandon is done, after **the store ended the act abandoned**; a test stops it at each step. What could not be
/// removed is returned, in words, for the caller to say.
fn clear_abandoned(world: &World, notes: &mut Vec<String>) -> Result<(), String> {
    let id = &world.record.id;
    if killed("abandon-ended") {
        return Err(kill_words("abandon-ended"));
    }
    if let Err(e) = swap::discard_build(&world.env.layout, &world.signer, id) {
        notes.push(e);
    }
    if killed("abandon-discarded") {
        return Err(kill_words("abandon-discarded"));
    }
    if let Err(e) = swap::remove_marker(&world.env.layout, id) {
        notes.push(e);
    }
    if killed("abandon-unmarked") {
        return Err(kill_words("abandon-unmarked"));
    }
    Ok(())
}

/// What a marker's act had come to.
enum Ended {
    /// The act ended *abandoned* and the marker (and the new repository) stayed.
    Abandoned(String),
    /// The act ended *finished* and the marker stayed.
    Finished(String),
}

impl Ended {
    /// What the command says of it.
    fn words(&self) -> String {
        match self {
            Ended::Abandoned(act) => format!(
                "removal {act} had been abandoned and was stopped before its marker was removed: the marker and the new repository are removed now; the wiki is as it was"
            ),
            Ended::Finished(act) => format!(
                "removal {act} had finished and was stopped before its marker was removed: the marker is removed now"
            ),
        }
    }
}

/// **A marker an ended act left** (RM-I7, RM-J4). The marker names its act: where the store shows that act ended *abandoned* (the
/// abandon was stopped after its end and before the marker went), the clean-up is finished here, under the wiki's lease; where it
/// ended *finished* (the run was stopped between the end and the marker's removal, or a restore brought the marker back), the marker
/// is removed. A marker of any other act (open, unknown) or one that cannot be read is not touched (`None`).
fn settle_marker(world: &World) -> Result<Option<Ended>, String> {
    use inklkunn_store::RemovalStore;
    let id = &world.record.id;
    let Ok(Some(marker)) = swap::read_marker(&world.env.layout, id) else {
        return Ok(None);
    };
    let entries = world
        .store
        .rebuild_acts_of(id)
        .map_err(|e| format!("the removal records could not be read ({e})"))?;
    let outcome = entries
        .iter()
        .find(|e| e.act.id == marker.act)
        .and_then(|e| e.end.map(|(how, _)| how));
    match outcome {
        Some(RebuildEnd::Abandoned) => {
            let mut notes = Vec::new();
            clear_abandoned(world, &mut notes)?;
            if !notes.is_empty() {
                return Err(format!(
                    "removal {} had been abandoned, but what it left beside the wiki could not be removed ({})",
                    marker.act,
                    notes.join("; ")
                ));
            }
            Ok(Some(Ended::Abandoned(marker.act)))
        }
        Some(RebuildEnd::Finished) => {
            swap::remove_marker(&world.env.layout, id).map_err(|e| {
                format!(
                    "removal {} had finished, but its marker could not be removed ({e})",
                    marker.act
                )
            })?;
            Ok(Some(Ended::Finished(marker.act)))
        }
        None => Ok(None),
    }
}

/// What a failed rebuild says of itself: a fixed word and never prikk's or the disk's text (which can name a path).
fn rebuild_category(e: &inklkunn_core::RebuildError) -> &'static str {
    use inklkunn_core::RebuildError::{Failed, Refused, VerifyFailed, ViewsDiffer};
    match e {
        Refused(_) => {
            "it was refused before anything was written, or a step did not match the act's list"
        }
        Failed(_) => "a step failed in prikk or on disk",
        VerifyFailed => "prikk's verify of the new repository reported failed conditions",
        ViewsDiffer(_) => "the new repository's views are not the old one's",
    }
}

/// The lease of the run: the wiki's write lock, with its record saying why.
fn take_lease(world: &World) -> Result<inklkunn_core::WriteLease, String> {
    world
        .leases
        .try_acquire_for_removal(&world.record.id)
        .map_err(|why| match why {
            inklkunn_core::LeaseRefusal::Removing { .. } => format!(
                "wiki {} is held by another removal, or its marker stands from one that did not finish: `--finish` or `--abandon` it",
                world.record.slug
            ),
            inklkunn_core::LeaseRefusal::BackedUp { .. } => format!(
                "wiki {} is being backed up; run again when the backup is done",
                world.record.slug
            ),
            inklkunn_core::LeaseRefusal::OtherProcess { holder } => format!(
                "wiki {} is held by {}; stop `serve`'s writes or wait, and run again",
                world.record.slug,
                holder.map_or("another process".to_owned(), |p| format!("process {p}"))
            ),
            inklkunn_core::LeaseRefusal::ThisProcess => {
                "another act of this process holds the wiki".to_owned()
            }
            inklkunn_core::LeaseRefusal::Unavailable(m) => m,
        })
}

/// The report with `name` taken out by `scrub`, **or the refusal if the whole text still has it** (RM-M9, RM-N3): the check asks the text
/// itself, with no splitting, so that a scrub that missed a form is found out here and nothing is written. (`scrub` is a parameter so
/// that a test can give it one that misses.)
pub(super) fn scrubbed_report(
    text: &str,
    name: &inklkunn_core::removal::SecretName,
    scrub: impl Fn(&str, &inklkunn_core::removal::SecretName) -> String,
) -> Result<String, String> {
    let scrubbed = scrub(text, name);
    if inklkunn_core::removal::report_lists(&scrubbed, name) {
        return Err("the import's report still lists the name after it was taken out of it; nothing was changed".to_owned());
    }
    Ok(scrubbed)
}

/// Take `name` out of the import's report, owner-only and in one rename; nothing is done where there is no report or it does not hold the
/// name.
fn scrub_import_report(
    world: &World,
    name: &inklkunn_core::removal::SecretName,
) -> Result<(), String> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let path = world.env.layout.import_report(&world.record.id);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(format!(
                "the import's report could not be read ({})",
                e.kind()
            ));
        }
    };
    let scrubbed = scrubbed_report(&text, name, inklkunn_core::removal::scrub_report)?;
    if scrubbed == text {
        return Ok(());
    }
    let temp = path.with_extension("txt.scrubbing");
    let _ = std::fs::remove_file(&temp);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|e| format!("the import's report could not be written ({})", e.kind()))?;
    file.write_all(scrubbed.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&temp, &path))
        // The rename is in the directory: it is made durable there (RM-M9).
        .and_then(|()| match path.parent() {
            Some(dir) => std::fs::File::open(dir).and_then(|d| d.sync_all()),
            None => Ok(()),
        })
        .map_err(|e| format!("the import's report could not be written ({})", e.kind()))
}

/// What a run is held to.
pub(super) enum Token<'a> {
    /// The digest an operator was given by a plan: the run is of the plan that was shown, or of nothing.
    Given(&'a str),
    /// **The plan the run makes itself, under the wiki's lease** (an account deletion's step 2, RM-N2): the operator approved the account and
    /// what it held, not each wiki's blocks, and a wiki is planned and rebuilt in the one hold of its lease, so that what it holds cannot
    /// change between the two. A wiki whose history names nothing is *nothing to rebuild*, said under the same lease.
    Own,
}

/// How a run ended, when it did.
pub(super) enum RunEnd {
    /// The history was rebuilt; `named` changes of it named what was taken out, as this run's own plan read them.
    Rebuilt { named: usize },
    /// The plan read nothing to take out (an account deletion's wiki): nothing was rebuilt.
    NothingNamed,
}

/// The run.
pub(super) fn run(
    settings: &Settings,
    wiki: &str,
    selection: &Selection,
    token: &str,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    run_with(
        settings,
        wiki,
        selection,
        &Token::Given(token),
        now,
        out,
        err,
        &|| Ok(()),
    )?;
    // The outcome says what the removal did not reach, in the plan's words, once (D-10).
    super::compact::not_reached(out, now);
    Ok(())
}

/// The run, held to `token`. `done` is called **under the wiki's lease**, once the wiki is as the run meant it (rebuilt, or found to need
/// nothing): an account deletion records the wiki as done there, so that nothing can come between the history and the record.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_with(
    settings: &Settings,
    wiki: &str,
    selection: &Selection,
    token: &Token<'_>,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
    done: &dyn Fn() -> Result<(), String>,
) -> Result<RunEnd, String> {
    let acts = &selection.acts;
    let given: Option<(String, String)> = match token {
        Token::Given(token) => {
            let (key, mac) = token
                .split_once('.')
                .filter(|(k, m)| !k.is_empty() && m.len() == 64)
                .ok_or("the plan digest is not one a plan printed (`<key>.<digest>`)")?;
            Some((key.to_owned(), mac.to_owned()))
        }
        Token::Own => None,
    };
    let world = World::open(settings, wiki, err)?;
    let id: WikiId = world.record.id.clone();
    // The wiki's write lease, for the whole run: from here no write reaches the wiki. **The open act is read after it** (RM-J4): what
    // the store says is read while no other run of this wiki can change it, so the message cannot be a wrong one.
    let lease = take_lease(&world)?;
    let _scope = lease.scope();
    if let Some(entry) = unfinished(&world)? {
        return Err(format!(
            "a removal of this wiki is not finished (act {}): `--finish` it (the store was rewritten) or `--abandon` it (it was not)",
            entry.act.id
        ));
    }
    // **A marker no open act explains** (RM-I7): the marker names its act. Where the store shows that act ended *abandoned* (the
    // abandon was stopped between its end and the marker's removal), the start says so and finishes the clean-up; any other marker is
    // not touched.
    if swap::marker_stands(&world.env.layout, &id) {
        match settle_marker(&world)? {
            Some(ended) => {
                let _ = writeln!(out, "{}", ended.words());
            }
            None => {
                return Err("a removal's marker stands beside this wiki and no act explains it: it is not touched; ask for help".to_owned());
            }
        }
    }

    let made = world.plan(selection, None)?;
    let (key, mac) = match given {
        Some(given) => given,
        None => {
            // **One predicate, before step 1 and after it** (RM-O1): `holds_no_name` says *nothing to rebuild*; a wiki that needs recovery may still
            // receive a change that names the account, and a wiki in a format no prikk makes (that never named it) has nothing to rebuild.
            if selection.acts.is_empty() && made.holds_no_name() {
                done()?;
                return Ok(RunEnd::NothingNamed);
            }
            let key = super::random_key()?;
            let mac = digest(&key, &made);
            (key, mac)
        }
    };
    let (key, mac) = (key.as_str(), mac.as_str());
    if !made.is_runnable() {
        for line in report(&made, &world.record.slug.to_string(), &utc, None, false) {
            let _ = writeln!(out, "{line}");
        }
        return Err("the removal is refused; the plan says why".to_owned());
    }
    if digest(key, &made) != mac {
        return Err("what the plan covered has changed since it was made: nothing was done; make a new plan".to_owned());
    }
    let named = made.people.changes();
    let inner = made
        .inner
        .as_deref()
        .ok_or("the plan kept nothing to build from")?;
    let repo = world.env.layout.repo_dir(&id);

    // ---- phase 1: build ----
    let steps = build::schedule(&inner.whole).map_err(|e| e.to_string())?;
    let source = Source {
        storage: &world.env.storage,
        repo: &repo,
        digests: &inner.digests,
    };
    let blocks = build::act_blocks(
        &inner.whole,
        &inner.removal,
        &inner.digests,
        &steps,
        &source,
    )
    .map_err(|e| e.to_string())?;
    let spec =
        build::spec(&inner.whole, &blocks, world.format_to_ask()).map_err(|e| e.to_string())?;
    let act = inklkunn_store::record::uuid_v7();
    let record = RebuildAct {
        id: act.clone(),
        wiki: id.clone(),
        plan_digest: mac.to_owned(),
        repo_name: format!("{}.rebuild", id.as_str()),
        keys_name: format!("{}.key.json.rebuild", id.as_str()),
        created_at: now,
        blocks: blocks.clone(),
    };
    begin(&world, now, &format!("removal {act} begun"))?;
    world
        .store
        .record_rebuild(&record)
        .map_err(|e| format!("the removal could not be recorded: {e}"))?;
    let _ = writeln!(
        out,
        "removal {act}: phase 1 of 5, the new repository is built beside the live one"
    );
    if killed("recorded") {
        return Err(kill_words("recorded"));
    }
    let kept = (|| -> Result<(Pairs, Pairs), String> {
        swap::discard_build(&world.env.layout, &world.signer, &id)?;
        let mut ops = build::ops(
            &inner.whole,
            &inner.removal,
            &inner.digests,
            &steps,
            &source,
        );
        let built = world
            .signer
            .rebuild_act(&id, &act, &*world.store, &spec, &mut ops)
            .map_err(|e| {
                format!(
                    "the new repository could not be built ({})",
                    rebuild_category(&e)
                )
            })?;
        world
            .signer
            .stage_key_reset(&id, now, &act)
            .map_err(|e| format!("the key record's reset could not be staged ({e})"))?;
        let views: Vec<(String, Vec<(String, String)>)> = built
            .views
            .iter()
            .map(|v| (v.name.clone(), v.blocks.clone()))
            .collect();
        let states =
            build::state_map(&inner.whole, &built.blocks, &views).map_err(|e| e.to_string())?;
        world
            .store
            .record_rebuild_phase(&act, 1, now)
            .map_err(|e| format!("phase 1 could not be recorded: {e}"))?;
        Ok((built.blocks, states))
    })();
    let (moved, states) = match kept {
        Ok(kept) => kept,
        Err(why) => return Err(abandon_clean(&world, &act, now, &why)),
    };
    if killed("built") {
        return Err(kill_words("built"));
    }
    // **The plan is made again with prikk, under the wiki's lease, before reads pause** (RM-H9, RM-I10): the store's write lock is
    // held by nothing while prikk is asked, and the whole of a plan's reading is not time the wiki's reads wait for. What people write
    // is refused from the act's first write, and what the rewrite drops (what reads cache) is not measured; inside the transaction only
    // SQL is read (each redacted cell's digest, each removed act's hide in force, the open act). **An error is an error**: a plan that
    // could not be made is not "what the plan covered changed".
    match world.plan(selection, Some(&act)) {
        Ok(again) if plan_still_holds(key, mac, &again) => {}
        Ok(_) => {
            return Err(abandon_clean(
                &world,
                &act,
                now,
                "what the plan covered changed while the new repository was built",
            ));
        }
        Err(why) => {
            return Err(abandon_clean(
                &world,
                &act,
                now,
                &format!("the plan could not be made again ({why})"),
            ));
        }
    }

    // **The import's report names the people the source named, as text** (`<id>.import-report.txt`, beside the repository): an imported
    // author's name goes out of it here, while this process still holds the name (a run finished later by `--finish` cannot know it,
    // and nothing stores it). A run abandoned before the commit leaves the report with less in it, never with more.
    if let Some(name) = &selection.imported_name {
        scrub_import_report(&world, name).map_err(|why| abandon_clean(&world, &act, now, &why))?;
    }

    // ---- phase 2: swap starting ----
    let _ = writeln!(out, "removal {act}: phase 2 of 5, the wiki's reads pause");
    let starting = swap::write_marker(
        &world.env.layout,
        &id,
        &Marker {
            act: act.clone(),
            since: now,
        },
    )
    .and_then(|()| {
        if killed("marked") {
            return Err(kill_words("marked"));
        }
        world
            .store
            .record_rebuild_phase(&act, 2, now)
            .map_err(|e| format!("phase 2 could not be recorded: {e}"))
    });
    if let Err(why) = starting {
        if why == kill_words("marked") {
            return Err(why);
        }
        return Err(abandon_clean(&world, &act, now, &why));
    }
    if killed("phase2") {
        return Err(kill_words("phase2"));
    }

    // ---- phase 3: the store's transaction ----
    let unsealed = {
        use inklkunn_store::RemovalStore;
        world.store.unsealed_acceptances(&id).map_err(|e| {
            // The act is open and the store is not yet rewritten: the way out is the one that works from here.
            abandon_clean(
                &world,
                &act,
                now,
                &format!("the acceptances could not be read ({e})"),
            )
        })?
    };
    let redacted = redact(inner, &made.cells, &unsealed);
    // **The new repository is still there, and is the one that was built**, asked just before the store commits (RM-I9): a repository
    // lost since phase 1 is found while the run can still be abandoned, not after the store's ids have moved.
    if let Err(found) = built_repository_stands(&world, &states, &act) {
        return Err(abandon_clean(
            &world,
            &act,
            now,
            &format!("the new repository is not the one that was built ({found})"),
        ));
    }
    let rewrite = Rewrite {
        wiki: id.clone(),
        act: act.clone(),
        plan_digest: mac.to_owned(),
        blocks: moved,
        states,
        redactions: redacted.redactions,
        contents: redacted.contents,
        unlinks: author_unlinks(&made),
        was: redacted.was,
        hides: acts.to_vec(),
        at: now,
    };
    let rows = match world.store.rewrite_for_removal(&rewrite) {
        Ok(rows) => rows,
        Err(inklkunn_store::StoreError::PlanChanged) => {
            return Err(abandon_clean(
                &world,
                &act,
                now,
                "what the plan covered changed while the new repository was built",
            ));
        }
        Err(e) => {
            return Err(abandon_clean(
                &world,
                &act,
                now,
                &format!("the store's rewrite was refused ({e})"),
            ));
        }
    };
    let _ = writeln!(
        out,
        "removal {act}: phase 3 of 5, the store was rewritten ({rows} rows); from here the run goes forward only"
    );
    if killed("committed") {
        return Err(kill_words("committed"));
    }

    // ---- phase 4: the swap ----
    finish_from_4(&world, &act, now, out)?;
    done()?;
    Ok(RunEnd::Rebuilt { named })
}

/// **The author links the plan clears** (RFC 013 D-1, D-8): one row for each act that hid the author of a store item (a comment, a claim
/// comment, a proposal that is closed), once whatever the number of acts.
fn author_unlinks(made: &inklkunn_core::removal::Plan) -> Vec<AuthorUnlink> {
    let mut rows: Vec<AuthorUnlink> = Vec::new();
    for act in &made.acts {
        if act.author_link != AuthorLink::Cleared {
            continue;
        }
        let table = match act.kind {
            HiddenItemKind::ProposalComment => "proposal_comments",
            HiddenItemKind::ClaimComment => "claim_comments",
            HiddenItemKind::ProposalRevision => "proposals",
            HiddenItemKind::PageRevision => {
                // A change of the history: the link that goes is the proposal's whose acceptance made it, when the plan found one.
                let Some(proposal) = &act.via_proposal else {
                    continue;
                };
                let row = AuthorUnlink {
                    table: "proposals",
                    id: proposal.clone(),
                };
                if !rows.contains(&row) {
                    rows.push(row);
                }
                continue;
            }
        };
        let row = AuthorUnlink {
            table,
            id: act.item.clone(),
        };
        if !rows.contains(&row) {
            rows.push(row);
        }
    }
    rows
}

/// A run that stopped before the store's rewrite ends itself, so that the wiki is as it was and a new plan can be made.
///
/// **The act is ended first, and the build is discarded only if the store agreed** (RM-H8): the store refuses an *abandoned* end once
/// its rewrite has committed, and an error that reached this run at the commit (an I/O error that says nothing of whether the
/// transaction was written) may be one where it did. Discarding first would delete the new repository of a wiki whose rows are the
/// new history's.
pub(super) fn abandon_clean(world: &World, act: &str, now: i64, why: &str) -> String {
    match world.store.end_rebuild(act, RebuildEnd::Abandoned, now) {
        Ok(()) => {
            let mut notes = Vec::new();
            if let Err(stopped) = clear_abandoned(world, &mut notes) {
                return stopped;
            }
            let said = ended(
                world,
                now,
                inklkunn_store::AuditOutcome::Failed,
                &format!("removal {act} abandoned"),
            );
            let mut text = format!("{why}; the removal was abandoned and the wiki is as it was");
            if !notes.is_empty() {
                text.push_str(&format!(
                    "; but what it left beside the wiki could not be removed ({}): the next removal's run removes the new repository, and the marker is removed by hand with the wiki's reads paused until then",
                    notes.join("; ")
                ));
            }
            if let Err(e) = said {
                text.push_str(&format!("; {e}"));
            }
            text
        }
        // The store's rewrite committed (the error that brought this run here was at the commit): going forward is the only way.
        Err(inklkunn_store::StoreError::StateChanged) => format!(
            "{why}; but the store's rewrite was committed, so the removal is not abandoned and nothing was removed: `--finish` completes it"
        ),
        Err(e) => open_run(&format!("{why}; the removal could not be ended ({e})"), act),
    }
}

/// Phases 4 and 5, from where the run, `--finish` or `serve` found them.
fn finish_from_4(world: &World, act: &str, now: i64, out: &mut dyn Write) -> Result<(), String> {
    let id = &world.record.id;
    let entry = unfinished(world)?.ok_or("no removal of this wiki is open")?;
    if entry.act.id != act {
        return Err("the open removal is another one".to_owned());
    }
    let phase = entry.phase.unwrap_or(0);
    if phase < 3 {
        return Err(
            "the store was not rewritten: this removal is `--abandon`ed, not finished".to_owned(),
        );
    }
    if phase < 4 {
        let new_states = world.store.new_states_of(act).map_err(|e| {
            open_run(
                &format!("the act's new states could not be read ({e})"),
                act,
            )
        })?;
        let evidence = |live: &std::path::Path| repository_is_the_built(world, live, &new_states);
        swap::complete_swap_observed(
            &world.env.layout,
            &world.signer,
            id,
            &entry.act.id,
            &evidence,
            &mut |at| killed(at),
        )
        .map_err(|e| open_run(&format!("the swap stopped ({e})"), act))?;
        world
            .store
            .record_rebuild_phase(act, 4, now)
            .map_err(|e| open_run(&format!("phase 4 could not be recorded ({e})"), act))?;
    }
    let _ = writeln!(
        out,
        "removal {act}: phase 4 of 5, the new repository is the wiki's"
    );
    if killed("phase4") {
        return Err(kill_words("phase4"));
    }

    // ---- phase 5: clean-up ----
    let clean: CleanUp = world
        .store
        .clean_up_after_removal(act, CHECKPOINT_WAIT, now)
        .map_err(|e| open_run(&format!("the store's clean-up stopped ({e})"), act))?;
    let _ = writeln!(
        out,
        "removal {act}: phase 5 of 5, the log was checkpointed ({})",
        clean
            .checkpoint_millis
            .map_or("not yet".to_owned(), |ms| format!("{ms} ms")),
    );
    if !clean.done {
        return Err(open_run(
            "readers hold the store's log (a running `serve`): stop `serve`, then run `--finish`",
            act,
        ));
    }
    if killed("cleaned") {
        return Err(kill_words("cleaned"));
    }
    // The marker goes **after** the checkpoint and **before** the act ends: a stop between leaves an open act that `--finish` ends,
    // never a marker no act explains.
    swap::remove_marker(&world.env.layout, id)
        .map_err(|e| open_run(&format!("the marker could not be removed ({e})"), act))?;
    if killed("unmarked") {
        return Err(kill_words("unmarked"));
    }
    world
        .store
        .end_rebuild(act, RebuildEnd::Finished, now)
        .map_err(|e| open_run(&format!("the removal could not be ended ({e})"), act))?;
    ended(
        world,
        now,
        inklkunn_store::AuditOutcome::Allowed,
        &format!("removal {act} finished"),
    )?;
    // What makes the store due is the end just written, in the store's own rows; the sentence is read back from there.
    let due = world.store.compaction_due().ok().flatten();
    let _ = writeln!(
        out,
        "removal {act}: finished. {}",
        due.map_or_else(
            || "The store is due for compaction: stop `serve` and run `inklkunn compact`."
                .to_owned(),
            |(since, by)| super::compact::due_sentence(since, &by)
        )
    );
    Ok(())
}

/// `--finish`.
pub(super) fn finish(
    settings: &Settings,
    wiki: &str,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let world = World::open(settings, wiki, err)?;
    // The lease first, and the open act and its phase read **after** it: what the store says is read while no other run of this
    // wiki can change it (RM-H8, RM-H13).
    let lease = take_lease(&world)?;
    let _scope = lease.scope();
    let Some(entry) = unfinished(&world)? else {
        // A marker an ended act left is settled here too (RM-J4), whichever way the act ended.
        return match settle_marker(&world)? {
            Some(ended) => {
                let _ = writeln!(out, "{}", ended.words());
                Ok(())
            }
            None => Err("no removal of this wiki is open".to_owned()),
        };
    };
    if entry.phase.unwrap_or(0) < 3 {
        return Err(format!(
            "the store was not rewritten by removal {}: nothing is finished, and `--abandon` ends it",
            entry.act.id
        ));
    }
    begin(
        &world,
        now,
        &format!("removal {} finish begun", entry.act.id),
    )?;
    finish_from_4(&world, &entry.act.id, now, out)?;
    super::compact::not_reached(out, now);
    Ok(())
}

/// `--abandon`.
pub(super) fn abandon(
    settings: &Settings,
    wiki: &str,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let world = World::open(settings, wiki, err)?;
    // The lease first, and the phase read **after** it (a run that was still going could commit the store's rewrite between a read
    // before and the lease: RM-H8); and *begun* is written once the command holds the wiki (RM-H13).
    let lease = take_lease(&world)?;
    let _scope = lease.scope();
    let Some(entry) = unfinished(&world)? else {
        // **No act is open, and a marker stands** (RM-I7): an abandon that was stopped after the act's end finishes its clean-up here.
        return match settle_marker(&world)? {
            Some(ended) => {
                let _ = writeln!(out, "{}", ended.words());
                Ok(())
            }
            None => Err("no removal of this wiki is open".to_owned()),
        };
    };
    if entry.phase.unwrap_or(0) >= 3 {
        return Err(format!(
            "the store was rewritten by removal {}: it cannot be abandoned, and `--finish` completes it",
            entry.act.id
        ));
    }
    begin(
        &world,
        now,
        &format!("removal {} abandon begun", entry.act.id),
    )?;
    // **The act is ended first**: the store says whether the abandon is allowed (it refuses once the rewrite has committed), and only
    // then is the build discarded.
    match world
        .store
        .end_rebuild(&entry.act.id, RebuildEnd::Abandoned, now)
    {
        Ok(()) => {}
        Err(inklkunn_store::StoreError::StateChanged) => {
            return Err(format!(
                "the store was rewritten by removal {} while this was starting: it cannot be abandoned, and `--finish` completes it",
                entry.act.id
            ));
        }
        Err(e) => return Err(format!("the removal could not be ended ({e})")),
    }
    let mut notes = Vec::new();
    clear_abandoned(&world, &mut notes)?;
    ended(
        &world,
        now,
        inklkunn_store::AuditOutcome::Failed,
        &format!("removal {} abandoned", entry.act.id),
    )?;
    if !notes.is_empty() {
        return Err(format!(
            "removal {} is abandoned, but what it left beside the wiki could not be removed ({}): the next removal removes the new repository; the marker is removed by hand, and the wiki's reads stay paused until it is",
            entry.act.id,
            notes.join("; ")
        ));
    }
    let _ = writeln!(
        out,
        "removal {} abandoned: the wiki is as it was. The store stays at version 20 (the tables of the removal are kept and empty of effect).",
        entry.act.id
    );
    Ok(())
}

/// What a start found of a wiki whose removal's marker stands.
pub(crate) enum Settled {
    /// The removal stopped after the store's rewrite, and this start completed it (the swap, the clean-up).
    Finished,
    /// The removal had been abandoned and was stopped before its marker was removed: the start removed the marker (RM-I7).
    Abandoned,
    /// The removal had finished and its marker had stayed: the start removed the marker (RM-J4).
    MarkerOfFinished,
    /// A removal was begun and its store was not rewritten, and no marker stands (it was stopped while it built): the wiki's content
    /// writes stay refused until `--abandon` (RM-J4). The start did nothing to it.
    Begun,
    /// The start did not complete it: the wiki takes no reads and no changes until `--finish` or `--abandon`.
    Held,
    /// The store could not be read for this wiki's removals: **the start cannot tell whether one was left behind, so the wiki is held**
    /// (RM-K5), not served as if there were none, until the server is started again with a readable store.
    Unreadable,
}

/// **At the server's start** (RFC 013 D-11, RM-I7, RM-I8): every wiki that a removal may have left behind is looked at **before anything
/// is read**: a wiki whose marker stands, **and a wiki whose store was rewritten by an act that is still open** whatever the marker
/// says (a stop after the marker went and before the act ended, RM-I8). A removal whose store rewrite was committed is completed (the
/// swap, the clean-up: the server has no readers yet to hold the log); an abandoned act's marker is removed; any other marker is left
/// alone, and the gate keeps the wiki paused and its writes refused.
pub(crate) fn settle_on_start(
    settings: &Settings,
    now: i64,
) -> Vec<(inklkunn_store::WikiId, Settled)> {
    use inklkunn_store::RemovalStore;
    let Ok(store) = inklkunn_store::SqliteStore::open(&settings.store_path()) else {
        return Vec::new();
    };
    let layout = inklkunn_store::RootLayout::new(settings.wikis_root());
    let Ok(wikis) = inklkunn_store::WikiStore::list(&store) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for record in wikis {
        let marked = swap::marker_stands(&layout, &record.id);
        // **A store that cannot be read holds the wiki** (RM-K5): an error is not "no removal", and the start is the one place this is
        // decided.
        let Ok(entries) = store.rebuild_acts_of(&record.id) else {
            out.push((record.id.clone(), Settled::Unreadable));
            continue;
        };
        let rewritten_open = entries
            .iter()
            .any(|e| e.end.is_none() && e.phase.unwrap_or(0) >= 3);
        if !marked && !rewritten_open {
            // **An open act that built and did not rewrite, with no marker, keeps the guard on the wiki's content writes** (RM-J4): the
            // start says so, and names the way out. It does nothing to it (a run that is going holds the wiki's lease).
            if entries
                .iter()
                .any(|e| e.end.is_none() && e.phase.unwrap_or(0) < 3)
            {
                out.push((record.id.clone(), Settled::Begun));
            }
            continue;
        }
        let mut sink = std::io::sink();
        let done = World::open(settings, record.id.as_str(), &mut sink).and_then(|world| {
            let lease = take_lease(&world)?;
            let _scope = lease.scope();
            let Some(entry) = unfinished(&world)? else {
                return match settle_marker(&world)? {
                    Some(Ended::Abandoned(_)) => Ok(Settled::Abandoned),
                    Some(Ended::Finished(_)) => Ok(Settled::MarkerOfFinished),
                    None => Err("no removal of this wiki is open".to_owned()),
                };
            };
            if entry.phase.unwrap_or(0) < 3 {
                return Err("the store was not rewritten".to_owned());
            }
            finish_from_4(&world, &entry.act.id, now, &mut sink).map(|()| Settled::Finished)
        });
        out.push((record.id.clone(), done.unwrap_or(Settled::Held)));
    }
    out
}

/// **Does the plan made again hold what the first plan held?** (R7-1; C-20c, *the build checks again before the swap*.) It holds when
/// it is still runnable and its digest, under the same key, is the one the run was started with. Once the second plan is runnable the
/// store's `PlanChanged` reads only what SQL holds, so a fact of the repository that changed under the run is caught by this comparison
/// and by nothing else: it is one function so that a test can give it two runnable plans that differ in one fact.
fn plan_still_holds(key: &str, digest_then: &str, again: &Plan) -> bool {
    again.is_runnable() && digest(key, again) == digest_then
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod plan_still_holds_tests {
    use super::{Plan, digest, plan_still_holds};
    use inklkunn_core::removal::{PeoplePlan, Refusal};
    use inklkunn_store::WikiId;

    /// A runnable plan by hand: an imported name that one change carries, and one fact the digest covers.
    fn plan(fact: &str) -> Plan {
        Plan {
            wiki: WikiId::new(),
            acts: Vec::new(),
            refusals: Vec::new(),
            partial: Vec::new(),
            strings: Vec::new(),
            cells: Vec::new(),
            rebuild: None,
            format: None,
            prikk: "0.54.0".to_owned(),
            people: PeoplePlan {
                read: true,
                imported_changes: 1,
                ..PeoplePlan::default()
            },
            facts: vec![fact.to_owned()],
            inner: None,
        }
    }

    /// **R7-1.** The same plan holds; a runnable plan that differs in one fact does not; a refusing plan does not, whatever its digest
    /// (a plan that refuses has the digest of its facts too, so the digest alone would let it through if the facts matched).
    /// Mutation: the digest comparison taken out of the function fails the second assertion.
    #[test]
    fn a_plan_made_again_holds_only_when_it_is_runnable_and_has_the_digest_of_the_first() {
        let key = "k";
        let first = plan("the repository's head is aaa");
        let then = digest(key, &first);
        assert!(first.is_runnable());
        assert!(plan_still_holds(
            key,
            &then,
            &plan("the repository's head is aaa")
        ));

        let moved = plan("the repository's head is bbb");
        assert!(moved.is_runnable(), "the changed plan is still runnable");
        assert!(!plan_still_holds(key, &then, &moved));

        let mut refusing = plan("the repository's head is aaa");
        refusing.refusals.push(Refusal::NameNotFound);
        assert_eq!(
            digest(key, &refusing),
            then,
            "the same facts, the same digest"
        );
        assert!(!plan_still_holds(key, &then, &refusing));

        // The key is part of what is compared: a digest made under another key does not hold.
        assert!(!plan_still_holds("other", &then, &first));
    }
}
