#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;

fn args(s: &[&str]) -> Vec<String> {
    s.iter().map(|a| (*a).to_owned()).collect()
}

#[test]
fn list_parses_and_anything_else_is_a_usage_error_that_shows_the_usage() {
    assert_eq!(
        parse(&args(&["notes", "--list"])),
        Ok(Command::List {
            wiki: "notes".to_owned()
        })
    );
    for bad in [&[][..], &["--list"], &["notes"], &["notes", "--bogus"]] {
        let Err(Usage(why)) = parse(&args(bad)) else {
            panic!("{bad:?} was understood");
        };
        assert!(why.contains("usage: inklkunn"), "{why}");
    }
}

/// **Readiness map G-6: an imported author's name is never an argument.** A name given on the command line (which the process list and the
/// shell's history keep) is a usage error that says where the name goes, and does not repeat the name; the flag given twice is one too.
#[test]
fn an_imported_name_given_as_an_argument_is_refused_and_never_repeated() {
    for bad in [
        &["notes", "--plan", "--imported-name", "Qzmarkname Secret"][..],
        &["notes", "--plan", "--imported-name"],
        &[
            "notes",
            "--plan",
            "--imported-name",
            "-",
            "--imported-name",
            "-",
        ],
    ] {
        let Err(Usage(why)) = parse(&args(bad)) else {
            panic!("{bad:?} was understood");
        };
        assert!(why.contains("--imported-name"), "{why}");
        assert!(!why.contains("Qzmarkname"), "the name is repeated: {why}");
    }
    assert!(parse(&args(&["notes", "--plan", "--imported-name", "-"])).is_ok());
}

/// **Readiness map G-4 (parse side): the run needs the plan's digest, and says so.** A run without `--plan-digest` and a digest given twice
/// are usage errors that name the flag and the way forward (plan first).
#[test]
fn a_run_without_the_plans_digest_or_with_two_is_a_usage_error_naming_the_way_forward() {
    let Err(Usage(why)) = parse(&args(&["notes", "--act", "a1"])) else {
        panic!("a run without a digest was understood");
    };
    assert!(
        why.contains("--plan-digest") || why.contains("plan"),
        "{why}"
    );
    let Err(Usage(why)) = parse(&args(&[
        "notes",
        "--act",
        "a1",
        "--plan-digest",
        "x",
        "--plan-digest",
        "y",
    ])) else {
        panic!("two digests were understood");
    };
    assert!(why.contains("--plan-digest is given once"), "{why}");
}

/// **RM-N3: a scrub that missed a form of the name is found out by the check, and nothing is written**: the check asks the whole text, not
/// the entries the scrub split. (The scrub is given as a parameter so that one that misses can be tried; the product's does not.)
#[test]
fn a_report_that_still_holds_the_name_after_the_scrub_is_refused() {
    use inklkunn_core::removal::{SecretName, scrub_report};
    let missing = |text: &str, _: &SecretName| text.to_owned();
    for name in ["Doe, Jane", &format!("{}!", "x".repeat(129))] {
        let name = SecretName::parse(name).unwrap();
        let written = inklkunn_core::import::bundle::shown(name.as_str());
        let text = format!("people named: 2\n  Ann, {written}\n");
        let refused = run::scrubbed_report(&text, &name, missing).unwrap_err();
        assert!(refused.contains("still lists the name"), "{refused}");
        let done = run::scrubbed_report(&text, &name, scrub_report).unwrap();
        assert_eq!(done, "people named: 2\n  Ann, (name removed)\n");
    }
}

// ---- against a real prikk, a real key store and a real SQLite store ----

mod real {
    use inklkunn_prikk::{Point, Storage};
    use inklkunn_store::access::Role;
    use inklkunn_store::governance::Actor as GovernanceActor;
    use inklkunn_store::{
        Account, AccountId, AccountStore, DisplayName, GovernanceStore, HiddenItem, HiddenItemKind,
        HiddenParts, ReasonCategory, Slug, TombstoneAct, TombstoneActId, TombstoneEvent,
        TombstoneEventId, WikiStore,
    };

    use crate::admin::tests::world::{World, all_files, world};

    /// A wiki with one hidden revision: the root change, its content and summary and author.
    fn hidden(w: &World) -> (String, String) {
        let (status, _, err) = w.cli(&["wiki", "create", "notes", "--name", "Notes"]);
        assert_eq!(status, 0, "{err}");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let root = w
            .storage
            .history(&repo, &Point::View(record.default_view.clone()), None)
            .unwrap()
            .blocks
            .last()
            .unwrap()
            .block_id
            .clone();
        let mona = AccountId::new();
        w.store
            .add_account(&Account {
                id: mona.clone(),
                display_name: DisplayName::new("Mona").unwrap().into(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
        let act = TombstoneActId::new();
        w.store
            .record_tombstone_event(&TombstoneEvent {
                id: TombstoneEventId::new(),
                wiki: record.id,
                at: 1_700_000_100,
                act: TombstoneAct::Hide,
                act_id: act.clone(),
                item: HiddenItem {
                    kind: HiddenItemKind::PageRevision,
                    id: root.clone(),
                    reference: None,
                },
                parts: HiddenParts {
                    content: true,
                    summary: true,
                    author: false,
                },
                category: Some(ReasonCategory::PersonalData),
                note: None,
                affected: None,
                by: GovernanceActor {
                    account: mona,
                    rung: Role::Maintainer,
                },
                policy_block: None,
                of_event: None,
                appeal: None,
                declined_transition: None,
            })
            .unwrap();
        (act.to_string(), root)
    }

    fn store_bytes(w: &World) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        all_files(&w.settings.data_dir)
            .into_iter()
            .filter(|(p, _)| p.to_string_lossy().contains("store.sqlite"))
            .collect()
    }

    #[test]
    fn list_prints_each_act_in_force_with_its_fields_and_never_a_content_a_path_or_a_name() {
        let Some(w) = world("rm-list") else { return };
        let (act, root) = hidden(&w);
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--list"]);
        assert_eq!(status, 0, "{err}");
        assert!(out.contains("1 hide act(s) in force"), "{out}");
        for needed in [
            act.as_str(),
            root.as_str(),
            "personal-data",
            "content, summary",
            "appeal none",
        ] {
            assert!(out.contains(needed), "{needed}: {out}");
        }
        for never in ["Welcome", "pages/", ".md"] {
            assert!(!out.contains(never), "{never}: {out}");
        }
    }

    #[test]
    fn plan_writes_nothing_and_says_what_is_not_reached_first_and_ends_with_a_digest_the_run_needs()
    {
        let Some(w) = world("rm-plan") else { return };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let (repo_before, store_before) = (all_files(&repo), store_bytes(&w));
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert_eq!(status, 0, "{err}\n{out}");
        assert_eq!(
            all_files(&repo),
            repo_before,
            "the repository is byte-equal"
        );
        assert_eq!(store_bytes(&w), store_before, "the store is byte-equal");
        assert!(out.find("does not reach") < out.find("Acts named"), "{out}");
        let token = out
            .lines()
            .find_map(|l| l.strip_prefix("plan digest: "))
            .unwrap_or_else(|| panic!("{out}"));
        let (key, mac) = token.split_once('.').expect("key.digest");
        assert_eq!((key.len(), mac.len()), (32, 64));
        for never in ["Welcome", "pages/", "Home.md"] {
            assert!(!out.contains(never), "{never}: {out}");
        }
        // Two plans never print the same key.
        let (_, again, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert_ne!(out, again);
    }

    #[test]
    fn a_plan_that_refuses_says_why_exits_nonzero_and_prints_no_digest() {
        let Some(w) = world("rm-plan-refused") else {
            return;
        };
        let (_, _) = hidden(&w);
        let unknown = TombstoneActId::new().to_string();
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &unknown]);
        assert_ne!(status, 0);
        assert!(
            out.contains("is not in this wiki's moderation log"),
            "{out}"
        );
        assert!(out.contains("There is no digest"), "{out}");
        assert!(!out.contains("plan digest:"), "{out}");
        assert!(err.contains("refused"), "{err}");
    }

    /// The plan's digest token, from the plan's output.
    fn token_of(out: &str) -> String {
        out.lines()
            .find_map(|l| l.strip_prefix("plan digest: "))
            .unwrap_or_else(|| panic!("{out}"))
            .to_owned()
    }

    /// **R6-1 (readiness map G-2): the wiki's own refusals are wired, end to end, on a real prikk.** A flagged wiki, another removal of the
    /// wiki that was begun and not ended, and (where the prikk lets inklkunn retire a key) a key retirement that was begun and not finished:
    /// each makes the real plan refuse, in its own words with its way forward, with no digest and nothing written; and when the cause is
    /// gone the same plan is runnable. (Before this, each refusal was shown only with the facts handed in; nothing showed that the command
    /// reads them from the store and the key record.)
    #[test]
    fn a_flagged_wiki_an_unfinished_removal_and_an_unfinished_retirement_each_refuse_the_real_plan()
    {
        use inklkunn_store::{ActStore, RecoveryFlag, RecoveryReason};
        let Some(mut w) = world("rm-own-refusals") else {
            return;
        };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let plan = |w: &World| w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let refused = |w: &World, words: &[&str], case: &str| {
            // A first plan folds the store's write-ahead log, which this test's own writes left open (a checkpoint is no plan write); the
            // second is the one that must leave the files as they were.
            let _ = plan(w);
            let (before_repo, before_store) = (all_files(&repo), store_bytes(w));
            let (status, out, err) = plan(w);
            assert_ne!(status, 0, "{case}: {out}{err}");
            for word in words {
                assert!(out.contains(word), "{case}: {word}: {out}");
            }
            assert!(out.contains("There is no digest"), "{case}: {out}");
            assert!(!out.contains("plan digest:"), "{case}: {out}");
            assert_eq!(all_files(&repo), before_repo, "{case}: the repository");
            assert_eq!(store_bytes(w), before_store, "{case}: the store");
        };
        let runnable = |w: &World, case: &str| {
            let (status, out, err) = plan(w);
            assert_eq!(status, 0, "{case}: {out}{err}");
            assert!(out.contains("plan digest:"), "{case}: {out}");
        };
        runnable(&w, "to begin with");

        // ---- a flagged wiki
        w.store
            .set_recovery_flag(&RecoveryFlag {
                wiki: record.id.clone(),
                reason: RecoveryReason::Interrupted,
                act: None,
                since: 1_700_000_000,
            })
            .unwrap();
        refused(
            &w,
            &["is flagged for recovery", "inklkunn wiki recover"],
            "flagged",
        );
        assert!(w.store.clear_recovery_flag(&record.id).unwrap());
        runnable(&w, "after the flag is cleared");

        // ---- another removal of the wiki, begun and not ended: the plan says to finish or abandon it
        let (_, plan_text, _) = plan(&w);
        let token = token_of(&plan_text);
        KILL_AT.with(|k| k.set(Some("built")));
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        KILL_AT.with(|k| k.set(None));
        assert_eq!(code, 1, "{out}{err}");
        refused(
            &w,
            &["is not finished", "--finish", "--abandon"],
            "an unfinished removal",
        );
        let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
        assert_eq!(code, 0, "{out}{err}");
        runnable(&w, "after the removal is abandoned");

        // ---- a key retirement begun and not finished (a prikk that lets inklkunn retire: below 0.66.0)
        let real = w.settings.prikk.clone();
        let stand_in = w.tmp.0.join("prikk-no-remove");
        inklkunn_prikk::test_support::write_stand_in(
            &stand_in,
            &format!(
                "#!/bin/sh\nif [ \"$1 $2 $3\" = 'trust maintainer remove' ]; then echo 'error: precondition not met: injected' >&2; exit 1; fi\nexec '{}' \"$@\"\n",
                real.display()
            ),
        );
        let (code, out, err) = w.cli(&["wiki", "keys", "rotate", "notes", "--confirm", "notes"]);
        assert_eq!(code, 0, "{out}{err}");
        let record_file = std::fs::read_dir(&w.settings.key_dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().ends_with(".key.json"))
            .expect("a key record");
        let first_key =
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&record_file).unwrap())
                .unwrap()
                .pointer("/superseded/0/maintainer_key_id")
                .and_then(serde_json::Value::as_str)
                .unwrap()
                .to_owned();
        w.settings.prikk = stand_in.into_os_string();
        let retire = [
            "wiki",
            "keys",
            "retire",
            "notes",
            "--key",
            first_key.as_str(),
            "--confirm",
            "notes",
            "--accept-unverifiable-history",
        ];
        let (code, out, err) = w.cli(&retire);
        w.settings.prikk = real;
        if err.contains("a key retirement needs a prikk below 0.66.0") {
            // prikk 0.66.0 and later: the retirement is refused before anything is written, so none is left unfinished.
            assert_ne!(code, 0, "{out}{err}");
            runnable(&w, "a refused retirement leaves nothing unfinished");
            return;
        }
        assert_ne!(code, 0, "the retirement was made to fail: {out}{err}");
        refused(
            &w,
            &[
                "key retirement of this wiki is unfinished",
                "finish-retirement",
                "abandon-retirement",
            ],
            "an unfinished retirement",
        );
        let (code, out, err) = w.cli(&[
            "wiki",
            "keys",
            "abandon-retirement",
            "notes",
            "--confirm",
            "notes",
        ]);
        assert_eq!(code, 0, "{out}{err}");
        runnable(&w, "after the retirement is abandoned");
    }

    /// **R6-2 (readiness map G-4, the rest; C-20c: *the build checks again before the swap*): a plan that changed while the new repository was
    /// built abandons the run.** The store refuses every write about a wiki under removal (an appeal, an unhide, a flag), so what can still
    /// change under the run is the repository outside the product: the default view is closed with prikk at the moment the build ends (the
    /// hook at `built`). The run's second plan differs, the run says what changed and abandons; the repository is as it was before the hook
    /// touched it, the store has no unfinished removal and no rewrite, and the plan made now says the view is closed. Mutation: the second
    /// plan not read at all (the run goes on and swaps a repository other than the one that was planned): this fails. **What it does not
    /// show:** the half of the check that compares the second plan's digest with the first's when the second plan is still runnable. The
    /// store refuses every write about a wiki under removal, and nothing outside it that the plan reads can change and leave the plan
    /// runnable, so no test can reach that half without a stand-in; with the comparison alone off, this test still passes.
    #[test]
    fn a_plan_that_changed_while_the_new_repository_was_built_abandons_the_run_and_writes_nothing()
    {
        use crate::remove::run::HOOK_AT;

        let Some(w) = world("rm-replan") else { return };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let settings = w.settings.clone();
        let (wiki, view, hook_repo) = (
            record.id.clone(),
            record
                .default_view
                .strip_prefix("heads/")
                .unwrap_or(&record.default_view)
                .to_owned(),
            repo.clone(),
        );
        let store =
            std::sync::Arc::new(inklkunn_store::SqliteStore::open(&settings.store_path()).unwrap());
        HOOK_AT.with(|h| {
            h.borrow_mut().push((
                "built",
                Box::new(move || {
                    let mut err = Vec::new();
                    let environment = crate::admin::environment(&settings, &mut err).unwrap();
                    let ledger = std::sync::Arc::new(inklkunn_core::StoreLedger::new(
                        store.clone(),
                        store.clone(),
                    ));
                    let signer = inklkunn_core::Signer::open(
                        inklkunn_core::SignerConfig::new(
                            settings.prikk.clone(),
                            environment.sandbox.clone(),
                            environment.layout.clone(),
                            &settings.key_dir,
                            &settings.secret_file,
                            &settings.seed_dir,
                        ),
                        ledger,
                    )
                    .unwrap();
                    signer
                        .close_view_for_a_test(&wiki, &hook_repo, &view)
                        .unwrap();
                }) as Box<dyn Fn()>,
            ));
        });
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        HOOK_AT.with(|h| h.borrow_mut().clear());
        assert_ne!(code, 0, "{out}{err}");
        assert!(
            err.contains("what the plan covered changed while the new repository was built")
                && err.contains("the removal was abandoned and the wiki is as it was"),
            "{out}{err}"
        );
        assert!(
            !out.contains("phase 3 of 5"),
            "the store was rewritten: {out}"
        );
        assert_eq!(leftovers(&w, &record), Vec::<std::path::PathBuf>::new());
        let (_, listed, _) = w.cli(&["wiki", "remove", "notes", "--list"]);
        assert!(!listed.contains("unfinished"), "{listed}");
        let (_, again, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert!(
            again.contains("; closed"),
            "the plan now says it is closed: {again}"
        );
    }

    /// **R-5, found by the container run: the seed directory is made.** It is a tmpfs, so it is not there after a reboot or in a new container,
    /// and the plan, the run and the account's deletion are run by the operator before `serve` may have made it. A plan and a listing with
    /// no seed directory work, and leave it private (mode 0700).
    #[test]
    fn a_plan_made_where_the_seed_directory_is_not_there_makes_it_private() {
        use std::os::unix::fs::PermissionsExt;
        let Some(w) = world("rm-no-seed-dir") else {
            return;
        };
        let (act, _) = hidden(&w);
        std::fs::remove_dir_all(&w.settings.seed_dir).unwrap();
        let (status, out, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert_eq!(status, 0, "{out}\n{err}");
        assert!(out.contains("plan digest:"), "{out}");
        let mode = std::fs::metadata(&w.settings.seed_dir)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700, "{mode:o}");
    }

    /// **Readiness map G-4: a run pinned to a digest that is not the plan's changes nothing.** A token with one character changed, and one
    /// whose key part is another's, are refused with the way forward (plan again); the repository and the store are byte-equal afterwards,
    /// no marker stands, and the right token still runs.
    #[test]
    fn a_run_with_a_digest_that_is_not_the_plans_is_refused_and_changes_nothing() {
        let Some(w) = world("rm-wrong-digest") else {
            return;
        };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let (key, mac) = token.split_once('.').unwrap();
        let flipped = {
            let mut m = mac.to_owned();
            let last = m.pop().unwrap();
            m.push(if last == '0' { '1' } else { '0' });
            format!("{key}.{m}")
        };
        let other_key = format!("{}.{mac}", "0".repeat(key.len()));
        let (repo_before, store_before) = (all_files(&repo), store_bytes(&w));
        for wrong in [flipped, other_key] {
            let (status, out, err) = w.cli(&[
                "wiki",
                "remove",
                "notes",
                "--act",
                &act,
                "--plan-digest",
                &wrong,
            ]);
            assert_ne!(status, 0, "{out}\n{err}");
            assert!(
                !out.contains("phase 1 of 5") && !err.contains("phase 1 of 5"),
                "a run began on a wrong digest: {out}\n{err}"
            );
            assert!(
                err.contains("--plan") || out.contains("--plan") || err.contains("plan"),
                "no way forward named: {out}\n{err}"
            );
            assert_eq!(all_files(&repo), repo_before, "the repository changed");
            assert_eq!(store_bytes(&w), store_before, "the store changed");
        }
        let (status, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        assert_eq!(status, 0, "the right digest still runs: {out}\n{err}");
    }

    #[test]
    fn a_run_rebuilds_the_wiki_moves_the_ids_leaves_no_marker_and_names_the_compaction_which_a_held_store_refuses()
     {
        let Some(w) = world("rm-run") else { return };
        let (act, root) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let (_, plan, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let (status, out, err2) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        assert_eq!(status, 0, "{err}\n{out}\n{err2}");
        for phase in [
            "phase 1 of 5",
            "phase 2 of 5",
            "phase 3 of 5",
            "phase 4 of 5",
            "phase 5 of 5",
            "finished",
            "inklkunn compact",
        ] {
            assert!(out.contains(phase), "{phase}: {out}");
        }
        // The outcome says, after the phases, what the removal did not reach (the plan's own list, line for line) and the date before which
        // every backup is to be destroyed (D-10).
        let tail = &out[out.find("finished").unwrap()..];
        assert!(tail.contains("What this removal does not reach:"), "{out}");
        for line in inklkunn_core::removal::NOT_REACHED {
            assert!(tail.contains(&format!("  - {line}")), "{line}: {out}");
        }
        assert!(
            tail.contains("Destroy every backup, export and archive made before "),
            "{out}"
        );
        assert!(
            tail.contains(" UTC: each still holds what was removed"),
            "{out}"
        );
        // The new repository is the wiki's: its history is another block, and verifies; no marker, no sibling is left.
        let history = w
            .storage
            .history(&repo, &Point::View(record.default_view.clone()), None)
            .unwrap();
        let new_root = history.blocks.last().unwrap().block_id.clone();
        assert_ne!(new_root, root);
        assert!(w.storage.verify(&repo).unwrap().verdict.ok);
        let layout = w.layout();
        for gone in [
            layout.removal_marker(&record.id),
            layout.rebuild_dir(&record.id),
            layout.removed_dir(&record.id),
        ] {
            assert!(!gone.exists(), "{}", gone.display());
        }
        // The store moved the id (the hide is on the new block) and the act is finished.
        use inklkunn_store::RemovalStore;
        let acts = w.store.rebuild_acts_of(&record.id).unwrap();
        assert_eq!(acts.len(), 1);
        assert!(matches!(
            acts[0].end,
            Some((inklkunn_store::RebuildEnd::Finished, _))
        ));
        assert_eq!(w.store.removal_generation(&record.id).unwrap(), 1);
        assert_eq!(
            w.store.moved_block(&record.id, &root).unwrap(),
            Some(new_root)
        );
        // `status` names the compaction.
        let (_, status_out, _) = w.cli(&["status"]);
        assert!(status_out.contains("compaction due since"), "{status_out}");
        // The trail has the run: begun before its first write, finished at its end, with ids and fixed words and nothing else.
        let (code, trail, err) = w.cli(&["audit", "export"]);
        assert_eq!(code, 0, "{err}");
        let lines: Vec<&str> = trail
            .lines()
            .filter(|l| l.contains("wiki-remove"))
            .collect();
        assert_eq!(lines.len(), 2, "{trail}");
        assert!(
            lines[0].contains("begun") && lines[1].contains("finished"),
            "{lines:?}"
        );
        for never in ["Welcome", "pages/", "Home.md", "Mona"] {
            assert!(
                !lines.iter().any(|l| l.contains(never)),
                "{never}: {lines:?}"
            );
        }
        // This test holds the store open itself, which is what a running `serve` does: compaction is refused and nothing is done.
        let (code, out, err) = w.cli(&["compact"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains("open in another process"), "{err}");
        let (_, status_out, _) = w.cli(&["status"]);
        assert!(status_out.contains("compaction due since"), "{status_out}");
        // A second run on the same plan is refused: its acts are not in force with the same history.
        let (code, _, _) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        assert_ne!(code, 0);
    }

    /// The gate in front of prikk (`serve`'s): a wiki whose store generation a removal raised is **forgotten once** (what the server
    /// held of it in memory is of a repository that is gone), and a wiki with a marker beside it is not read at all.
    #[test]
    fn the_serve_gate_forgets_a_wiki_once_when_a_removal_raises_its_generation_and_pauses_reads_while_a_marker_stands()
     {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        use crate::serve::removal_gate::RemovalGate;

        let Some(w) = world("rm-gate") else { return };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let second = Arc::new(inklkunn_store::SqliteStore::open(&w.settings.store_path()).unwrap());
        let gate = RemovalGate::new(Arc::new(w.storage.clone()), second, Default::default());
        let forgotten = Arc::new(AtomicUsize::new(0));
        let counted = forgotten.clone();
        gate.on_raised(Box::new(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
        }));
        // The server looks first: nothing was raised.
        gate.views(&repo).unwrap();
        gate.views(&repo).unwrap();
        assert_eq!(forgotten.load(Ordering::SeqCst), 0);
        // A removal runs; the next call forgets the wiki, and only the next.
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let (status, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        assert_eq!(status, 0, "{out}{err}");
        gate.views(&repo).unwrap();
        gate.views(&repo).unwrap();
        assert_eq!(forgotten.load(Ordering::SeqCst), 1, "forgotten once");
        // A marker beside the wiki: the call does not reach prikk.
        let marker = w.layout().removal_marker(&record.id);
        std::fs::write(&marker, b"x").unwrap();
        assert!(gate.views(&repo).is_err(), "a read pauses under a marker");
        std::fs::remove_file(&marker).unwrap();
        gate.views(&repo).unwrap();
    }

    use crate::remove::run::KILL_AT;

    /// What the wiki's directory holds besides the live repository.
    fn leftovers(w: &World, record: &inklkunn_store::WikiRecord) -> Vec<std::path::PathBuf> {
        let layout = w.layout();
        [
            layout.removal_marker(&record.id),
            layout.rebuild_dir(&record.id),
            layout.removed_dir(&record.id),
        ]
        .into_iter()
        .filter(|p| std::fs::symlink_metadata(p).is_ok())
        .collect()
    }

    fn root_of(w: &World, record: &inklkunn_store::WikiRecord) -> String {
        let repo = w.layout().repo_dir(&record.id);
        w.storage
            .history(&repo, &Point::View(record.default_view.clone()), None)
            .unwrap()
            .blocks
            .last()
            .unwrap()
            .block_id
            .clone()
    }

    /// The kill matrix (RFC 013 D-11): the run is stopped as a kill would stop it at each point, **doing nothing more**; then the
    /// wiki is mended the one way its state allows. Before the store's commit: nothing refuses it but the marker, `--abandon` leaves
    /// the wiki as it was and a new plan runs. From the commit on: `--finish` completes it, whatever rename it stopped after.
    #[test]
    fn a_run_killed_at_each_point_is_abandoned_before_the_commit_and_finished_after_it_and_the_wiki_is_whole()
     {
        const POINTS: &[(&str, bool)] = &[
            ("recorded", false),
            ("built", false),
            ("marked", false),
            ("phase2", false),
            ("committed", true),
            ("aside", true),
            ("in-place", true),
            ("key", true),
            ("deleted", true),
            ("phase4", true),
            ("cleaned", true),
            ("unmarked", true),
        ];
        for (n, (point, committed)) in POINTS.iter().enumerate() {
            let Some(w) = world(&format!("rm-kill-{n}")) else {
                return;
            };
            let (act, root) = hidden(&w);
            let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
            let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
            let token = token_of(&plan);
            let run = [
                "wiki",
                "remove",
                "notes",
                "--act",
                act.as_str(),
                "--plan-digest",
                token.as_str(),
            ];
            KILL_AT.with(|k| k.set(Some(point)));
            let (code, out, err) = w.cli(&run);
            KILL_AT.with(|k| k.set(None));
            assert_eq!(code, 1, "{point}: {out}{err}");
            assert!(
                err.contains(&format!("killed at {point}"))
                    || err.contains(&format!("stopped at {point}")),
                "{point}: {out}{err}"
            );
            // The killed run left its mark or nothing: a wiki with a marker takes no write, whoever holds no lock.
            let has_marker = w.layout().removal_marker(&record.id).exists();
            if !matches!(*point, "recorded" | "built" | "unmarked") {
                assert!(has_marker, "{point}: the marker stands");
                let leases = inklkunn_core::WriteLeases::new(w.layout());
                assert!(
                    matches!(
                        leases.try_acquire(&record.id),
                        Err(inklkunn_core::LeaseRefusal::Removing { .. })
                    ),
                    "{point}: a write is refused while the marker stands"
                );
            }
            // A second run is refused while the removal is open.
            let (again, _, err) = w.cli(&run);
            assert_ne!(again, 0, "{point}");
            assert!(err.contains("not finished"), "{point}: {err}");
            if *committed {
                let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
                if *point != "unmarked" {
                    assert_ne!(
                        code, 0,
                        "{point}: a rewritten store is not abandoned: {out}"
                    );
                    assert!(err.contains("cannot be abandoned"), "{point}: {err}");
                }
                let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--finish"]);
                assert_eq!(code, 0, "{point}: {out}{err}");
                assert_ne!(root_of(&w, &record), root, "{point}: the new history");
                if *point == "committed" {
                    // A finish says what the removal did not reach, as a run does (D-10).
                    assert!(out.contains("What this removal does not reach:"), "{out}");
                    assert!(
                        out.contains("Destroy every backup, export and archive made before"),
                        "{out}"
                    );
                }
            } else {
                let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--finish"]);
                assert_ne!(
                    code, 0,
                    "{point}: nothing to finish before the commit: {out}"
                );
                assert!(err.contains("--abandon"), "{point}: {err}");
                let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
                assert_eq!(code, 0, "{point}: {out}{err}");
                assert!(out.contains("store stays at version 20"), "{point}: {out}");
                assert_eq!(root_of(&w, &record), root, "{point}: the wiki is as it was");
            }
            assert_eq!(
                leftovers(&w, &record),
                Vec::<std::path::PathBuf>::new(),
                "{point}"
            );
            assert!(
                w.storage
                    .verify(&w.layout().repo_dir(&record.id))
                    .unwrap()
                    .verdict
                    .ok,
                "{point}"
            );
            // Whole: a new plan is made and the removal runs to its end (a finished one has nothing left in force to remove, and a
            // plan of the same act says so).
            if !*committed {
                let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
                let again = token_of(&plan);
                let (code, out, err) = w.cli(&[
                    "wiki",
                    "remove",
                    "notes",
                    "--act",
                    &act,
                    "--plan-digest",
                    &again,
                ]);
                assert_eq!(code, 0, "{point}: {out}{err}");
                assert_ne!(root_of(&w, &record), root, "{point}");
                assert_eq!(
                    leftovers(&w, &record),
                    Vec::<std::path::PathBuf>::new(),
                    "{point}"
                );
            }
        }
    }

    /// The start of `serve` completes a removal that stopped after the store's commit, whatever rename it stopped after, and holds the
    /// wiki of one that stopped before it.
    #[test]
    fn the_start_completes_a_removal_stopped_after_the_commit_and_holds_one_stopped_before_it() {
        use crate::remove::{Settled, settle_on_start};
        for (point, committed) in [
            ("aside", true),
            ("in-place", true),
            ("key", true),
            ("phase4", true),
            ("cleaned", true),
            ("phase2", false),
        ] {
            let Some(w) = world(&format!("rm-start-{point}")) else {
                return;
            };
            let (act, root) = hidden(&w);
            let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
            let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
            let token = token_of(&plan);
            KILL_AT.with(|k| k.set(Some(point)));
            let (code, _, _) = w.cli(&[
                "wiki",
                "remove",
                "notes",
                "--act",
                &act,
                "--plan-digest",
                &token,
            ]);
            KILL_AT.with(|k| k.set(None));
            assert_eq!(code, 1, "{point}");
            let settled = settle_on_start(&w.settings, 1_700_000_500);
            assert_eq!(settled.len(), 1, "{point}");
            if committed {
                assert!(matches!(settled[0].1, Settled::Finished), "{point}");
                assert_ne!(root_of(&w, &record), root, "{point}");
                assert_eq!(
                    leftovers(&w, &record),
                    Vec::<std::path::PathBuf>::new(),
                    "{point}"
                );
                assert!(
                    w.storage
                        .verify(&w.layout().repo_dir(&record.id))
                        .unwrap()
                        .verdict
                        .ok,
                    "{point}"
                );
            } else {
                assert!(matches!(settled[0].1, Settled::Held), "{point}");
                assert!(
                    w.layout().removal_marker(&record.id).exists(),
                    "{point}: the wiki stays held"
                );
                assert_eq!(root_of(&w, &record), root, "{point}");
            }
        }
    }

    /// Run the removal of `notes` and stop it at `point`, as a kill would; the act and the history's root it started from.
    fn killed_at(w: &World, point: &'static str) -> (String, String) {
        let (act, root) = hidden(w);
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        KILL_AT.with(|k| k.set(Some(point)));
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        KILL_AT.with(|k| k.set(None));
        assert_eq!(code, 1, "{point}: {out}{err}");
        (act, root)
    }

    /// **An abandon that was stopped is finished** (RM-I7): the marker names its act, and where the store shows that act ended
    /// *abandoned*, `--abandon` again, a run and the start of `serve` each remove what the abandon left (the new repository, the
    /// marker) and say so; none of them takes the marker for another removal's. A kill at each step of the abandon.
    #[test]
    fn an_abandon_stopped_at_each_step_is_finished_by_abandon_a_run_and_the_start() {
        use crate::remove::{Settled, settle_on_start};
        for (n, point) in ["abandon-ended", "abandon-discarded", "abandon-unmarked"]
            .into_iter()
            .enumerate()
        {
            for way in ["abandon", "run", "start"] {
                let Some(w) = world(&format!("rm-abandon-{n}-{way}")) else {
                    return;
                };
                let (act, root) = hidden(&w);
                let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
                let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
                let token = token_of(&plan);
                let run = [
                    "wiki",
                    "remove",
                    "notes",
                    "--act",
                    act.as_str(),
                    "--plan-digest",
                    token.as_str(),
                ];
                KILL_AT.with(|k| k.set(Some("phase2")));
                let (code, out, err) = w.cli(&run);
                KILL_AT.with(|k| k.set(None));
                assert_eq!(code, 1, "{point}/{way}: {out}{err}");
                // The abandon is killed at `point`: the act is ended, and the rest is what the point left.
                KILL_AT.with(|k| k.set(Some(point)));
                let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
                KILL_AT.with(|k| k.set(None));
                assert_eq!(code, 1, "{point}/{way}: {out}{err}");
                assert!(
                    err.contains(&format!("killed at {point}")),
                    "{point}/{way}: {err}"
                );
                let marked = w.layout().removal_marker(&record.id).exists();
                assert_eq!(marked, point != "abandon-unmarked", "{point}/{way}");
                // No act is open now; what remains is settled by any of the three, and the wiki is as it was.
                match way {
                    "abandon" => {
                        let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
                        if marked {
                            assert_eq!(code, 0, "{point}: {out}{err}");
                            assert!(out.contains("had been abandoned"), "{point}: {out}");
                        } else {
                            assert_ne!(code, 0, "{point}: nothing is open: {out}");
                        }
                    }
                    "run" => {
                        let (code, out, err) = w.cli(&run);
                        assert_eq!(code, 0, "{point}: {out}{err}");
                        if marked {
                            assert!(out.contains("had been abandoned"), "{point}: {out}");
                        }
                        assert_ne!(root_of(&w, &record), root, "{point}: the run finished");
                    }
                    _ => {
                        let settled = settle_on_start(&w.settings, 1_700_000_500);
                        if marked {
                            assert_eq!(settled.len(), 1, "{point}");
                            assert!(matches!(settled[0].1, Settled::Abandoned), "{point}");
                        } else {
                            assert!(settled.is_empty(), "{point}");
                        }
                    }
                }
                assert_eq!(
                    leftovers(&w, &record),
                    Vec::<std::path::PathBuf>::new(),
                    "{point}/{way}"
                );
                if way != "run" {
                    assert_eq!(root_of(&w, &record), root, "{point}/{way}: as it was");
                }
                assert!(
                    w.storage
                        .verify(&w.layout().repo_dir(&record.id))
                        .unwrap()
                        .verdict
                        .ok,
                    "{point}/{way}"
                );
            }
        }
    }

    /// **A marker of any other act is not touched** (RM-I7): a marker no act of the wiki explains, and one an open act explains, are
    /// left as they are by the run; the start holds the wiki.
    #[test]
    fn a_marker_that_no_abandoned_act_explains_is_left_alone() {
        use inklkunn_core::removal::swap::{Marker, write_marker};
        let Some(w) = world("rm-marker-unknown") else {
            return;
        };
        let (act, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        write_marker(
            &w.layout(),
            &record.id,
            &Marker {
                act: "an-act-the-store-never-had".to_owned(),
                since: 1,
            },
        )
        .unwrap();
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        assert_ne!(code, 0, "{out}");
        assert!(err.contains("no act explains it"), "{err}");
        assert!(
            w.layout().removal_marker(&record.id).exists(),
            "the marker is not touched"
        );
    }

    /// **A store rewritten and not finished is finished by the start whether or not the marker stands** (RM-I8). A run stopped after
    /// the marker went and before the act ended leaves an open act at phase 5 and no marker; the start finishes it, the store is
    /// *due* from the rewrite, and a backup of the wiki is refused until then.
    #[test]
    fn a_run_killed_after_the_marker_went_is_finished_by_the_start_and_a_backup_waits() {
        use crate::remove::{Settled, settle_on_start};
        use inklkunn_store::RemovalStore;
        let Some(w) = world("rm-unmarked") else {
            return;
        };
        let (act, root) = killed_at(&w, "unmarked");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        assert!(!w.layout().removal_marker(&record.id).exists());
        // The store is due from the rewrite, though the act is not finished.
        assert!(w.store.compaction_due().unwrap().is_some());
        // A backup is refused: its copy would be half old and half new.
        let to = w.settings.data_dir.with_file_name("rm-unmarked-half.tar");
        let (code, out, err) = w.cli(&["backup", "--to", to.to_str().unwrap()]);
        assert_ne!(code, 0, "{out}");
        assert!(err.contains("is not finished"), "{err}");
        assert!(err.contains("--finish"), "{err}");
        let settled = settle_on_start(&w.settings, 1_700_000_500);
        assert_eq!(settled.len(), 1);
        assert!(matches!(settled[0].1, Settled::Finished));
        assert_ne!(root_of(&w, &record), root, "the new history");
        let entries = w.store.rebuild_acts_of(&record.id).unwrap();
        assert!(
            entries
                .iter()
                .all(|e| matches!(e.end, Some((inklkunn_store::RebuildEnd::Finished, _)))),
            "{entries:?}"
        );
        let _ = act;
    }

    /// **The new repository is asked just before the store commits** (RM-I9): one taken away after the build (a disk repaired by hand,
    /// a stray `rm`) is found while the run can still be abandoned, and the wiki is as it was.
    #[test]
    fn a_new_repository_lost_after_the_build_abandons_the_run_before_the_commit() {
        use crate::remove::run::HOOK_AT;
        let Some(w) = world("rm-lost-build") else {
            return;
        };
        let (act, root) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let dir = w.layout().rebuild_dir(&record.id);
        HOOK_AT.with(|h| {
            h.borrow_mut().push((
                "phase2",
                Box::new(move || {
                    let _ = std::fs::remove_dir_all(&dir);
                }) as Box<dyn Fn()>,
            ));
        });
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        HOOK_AT.with(|h| h.borrow_mut().clear());
        assert_ne!(code, 0, "{out}");
        assert!(
            err.contains("the new repository is not the one that was built")
                && err.contains("the removal was abandoned"),
            "{err}"
        );
        assert_eq!(root_of(&w, &record), root, "the wiki is as it was");
        assert_eq!(leftovers(&w, &record), Vec::<std::path::PathBuf>::new());
    }

    /// **The staged key record is asked before the commit too** (RM-J3): one lost after phase 2 abandons the run cleanly, the wiki as it
    /// was, rather than committing a store whose key step could never be done.
    #[test]
    fn a_staged_key_record_lost_after_the_build_abandons_the_run_before_the_commit() {
        use crate::remove::run::HOOK_AT;
        let Some(w) = world("rm-lost-key") else {
            return;
        };
        let (act, root) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let staged = w
            .settings
            .key_dir
            .join(format!("{}.key.json.rebuild", record.id));
        HOOK_AT.with(|h| {
            h.borrow_mut().push((
                "phase2",
                Box::new(move || {
                    let _ = std::fs::remove_file(&staged);
                }) as Box<dyn Fn()>,
            ));
        });
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        HOOK_AT.with(|h| h.borrow_mut().clear());
        assert_ne!(code, 0, "{out}");
        assert!(
            err.contains("staged key record") && err.contains("the removal was abandoned"),
            "{err}"
        );
        assert_eq!(root_of(&w, &record), root, "the wiki is as it was");
        assert_eq!(leftovers(&w, &record), Vec::<std::path::PathBuf>::new());
    }

    /// **A staged key record that is not this act's, or cannot be read, abandons the run before the commit too** (RM-K6): the live
    /// record put over the staged one (it holds no reset of this act), and bytes that are no record.
    #[test]
    fn a_staged_key_record_that_is_another_acts_or_unreadable_abandons_the_run_before_the_commit() {
        use crate::remove::run::HOOK_AT;
        for (n, how) in ["the live record in its place", "bytes that are no record"]
            .into_iter()
            .enumerate()
        {
            let Some(w) = world(&format!("rm-bad-staged-key-{n}")) else {
                return;
            };
            let (act, root) = hidden(&w);
            let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
            let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
            let token = token_of(&plan);
            let live = w.settings.key_dir.join(format!("{}.key.json", record.id));
            let staged = w
                .settings
                .key_dir
                .join(format!("{}.key.json.rebuild", record.id));
            HOOK_AT.with(|h| {
                h.borrow_mut().push((
                    "phase2",
                    Box::new(move || {
                        if n == 0 {
                            let _ = std::fs::copy(&live, &staged);
                        } else {
                            let _ = std::fs::write(&staged, b"not a key record");
                        }
                    }) as Box<dyn Fn()>,
                ));
            });
            let (code, out, err) = w.cli(&[
                "wiki",
                "remove",
                "notes",
                "--act",
                &act,
                "--plan-digest",
                &token,
            ]);
            HOOK_AT.with(|h| h.borrow_mut().clear());
            assert_ne!(code, 0, "{how}: {out}");
            assert!(
                err.contains("staged key record") && err.contains("the removal was abandoned"),
                "{how}: {err}"
            );
            assert_eq!(root_of(&w, &record), root, "{how}: the wiki is as it was");
            assert_eq!(
                leftovers(&w, &record),
                Vec::<std::path::PathBuf>::new(),
                "{how}"
            );
        }
    }

    /// **A store the start cannot read holds the wiki** (RM-K5): the start does not take an error for "no removal", names the wiki, and
    /// the gate does not read it.
    #[test]
    fn a_start_that_cannot_read_the_removals_of_a_wiki_holds_it_and_the_gate_does_not_read_it() {
        use std::sync::Arc;

        use crate::remove::{Settled, settle_on_start};
        use crate::serve::removal_gate::RemovalGate;

        let Some(w) = world("rm-unreadable-start") else {
            return;
        };
        let (_, _) = hidden(&w);
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        // The store's record of removals cannot be read: a table of that name is there and is not the one the store reads.
        {
            let conn = rusqlite::Connection::open(w.settings.store_path()).unwrap();
            conn.execute_batch("CREATE TABLE rebuild_acts (x TEXT)")
                .unwrap();
        }
        let settled = settle_on_start(&w.settings, 1_700_000_500);
        assert_eq!(settled.len(), 1);
        assert_eq!(settled[0].0, record.id);
        assert!(matches!(settled[0].1, Settled::Unreadable));
        // The gate holds the wiki the start named, and another is not held.
        let repo = w.layout().repo_dir(&record.id);
        let second = Arc::new(inklkunn_store::SqliteStore::open(&w.settings.store_path()).unwrap());
        let held = std::iter::once(record.id.clone()).collect();
        let gate = RemovalGate::new(Arc::new(w.storage.clone()), second.clone(), held);
        assert!(gate.views(&repo).is_err(), "a held wiki is not read");
        let free = RemovalGate::new(Arc::new(w.storage.clone()), second, Default::default());
        assert!(free.views(&repo).is_ok());
    }

    /// A wiki `notes` with one closed proposal (revision 1 is `files`) and the account of a moderator; the proposal's id, the moderator
    /// and the revision's base are the real wiki's.
    fn wiki_with_a_closed_proposal(
        w: &World,
        files: Vec<inklkunn_store::FileChange>,
    ) -> (inklkunn_store::ProposalId, AccountId) {
        use inklkunn_store::{
            Base, ProposalChange, ProposalId, ProposalOp, ProposalRecord, ProposalState,
            ProposalStore, ProposalTransition, RevisionContent, RevisionRecord,
        };
        let (status, _, err) = w.cli(&["wiki", "create", "notes", "--name", "Notes"]);
        assert_eq!(status, 0, "{err}");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let repo = w.layout().repo_dir(&record.id);
        let root = w
            .storage
            .history(&repo, &Point::View(record.default_view.clone()), None)
            .unwrap()
            .blocks
            .last()
            .unwrap()
            .block_id
            .clone();
        let state = w
            .storage
            .all_views(&repo)
            .unwrap()
            .views
            .into_iter()
            .find(|v| v.name == record.default_view)
            .unwrap()
            .state_id;
        let author = AccountId::new();
        w.store
            .add_account(&Account {
                id: author.clone(),
                display_name: DisplayName::new("Writer").unwrap().into(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
        let id = ProposalId::new();
        let content = RevisionContent {
            base: Base {
                state_id: state,
                block_id: root,
            },
            files,
            renames: Vec::new(),
            minor: false,
            automated: false,
        };
        let step = |op, from, to| ProposalTransition {
            proposal: id.clone(),
            op,
            from,
            to,
            actor: author.clone().into(),
            reason: (to == ProposalState::Declined).then(|| "no".to_owned()),
            at: 11,
        };
        w.store
            .create_proposal(
                &ProposalRecord {
                    id: id.clone(),
                    wiki: record.id.clone(),
                    view: record.default_view.clone(),
                    state: ProposalState::Draft,
                    author: author.clone().into(),
                    summary: "a summary".to_owned(),
                    sources: Vec::new(),
                    superseded_by: None,
                    created_at: 10,
                    updated_at: 10,
                    submitted_at: None,
                    closed_at: None,
                },
                &content,
                &step(ProposalOp::Create, None, ProposalState::Draft),
            )
            .unwrap();
        let held = ProposalState::HeldForReview;
        w.store
            .change_proposal(&ProposalChange {
                transition: step(ProposalOp::Submit, Some(ProposalState::Draft), held),
                text: None,
                revision: Some(RevisionRecord {
                    proposal: id.clone(),
                    seq: 1,
                    content,
                    created_at: 11,
                }),
                superseded_by: None,
            })
            .unwrap();
        w.store
            .change_proposal(&ProposalChange {
                transition: step(ProposalOp::Decline, Some(held), ProposalState::Declined),
                text: None,
                revision: None,
                superseded_by: None,
            })
            .unwrap();
        (id, author)
    }

    /// A hide of `item` (its content), by a moderator.
    fn hide_item(w: &World, item: HiddenItem) -> String {
        hide_item_parts(
            w,
            item,
            HiddenParts {
                content: true,
                summary: false,
                author: false,
            },
        )
    }

    /// A hide of `item`'s `parts`, by a moderator.
    fn hide_item_parts(w: &World, item: HiddenItem, parts: HiddenParts) -> String {
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let mona = AccountId::new();
        w.store
            .add_account(&Account {
                id: mona.clone(),
                display_name: DisplayName::new("Mona").unwrap().into(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
        let act = TombstoneActId::new();
        w.store
            .record_tombstone_event(&TombstoneEvent {
                id: TombstoneEventId::new(),
                wiki: record.id,
                at: 1_700_000_100,
                act: TombstoneAct::Hide,
                act_id: act.clone(),
                item,
                parts,
                category: Some(ReasonCategory::PersonalData),
                note: None,
                affected: None,
                by: GovernanceActor {
                    account: mona,
                    rung: Role::Maintainer,
                },
                policy_block: None,
                of_event: None,
                appeal: None,
                declined_transition: None,
            })
            .unwrap();
        act.to_string()
    }

    /// **A removal whose own cell holds nothing of the item runs to its end** (RM-K1), through the real run: the store refuses a
    /// redaction that changes nothing, so a plan that counted the cell redacted would abandon at every try. Two cases: a comment that an
    /// earlier removal had already redacted, and a revision that only deleted a page. The plan says the cell was already removed.
    #[test]
    fn a_removal_of_an_item_that_holds_nothing_of_it_any_more_runs_to_its_end_and_says_it_was_already_removed()
     {
        use inklkunn_store::{
            CommentId, CommentRecord, FileChange, HiddenItem, HiddenItemKind, ProposalState,
            ProposalStore, REMOVED_TEXT,
        };
        for case in ["a redacted comment", "a revision that deleted a page"] {
            let Some(w) = world(&format!("rm-already-{}", case.len())) else {
                return;
            };
            let files = vec![FileChange {
                path: "pages/Gone.md".to_owned(),
                text: None,
            }];
            let (proposal, author) = wiki_with_a_closed_proposal(&w, files);
            let item = if case == "a redacted comment" {
                let said = CommentId::new();
                w.store
                    .add_comment(
                        &CommentRecord {
                            id: said.clone(),
                            proposal: proposal.clone(),
                            revision: 1,
                            author: author.into(),
                            parent: None,
                            body: REMOVED_TEXT.to_owned(),
                            anchor: None,
                            created_at: 12,
                        },
                        &[
                            ProposalState::HeldForReview,
                            ProposalState::Declined,
                            ProposalState::NeedsRevision,
                        ],
                    )
                    .unwrap();
                HiddenItem {
                    kind: HiddenItemKind::ProposalComment,
                    id: said.to_string(),
                    reference: None,
                }
            } else {
                HiddenItem {
                    kind: HiddenItemKind::ProposalRevision,
                    id: proposal.to_string(),
                    reference: Some("1".to_owned()),
                }
            };
            let act = hide_item(&w, item);
            let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
            let (code, plan, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
            assert_eq!(code, 0, "{case}: {plan}{err}");
            assert!(
                plan.contains("Already removed: 1 cell(s)"),
                "{case}: {plan}"
            );
            let token = token_of(&plan);
            let (code, out, err) = w.cli(&[
                "wiki",
                "remove",
                "notes",
                "--act",
                &act,
                "--plan-digest",
                &token,
            ]);
            assert_eq!(code, 0, "{case}: {out}{err}");
            assert_eq!(leftovers(&w, &record), Vec::<std::path::PathBuf>::new());
            let (_, status, _) = w.cli(&["wiki", "remove", "notes", "--list"]);
            assert!(!status.contains("unfinished"), "{case}: {status}");
        }
    }

    /// **The author link of a closed proposal whose author a moderator hid is cleared by the real run** (RFC 013 D-1, D-8; RM-T5): the
    /// plan says so, the run clears it in the store's one transaction, the proposal reads on with its text and no author, nothing is
    /// notified to it, and the hide reads *removed* with the run's time.
    #[test]
    fn the_run_clears_the_author_link_of_a_closed_proposal_whose_author_was_hidden() {
        use inklkunn_store::{
            Author, HiddenItem, HiddenItemKind, InboxStore, ProposalStore, RemovalStore,
            SqliteStore,
        };
        let Some(w) = world("rm-unlink-run") else {
            return;
        };
        let (proposal, writer) = wiki_with_a_closed_proposal(
            &w,
            vec![inklkunn_store::FileChange {
                path: "pages/Home.md".to_owned(),
                text: Some("the text".to_owned()),
            }],
        );
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let act = hide_item_parts(
            &w,
            HiddenItem {
                kind: HiddenItemKind::ProposalRevision,
                id: proposal.to_string(),
                reference: Some("1".to_owned()),
            },
            HiddenParts {
                content: false,
                summary: false,
                author: true,
            },
        );
        let read = |store: &SqliteStore| store.proposal(&proposal, None).unwrap().unwrap();
        assert!(read(&w.store).author.is(&writer));
        // **What else names the hidden author on the item** (RM-M1): a comment the person wrote, the steps of the log they made, and an
        // event of someone's inbox with them as the actor. A page masks each of these by the proposal's author link, so each must go
        // with it. Another person's comment on the same proposal stays.
        let rey = AccountId::new();
        w.store
            .add_account(&Account {
                id: rey.clone(),
                display_name: DisplayName::new("Rey").unwrap().into(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
        let comment = |by: &AccountId| inklkunn_store::CommentRecord {
            id: inklkunn_store::CommentId::new(),
            proposal: proposal.clone(),
            revision: 1,
            author: by.clone().into(),
            parent: None,
            body: "words".to_owned(),
            anchor: None,
            created_at: 12,
        };
        for by in [&writer, &rey] {
            w.store
                .add_comment(&comment(by), &[inklkunn_store::ProposalState::Declined])
                .unwrap();
        }
        w.store
            .push_event(&inklkunn_store::InboxEvent {
                id: inklkunn_store::InboxEventId::new(),
                account: rey.clone(),
                wiki: record.id.clone(),
                proposal: Some(proposal.clone()),
                kind: inklkunn_store::InboxEventKind::Declined,
                actor: Some(writer.clone()),
                actor_removed: false,
                comment: None,
                created_at: 12,
                read_at: None,
            })
            .unwrap();
        // **An event told to the hidden author about the item** (RM-N12) links them as the author column does: it goes with the link.
        w.store
            .push_event(&inklkunn_store::InboxEvent {
                id: inklkunn_store::InboxEventId::new(),
                account: writer.clone(),
                wiki: record.id.clone(),
                proposal: Some(proposal.clone()),
                kind: inklkunn_store::InboxEventKind::Declined,
                actor: Some(rey.clone()),
                actor_removed: false,
                comment: None,
                created_at: 11,
                read_at: None,
            })
            .unwrap();
        assert_eq!(w.store.inbox(&writer, false, 10).unwrap().len(), 1);
        let (code, plan, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert_eq!(code, 0, "{plan}{err}");
        assert!(
            plan.contains("the link to the account is cleared in the store"),
            "{plan}"
        );
        let token = token_of(&plan);
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        assert_eq!(code, 0, "{out}{err}");
        let after = read(&w.store);
        assert_eq!(after.author, Author::Removed);
        assert!(!after.author.is(&writer));
        assert_eq!(after.summary, "a summary", "the text and the place stay");
        // No row of the item holds the hidden author's id any more, and the other person's comment still names them.
        let steps = w.store.transitions(&proposal, None).unwrap();
        assert!(!steps.is_empty());
        assert!(
            steps
                .iter()
                .all(|s| s.actor == inklkunn_store::Doer::Removed),
            "{steps:?}"
        );
        let comments = w.store.comments(&proposal, None).unwrap();
        assert_eq!(comments.len(), 2);
        assert!(comments.iter().any(|c| c.author.is(&rey)));
        assert!(comments.iter().all(|c| !c.author.is(&writer)));
        assert!(
            comments.iter().any(|c| c.author == Author::Removed),
            "the hidden author's own comment reads as removed"
        );
        assert!(
            w.store.inbox(&writer, false, 10).unwrap().is_empty(),
            "no event in the hidden author's own inbox is about the item"
        );
        assert!(
            plan.contains("the proposer of each acceptance of it")
                && !plan.contains("`acceptances.proposer`"),
            "the plan says the proposer of an acceptance is cleared with the link, and no longer that it is kept: {plan}"
        );
        let told = w.store.inbox(&rey, false, 10).unwrap();
        assert_eq!(told.len(), 1);
        assert_eq!(told.first().and_then(|e| e.actor.clone()), None);
        // **Its own state** (RM-N4): the event says a removal took out who did it, so it is never read as a decline by moderation.
        assert!(told.first().is_some_and(|e| e.actor_removed), "{told:?}");
        let removed = w.store.removed_hides(&record.id).unwrap();
        assert!(removed.contains_key(&act), "{removed:?}");
        // **`--list` says so** (RM-R): the act stays in force, and its line says it was removed, as the tombstone does.
        let (code, list, err) = w.cli(&["wiki", "remove", "notes", "--list"]);
        assert_eq!(code, 0, "{err}");
        assert!(
            list.lines()
                .any(|l| l.contains(act.as_str()) && l.contains("  removed ")),
            "{list}"
        );
        // **A link that is clear is not cleared again** (RM-M12): the same act planned again says so, and does not count it among the links
        // it clears (the store refuses to clear a clear one, so a plan that did would run to its end and be refused at the commit).
        let (code, again, err) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        assert!(
            again.contains("the link to the account is already clear")
                && !again.contains("is cleared in the store"),
            "{code}: {again}{err}"
        );
        // And together with another act, the plan runs to its end: it is not refused after the rebuild for a link it counted twice.
        let other = hide_item_parts(
            &w,
            HiddenItem {
                kind: HiddenItemKind::ProposalRevision,
                id: proposal.to_string(),
                reference: Some("1".to_owned()),
            },
            HiddenParts {
                content: true,
                summary: false,
                author: false,
            },
        );
        let (code, plan, err) = w.cli(&[
            "wiki", "remove", "notes", "--plan", "--act", &act, "--act", &other,
        ]);
        assert_eq!(code, 0, "{plan}{err}");
        let token = token_of(&plan);
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--act",
            &other,
            "--plan-digest",
            &token,
        ]);
        assert_eq!(code, 0, "{out}{err}");
    }

    /// **A marker of a finished act is removed** (RM-J4), by `--finish`, `--abandon`, a run and the start, and the operator is told. The
    /// state is made by a restore of the marker file beside a wiki whose removal finished.
    /// **An imported author's name** (RFC 013 D-9): read from standard input and nowhere else, compared as the changes hold it, taken out
    /// of each change that carries it with the kind staying; the plan, the run, the trail and every file say it nowhere.
    #[test]
    fn an_imported_authors_name_is_taken_out_of_the_history_and_said_nowhere() {
        let Some(w) = world("rm-imported") else {
            return;
        };
        let name = "Ann Imported";
        let bundle = w.tmp.0.join("bundle");
        std::fs::create_dir_all(bundle.join("pages")).unwrap();
        std::fs::create_dir_all(bundle.join("history")).unwrap();
        std::fs::write(
            bundle.join("wiki-bundle.yaml"),
            "format: portable-wiki-bundle\nversion: '0.4'\nlicense: CC-BY-SA-4.0\n",
        )
        .unwrap();
        let page =
            |n: u32| format!("---\ntitle: Home\nid: home\n---\n\nRevision {n} of the page.\n");
        std::fs::write(bundle.join("pages/Home.md"), page(3)).unwrap();
        let lines: Vec<String> = (1..=3)
            .map(|n| {
                serde_json::json!({
                    "rev": format!("r{n}"),
                    "parent": if n == 1 { serde_json::Value::Null } else { format!("r{}", n - 1).into() },
                    "type": "edit", "at": format!("2025-01-0{n}T00:00:00Z"),
                    "author": {"id": "ann", "name": name},
                    "content": page(n),
                })
                .to_string()
            })
            .collect();
        std::fs::write(bundle.join("history/home.jsonl"), lines.join("\n") + "\n").unwrap();
        let (code, out, err) = w.cli(&[
            "wiki",
            "import-bundle",
            "orchard",
            bundle.to_str().unwrap(),
            "--name",
            "Orchard",
        ]);
        assert_eq!(code, 0, "{out}{err}");

        // A name no change carries, or only a part of one, is refused: nothing is removed that was not found.
        for wrong in ["Ann", "ann imported", "Nobody At All"] {
            let (code, out, err) = w.cli_stdin(
                &format!("{wrong}\n"),
                &[
                    "wiki",
                    "remove",
                    "orchard",
                    "--plan",
                    "--imported-name",
                    "-",
                ],
            );
            assert_eq!(code, 1, "{wrong}: {out}{err}");
            assert!(
                out.contains("carries the imported author name"),
                "{wrong}: {out}"
            );
            assert!(
                !out.contains("digest the run needs") && !out.contains("plan digest:"),
                "{out}"
            );
        }
        // Standard input that holds no name is refused before anything is read.
        let (code, _, err) = w.cli_stdin(
            "",
            &[
                "wiki",
                "remove",
                "orchard",
                "--plan",
                "--imported-name",
                "-",
            ],
        );
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("standard input holds no name"), "{err}");
        // The name is never an argument.
        let (code, _, err) = w.cli(&[
            "wiki",
            "remove",
            "orchard",
            "--plan",
            "--imported-name",
            name,
        ]);
        assert_eq!(code, 2, "{err}");
        assert!(!err.contains(name), "{err}");

        let (code, plan, err) = w.cli_stdin(
            &format!("{name}\n"),
            &[
                "wiki",
                "remove",
                "orchard",
                "--plan",
                "--imported-name",
                "-",
            ],
        );
        assert_eq!(code, 0, "{plan}{err}");
        assert!(plan.contains("change(s) carry it"), "{plan}");
        let token = token_of(&plan);
        // A run with another name than the plan's is not the plan's: refused, nothing done.
        let (code, out, err) = w.cli_stdin(
            "Ann\n",
            &[
                "wiki",
                "remove",
                "orchard",
                "--imported-name",
                "-",
                "--plan-digest",
                &token,
            ],
        );
        assert_eq!(code, 1, "{out}{err}");
        let (code, out, err) = w.cli_stdin(
            &format!("{name}\n"),
            &[
                "wiki",
                "remove",
                "orchard",
                "--imported-name",
                "-",
                "--plan-digest",
                &token,
            ],
        );
        assert_eq!(code, 0, "{out}{err}");
        for said in [&plan, &out, &err] {
            assert!(!said.contains(name) && !said.contains("Ann"), "{said}");
        }

        // The history says the kind and not the name: the wiki exported again, and every file of the deployment.
        let again = w.tmp.0.join("again");
        let (code, out, err) = w.cli(&[
            "wiki",
            "export",
            "orchard",
            "--bundle",
            again.to_str().unwrap(),
        ]);
        assert_eq!(code, 0, "{out}{err}");
        let mut records = 0;
        for entry in std::fs::read_dir(again.join("history")).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            assert!(!text.contains("Ann Imported"), "{text}");
            records += text.lines().count();
        }
        assert!(records >= 3, "the revisions are still there: {records}");
        let (_, trail, _) = w.cli(&["audit", "export"]);
        assert!(!trail.contains("Ann"), "{trail}");
        for (path, bytes) in all_files(&w.settings.data_dir) {
            assert!(
                !bytes.windows(name.len()).any(|b| b == name.as_bytes()),
                "the name is in {}: {:?}",
                path.display(),
                String::from_utf8_lossy(&bytes)
                    .lines()
                    .filter(|l| l.contains(name))
                    .collect::<Vec<_>>()
            );
        }
    }

    /// **The import's report is scrubbed of the name as the report writes it** (RM-M9): the report holds each name as Rust's `escape_debug`
    /// writes it (`O\'Brien`, a soft hyphen as `\u{ad}`), and the run takes that out; where it could not, the run refuses before it writes.
    #[test]
    fn the_imports_report_is_scrubbed_of_a_name_as_the_report_writes_it() {
        for (n, name) in ["Ann O'Brien", "Zoe\u{ad}Lee", "Doe, Jane"]
            .into_iter()
            .enumerate()
        {
            let Some(w) = world(&format!("rm-imported-report-{n}")) else {
                return;
            };
            let bundle = w.tmp.0.join("bundle");
            std::fs::create_dir_all(bundle.join("pages")).unwrap();
            std::fs::create_dir_all(bundle.join("history")).unwrap();
            std::fs::write(
                bundle.join("wiki-bundle.yaml"),
                "format: portable-wiki-bundle\nversion: '0.4'\nlicense: CC-BY-SA-4.0\n",
            )
            .unwrap();
            let page = |n: u32| format!("---\ntitle: Home\nid: home\n---\n\nRevision {n}.\n");
            std::fs::write(bundle.join("pages/Home.md"), page(2)).unwrap();
            let lines: Vec<String> = (1..=2)
                .map(|n| {
                    serde_json::json!({
                        "rev": format!("r{n}"),
                        "parent": if n == 1 { serde_json::Value::Null } else { format!("r{}", n - 1).into() },
                        "type": "edit", "at": format!("2025-01-0{n}T00:00:00Z"),
                        "author": {"id": "ann", "name": name},
                        "content": page(n),
                    })
                    .to_string()
                })
                .collect();
            std::fs::write(bundle.join("history/home.jsonl"), lines.join("\n") + "\n").unwrap();
            let (code, out, err) = w.cli(&[
                "wiki",
                "import-bundle",
                "orchard",
                bundle.to_str().unwrap(),
                "--name",
                "Orchard",
            ]);
            assert_eq!(code, 0, "{out}{err}");
            let record = w.store.by_slug(&Slug::new("orchard").unwrap()).unwrap();
            let report = w.layout().import_report(&record.id);
            // The report as the import writes it names the person with the name escaped as `{:?}` writes it, inside the quotes' absence.
            let shown = name.escape_debug().to_string();
            // As the import writes it (`safe::shown`), and as `escape_debug` does (an older reading of it).
            let written = inklkunn_core::import::bundle::shown(name);
            std::fs::write(
                &report,
                format!("people the source named:\n  {written}, {shown}, another\n  Bea Other\n"),
            )
            .unwrap();
            let stdin = format!("{name}\n");
            let (code, plan, err) = w.cli_stdin(
                &stdin,
                &[
                    "wiki",
                    "remove",
                    "orchard",
                    "--plan",
                    "--imported-name",
                    "-",
                ],
            );
            assert_eq!(code, 0, "{plan}{err}");
            let token = token_of(&plan);
            let (code, out, err) = w.cli_stdin(
                &stdin,
                &[
                    "wiki",
                    "remove",
                    "orchard",
                    "--imported-name",
                    "-",
                    "--plan-digest",
                    &token,
                ],
            );
            assert_eq!(code, 0, "{n}: {out}{err}");
            let after = std::fs::read_to_string(&report).unwrap();
            assert!(
                !after.contains(&shown) && !after.contains(&written) && !after.contains(name),
                "{n}: the name is still in the report: {after}"
            );
            assert!(after.contains("Bea Other"), "{n}: the rest stays: {after}");
        }
    }

    #[test]
    fn a_marker_of_a_finished_removal_is_removed_by_each_command_and_by_the_start() {
        use crate::remove::{Settled, settle_on_start};
        use inklkunn_core::removal::swap::{Marker, write_marker};
        for way in ["finish", "abandon", "start"] {
            let Some(w) = world(&format!("rm-finished-marker-{way}")) else {
                return;
            };
            let (act, _) = hidden(&w);
            let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
            let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
            let token = token_of(&plan);
            let (code, out, err) = w.cli(&[
                "wiki",
                "remove",
                "notes",
                "--act",
                &act,
                "--plan-digest",
                &token,
            ]);
            assert_eq!(code, 0, "{out}{err}");
            // A restore (or a hand) brings the marker of the act that finished back.
            use inklkunn_store::RemovalStore;
            let finished = w.store.rebuild_acts_of(&record.id).unwrap();
            let id = finished.first().unwrap().act.id.clone();
            write_marker(&w.layout(), &record.id, &Marker { act: id, since: 1 }).unwrap();
            match way {
                "start" => {
                    let settled = settle_on_start(&w.settings, 1_700_000_500);
                    assert_eq!(settled.len(), 1);
                    assert!(matches!(settled[0].1, Settled::MarkerOfFinished));
                }
                other => {
                    let (code, out, err) =
                        w.cli(&["wiki", "remove", "notes", &format!("--{other}")]);
                    assert_eq!(code, 0, "{other}: {out}{err}");
                    assert!(out.contains("had finished"), "{other}: {out}");
                }
            }
            assert_eq!(
                leftovers(&w, &record),
                Vec::<std::path::PathBuf>::new(),
                "{way}"
            );
        }
    }

    /// **A removal begun and not rewritten, with no marker, is named by the start** (RM-J4), with its way out.
    #[test]
    fn the_start_names_a_removal_that_was_begun_and_not_rewritten_and_does_nothing_to_it() {
        use crate::remove::{Settled, settle_on_start};
        let Some(w) = world("rm-begun") else {
            return;
        };
        killed_at(&w, "built");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let settled = settle_on_start(&w.settings, 1_700_000_500);
        assert_eq!(settled.len(), 1);
        assert!(matches!(settled[0].1, Settled::Begun));
        // Nothing was done to it: it is still open, and `--abandon` ends it.
        let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(settle_on_start(&w.settings, 1_700_000_501).is_empty());
        assert_eq!(leftovers(&w, &record), Vec::<std::path::PathBuf>::new());
    }

    /// **Another wiki is not stopped by a removal** (RM-H16; RM-H12): during a real run of one wiki, a write to a second wiki goes
    /// through (in phase 1, in the instant before phase 3, and a writer that is waiting while the transaction holds the store), and a
    /// write to the removed wiki is refused with the maintenance refusal from the run's first write until its end, never stored.
    #[test]
    fn a_second_wikis_writes_go_through_during_a_real_run_and_the_removed_wikis_do_not() {
        use std::path::{Path, PathBuf};
        use std::sync::{Arc, Mutex};

        use inklkunn_store::{
            Base, FileChange, ProposalId, ProposalOp, ProposalRecord, ProposalState, ProposalStore,
            ProposalTransition, RevisionContent, SqliteStore, StoreError,
        };

        use crate::remove::run::HOOK_AT;

        let Some(w) = world("rm-second") else { return };
        let (act, _) = hidden(&w);
        let (code, _, err) = w.cli(&["wiki", "create", "other", "--name", "Other"]);
        assert_eq!(code, 0, "{err}");
        let (notes, other) = (w.record("notes"), w.record("other"));
        let author = AccountId::new();
        w.store
            .add_account(&Account {
                id: author.clone(),
                display_name: DisplayName::new("Writer").unwrap().into(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
        let path: PathBuf = w.settings.store_path();
        let propose = |path: &Path, wiki: &inklkunn_store::WikiRecord, author: &AccountId| {
            let store = SqliteStore::open(path)?;
            let id = ProposalId::new();
            store.create_proposal(
                &ProposalRecord {
                    id: id.clone(),
                    wiki: wiki.id.clone(),
                    view: wiki.default_view.clone(),
                    state: ProposalState::Draft,
                    author: author.clone().into(),
                    summary: "a summary".to_owned(),
                    sources: Vec::new(),
                    superseded_by: None,
                    created_at: 10,
                    updated_at: 10,
                    submitted_at: None,
                    closed_at: None,
                },
                &RevisionContent {
                    base: Base {
                        state_id: "5".repeat(64),
                        block_id: "b".repeat(64),
                    },
                    files: vec![FileChange {
                        path: "pages/Mine.md".to_owned(),
                        text: Some("mine\n".to_owned()),
                    }],
                    renames: Vec::new(),
                    minor: false,
                    automated: false,
                },
                &ProposalTransition {
                    proposal: id,
                    op: ProposalOp::Create,
                    from: None,
                    to: ProposalState::Draft,
                    actor: author.clone().into(),
                    reason: None,
                    at: 10,
                },
            )
        };
        type Done = Vec<(&'static str, Result<(), StoreError>)>;
        type Writers = Vec<std::thread::JoinHandle<Result<(), StoreError>>>;
        let results: Arc<Mutex<Done>> = Arc::new(Mutex::new(Vec::new()));
        let threads: Arc<Mutex<Writers>> = Arc::new(Mutex::new(Vec::new()));
        let at = |point: &'static str| {
            let (path, other, notes, author) =
                (path.clone(), other.clone(), notes.clone(), author.clone());
            let (results, threads) = (results.clone(), threads.clone());
            (
                point,
                Box::new(move || {
                    // The second wiki: written to now; and a writer that does not wait for the answer, which meets the
                    // transaction if the run has reached it.
                    results
                        .lock()
                        .unwrap()
                        .push((point, propose(&path, &other, &author)));
                    let (p, o, a) = (path.clone(), other.clone(), author.clone());
                    threads
                        .lock()
                        .unwrap()
                        .push(std::thread::spawn(move || propose(&p, &o, &a)));
                    // The removed wiki: refused, whatever the writer is.
                    results
                        .lock()
                        .unwrap()
                        .push(("removed", propose(&path, &notes, &author)));
                }) as Box<dyn Fn()>,
            )
        };
        HOOK_AT.with(|h| {
            h.borrow_mut().push(at("built"));
            h.borrow_mut().push(at("phase2"));
        });
        let (_, plan, _) = w.cli(&["wiki", "remove", "notes", "--plan", "--act", &act]);
        let token = token_of(&plan);
        let (code, out, err) = w.cli(&[
            "wiki",
            "remove",
            "notes",
            "--act",
            &act,
            "--plan-digest",
            &token,
        ]);
        HOOK_AT.with(|h| h.borrow_mut().clear());
        assert_eq!(code, 0, "{out}{err}");
        let results = results.lock().unwrap();
        for (point, result) in results.iter() {
            match *point {
                "removed" => assert!(
                    matches!(result, Err(StoreError::UnderRemoval)),
                    "the removed wiki's write is refused: {result:?}"
                ),
                _ => assert!(
                    result.is_ok(),
                    "{point}: the second wiki's write: {result:?}"
                ),
            }
        }
        assert_eq!(
            results.iter().filter(|(p, _)| *p == "built").count(),
            1,
            "{results:?}"
        );
        assert_eq!(
            results.iter().filter(|(p, _)| *p == "phase2").count(),
            1,
            "{results:?}"
        );
        for t in threads.lock().unwrap().drain(..) {
            let done = t.join().unwrap();
            assert!(
                done.is_ok(),
                "a waiting writer of the second wiki: {done:?}"
            );
        }
        // The removal is finished: the removed wiki takes writes again.
        assert!(propose(&path, &notes, &author).is_ok());
    }

    /// **The swap demands evidence** (RM-H8): after the store's rewrite, a new repository that is gone from beside the wiki, with the
    /// old one at the live path, is **not** a swap that was done. It is a wiki that is half old and half new, and `--finish` refuses it,
    /// naming what it found, moves nothing and does not finish the act.
    #[test]
    fn a_new_repository_taken_away_after_the_commit_is_not_taken_for_a_swap_that_was_done() {
        let Some(w) = world("rm-evidence") else {
            return;
        };
        let (_, root) = killed_at(&w, "committed");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        std::fs::remove_dir_all(w.layout().rebuild_dir(&record.id)).unwrap();
        let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--finish"]);
        assert_ne!(code, 0, "{out}{err}");
        assert!(
            err.contains("not shown to be the one this removal built"),
            "{err}"
        );
        // Nothing moved, nothing finished: the live repository is the old one, and the act is open.
        assert_eq!(root_of(&w, &record), root);
        assert!(!w.layout().removed_dir(&record.id).exists());
        use inklkunn_store::RemovalStore;
        let open = w.store.rebuild_acts_of(&record.id).unwrap();
        assert!(
            open.iter().any(|e| e.end.is_none() && e.phase == Some(3)),
            "{open:?}"
        );
        // And abandoning is not allowed either: the store's rows are the new history's.
        let (code, _, err) = w.cli(&["wiki", "remove", "notes", "--abandon"]);
        assert_ne!(code, 0);
        assert!(err.contains("cannot be abandoned"), "{err}");
    }

    /// **An error that reaches the run at the commit** may be one where the transaction was written (RM-H8): the run asks the store to
    /// end the act as abandoned *first*, and discards the build only if the store agreed. Here the store had committed, so it does not,
    /// and `--finish` completes the removal from the build that is still there.
    #[test]
    fn an_error_at_the_commit_that_the_store_did_commit_does_not_discard_the_new_repository() {
        let Some(w) = world("rm-commit-error") else {
            return;
        };
        let (_, root) = killed_at(&w, "committed");
        let record = w.store.by_slug(&Slug::new("notes").unwrap()).unwrap();
        let world = super::super::world::World::open(&w.settings, "notes", &mut std::io::sink())
            .expect("a world");
        use inklkunn_store::RemovalStore;
        let act = world
            .store
            .rebuild_acts_of(&record.id)
            .unwrap()
            .into_iter()
            .find(|e| e.end.is_none())
            .expect("the open act")
            .act
            .id;
        let said = super::super::run::abandon_clean(
            &world,
            &act,
            1_700_000_400,
            "the store's rewrite was refused (disk I/O error)",
        );
        assert!(said.contains("`--finish` completes it"), "{said}");
        assert!(
            w.layout().rebuild_dir(&record.id).exists(),
            "the new repository is kept"
        );
        assert!(
            w.layout().removal_marker(&record.id).exists(),
            "and so is the marker"
        );
        assert!(
            world
                .store
                .rebuild_acts_of(&record.id)
                .unwrap()
                .iter()
                .any(|e| e.act.id == act && e.end.is_none()),
            "the act is not ended"
        );
        drop(world);
        let (code, out, err) = w.cli(&["wiki", "remove", "notes", "--finish"]);
        assert_eq!(code, 0, "{out}{err}");
        assert_ne!(root_of(&w, &record), root);
    }
}
