//! A wiki's first change never depends on the repository's **current branch** (maintenance M0-1). With that branch
//! closed (an operator's `prikk branch close`), prikk refuses `log`, `commit` and `seal` that name no ref, and its
//! refusal advises `prikk branch switch`, which inklkunn's operators do not run. The history check, the commit, the
//! seal and the read after it all name `heads/main`. Against the real prikk, whatever its version (on 0.61.0 and later
//! the repository is format 9). Self-skips with a visible line when prikk is not on `PATH`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;

use inklkunn_prikk::Sandbox;
use inklkunn_signer::message::{Message, Summary, SystemLabel};
use inklkunn_signer::{
    AcceptanceLedger, AcceptanceToken, BootstrapSigner, ExpectedMessage, KeyAuthority, LedgerError,
    RepositoryBootstrap, Signer, SignerConfig, SignerError, ViewCreationAct, ViewCreationFacts,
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
/// are still `heads/main`'s. Asserts that this is the situation: a read that names no ref is refused, with the advice.
fn close_the_current_branch(prikk: &Path, repo: &Path, maintainer_seed: &Path) {
    for args in [
        &["branch", "create", "heads/side", "--from", "heads/main"][..],
        &["branch", "switch", "heads/side"],
        &["branch", "close", "heads/side"],
    ] {
        done(prikk, repo, maintainer_seed, args);
    }
    let bare = by_hand(prikk, repo, maintainer_seed, &["log", "--limit", "1"]);
    let said = String::from_utf8_lossy(&bare.stderr);
    assert!(
        !bare.status.success()
            && said.contains("which is closed")
            && said.contains("prikk branch switch"),
        "{said}"
    );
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
    let tmp = dir_under(&std::env::temp_dir(), "asked");
    let shm = dir_under(Path::new("/dev/shm"), "asked");
    let secret = tmp.0.join("secret");
    std::fs::write(
        &secret,
        "an operator secret for the current branch test, long enough",
    )
    .unwrap();
    let root = RootLayout::new(tmp.0.join("root"));
    let mut cfg = SignerConfig::new(
        &prikk,
        Sandbox::Unconfined,
        root.clone(),
        tmp.0.join("keys"),
        &secret,
        &shm.0,
    );
    cfg.cheap_derivation = true;
    let signer = Signer::open_creating_store(cfg, Arc::new(NoLedger)).expect("signer");
    let wiki = WikiId::new();
    let repo = root.prepare(&wiki).expect("directories");
    signer
        .create_repository(&repo, &KeyAuthority::for_tests())
        .expect("repository");
    std::fs::write(repo.join("Main.md"), "# Main\n").unwrap();
    let first = Message::system(
        Summary::from_text("Create the wiki").unwrap(),
        SystemLabel::inklkunn(),
    )
    .to_text();
    signer.commit_and_seal(&repo, &first).expect("first change");
    // The wiki's own seeds are sealed: another maintainer key, adopted by hand, signs the branch's making and closing.
    let seed = tmp.0.join("hand.seed");
    let seed_arg = seed.to_str().unwrap();
    done(
        &prikk,
        &repo,
        &seed,
        &["key", "generate", "--out", seed_arg],
    );
    let public = done(
        &prikk,
        &repo,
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
        &prikk,
        &repo,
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
    close_the_current_branch(&prikk, &repo, &seed);

    let again = signer.commit_and_seal(&repo, &first);
    assert!(
        matches!(&again, Err(SignerError::Refused(why))
            if why.contains("already has history")
                && !why.contains("prikk branch")
                && !why.contains("closed")),
        "{again:?}"
    );
}
