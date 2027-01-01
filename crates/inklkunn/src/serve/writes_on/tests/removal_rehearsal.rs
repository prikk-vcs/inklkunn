#![allow(clippy::expect_used, clippy::unwrap_used)]
//! RFC 013 acceptance criterion 1 (handoff RM-T8): **the rehearsal of a removal and of an account's deletion on a real prikk**, over the real
//! server's own history: pages changed by proposals that were reviewed and accepted, a comment, views (one forked from another and one
//! closed outside the wiki, as an operator closes one), an account to delete, a wiki imported with an author's name. Names and text are
//! **planted markers** (one word no page, address or word of the program contains), and the rehearsal searches for them where inklkunn
//! reads and writes: the repository's objects, the store file and its write-ahead log, the files beside them, a new export and a new
//! backup, **before** (so that the search is known to find them) and **after**.
//!
//! The run is killed at `in-place` and at `key` and resumed, and the evidence is read after it. What is held afterwards: the markers are
//! found nowhere (except where the plan listed them: the near copy keeps its own word); every other page answers; every change keeps its
//! number and its date; every old id answers `308`; `verify` passes; the hide that was not named still hides; the store file, searched
//! after `inklkunn compact`, holds no marker; the outcome before it said the step was due.
//!
//! **Two passes** (the same rehearsal over two prikk): the floor (CI's first prikk), where a key is retired too, and the first prikk of 0.57.0
//! or later, where inklkunn refuses a retirement (RFC 013 *Corrections*; maintenance P66). Each needs its prikk and prints the guarded line
//! (`WITH_PRIKK_GUARDED`) when it finds none.

use inklkunn_store::governance::Actor as GovernanceActor;
use inklkunn_store::{
    GovernanceStore, HiddenItem, HiddenItemKind, HiddenParts, ProposalStore, ReasonCategory,
    RemovalStore, TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId,
};

use super::knowledge::{SURVEY, approve_and_accept, attach, ids_after, signed_into_history};
use super::*;

/// The removed line: its first word is the marker, the rest is eleven ordinary words.
pub(super) const LINE: &str =
    "qzmarktextone the quick brown fox jumps over the lazy dog again and again";
/// An edited copy of it: the first word changed, eleven words in a row shared. **Listed by the plan, not removed**: it keeps its own word.
/// A line that the change which holds the removed one adds, and the change that takes the removed one out takes out too (so that no later change
/// holds what the earlier holder wrote).
const NOTE: &str = "a short note that the next change takes out again";
const COPY: &str = "qzmarkcopyone the quick brown fox jumps over the lazy dog again and again";
const M_TEXT: &str = "qzmarktextone";
const M_SUMMARY: &str = "qzmarksummaryone";
const M_COMMENT: &str = "qzmarkcommentone";
const M_KEPT: &str = "qzmarkunnamedone";
const M_NAME: &str = "Qzmarknameone";
const M_IMPORTED: &str = "Qzmarkimportedone";
/// The text of a file kept in the imported wiki, whose revision is hidden and removed.
const M_FILE: &str = "qzmarkfileone";

/// **The transcript** (R-5): what the operator is told at each step, printed to stderr (`cargo test -- --nocapture`), so that the readiness
/// request can hold it. Only what the program prints: a plan, an outcome and a status never hold a removed text, a path of a page or a name
/// (the rehearsal asserts that where it reads them); the temporary directory is the one place that varies.
fn show(step: &str, command: &str, out: &str, err: &str) {
    eprintln!("\n== {step}\n$ inklkunn {command}\n{}{}", out, err);
}

/// The digest a `wiki remove` plan ends with.
pub(super) fn token_of(out: &str) -> String {
    out.lines()
        .find_map(|l| l.strip_prefix("plan digest: "))
        .unwrap_or_else(|| panic!("{out}"))
        .to_owned()
}

/// The digest an `account delete` plan names in its last instruction.
fn account_token_of(out: &str) -> String {
    out.lines()
        .find_map(|l| l.split("--plan-digest ").nth(1))
        .unwrap_or_else(|| panic!("{out}"))
        .trim()
        .to_owned()
}

/// Every file under `root`, with its bytes.
fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    crate::admin::tests::world::all_files(root)
}

/// Does `bytes` hold `needle`, **or its lower-case form** (RM-R6)? The search index keeps folded text, so a name planted with a capital is
/// searched as the index holds it too.
fn holds(bytes: &[u8], needle: &str) -> bool {
    let has = |n: &str| !n.is_empty() && bytes.windows(n.len()).any(|w| w == n.as_bytes());
    has(needle) || has(&needle.to_lowercase())
}

/// The message of the change `block` of the default view of `wiki` (every patch's, one after the other).
fn message_of(world: &World, wiki: &inklkunn_store::WikiRecord, block: &str) -> String {
    use inklkunn_prikk::{Point, Storage};
    let layout = RootLayout::new(world.settings.wikis_root());
    let history = world
        .storage()
        .history(
            &layout.repo_dir(&wiki.id),
            &Point::View(wiki.default_view.clone()),
            None,
        )
        .unwrap();
    history
        .blocks
        .iter()
        .find(|b| b.block_id == block)
        .map(|b| {
            b.patch_messages
                .iter()
                .map(|m| m.message.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_else(|| panic!("no change {block}"))
}

/// The change of `wiki`'s default view that wrote the file at `path`.
fn block_writing(world: &World, wiki: &inklkunn_store::WikiRecord, path: &str) -> String {
    use inklkunn_prikk::{Point, Storage};
    let layout = RootLayout::new(world.settings.wikis_root());
    let repo = layout.repo_dir(&wiki.id);
    let history = world
        .storage()
        .history(&repo, &Point::View(wiki.default_view.clone()), None)
        .unwrap();
    for block in history.blocks {
        let change = world.storage().change(&repo, &block.block_id).unwrap();
        let writes = change
            .patches
            .iter()
            .flat_map(|p| &p.operations)
            .any(|o| o.paths.iter().any(|r| r.path.as_deref() == Some(path)));
        if writes {
            return block.block_id;
        }
    }
    panic!("no change wrote {path}");
}

/// The files (by path) of `all` that hold `needle`.
fn found_in(all: &[(PathBuf, Vec<u8>)], needle: &str) -> Vec<PathBuf> {
    all.iter()
        .filter(|(_, bytes)| holds(bytes, needle))
        .map(|(p, _)| p.clone())
        .collect()
}

/// Propose an edit of *Help* as `author`, have `reviewer` approve and accept it, and say which block it became.
fn change(
    world: &World,
    author: &mut Person,
    reviewer: &mut Person,
    summary: &str,
    edit: impl Fn(&str) -> String,
) -> (String, String) {
    let id = propose_edit(author, "Help", summary, edit);
    let accepted = approve_and_accept(reviewer, &id);
    signed_into_history(&accepted);
    let block = world.blocks().first().cloned().unwrap();
    (id, block)
}

/// A hide act of one item by the moderator (the store's record, as the moderation form makes it).
pub(super) fn hide(
    world: &World,
    by: &inklkunn_store::AccountId,
    item: HiddenItem,
    parts: HiddenParts,
) -> String {
    hide_in(world, &world.wiki.id, by, item, parts)
}

/// The same, in the wiki `wiki`.
fn hide_in(
    world: &World,
    wiki: &inklkunn_store::WikiId,
    by: &inklkunn_store::AccountId,
    item: HiddenItem,
    parts: HiddenParts,
) -> String {
    let act = TombstoneActId::new();
    world
        .store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            wiki: wiki.clone(),
            at: 1_700_000_100,
            act: TombstoneAct::Hide,
            act_id: act.clone(),
            item,
            parts,
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: GovernanceActor {
                account: by.clone(),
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

pub(super) fn revision(block: &str) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::PageRevision,
        id: block.to_owned(),
        reference: None,
    }
}

/// The number (the update sequence) of each change of the default view, oldest first.
fn numbers(world: &World) -> Vec<u64> {
    use inklkunn_prikk::{Point, Storage};
    let layout = RootLayout::new(world.settings.wikis_root());
    let history = world
        .storage()
        .history(
            &layout.repo_dir(&world.wiki.id),
            &Point::View(world.wiki.default_view.clone()),
            None,
        )
        .unwrap();
    history.blocks.iter().rev().map(|b| b.update_seq).collect()
}

/// Every `datetime="…"` a page shows, in order: the date of each change on the recent changes page.
fn dates_of(page: &str) -> Vec<String> {
    page.split("datetime=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect()
}

/// The rehearsal. `retire_key`: also rotate the wiki's key and retire the old one before anything else (a prikk that lets inklkunn).
fn rehearse(mut world: World, retire_key: bool) {
    // ---- the people, and the wiki's history through the real server
    let running = Running::start(&world);
    let mut maya = join(
        &world,
        &running,
        "maya",
        "Maya Maintainer",
        Role::Maintainer,
    );
    let mut noor = join(
        &world,
        &running,
        "noor",
        "Noor Qzmarknameone",
        Role::Contributor,
    );
    let maya_id = world.account_of("maya");
    let noor_id = world.account_of("noor");

    let (_, b0) = change(&world, &mut noor, &mut maya, "Add a line", |t| {
        format!("{t}\n{LINE}\n")
    });
    let (_, _b0d) = change(&world, &mut noor, &mut maya, "Take the line out", |t| {
        t.replace(LINE, "")
    });
    // A view forked from the default one at the change that took the line out (its tip holds none of it, and the change that wrote it first
    // is in its history), and one forked from that view.
    let page = maya.browser.get("/handbook/-/views/new");
    let mut form = form_to(&page, "/handbook/-/views/new");
    form.set("name", "alt")
        .check("kind", "interpretation")
        .set("from", "main");
    assert_eq!(maya.browser.submit(&form, None).status, 303);
    let page = maya.browser.get("/handbook/-/views/new");
    let mut form = form_to(&page, "/handbook/-/views/new");
    form.set("name", "deep")
        .check("kind", "interpretation")
        .set("from", "alt");
    assert_eq!(maya.browser.submit(&form, None).status, 303);
    let (_, b1) = change(
        &world,
        &mut noor,
        &mut maya,
        &format!("Add the line again {M_SUMMARY}"),
        |t| format!("{t}\n{LINE}\n"),
    );
    let (_, b2) = change(&world, &mut noor, &mut maya, "Add a short note", |t| {
        format!("{t}\n{NOTE}\n")
    });
    let (_, _b3) = change(
        &world,
        &mut noor,
        &mut maya,
        "Take the line and the note out",
        |t| t.replace(LINE, "").replace(NOTE, ""),
    );
    let (_, bc) = change(&world, &mut noor, &mut maya, "Add a near copy", |t| {
        format!("{t}\n{COPY}\n")
    });
    // A claim with a source, made through the forms (the claim's own page answers before and after).
    let claim_proposal = attach(&mut noor, None, "supports", &SURVEY, "Cite the link syntax");
    signed_into_history(&approve_and_accept(&mut maya, &claim_proposal));
    let claim = ids_after(
        &maya.browser.get("/handbook/Help").body,
        "/handbook/-/claim/",
    )
    .into_iter()
    .next()
    .expect("the claim is on the page");
    // Two comments on a proposal that stays open (its base holds none of the line): one is removed, one is hidden and stays.
    let p_open = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    for text in [
        format!("{M_COMMENT} please look at this"),
        format!("{M_KEPT} and this"),
    ] {
        let said = comment(&mut noor, &p_open, &text);
        assert_eq!(said.status, 303, "{}", said.body);
    }
    let comments = world
        .store
        .comments(&inklkunn_store::ProposalId::parse(&p_open).unwrap(), None)
        .unwrap();
    let comment_of = |marker: &str| {
        comments
            .iter()
            .find(|c| c.body.contains(marker))
            .unwrap_or_else(|| panic!("no comment with {marker}"))
            .id
            .to_string()
    };
    let before_numbers = numbers(&world);
    let history_page = "/handbook/-/changes";
    let before_dates = dates_of(&maya.browser.get(history_page).body);
    assert!(before_dates.len() >= 6, "{before_dates:?}");
    let blocks_before = world.blocks();
    running.stop();
    let layout = RootLayout::new(world.settings.wikis_root());
    let repo = layout.repo_dir(&world.wiki.id);

    // ---- a key retired (the old one out of the repository's trust), where a prikk lets inklkunn; before the view is closed, since a branch closed by a
    // superseded key cannot be traced to what it sealed
    if retire_key {
        let (code, out, err) = world.cli(&[
            "wiki",
            "keys",
            "rotate",
            "handbook",
            "--confirm",
            "handbook",
            "--retire-old",
            "--accept-unverifiable-history",
        ]);
        assert_eq!(code, 0, "{out}\n{err}");
    }

    // ---- a view closed outside the wiki, as an operator closes one (the product closes a branch only in a removal's own repository)
    {
        let mut err = Vec::new();
        let environment = crate::admin::environment(&world.settings, &mut err).unwrap();
        let ledger = Arc::new(inklkunn_core::StoreLedger::new(
            world.store.clone(),
            world.store.clone(),
        ));
        let signer = inklkunn_core::Signer::open(
            inklkunn_core::SignerConfig::new(
                world.settings.prikk.clone(),
                environment.sandbox.clone(),
                environment.layout.clone(),
                &world.settings.key_dir,
                &world.settings.secret_file,
                &world.settings.seed_dir,
            ),
            ledger,
        )
        .unwrap();
        signer
            .close_view_for_a_test(&world.wiki.id, &repo, "deep")
            .unwrap();
    }

    // ---- the wiki, before: where the markers are (a search that finds nothing proves nothing)
    let data = world.settings.data_dir.clone();
    let before = files(&data);
    for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_KEPT, M_NAME] {
        assert!(
            !found_in(&before, marker).is_empty(),
            "the search does not find {marker} before the removal"
        );
    }
    assert!(
        found_in(&before, M_TEXT)
            .iter()
            .any(|p| p.starts_with(&repo) || p.to_string_lossy().contains("/wikis/")),
        "the repository holds the removed line"
    );
    assert!(
        found_in(&before, M_TEXT)
            .iter()
            .any(|p| p.to_string_lossy().contains("store.sqlite")),
        "the store holds the removed line"
    );

    // ---- the hides: the line's changes (the earlier one, the one that wrote it again, the later one that still held it), the summary and
    // the author of the second, a comment, and **a hide that is not named**
    let hide_all = HiddenParts {
        content: true,
        summary: true,
        author: true,
    };
    let content = HiddenParts {
        content: true,
        summary: false,
        author: false,
    };
    let act_b0 = hide(&world, &maya_id, revision(&b0), content);
    let act_b1 = hide(&world, &maya_id, revision(&b1), hide_all);
    let act_b2 = hide(&world, &maya_id, revision(&b2), content);
    let comment_item = |id: String| HiddenItem {
        kind: HiddenItemKind::ProposalComment,
        id,
        reference: None,
    };
    let body_only = HiddenParts {
        content: true,
        summary: false,
        author: false,
    };
    let act_comment = hide(
        &world,
        &maya_id,
        comment_item(comment_of(M_COMMENT)),
        body_only,
    );
    let act_kept = hide(
        &world,
        &maya_id,
        comment_item(comment_of(M_KEPT)),
        body_only,
    );
    // **A hide of a page revision that is not named** (RM-R3): the author of the near copy's change. Its record is on the change's id, which
    // the run moves; the change's page must hide it afterwards.
    let act_unnamed = hide(
        &world,
        &maya_id,
        revision(&bc),
        HiddenParts {
            content: false,
            summary: false,
            author: true,
        },
    );

    // ---- the plan, read; the run, killed after the store was rewritten and again while the key record was swapped, and resumed
    let acts = [&act_b0, &act_b1, &act_b2, &act_comment];
    let mut plan_args = vec!["wiki", "remove", "handbook", "--plan"];
    for a in acts {
        plan_args.extend(["--act", a.as_str()]);
    }
    let (code, plan, err) = world.cli(&plan_args);
    assert_eq!(code, 0, "{plan}\n{err}");
    show(
        "the plan of a removal (four acts)",
        "wiki remove handbook --plan --act <act> ...",
        &plan,
        &err,
    );
    assert!(
        plan.find("does not reach") < plan.find("Acts named"),
        "{plan}"
    );
    assert!(
        plan.contains("Near copies") && !plan.contains("Near copies (a run of eight words, or of twenty characters in a script without spaces): 0"),
        "the plan lists the near copy: {plan}"
    );
    for never in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, "Noor"] {
        assert!(!plan.contains(never), "the plan says {never}: {plan}");
    }
    let token = token_of(&plan);
    let mut run_args = vec!["wiki", "remove", "handbook"];
    for a in acts {
        run_args.extend(["--act", a.as_str()]);
    }
    run_args.extend(["--plan-digest", token.as_str()]);
    let blocks_planned = world.blocks();
    assert_eq!(blocks_planned, blocks_before);

    crate::remove::run::KILL_AT.with(|k| k.set(Some("in-place")));
    let (code, out, err) = world.cli(&run_args);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    show(
        "the run, killed at in-place (after the store was rewritten)",
        "wiki remove handbook --act <act> ... --plan-digest <digest>",
        &out,
        &err,
    );
    assert!(err.contains("in-place"), "{err}");
    // A wiki whose store was rewritten is finished, not abandoned; the finish is killed once more, at the key record, and then finished.
    let (code, _, err) = world.cli(&["wiki", "remove", "handbook", "--abandon"]);
    assert_ne!(code, 0, "a rewritten store is not abandoned");
    show(
        "--abandon after the store was rewritten",
        "wiki remove handbook --abandon",
        "",
        &err,
    );
    assert!(err.contains("cannot be abandoned"), "{err}");
    crate::remove::run::KILL_AT.with(|k| k.set(Some("key")));
    let (code, out, err) = world.cli(&["wiki", "remove", "handbook", "--finish"]);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("key"), "{err}");
    let (code, out, err) = world.cli(&["wiki", "remove", "handbook", "--finish"]);
    assert_eq!(code, 0, "{out}\n{err}");
    show(
        "--finish, after a second kill at the key record",
        "wiki remove handbook --finish",
        &out,
        &err,
    );
    assert!(out.contains("finished"), "{out}");
    // The outcome said the compaction was due, and what it did not reach.
    assert!(out.contains("inklkunn compact"), "{out}");
    assert!(out.contains("What this removal does not reach:"), "{out}");

    // ---- **the author part of the removal, on its own** (RM-R4), before the account is deleted: the change whose author the act hid has no
    // name in its message, and the changes of the same person that the act did not hide keep it, as the repository's messages do
    let moved_to = |old: &str| -> String {
        let at = blocks_before
            .iter()
            .position(|b| b == old)
            .unwrap_or_else(|| panic!("no change {old}"));
        world.blocks().get(at).cloned().unwrap()
    };
    let (hidden_author, kept_author) = (
        message_of(&world, &world.wiki, &moved_to(&b1)),
        message_of(&world, &world.wiki, &moved_to(&b2)),
    );
    assert!(
        !hidden_author.contains(M_NAME) && !hidden_author.contains("Noor"),
        "the change whose author was hidden still has the name: {hidden_author}"
    );
    assert!(
        hidden_author.contains("Removed:") && !hidden_author.contains(M_SUMMARY),
        "its message says what was taken out and holds no summary: {hidden_author}"
    );
    assert!(
        kept_author.contains(M_NAME),
        "the person's change that was not hidden for its author keeps the name until the account is deleted: {kept_author}"
    );
    assert!(
        message_of(&world, &world.wiki, &moved_to(&bc)).contains(M_NAME),
        "so does the change whose author an act hid that the run did not name"
    );

    // ---- the account to delete
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    show(
        "the plan of an account deletion",
        "account delete noor --plan",
        &plan,
        &err,
    );
    for never in [M_NAME, "Noor"] {
        assert!(!plan.contains(never), "the plan says {never}: {plan}");
    }
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        "noor",
        "--plan-digest",
        &account_token_of(&plan),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    show(
        "the account deletion",
        "account delete noor --plan-digest <digest>",
        &out,
        &err,
    );
    assert!(out.contains("is deleted"), "{out}");

    // ---- a wiki imported with an author's name, and the name removed
    let bundle = world.tmp.0.join("bundle");
    std::fs::create_dir_all(bundle.join("pages")).unwrap();
    std::fs::create_dir_all(bundle.join("history")).unwrap();
    std::fs::create_dir_all(bundle.join("attachments")).unwrap();
    std::fs::write(
        bundle.join("attachments/note.txt"),
        format!("{M_FILE} a note the importer kept as a file\n"),
    )
    .unwrap();
    std::fs::write(
        bundle.join("attachments/note.txt.meta.yaml"),
        "filename: note.txt\nlicense: CC0-1.0\n",
    )
    .unwrap();
    std::fs::write(
        bundle.join("wiki-bundle.yaml"),
        "format: portable-wiki-bundle\nversion: '0.4'\nlicense: CC-BY-SA-4.0\n",
    )
    .unwrap();
    let page = |n: u32| format!("---\ntitle: Home\nid: home\n---\n\nRevision {n} of the page.\n");
    std::fs::write(bundle.join("pages/Home.md"), page(3)).unwrap();
    let lines: Vec<String> = (1..=3)
        .map(|n| {
            serde_json::json!({
                "rev": format!("r{n}"),
                "parent": if n == 1 { serde_json::Value::Null } else { format!("r{}", n - 1).into() },
                "type": "edit", "at": format!("2025-01-0{n}T00:00:00Z"),
                "author": {"id": "ann", "name": M_IMPORTED},
                "content": page(n),
            })
            .to_string()
        })
        .collect();
    std::fs::write(bundle.join("history/home.jsonl"), lines.join("\n") + "\n").unwrap();
    let (code, out, err) = world.cli(&[
        "wiki",
        "import-bundle",
        "orchard",
        bundle.to_str().unwrap(),
        "--name",
        "Orchard",
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    for marker in [M_IMPORTED, M_FILE] {
        assert!(
            !found_in(&files(&data), marker).is_empty(),
            "{marker} is in the repository"
        );
    }
    // **A hidden file** (RM-R8): the revision that added the file is hidden, for the file, and removed with the imported name.
    let orchard = world
        .store
        .by_slug(&inklkunn_store::Slug::new("orchard").unwrap())
        .unwrap();
    let file_block = block_writing(&world, &orchard, "attachments/note.txt");
    let act_file = hide_in(
        &world,
        &orchard.id,
        &maya_id,
        HiddenItem {
            kind: HiddenItemKind::PageRevision,
            id: file_block,
            reference: Some("attachments/note.txt".to_owned()),
        },
        content,
    );
    let imported = [
        "wiki",
        "remove",
        "orchard",
        "--act",
        act_file.as_str(),
        "--imported-name",
        "-",
    ];
    let mut plan_imported = imported.to_vec();
    plan_imported.insert(3, "--plan");
    let (code, plan, err) = world.cli_stdin(&format!("{M_IMPORTED}\n"), &plan_imported);
    assert_eq!(code, 0, "{plan}\n{err}");
    let mut run_imported = imported.to_vec();
    let digest = token_of(&plan);
    run_imported.extend(["--plan-digest", digest.as_str()]);
    let (code, out, err) = world.cli_stdin(&format!("{M_IMPORTED}\n"), &run_imported);
    assert_eq!(code, 0, "{out}\n{err}");

    // ---- afterwards, before the store is compacted: the repository and the store hold nothing that was removed; the compaction is due
    let (code, status, _) = world.cli(&["status"]);
    assert_eq!(code, 0);
    show(
        "status after the removals, before the compaction",
        "status",
        &status,
        "",
    );
    assert!(status.contains("compaction due since"), "{status}");
    // `serve` is stopped, and this test's own handle on the store is closed (a held store refuses the compaction, and says so).
    world.store = Arc::new(inklkunn_store::SqliteStore::open_in_memory().unwrap());
    let (code, out, err) = world.cli(&["compact"]);
    assert_eq!(code, 0, "{out}\n{err}");
    show("the compaction", "compact", &out, &err);
    world.store =
        Arc::new(inklkunn_store::SqliteStore::open(&world.settings.store_path()).unwrap());
    let (_, status, _) = world.cli(&["status"]);
    assert!(!status.contains("compaction due since"), "{status}");

    let after = files(&data);
    // **Every marker of what was removed is nowhere** (RM-R1): the hidden summary of the accepted proposal with the rest, in the store file too.
    for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, M_IMPORTED, M_FILE] {
        assert_eq!(
            found_in(&after, marker),
            Vec::<PathBuf>::new(),
            "{marker} is still in a file inklkunn writes"
        );
    }
    // What the plan listed stays, and so does the hide that was not named: its text is where it was, and a reader does not see it.
    assert!(
        !found_in(&after, "qzmarkcopyone").is_empty(),
        "the listed near copy stays"
    );
    assert!(
        !found_in(&after, M_KEPT).is_empty(),
        "the hide not named is not removed"
    );
    let (code, list, err) = world.cli(&["wiki", "remove", "handbook", "--list"]);
    assert_eq!(code, 0, "{err}");
    show(
        "the list afterwards (a removed hide says so; the hides not named stay)",
        "wiki remove handbook --list",
        &list,
        &err,
    );
    assert!(list.contains(&act_kept), "{list}");
    assert!(list.contains(&act_unnamed), "{list}");
    // A removed hide stays an act in force (the tombstone reads *removed*): the list still has it, and a plan naming it says there is nothing left.
    assert!(
        list.lines()
            .any(|l| l.contains(&act_comment) && l.contains("  removed ")),
        "the list says the removed hide was removed: {list}"
    );
    assert!(
        list.lines()
            .any(|l| l.contains(&act_kept) && !l.contains("  removed ")),
        "and says nothing of the hide that stays: {list}"
    );

    // ---- a new export and a new backup hold none of it
    let export = world.tmp.0.join("export");
    let (code, out, err) = world.cli(&[
        "wiki",
        "export",
        "handbook",
        "--bundle",
        export.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    let exported = files(&export);
    assert!(!exported.is_empty());
    let orchard_export = world.tmp.0.join("orchard-export");
    let (code, out, err) = world.cli(&[
        "wiki",
        "export",
        "orchard",
        "--bundle",
        orchard_export.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    let orchard_exported = files(&orchard_export);
    let archive = world.tmp.0.join("backup.tar");
    let (code, out, err) = world.cli(&["backup", "--to", archive.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}\n{err}");
    let backed_up = vec![(archive.clone(), std::fs::read(&archive).unwrap())];
    // **A search that finds nothing is not empty by accident** (RM-R6): what the removal keeps is found in the export and in the backup.
    assert!(
        !found_in(&exported, "qzmarkcopyone").is_empty(),
        "the export holds the near copy, which stays"
    );
    assert!(
        !found_in(&orchard_exported, "Revision 3 of the page").is_empty(),
        "the imported wiki's export holds its page"
    );
    for kept in ["qzmarkcopyone", M_KEPT] {
        assert!(
            !found_in(&backed_up, kept).is_empty(),
            "the backup holds {kept}, which stays: the search reads it"
        );
    }
    for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, M_IMPORTED, M_FILE] {
        for (what, searched) in [
            ("the export", &exported),
            ("the imported wiki's export", &orchard_exported),
            ("the backup", &backed_up),
        ] {
            assert!(
                found_in(searched, marker).is_empty(),
                "{marker} is in {what}"
            );
        }
    }

    // ---- the wiki is whole: the history keeps its numbers and dates, verifies, and every old id answers 308 to the new one
    assert_eq!(
        numbers(&world),
        before_numbers,
        "every change keeps its number"
    );
    assert!(world.storage().verify(&repo).unwrap().verdict.ok);
    // **The view closed outside the wiki is closed again, and the others are open** (readiness map G-8): a rebuild that opened it would let a
    // closed view take writes, and one that closed another would take a view from its contributors.
    let views = world.storage().all_views(&repo).unwrap();
    let state_of = |name: &str| {
        views
            .views
            .iter()
            .find(|v| v.name == name)
            .map(|v| v.closed)
            .unwrap_or_else(|| panic!("no view {name}: {:?}", views.views))
    };
    assert!(state_of("heads/deep"), "the closed view is closed again");
    assert!(
        !state_of("heads/alt") && !state_of("heads/main"),
        "the other views are open"
    );
    let blocks_after = world.blocks();
    assert_eq!(blocks_after.len(), blocks_before.len());
    let running = Running::start(&world);
    let mut reader = running.browser();
    let moved: Vec<(&String, &String)> = blocks_before
        .iter()
        .zip(&blocks_after)
        .filter(|(old, new)| old != new)
        .collect();
    assert!(!moved.is_empty(), "the removal moved ids");
    for (old, new) in moved {
        let reply = reader.get(&format!("/handbook/-/change/{old}"));
        assert_eq!(reply.status, 308, "{old}: {}\n{}", reply.head, reply.body);
        assert!(
            reply.location().contains(new.as_str()),
            "{old}: {}",
            reply.head
        );
    }
    assert_eq!(
        dates_of(&reader.get(history_page).body),
        before_dates,
        "every change keeps its date"
    );
    for path in [
        "/handbook/Help",
        "/handbook/-/history/Help",
        "/handbook/-/changes",
        "/handbook/-/proposals",
        "/handbook/-/views",
        "/orchard/Home",
    ] {
        let page = reader.get(path);
        assert_eq!(page.status, 200, "{path}: {}\n{}", page.head, page.body);
        for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, M_KEPT, M_IMPORTED] {
            assert!(!page.body.contains(marker), "{path} shows {marker}");
        }
    }
    // **Every other claim and its permalink work** (criterion 1): the claim's page answers, with its source, and the page still links it.
    let claim_page = reader.get(&format!("/handbook/-/claim/{claim}"));
    assert_eq!(
        claim_page.status, 200,
        "the claim's permalink: {}\n{}",
        claim_page.head, claim_page.body
    );
    assert!(
        claim_page.body.contains("A survey of wiki link syntax"),
        "the claim keeps its source: {}",
        claim_page.body
    );
    assert!(
        reader
            .get("/handbook/Help")
            .body
            .contains(&format!("/handbook/-/claim/{claim}")),
        "the page links the claim"
    );
    // **The hide of a page revision that was not named moved with its change** (RM-R3): its record is on the change's new id, none is left on
    // the old one, and the change's page still hides the author.
    let at = blocks_before.iter().position(|b| b == &bc).unwrap();
    let (old_bc, new_bc) = (bc.clone(), blocks_after.get(at).cloned().unwrap());
    assert_ne!(old_bc, new_bc, "the near copy's change was given a new id");
    let events_of = |block: &str| {
        world
            .store
            .tombstone_events_of_id(&world.wiki.id, HiddenItemKind::PageRevision, block)
            .unwrap()
    };
    assert!(
        events_of(&old_bc).is_empty(),
        "no record is left on the old id"
    );
    assert!(
        events_of(&new_bc)
            .iter()
            .any(|e| e.act_id.to_string() == act_unnamed),
        "the hide is on the change's new id"
    );
    let change_page = reader.get(&format!("/handbook/-/change/{new_bc}"));
    assert_eq!(change_page.status, 200, "{}", change_page.body);
    assert!(
        change_page.body.contains("(hidden)"),
        "the change's page still hides its author: {}",
        change_page.body
    );
    // The hide that was not named still hides, on the proposal's page.
    let page = reader.get(&proposal_page(&p_open));
    assert_eq!(page.status, 200, "{}", page.body);
    assert!(!page.body.contains(M_KEPT), "the hidden comment is shown");
    running.stop();
    // Nothing is left beside the wiki.
    let layout = RootLayout::new(world.settings.wikis_root());
    for gone in [
        layout.removal_marker(&world.wiki.id),
        layout.rebuild_dir(&world.wiki.id),
        layout.removed_dir(&world.wiki.id),
    ] {
        assert!(!gone.exists(), "{}", gone.display());
    }
    // The store says the removal is finished, and the account is deleted.
    let acts_done = world.store.rebuild_acts_of(&world.wiki.id).unwrap();
    assert!(!acts_done.is_empty());
    assert!(
        acts_done
            .iter()
            .all(|a| matches!(a.end, Some((inklkunn_store::RebuildEnd::Finished, _)))),
        "{acts_done:?}"
    );
    assert!(world.store.account_deletion(&noor_id).unwrap().is_some());
}

/// The rehearsal over the floor prikk (CI's first), with a key retired first.
#[test]
fn a_wiki_is_rehearsed_through_a_removal_and_an_account_deletion_on_the_floor_prikk() {
    let Some(floor) = crate::keys::tests::prikk_probes::prikk_floor() else {
        return;
    };
    rehearse(World::on("removal-rehearsal-floor", floor), true);
}

/// The same rehearsal over the first prikk of 0.57.0 or later (the test-only one beside the floor in CI), where a retirement is refused.
#[test]
fn a_wiki_is_rehearsed_through_a_removal_and_an_account_deletion_on_a_newer_prikk() {
    let Some(newer) = crate::keys::tests::prikk_probes::prikk_057() else {
        return;
    };
    rehearse(World::on("removal-rehearsal-newer", newer), false);
}
