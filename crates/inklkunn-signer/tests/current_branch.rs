//! A wiki's first change never depends on the repository's **current branch** (maintenance M0-1). With that branch
//! closed (an operator's `prikk branch close`), prikk refuses `log`, `commit` and `seal` that name no ref, and its
//! refusal advises `prikk branch switch`, which inklkunn's operators do not run. The history check, the commit, the
//! seal and the read after it all name `heads/main`. Against the real prikk, whatever its version. Self-skips with a
//! visible line when prikk is not on `PATH`.
//!
//! What prikk refuses all the same is `worktree-status` as the signer asks it, naming no ref (M0-5): an acceptance
//! then ends in inklkunn's own sentence, and the way out it names is followed here to a working acceptance.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::{BTreeMap, HashMap};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use inklkunn_prikk::Sandbox;
use inklkunn_signer::message::{Actor, BlockId, ImportSource, Kind, Message, Summary, SystemLabel};
use inklkunn_signer::{
    Accept, AcceptError, AcceptanceLedger, AcceptanceToken, BootstrapSigner, ExpectedMessage,
    KeyAuthority, LedgerError, PreparedChange, PreparedFile, RepositoryBootstrap, SealedChange,
    Signer, SignerConfig, SignerError, ViewCreationAct, ViewCreationFacts, Witnesses,
};
use inklkunn_store::{RootLayout, WikiId};

/// Every question these tests ask of the prikk on `PATH`: the only place a test reaches a capability (maintenance M39).
#[path = "support/prikk_probes.rs"]
mod prikk_probes;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir_under(base: &Path, tag: &str) -> Dir {
    let p = base.join(format!("inklkunn-cb-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
    Dir(p)
}

struct NoLedger;

impl AcceptanceLedger for NoLedger {
    fn pending(&self, _: &AcceptanceToken) -> Result<Option<ExpectedMessage>, LedgerError> {
        Ok(None)
    }
    fn view_creation(&self, _: &ViewCreationAct) -> Result<Option<ViewCreationFacts>, LedgerError> {
        Ok(None)
    }
}

/// `prikk <args>` in `repo` as a person at the host would run it, signing (where it signs) with this maintainer seed.
fn by_hand(prikk: &Path, repo: &Path, maintainer_seed: &Path, args: &[&str]) -> Output {
    Command::new(prikk)
        .args(args)
        .current_dir(repo)
        .env("PRIKK_MAINTAINER_SEED_FILE", maintainer_seed)
        .output()
        .expect("prikk runs")
}

fn done(prikk: &Path, repo: &Path, maintainer_seed: &Path, args: &[&str]) -> String {
    let out = by_hand(prikk, repo, maintainer_seed, args);
    assert!(
        out.status.success(),
        "prikk {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Make a branch of `heads/main`, switch to it and close it: the current branch is a closed one, and the files on disk
/// are still `heads/main`'s. Asserts what each prikk says to a read that names no ref (P67-1): before 0.67.0 it is refused, with the
/// advice; from 0.67.0 the closed current branch is read.
fn close_the_current_branch(prikk: &Path, repo: &Path, maintainer_seed: &Path) {
    for args in [
        &["branch", "create", "heads/side", "--from", "heads/main"][..],
        &["branch", "switch", "heads/side"],
        &["branch", "close", "heads/side"],
    ] {
        done(prikk, repo, maintainer_seed, args);
    }
    let bare = by_hand(prikk, repo, maintainer_seed, &["log", "--limit", "1"]);
    prikk_probes::assert_a_bare_read_off_a_closed_current_branch(prikk, &bare);
}

/// A wiki made by the real signer, with its first change sealed (`Main.md`).
struct Wiki {
    tmp: Dir,
    _shm: Dir,
    signer: Signer,
    id: WikiId,
    repo: PathBuf,
    first_message: String,
    first_block: String,
}

impl Wiki {
    fn new(prikk: &Path, tag: &str, ledger: Arc<dyn AcceptanceLedger>) -> Wiki {
        let tmp = dir_under(&std::env::temp_dir(), tag);
        let shm = dir_under(Path::new("/dev/shm"), tag);
        let secret = tmp.0.join("secret");
        std::fs::write(
            &secret,
            "an operator secret for the current branch test, long enough",
        )
        .unwrap();
        let root = RootLayout::new(tmp.0.join("root"));
        let mut cfg = SignerConfig::new(
            prikk,
            Sandbox::Unconfined,
            root.clone(),
            tmp.0.join("keys"),
            &secret,
            &shm.0,
        );
        cfg.cheap_derivation = true;
        let signer = Signer::open_creating_store(cfg, ledger).expect("signer");
        let id = WikiId::new();
        let repo = root.prepare(&id).expect("directories");
        signer
            .create_repository(&repo, &KeyAuthority::for_tests())
            .expect("repository");
        std::fs::write(repo.join("Main.md"), "# Main\n").unwrap();
        let first_message = Message::system(
            Summary::from_text("Create the wiki").unwrap(),
            SystemLabel::inklkunn(),
        )
        .to_text();
        let first_block = signer
            .commit_and_seal(&repo, &first_message)
            .expect("first change")
            .block_id;
        Wiki {
            tmp,
            _shm: shm,
            signer,
            id,
            repo,
            first_message,
            first_block,
        }
    }

    /// The wiki's own seeds are sealed: another maintainer key, adopted by hand, signs a branch's making and closing.
    /// Returns its seed file.
    fn adopt_a_hand_key(&self, prikk: &Path) -> PathBuf {
        let seed = self.tmp.0.join("hand.seed");
        let seed_arg = seed.to_str().unwrap();
        done(
            prikk,
            &self.repo,
            &seed,
            &["key", "generate", "--out", seed_arg],
        );
        let public = done(
            prikk,
            &self.repo,
            &seed,
            &["key", "public", "--seed-file", seed_arg],
        );
        let public = public
            .lines()
            .find_map(|l| l.strip_prefix("public key: "))
            .expect("the public key")
            .trim()
            .to_owned();
        let id = std::fs::read_to_string(format!("{seed_arg}.key-id")).unwrap();
        done(
            prikk,
            &self.repo,
            &seed,
            &[
                "trust",
                "maintainer",
                "add",
                "--key-id",
                id.trim(),
                "--public-key",
                &public,
            ],
        );
        seed
    }
}

#[test]
fn a_change_is_sealed_and_read_back_on_its_own_view_though_the_current_branch_is_closed() {
    // The signer's `commit`, `seal` and the read after them. (The bootstrap signer asks no history of its own, so it
    // can make a second change in a repository whose branch was closed after the first.)
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    let tmp = dir_under(&std::env::temp_dir(), "written");
    let (keys, repo) = (tmp.0.join("keys"), tmp.0.join("repo"));
    std::fs::create_dir_all(&repo).unwrap();
    let signer = BootstrapSigner::new(&prikk, Sandbox::Unconfined, &keys).expect("signer");
    signer
        .create_repository(&repo, &KeyAuthority::for_tests())
        .expect("repository");
    std::fs::write(repo.join("a.md"), "# A\n").unwrap();
    let first = signer.commit_and_seal(&repo, "Add A").expect("first");
    let seed = keys.join("maintainer.seed");
    close_the_current_branch(&prikk, &repo, &seed);

    std::fs::write(repo.join("b.md"), "# B\n").unwrap();
    let second = signer.commit_and_seal(&repo, "Add B").expect("answers");
    assert_ne!(second.block_id, first.block_id);
    // What was read back is what was sealed: the tip of `heads/main`.
    let log = done(
        &prikk,
        &repo,
        &seed,
        &[
            "log",
            "--ref",
            "heads/main",
            "--limit",
            "1",
            "--format",
            "json",
        ],
    );
    let log: serde_json::Value = serde_json::from_str(&log).unwrap();
    assert_eq!(
        log.pointer("/blocks/0/block_id")
            .and_then(serde_json::Value::as_str),
        Some(second.block_id.as_str()),
    );
}

#[test]
fn a_first_change_asked_of_a_wiki_with_history_is_refused_in_inklkunns_words() {
    // The signer's history check, with the current branch closed: it answers from `heads/main`, and what the operator
    // reads is inklkunn's refusal, not prikk's advice.
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    let w = Wiki::new(&prikk, "asked", Arc::new(NoLedger));
    let (signer, repo) = (&w.signer, w.repo.clone());
    let seed = w.adopt_a_hand_key(&prikk);
    close_the_current_branch(&prikk, &repo, &seed);

    let again = signer.commit_and_seal(&repo, &w.first_message);
    // In inklkunn's words on every prikk: the history check answers from `heads/main`, so what prikk says of the closed current
    // branch (before 0.67.0) or reads of it (from) does not reach the operator.
    assert!(
        matches!(&again, Err(SignerError::Refused(why))
            if why.contains("already has history")
                && !why.contains("prikk branch")
                && !why.contains("closed")),
        "{again:?}"
    );
}

#[derive(Default)]
struct Ledger(Mutex<HashMap<String, ExpectedMessage>>);

impl AcceptanceLedger for Ledger {
    fn pending(&self, t: &AcceptanceToken) -> Result<Option<ExpectedMessage>, LedgerError> {
        Ok(self.0.lock().unwrap().get(t.as_str()).cloned())
    }
    fn view_creation(&self, _: &ViewCreationAct) -> Result<Option<ViewCreationFacts>, LedgerError> {
        Ok(None)
    }
}

/// Accept, on `heads/main` at the block `tip`, the change that leaves `pages/Main.md` holding `text`.
fn accept(w: &Wiki, ledger: &Ledger, tip: &str, text: &str) -> Result<SealedChange, AcceptError> {
    let label = SystemLabel::inklkunn();
    let mut change = PreparedChange {
        files: vec![PreparedFile {
            path: "pages/Main.md".into(),
            content: Some(text.as_bytes().to_vec()),
        }],
        renames: vec![],
        message: String::new(),
    };
    let digest = change.digest();
    let source = ImportSource::new(&format!("folder sha256:{digest}")).unwrap();
    change.message = Message::import(
        Summary::from_text("Edit Main").unwrap(),
        label.clone(),
        source.clone(),
    )
    .to_text();
    ledger.0.lock().unwrap().insert(
        digest.to_string(),
        ExpectedMessage {
            wiki: w.id.clone(),
            view: "heads/main".to_owned(),
            kind: Kind::Import,
            proposal: None,
            proposed_by: Actor::System(label.clone()),
            accepted_by: Actor::System(label),
            base: None,
            imported_from: Some(source),
            source: None,
            notice: None,
            pinned_tip: BlockId::new(tip).unwrap(),
            change_digest: digest,
        },
    );
    w.signer.accept(
        &w.id,
        "heads/main",
        &AcceptanceToken::new(digest.to_string()),
        &change,
    )
}

/// Every file of the worktree under `root` (not `.prikk`), with what it holds.
fn worktree_files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == ".prikk") {
                continue;
            }
            if path.is_dir() {
                dirs.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap().to_path_buf();
                files.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// An acceptance over a closed current branch, and the question recovery's plan asks (`worktree`), end in inklkunn's
/// sentence, never prikk's advice; the way out it names, followed word for word with no key, ends in a working
/// acceptance. The closed branch is **behind** `heads/main` in a file that both hold, so a plain
/// `branch switch heads/main` is refused (*in the way of its files*) before prikk 0.64.0, and works from it (M0-25).
fn a_closed_current_branch_is_said_and_the_way_out_works(prikk: &Path, tag: &str) {
    let ledger = Arc::new(Ledger::default());
    let w = Wiki::new(prikk, tag, ledger.clone());
    let one = accept(&w, &ledger, &w.first_block, "# Main\n\none\n").expect("accepted");
    let seed = w.adopt_a_hand_key(prikk);
    done(
        prikk,
        &w.repo,
        &seed,
        &["branch", "create", "heads/side", "--from", "heads/main"],
    );
    let two = accept(&w, &ledger, &one.block_id, "# Main\n\ntwo\n").expect("accepted");
    for args in [
        &["branch", "switch", "heads/side"][..],
        &["branch", "close", "heads/side"],
    ] {
        done(prikk, &w.repo, &seed, args);
    }
    let said = |text: &str| {
        assert!(
            text.contains(
                "the repository's current branch, `heads/side`, was closed outside inklkunn"
            ) && text.contains("`prikk branch switch heads/main`"),
            "{text}"
        );
        assert!(
            !text.contains("branch create") && !text.contains("heads/<"),
            "prikk's advice: {text}"
        );
    };
    let three = "# Main\n\nthree\n";
    let first_try = accept(&w, &ledger, &two.block_id, three);
    prikk_probes::assert_an_acceptance_over_a_closed_current_branch(prikk, first_try.is_err());
    match first_try {
        Err(AcceptError::CurrentBranchClosed(why)) => said(&why),
        // From prikk 0.67.0 the closed current branch is read and the view written is another: the acceptance is sealed, the
        // file is the new one (`heads/side`'s older text did not reach it), the question recovery asks is answered with no
        // advice of prikk's, and there is no way out to follow (P67-1).
        Ok(sealed) => {
            assert_ne!(sealed.block_id, two.block_id);
            assert_eq!(
                std::fs::read_to_string(w.repo.join("pages/Main.md")).unwrap(),
                three
            );
            let witnesses = Witnesses::new(
                prikk,
                Sandbox::Unconfined,
                RootLayout::new(w.tmp.0.join("root")),
            );
            assert!(witnesses.worktree(&w.id).expect("compared").clean);
            let checked = by_hand(prikk, &w.repo, &seed, &["verify"]);
            assert!(checked.status.success(), "{checked:?}");
            return;
        }
        other => panic!("{other:?}"),
    }
    let witnesses = Witnesses::new(
        prikk,
        Sandbox::Unconfined,
        RootLayout::new(w.tmp.0.join("root")),
    );
    match witnesses.worktree(&w.id) {
        Err(e @ SignerError::CurrentBranchClosed { .. }) => said(&e.to_string()),
        other => panic!("{other:?}"),
    }

    // The way out, followed word for word with no key (M0-25): the plain switch; **if prikk answers that it is in the way of its
    // files** (before 0.64.0), everything but `.prikk` moved to a place outside, and the switch again. From 0.64.0 the first works.
    let had = worktree_files(&w.repo);
    let no_key = w.tmp.0.join("no-such-seed");
    let plain = by_hand(prikk, &w.repo, &no_key, &["branch", "switch", "heads/main"]);
    prikk_probes::assert_a_plain_switch_off_a_closed_branch(prikk, &plain);
    if !plain.status.success() {
        let away = w.tmp.0.join("away");
        std::fs::create_dir_all(&away).unwrap();
        for entry in std::fs::read_dir(&w.repo).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() != ".prikk" {
                std::fs::rename(entry.path(), away.join(entry.file_name())).unwrap();
            }
        }
        done(prikk, &w.repo, &no_key, &["branch", "switch", "heads/main"]);
        assert_eq!(
            worktree_files(&away).keys().collect::<Vec<_>>(),
            had.keys().collect::<Vec<_>>(),
            "what was moved is what the closed branch held"
        );
    }
    assert_eq!(
        worktree_files(&w.repo).keys().collect::<Vec<_>>(),
        had.keys().collect::<Vec<_>>(),
        "every file is back"
    );
    assert!(witnesses.worktree(&w.id).expect("compared").clean);
    let sealed = accept(&w, &ledger, &two.block_id, three).expect("accepted after the way out");
    assert_ne!(sealed.block_id, two.block_id);
    assert_eq!(
        std::fs::read_to_string(w.repo.join("pages/Main.md")).unwrap(),
        three
    );
}

#[test]
fn a_closed_current_branch_is_said_and_the_way_out_works_on_the_first_prikk_on_path() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    a_closed_current_branch_is_said_and_the_way_out_works(&prikk, "way-first");
}

#[test]
fn a_closed_current_branch_is_said_and_the_way_out_works_on_prikk_0_57_0_and_newer() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    a_closed_current_branch_is_said_and_the_way_out_works(&prikk, "way-057");
}

/// The signer asked to sign into a view that was closed under it (M0-8; core asks prikk's list first, so this is the
/// signer's own answer, for a view closed between that read and the switch): prikk refuses the switch, and what is said
/// is inklkunn's sentence. Nothing is written.
fn the_signer_says_a_closed_view_in_inklkunns_words(prikk: &Path, tag: &str) {
    let ledger = Arc::new(Ledger::default());
    let w = Wiki::new(prikk, tag, ledger.clone());
    let one = accept(&w, &ledger, &w.first_block, "# Main\n\none\n").expect("accepted");
    let seed = w.adopt_a_hand_key(prikk);
    for args in [
        &["branch", "create", "heads/side", "--from", "heads/main"][..],
        &["branch", "switch", "heads/side"],
        &["branch", "close", "heads/main"],
    ] {
        done(prikk, &w.repo, &seed, args);
    }
    let before = worktree_files(&w.repo);
    match accept(&w, &ledger, &one.block_id, "# Main\n\ntwo\n") {
        Err(AcceptError::ViewClosed(why)) => assert!(
            why.contains("the view `heads/main` was closed outside inklkunn")
                && !why.contains("branch list"),
            "{why}"
        ),
        other => panic!("{other:?}"),
    }
    assert_eq!(worktree_files(&w.repo), before);
}

#[test]
fn the_signer_says_a_closed_view_in_inklkunns_words_on_the_first_prikk_on_path() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    the_signer_says_a_closed_view_in_inklkunns_words(&prikk, "view-first");
}

#[test]
fn the_signer_says_a_closed_view_in_inklkunns_words_on_prikk_0_57_0_and_newer() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    the_signer_says_a_closed_view_in_inklkunns_words(&prikk, "view-057");
}
