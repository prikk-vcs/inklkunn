//! **The run of a permanent removal** (RFC 013 D-11): five phases, one marker, the wiki's write lease held from the first step to the
//! end of the fifth.
//!
//! 1. **Build.** The act is recorded (the run's first write), the new repository is made beside the live one, the key record's reset is
//!    staged, and the one `verify` passes. The live repository is not touched: a failure here is abandoned by the run itself.
//! 2. **Swap starting.** The marker is written (durably), then the phase is recorded; reads of the wiki pause.
//! 3. **The store's transaction.** The plan digest is read again with the store's write lock held; the block ids move, the cells are
//!    redacted, the generation is raised. After it the old ids are gone from the store: the run only goes forward.
//! 4. **The swap.** The live repository is put aside, the new one in its place, the key record in place, the old one deleted.
//! 5. **Clean-up.** The search index is merged, the log checkpointed, the marker removed.
//!
//! A run that stops anywhere is mended by running the command again with `--finish` (from phase 3), or ended with `--abandon` (before
//! it); `serve` completes the swap of a wiki whose marker it finds, or refuses the wiki.

use std::io::Write;
use std::time::Duration;

use inklkunn_core::removal::build::{self, Source};
use inklkunn_core::removal::redact::redact;
use inklkunn_core::removal::swap::{self, Marker};
use inklkunn_core::removal::{digest, report};
use inklkunn_prikk::Storage as _;
use inklkunn_store::{CleanUp, RebuildAct, RebuildEnd, RebuildEntry, Rewrite, WikiId};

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
fn killed(point: &'static str) -> bool {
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
fn kill_words(point: &str) -> String {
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

/// The run.
pub(super) fn run(
    settings: &Settings,
    wiki: &str,
    acts: &[String],
    token: &str,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let (key, mac) = token
        .split_once('.')
        .filter(|(k, m)| !k.is_empty() && m.len() == 64)
        .ok_or("the plan digest is not one a plan printed (`<key>.<digest>`)")?;
    let world = World::open(settings, wiki, err)?;
    let id: WikiId = world.record.id.clone();
    if let Some(entry) = unfinished(&world)? {
        return Err(format!(
            "a removal of this wiki is not finished (act {}): `--finish` it (the store was rewritten) or `--abandon` it (it was not)",
            entry.act.id
        ));
    }
    if swap::marker_stands(&world.env.layout, &id) {
        return Err("a removal's marker stands beside this wiki and no act is open: it is not touched; ask for help".to_owned());
    }
    // The wiki's write lease, for the whole run: from here no write reaches the wiki.
    let lease = take_lease(&world)?;
    let _scope = lease.scope();

    let made = world.plan(acts, None)?;
    if !made.is_runnable() {
        for line in report(&made, &world.record.slug.to_string(), &utc, None, false) {
            let _ = writeln!(out, "{line}");
        }
        return Err("the removal is refused; the plan says why".to_owned());
    }
    if digest(key, &made) != mac {
        return Err("what the plan covered has changed since it was made: nothing was done; make a new plan".to_owned());
    }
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
            .map_err(|e| format!("the new repository could not be built ({e:?})"))?;
        world
            .signer
            .stage_key_reset(&id, now)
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
    // **The plan is made again before the transaction, with prikk, under the wiki's lease** (RM-H9): the store's write lock is
    // held by nothing while prikk is asked. Inside the transaction only SQL is read (each redacted cell's digest, each removed
    // act's hide in force, the open act), and no call to prikk is made while the write lock is held.
    {
        let again = world
            .plan(acts, Some(&act))
            .ok()
            .is_some_and(|p| p.is_runnable() && digest(key, &p) == mac);
        if !again {
            return Err(abandon_clean(
                &world,
                &act,
                now,
                "what the plan covered changed while the new repository was built",
            ));
        }
    }
    let rewrite = Rewrite {
        wiki: id.clone(),
        act: act.clone(),
        plan_digest: mac.to_owned(),
        blocks: moved,
        states,
        redactions: redacted.redactions,
        contents: redacted.contents,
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
    finish_from_4(&world, &act, now, out)
}

/// A run that stopped before the store's rewrite ends itself, so that the wiki is as it was and a new plan can be made.
///
/// **The act is ended first, and the build is discarded only if the store agreed** (RM-H8): the store refuses an *abandoned* end once
/// its rewrite has committed, and an error that reached this run at the commit (an I/O error that says nothing of whether the
/// transaction was written) may be one where it did. Discarding first would delete the new repository of a wiki whose rows are the
/// new history's.
pub(super) fn abandon_clean(world: &World, act: &str, now: i64, why: &str) -> String {
    let id = &world.record.id;
    match world.store.end_rebuild(act, RebuildEnd::Abandoned, now) {
        Ok(()) => {
            let mut notes = Vec::new();
            if let Err(e) = swap::discard_build(&world.env.layout, &world.signer, id) {
                notes.push(e);
            }
            if let Err(e) = swap::remove_marker(&world.env.layout, id) {
                notes.push(e);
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
        let evidence = |live: &std::path::Path| -> Result<(), String> {
            let views = world
                .env
                .storage
                .all_views(live)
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
                    "{foreign} of its {} view(s) stand at a state the rewrite did not give",
                    tips.len()
                ))
            }
        };
        swap::complete_swap_observed(
            &world.env.layout,
            &world.signer,
            id,
            entry.act.created_at,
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
        return Err("no removal of this wiki is open".to_owned());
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
    finish_from_4(&world, &entry.act.id, now, out)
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
    let entry = unfinished(&world)?.ok_or("no removal of this wiki is open")?;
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
    if let Err(e) = swap::discard_build(&world.env.layout, &world.signer, &world.record.id) {
        notes.push(e);
    }
    if let Err(e) = swap::remove_marker(&world.env.layout, &world.record.id) {
        notes.push(e);
    }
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
    /// The start did not complete it: the wiki takes no reads and no changes until `--finish` or `--abandon`.
    Held,
}

/// **At the server's start** (RFC 013 D-11): every wiki whose marker stands is looked at **before anything is read**. A removal whose
/// store rewrite was committed is completed (the swap, the clean-up: the server has no readers yet to hold the log); any other is
/// left alone, and the gate keeps the wiki paused and its writes refused.
pub(crate) fn settle_on_start(
    settings: &Settings,
    now: i64,
) -> Vec<(inklkunn_store::WikiId, Settled)> {
    let Ok(store) = inklkunn_store::SqliteStore::open(&settings.store_path()) else {
        return Vec::new();
    };
    let layout = inklkunn_store::RootLayout::new(settings.wikis_root());
    let Ok(wikis) = inklkunn_store::WikiStore::list(&store) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for record in wikis {
        if !swap::marker_stands(&layout, &record.id) {
            continue;
        }
        let mut sink = std::io::sink();
        let done = World::open(settings, record.id.as_str(), &mut sink).and_then(|world| {
            let entry = unfinished(&world)?.ok_or("no removal of this wiki is open")?;
            if entry.phase.unwrap_or(0) < 3 {
                return Err("the store was not rewritten".to_owned());
            }
            let lease = take_lease(&world)?;
            let _scope = lease.scope();
            finish_from_4(&world, &entry.act.id, now, &mut sink)
        });
        out.push((
            record.id.clone(),
            if done.is_ok() {
                Settled::Finished
            } else {
                Settled::Held
            },
        ));
    }
    out
}
