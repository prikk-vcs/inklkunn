//! Key lifecycle against a real prikk (RFC 002 D-8; handoff 002 T7). Self-skips with a visible line when
//! prikk is not on `PATH`. Unconfined: these tests are about keys and trust, and the sandbox has its own.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::Command;

use inklkunn_prikk::sandbox::Sandbox;
use inklkunn_store::RootLayout;

mod prikk_probes;

use super::*;
use crate::RepositoryBootstrap;
use crate::accept::{AcceptanceLedger, AcceptanceToken, ExpectedMessage, LedgerError};
use crate::keys::Role;
use crate::message::{Message, Summary, SystemLabel};
use crate::signer::retirement::{Narrowing, abandon_retirement_command, finish_retirement_command};
use crate::signer::superseded::{LateSeal, LateSealCheck};
use crate::{SignerConfig, accept::ViewCreationAct, accept::ViewCreationFacts};

const SECRET: &str = "an operator secret for the lifecycle tests, long enough";

struct NoLedger;

impl AcceptanceLedger for NoLedger {
    fn pending(&self, _: &AcceptanceToken) -> Result<Option<ExpectedMessage>, LedgerError> {
        Ok(None)
    }
    fn view_creation(&self, _: &ViewCreationAct) -> Result<Option<ViewCreationFacts>, LedgerError> {
        Ok(None)
    }
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(base: &Path, tag: &str) -> Dir {
    let p = base.join(format!("inklkunn-lc-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
    Dir(p)
}

struct World {
    _tmp: Dir,
    shm: Dir,
    signer: Signer,
    wiki: WikiId,
    repo: PathBuf,
    prikk: PathBuf,
    root: RootLayout,
    key_dir: PathBuf,
    secret_file: PathBuf,
}

/// A wiki made through the signer's own entry points, with its first change sealed.
fn world(tag: &str) -> Option<World> {
    let prikk = prikk_probes::prikk_first()?;
    world_over(tag, prikk)
}

/// As [`world`], over the **first** `prikk` on `PATH` when it is older than 0.57.0 (CI's is the floor): the tests of
/// what prikk did before it reported `block_seals`. A first prikk that reports them prints the guarded skip line (CI
/// fails on it: the floor must be first), and the subject runs on the 0.57.0 side through [`world_057`] (maintenance
/// M34).
fn world_floor(tag: &str) -> Option<World> {
    let prikk = prikk_probes::prikk_floor()?;
    let w = world_over(tag, prikk)?;
    prikk_probes::assert_reports_block_seals(&w.prikk, &w.repo, false);
    Some(w)
}

/// As [`world`], over the first `prikk` on `PATH` that is 0.57.0 or newer (the host's, when the gate runs with the
/// floor first): the tests of what 0.57.0 reports (`verify --format json`'s `block_seals`, ledger PK-39). With none it
/// prints the guarded skip line, which CI fails on (maintenance M34).
fn world_057(tag: &str) -> Option<World> {
    let prikk = prikk_probes::prikk_057()?;
    let w = world_over(tag, prikk)?;
    prikk_probes::assert_reports_block_seals(&w.prikk, &w.repo, true);
    Some(w)
}

/// As [`world`], over the first `prikk` on `PATH` that is 0.65.0 or newer (M0-28). With none it prints the guarded skip line,
/// which CI fails on.
fn world_065(tag: &str) -> Option<World> {
    let prikk = prikk_probes::prikk_065()?;
    world_over(tag, prikk)
}

/// A world for a test of a key retirement (maintenance P66-3, P66-4): on prikk 0.66.0 and later (and on one whose
/// version cannot be read) a retirement is refused before anything is written, and that refusal is asserted here, whole,
/// with nothing changed; the test then ends (what it tests after a retirement cannot happen there). Elsewhere, CI's floor
/// run among them, the world is the test's and the whole retirement runs. **Transitional, deleted by 0.8.0's floor move
/// (P-3).**
fn for_retirement(w: Option<World>) -> Option<World> {
    let w = w?;
    (!retirement_refused_here(&w)).then_some(w)
}

/// Whether the world's prikk refuses a retirement; where it does, the refusal is asserted (see [`for_retirement`]).
fn retirement_refused_here(w: &World) -> bool {
    let refused = w.signer.retirement_refused_here(&w.repo).is_some();
    prikk_probes::assert_retirement_refusal_matches(&w.prikk, refused);
    if !refused {
        return false;
    }
    let keys = w.signer.key_status(&w.wiki).unwrap();
    let superseded = w.signer.superseded_keys(&w.wiki).unwrap();
    let trusted = w.signer.trusted_maintainer_ids(&w.repo).unwrap();
    let r = w
        .signer
        .rotate_keys(&KeyAuthority::for_tests(), &w.repo, OldKey::Retire);
    let Err(SignerError::Refused(why)) = &r else {
        panic!("a retirement on a prikk that refuses it was not refused: {r:?}");
    };
    assert_retirement_refusal_words(why);
    assert_eq!(w.signer.key_status(&w.wiki).unwrap(), keys);
    assert_eq!(w.signer.superseded_keys(&w.wiki).unwrap(), superseded);
    assert_eq!(w.signer.trusted_maintainer_ids(&w.repo).unwrap(), trusted);
    assert_eq!(w.signer.unfinished_retirement(&w.wiki).unwrap(), None);
    true
}

/// P66-3's words (the same assertion as the integration tests' `retirement_refused::assert_words`).
fn assert_retirement_refusal_words(why: &str) {
    assert!(
        why.starts_with("a key retirement needs a prikk below 0.66.0 until inklkunn 0.8.0: prikk 0.66.0 and later write nothing on history a retired key signed, so retiring one now would stop every change to this wiki, and "),
        "{why}"
    );
    assert!(
        why.contains("To retire a key, run prikk 0.")
            && why.contains(" to 0.65.x for this server (docs/KEYS.md, the retirement section)")
            && why.ends_with("; nothing was changed"),
        "{why}"
    );
    for never in [
        "trust maintainer add",
        "maintainer retire",
        "format upgrade",
        "add it back",
    ] {
        assert!(!why.contains(never), "{never}: {why}");
    }
}

fn world_over(tag: &str, prikk: PathBuf) -> Option<World> {
    world_made(tag, prikk, |_, _| {})
}

/// As [`world`], in a repository of **format 9 at most**: where prikk can be asked for format 9 (0.62.0 and later) the
/// repository is made in it first, and the signer's own `init` over it changes nothing; an older prikk makes its own.
/// For what format 10 answers another way (M0-7).
fn world_at_format_9(tag: &str) -> Option<World> {
    let prikk = prikk_probes::prikk_first()?;
    world_made(
        tag,
        prikk,
        prikk_probes::init_as_format_9_where_it_can_be_asked,
    )
}

/// [`world_over`], with `before` run on prikk and the empty repository directory first.
fn world_made(tag: &str, prikk: PathBuf, before: fn(&Path, &Path)) -> Option<World> {
    let tmp = dir(&std::env::temp_dir(), tag);
    let shm = dir(Path::new("/dev/shm"), tag);
    let root = RootLayout::new(tmp.0.join("wikis"));
    let key_dir = tmp.0.join("keys");
    let secret_file = tmp.0.join("operator.secret");
    std::fs::write(&secret_file, SECRET).unwrap();
    let mut cfg = SignerConfig::new(
        &prikk,
        Sandbox::Unconfined,
        root.clone(),
        &key_dir,
        &secret_file,
        &shm.0,
    );
    cfg.cheap_derivation = true;
    let signer = Signer::open_creating_store(cfg, std::sync::Arc::new(NoLedger)).unwrap();
    let wiki = WikiId::new();
    let repo = root.prepare(&wiki).unwrap();
    before(&prikk, &repo);
    signer
        .create_repository(&repo, &crate::KeyAuthority::for_tests())
        .unwrap();
    std::fs::write(repo.join("Main.md"), "# Main\n").unwrap();
    signer
        .commit_and_seal(
            &repo,
            &Message::system(
                Summary::from_text("Create the wiki").unwrap(),
                SystemLabel::inklkunn(),
            )
            .to_text(),
        )
        .unwrap();
    Some(World {
        _tmp: tmp,
        shm,
        signer,
        wiki,
        repo,
        prikk,
        root,
        key_dir,
        secret_file,
    })
}

impl World {
    /// A second signer over the same wiki, key store and seed base, that runs this `prikk` instead.
    fn signer_with_prikk(&self, prikk: &Path) -> Signer {
        let mut cfg = SignerConfig::new(
            prikk,
            Sandbox::Unconfined,
            self.root.clone(),
            &self.key_dir,
            &self.secret_file,
            &self.shm.0,
        );
        cfg.cheap_derivation = true;
        Signer::open_creating_store(cfg, std::sync::Arc::new(NoLedger)).unwrap()
    }

    fn prikk(&self, args: &[&str]) -> std::process::Output {
        Command::new(&self.prikk)
            .args(args)
            .current_dir(&self.repo)
            .output()
            .unwrap()
    }

    fn verify(&self) -> (bool, String) {
        let o = self.prikk(&["verify"]);
        (
            o.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
        )
    }

    /// A change sealed by the service with whatever keys are in force now (the acceptance guard is
    /// `Accept`'s, and has its own tests; this is about which key signs).
    fn seal_with_current_keys(&self, text: &str) {
        std::fs::write(self.repo.join("Main.md"), text).unwrap();
        let message = Message::system(
            Summary::from_text("A change").unwrap(),
            SystemLabel::inklkunn(),
        )
        .to_text();
        let seeds = self.signer.seeds(&self.wiki);
        self.signer
            .writes
            .commit_and_seal(&self.repo, &seeds, &message)
            .unwrap();
        assert!(!seeds.left_over());
    }

    /// The maintainer key ids that signed the sealed blocks, as `prikk verify` lists them.
    fn sealing_keys(&self) -> Vec<String> {
        let (_, out) = self.verify();
        out.lines()
            .filter_map(|l| l.strip_prefix("sealed-block "))
            .filter_map(|l| l.split(": ").nth(1))
            .map(str::to_owned)
            .collect()
    }

    /// Copy the seeds in force now to a directory the test keeps, as a thief would have them.
    fn steal_seeds(&self, into: &Path) -> (String, String) {
        std::fs::create_dir_all(into).unwrap();
        let mut ids = (String::new(), String::new());
        for role in [Role::Author, Role::Maintainer] {
            let (meta, seeds) = self
                .signer
                .store
                .checkout(&self.wiki, &self.signer.seed_base, role)
                .unwrap();
            std::fs::copy(
                seeds.key_dir().seed_file(role.name()),
                into.join(format!("{}.seed", role.name())),
            )
            .unwrap();
            seeds.finish().unwrap();
            ids = (meta.author_key_id, meta.maintainer_key_id);
        }
        ids
    }

    /// Try to commit and seal under stolen keys; the output of the failing step, or `None` when it worked.
    fn seal_with_stolen(&self, dir: &Path, ids: &(String, String)) -> Option<String> {
        std::fs::write(self.repo.join("Main.md"), "forged\n").unwrap();
        let run = |args: &[&str]| {
            Command::new(&self.prikk)
                .args(args)
                .current_dir(&self.repo)
                .env("PRIKK_AUTHOR_KEY_ID", &ids.0)
                .env("PRIKK_AUTHOR_SEED_FILE", dir.join("author.seed"))
                .env("PRIKK_MAINTAINER_KEY_ID", &ids.1)
                .env("PRIKK_MAINTAINER_SEED_FILE", dir.join("maintainer.seed"))
                .output()
                .unwrap()
        };
        let commit = run(&["commit", "-m", "forged"]);
        assert!(
            commit.status.success(),
            "{}",
            String::from_utf8_lossy(&commit.stderr)
        );
        let seal = run(&["seal", "--allow-no-audit"]);
        (!seal.status.success()).then(|| String::from_utf8_lossy(&seal.stderr).into_owned())
    }
}

#[test]
fn keys_are_created_for_an_initialised_repository_that_has_none_and_only_once() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    let tmp = dir(&std::env::temp_dir(), "create");
    let shm = dir(Path::new("/dev/shm"), "create");
    let root = RootLayout::new(tmp.0.join("wikis"));
    let secret_file = tmp.0.join("operator.secret");
    std::fs::write(&secret_file, SECRET).unwrap();
    let mut cfg = SignerConfig::new(
        &prikk,
        Sandbox::Unconfined,
        root.clone(),
        tmp.0.join("keys"),
        &secret_file,
        &shm.0,
    );
    cfg.cheap_derivation = true;
    let signer = Signer::open_creating_store(cfg, std::sync::Arc::new(NoLedger)).unwrap();
    let wiki = WikiId::new();
    let repo = root.prepare(&wiki).unwrap();
    // A repository that exists and has no keys (restored from a backup of the repository alone).
    let init = Command::new(&prikk)
        .args(["init", "."])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(init.status.success());
    assert!(
        matches!(signer.key_status(&wiki), Err(SignerError::Refused(_))),
        "no keys yet"
    );

    let ids = signer
        .create_keys(&crate::KeyAuthority::for_tests(), &repo)
        .unwrap();
    assert_eq!(ids.author, format!("inklkunn-{wiki}-author"));
    assert_eq!(ids.maintainer, format!("inklkunn-{wiki}-maintainer"));
    let status = signer.key_status(&wiki).unwrap();
    assert_eq!((status.generation, status.rotated_at), (1, None));
    assert!(
        matches!(
            signer.create_keys(&crate::KeyAuthority::for_tests(), &repo),
            Err(SignerError::Refused(_))
        ),
        "not twice"
    );
}

#[test]
fn a_rotation_that_keeps_the_old_key_gives_new_ids_signs_with_them_and_the_repository_verifies() {
    let Some(w) = world("keep") else { return };
    let before = w.signer.key_status(&w.wiki).unwrap();
    assert_eq!(before.generation, 1);
    let rotation = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    let after = w.signer.key_status(&w.wiki).unwrap();
    assert_eq!(after, rotation.status);
    assert_eq!(after.generation, 2);
    assert_eq!(
        rotation.previous_maintainer_key_id,
        before.maintainer_key_id
    );
    assert_ne!(after.author_key_id, before.author_key_id);
    assert_ne!(after.maintainer_key_id, before.maintainer_key_id);
    assert!(
        after
            .maintainer_key_id
            .starts_with(&format!("inklkunn-{}-maintainer-2-", w.wiki))
    );
    assert_eq!(
        after.created_at, before.created_at,
        "the first keys' date is kept"
    );
    assert!(after.rotated_at.is_some());

    // New changes are signed by the new keys; the old history still verifies.
    w.seal_with_current_keys("second\n");
    let (ok, out) = w.verify();
    assert!(ok, "{out}");
    let signers = w.sealing_keys();
    assert!(signers.contains(&before.maintainer_key_id), "{signers:?}");
    assert!(signers.contains(&after.maintainer_key_id), "{signers:?}");
}

#[test]
fn keeping_the_old_key_trusted_means_a_copy_of_its_seed_can_still_seal() {
    let Some(w) = world("keep-thief") else { return };
    let loot = dir(Path::new("/dev/shm"), "keep-loot");
    let stolen_ids = w.steal_seeds(&loot.0);
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    // This is what `Keep` costs, said in a test so nobody has to take it on trust.
    assert_eq!(
        w.seal_with_stolen(&loot.0, &stolen_ids),
        None,
        "the old key still seals"
    );
    let (ok, out) = w.verify();
    assert!(ok, "and the repository verifies: {out}");
}

#[test]
fn retiring_the_old_key_stops_it_sealing_and_prikk_then_cannot_verify_what_it_sealed() {
    let Some(w) = for_retirement(world("retire")) else {
        return;
    };
    let loot = dir(Path::new("/dev/shm"), "retire-loot");
    let stolen_ids = w.steal_seeds(&loot.0);
    let rotation = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .unwrap();
    assert_eq!(rotation.old_key, OldKeyOutcome::Retired);

    // The new keys seal.
    w.seal_with_current_keys("second\n");
    // The old maintainer key no longer verifies new seals: prikk refuses to seal under it at all.
    let refused = w
        .seal_with_stolen(&loot.0, &stolen_ids)
        .expect("the old key must not seal");
    assert!(refused.contains("not trusted by policy"), "{refused}");

    // The canary for ledger PK-34. prikk 0.54.1 cannot keep a retired key's history verifiable: `verify`
    // fails for the blocks it signed. When a prikk release fixes that, this assertion flips and RFC 002 D-8's
    // "the repository still verifies" becomes true of `Retire`; update PK-34 and the runbook then.
    let (ok, out) = w.verify();
    assert!(
        !ok,
        "prikk now verifies history sealed by a retired key; see PK-34\n{out}"
    );
    assert!(out.contains("PRIKK-TRUST-PUBLICATION-UNTRUSTED"), "{out}");
    assert!(
        w.sealing_keys().iter().all(|k| *k != stolen_ids.1),
        "the retired key's seals are not counted as sealed blocks"
    );
}

#[test]
fn a_rotation_that_fails_before_the_record_changes_leaves_the_wiki_as_it_was() {
    let Some(w) = world("atomic") else { return };
    let before = w.signer.key_status(&w.wiki).unwrap();
    // Damage the repository so that adopting the new key fails.
    std::fs::remove_dir_all(w.repo.join(".prikk")).unwrap();
    assert!(
        w.signer
            .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
            .is_err()
    );
    assert_eq!(
        w.signer.key_status(&w.wiki).unwrap(),
        before,
        "the record is untouched"
    );
    // No decrypted seed or scratch directory was left behind.
    assert_eq!(w.signer.leftover_call_directories_removed(), 0);
}

#[test]
fn only_a_wiki_with_keys_can_be_rotated_and_only_its_own_repository_directory() {
    let Some(w) = world("refuse") else { return };
    let elsewhere = w.repo.parent().unwrap().join("not-a-wiki-id");
    std::fs::create_dir_all(&elsewhere).unwrap();
    assert!(matches!(
        w.signer
            .rotate_keys(&crate::KeyAuthority::for_tests(), &elsewhere, OldKey::Keep),
        Err(SignerError::Refused(_))
    ));
    // A well-formed wiki id with no keys.
    let other = WikiId::new();
    let other_repo = w.signer.root.prepare(&other).unwrap();
    assert!(matches!(
        w.signer
            .rotate_keys(&crate::KeyAuthority::for_tests(), &other_repo, OldKey::Keep),
        Err(SignerError::Refused(_))
    ));
}

#[test]
fn two_rotations_in_a_row_get_distinct_ids_each_time() {
    let Some(w) = world("twice") else { return };
    let first = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap()
        .status;
    let second = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap()
        .status;
    assert_eq!((first.generation, second.generation), (2, 3));
    assert_ne!(first.maintainer_key_id, second.maintainer_key_id);
    assert_ne!(first.author_key_id, second.author_key_id);
    w.seal_with_current_keys("third\n");
    assert!(w.verify().0);
}

#[test]
fn a_retirement_that_fails_is_a_rotation_that_happened_and_says_the_old_key_is_still_trusted() {
    let Some(w) = for_retirement(world("retire-fails")) else {
        return;
    };
    let before = w.signer.key_status(&w.wiki).unwrap();
    // `trust maintainer remove` of an id prikk refuses to remove: make the adopted set hold only the key we
    // are about to leave, so removing it after the new one is adopted is allowed — then break the repository
    // so that the removal itself fails (the new key's adoption must succeed first, so only the removal fails).
    // A stand-in is the clean way to do that: wrap prikk so that `trust maintainer remove` fails.
    let standin = w._tmp.0.join("prikk-standin");
    inklkunn_prikk::test_support::write_stand_in(
        &standin,
        &format!(
            "#!/bin/sh\nif [ \"$1 $2 $3\" = \"trust maintainer remove\" ]; then echo 'error: precondition not met: injected' >&2; exit 1; fi\nexec {} \"$@\"\n",
            w.prikk.display()
        ),
    );
    let signer = w.signer_with_prikk(&standin);
    let rotation = signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .expect("the rotation happened");
    assert!(
        matches!(rotation.old_key, OldKeyOutcome::RetireFailed(ref why) if why.contains("injected")),
        "{rotation:?}"
    );
    // The key store did change, and the old key is still trusted, so the history still verifies.
    let after = signer.key_status(&w.wiki).unwrap();
    assert_eq!(after.generation, before.generation + 1);
    assert_eq!(after, rotation.status);
    assert!(
        w.verify().0,
        "the old key is still trusted: {}",
        w.verify().1
    );
}

// ---- seals by a superseded key (corrections handoff C11, DR-10) ----

impl World {
    fn tip_block(&self) -> String {
        self.signer
            .writes
            .tip(&self.repo, "heads/main")
            .unwrap()
            .expect("a block")
            .block_id
    }
}

#[test]
fn a_seal_by_the_old_key_after_a_default_rotation_is_reported_with_its_block_and_earlier_seals_are_not()
 {
    let Some(w) = world("late-seal") else { return };
    // A change sealed by the first keys before anything is stolen or rotated: history the old key really made.
    w.seal_with_current_keys("one\n");
    let loot = dir(Path::new("/dev/shm"), "late-loot");
    let stolen = w.steal_seeds(&loot.0);
    let first = w.signer.key_status(&w.wiki).unwrap();
    // Never rotated: nothing superseded, nothing to report.
    assert!(w.signer.superseded_keys(&w.wiki).unwrap().is_empty());
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);

    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    // The rotation recorded where the old key stopped: one view, and the key is still trusted.
    let superseded = w.signer.superseded_keys(&w.wiki).unwrap();
    assert_eq!(superseded.len(), 1);
    assert_eq!(superseded.first().unwrap().generation, 1);
    assert_eq!(
        superseded.first().unwrap().maintainer_key_id,
        first.maintainer_key_id
    );
    assert!(!superseded.first().unwrap().retired);
    assert_eq!(superseded.first().unwrap().views_recorded, 1);
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);

    // The service seals with the new keys: nothing is reported for those.
    w.seal_with_current_keys("two\n");
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);

    // A thief with the old seed seals: reported, with the block and the key.
    assert_eq!(w.seal_with_stolen(&loot.0, &stolen), None);
    let forged = w.tip_block();
    let late = w.signer.seals_by_superseded_keys(&w.repo).unwrap();
    assert_eq!(
        late,
        vec![LateSeal {
            generation: 1,
            maintainer_key_id: first.maintainer_key_id.clone(),
            block_id: forged.clone(),
        }]
    );
    assert!(late.first().unwrap().to_string().contains(&forged));
    // The repository still verifies (that is the cost of keeping the key) and the report does not change it.
    assert!(w.verify().0);
    // The service goes on sealing with its new keys; the report stays exactly the one block.
    w.seal_with_current_keys("three\n");
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), late);
}

#[test]
fn a_second_rotation_does_not_make_what_the_first_keys_sealed_in_between_late() {
    let Some(w) = world("late-twice") else { return };
    let loot = dir(Path::new("/dev/shm"), "late-twice-loot");
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    // The second pair seals one change, is stolen, and is then rotated away too.
    w.seal_with_current_keys("by the second pair\n");
    let stolen_second = w.steal_seeds(&loot.0);
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    assert_eq!(w.signer.superseded_keys(&w.wiki).unwrap().len(), 2);
    // What the second pair sealed before its replacement is history up to its recorded point: not late.
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);
    // After it, the second pair's key seals: late, and attributed to generation 2 only.
    assert_eq!(w.seal_with_stolen(&loot.0, &stolen_second), None);
    let late = w.signer.seals_by_superseded_keys(&w.repo).unwrap();
    assert_eq!(late.len(), 1);
    assert_eq!(late.first().unwrap().generation, 2);
    assert_eq!(late.first().unwrap().block_id, w.tip_block());
}

/// Rotate with a retirement and check the record, as every prikk shows it; the late-seal check afterwards is the
/// subject of the two tests below (one per side of PK-39).
fn rotate_retiring(w: &World) {
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .unwrap();
    let superseded = w.signer.superseded_keys(&w.wiki).unwrap();
    assert_eq!(superseded.len(), 1);
    assert!(
        superseded.first().unwrap().retired,
        "the record says the key was retired"
    );
    assert_eq!(superseded.first().unwrap().views_recorded, 1);
    // The sealed block, its ref state and its ref update: what `verify` named just after the removal (P2′).
    assert_eq!(superseded.first().unwrap().findings_recorded, 3);
}

#[test]
fn a_retirement_records_the_point_too_and_marks_the_key_retired() {
    // After a retirement prikk cannot verify the old history (ledger PK-34). Up to 0.56.0 it also printed no list of
    // who sealed what then (ledger PK-39), so the check could not run: it said so and never answered "nothing found"
    // from nothing. (The 0.57.0 side is `on_0_57_0_a_retirement_...` below.)
    let Some(w) = world_floor("late-retire") else {
        return;
    };
    rotate_retiring(&w);
    let r = w.signer.late_seal_check(&w.repo);
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("publication-trust")),
        "{r:?}"
    );
}

#[test]
fn on_0_57_0_a_retirement_records_the_point_too_and_the_late_seal_check_runs_and_sees_the_removed_key()
 {
    // 0.57.0 reports who sealed which block as recorded, failing verification or not, so the check runs, finds
    // nothing late (the retired key sealed only before its replacement) and sees the removed key.
    let Some(w) = for_retirement(world_057("late-retire-057")) else {
        return;
    };
    rotate_retiring(&w);
    assert_eq!(
        w.signer.late_seal_check(&w.repo),
        Ok(LateSealCheck {
            late: vec![],
            sees_untrusted_keys: true
        })
    );
}

#[test]
fn on_0_57_0_a_block_prikk_cannot_read_makes_the_late_seal_check_unavailable_and_never_clean() {
    // Measured on the published 0.57.0 (m3-measurements, section 8): with a block container that cannot be read,
    // `block_seals` is empty while every stage is `evaluated`, and the verdict fails on `item-failure`. A check that
    // read that list would say "no late seals" (and `sees_untrusted_keys: true`) of a repository it could not read.
    let Some(w) = world_057("late-unreadable-057") else {
        return;
    };
    w.seal_with_current_keys("one\n");
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    w.seal_with_current_keys("two\n");
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);
    std::fs::write(
        w.repo.join(".prikk/containers/block/a.container"),
        b"garbage",
    )
    .unwrap();
    let r = w.signer.late_seal_check(&w.repo);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why)) if why.contains("may be incomplete")),
        "{r:?}"
    );
}

#[test]
fn a_block_prikk_cannot_read_is_refused_by_the_late_seal_check_and_never_clean() {
    // The floor's side of the test below: before 0.57.0 prikk lists no `block_seals`, and a repository with a block it
    // cannot read fails verification, which the check refuses on; it never answers "no late seals".
    let Some(w) = world_floor("late-unreadable") else {
        return;
    };
    w.seal_with_current_keys("one\n");
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    w.seal_with_current_keys("two\n");
    std::fs::write(
        w.repo.join(".prikk/containers/block/a.container"),
        b"garbage",
    )
    .unwrap();
    let r = w.signer.late_seal_check(&w.repo);
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("failed object")),
        "{r:?}"
    );
}

#[test]
fn a_retirement_recorded_without_findings_excuses_nothing() {
    // P2′: a record from before the set was kept (format 2 opens as a retired key with no findings) excuses nothing,
    // even when the failure is, in fact, that key's.
    let Some(w) = for_retirement(world("retire-old-format")) else {
        return;
    };
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .unwrap();
    assert!(
        matches!(w.signer.retirement_explains(&w.repo, &w.wiki), Ok(Some(_))),
        "the same failure is excused by the record that holds it"
    );
    let mut meta = w.signer.store.status(&w.wiki).unwrap();
    meta.superseded.last_mut().unwrap().excused = Excused::default();
    let seeds = crate::key_store::Seeds::new(
        format!("{}\n", "1".repeat(64)).as_bytes(),
        format!("{}\n", "2".repeat(64)).as_bytes(),
    )
    .unwrap();
    w.signer.store.replace(&meta, &seeds).unwrap();
    assert_eq!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(None),
        "a retirement with no recorded findings excuses nothing"
    );
}

#[test]
fn a_verdict_and_a_text_that_disagree_conclude_nothing() {
    // P14: the verdict (JSON) and the findings (text) are one look at `verify`. A prikk whose text says "verifies"
    // where its verdict says "fails" is not read from: nothing is concluded and nothing is excused.
    let Some(w) = for_retirement(world("retire-disagree")) else {
        return;
    };
    w.signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .unwrap();
    let standin = w._tmp.0.join("prikk-disagrees");
    inklkunn_prikk::test_support::write_stand_in(
        &standin,
        &format!(
            "#!/bin/sh\nif [ \"$1\" = verify ] && [ $# -eq 1 ]; then {} verify; exit 0; fi\nexec {} \"$@\"\n",
            w.prikk.display(),
            w.prikk.display()
        ),
    );
    let signer = w.signer_with_prikk(&standin);
    let r = signer.retirement_explains(&w.repo, &w.wiki);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why)) if why.contains("same answer")),
        "{r:?}"
    );
    // The same prikk without the disguise: excused.
    assert!(matches!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(Some(_))
    ));
}

#[test]
fn the_text_of_prikks_verify_is_read_strictly() {
    let block = "ab".repeat(32);
    let text = format!(
        "verified repository: /x\nsealed blocks: 2\nsealed-block {block}: inklkunn-w-maintainer-2-0a1b2c3d\n\
         sealed-block {}: \nsealed-block {block}x: key\nsealed-block {block}: bad key\nsealed-block short: k\n\
         sealed-blocks: {block}: k\n",
        "cd".repeat(32)
    );
    assert_eq!(
        crate::writes::parse_sealed_blocks(&text),
        vec![
            (block.clone(), "inklkunn-w-maintainer-2-0a1b2c3d".to_owned()),
            ("cd".repeat(32), String::new()),
        ]
    );
}

use crate::signer::retirement::{RetirementAbandoned, RetirementFinished};

// ---- a retirement never strands a wiki (handoff 004, Q1; Q3, Q4, Q7)

impl World {
    /// A `prikk` that does the real thing and misbehaves on cue, by the files named in the returned directory:
    /// `remove-fails` (the removal of a key from trust fails), `lock-the-key-store` (the key directory stops being
    /// writable once a key was removed), and, once a key was removed, `verify-dies` (it cannot run), `disagree` (its
    /// text says the repository verifies where its verdict says it fails), `count-differs` (the text counts more
    /// records than before); at any time `count-missing` (the text prints no count), `duplicate-block` (the text lists
    /// the first block twice, with another signer), `hide-signers` (the text lists no `sealed-block` line), `extra-finding` (the text names a finding of another condition) and `halted` (the verdict is that of a run that stopped early);
    /// and, for what abandoning does to the trust list: `list-dies-after-add` (the list cannot be read once a key was
    /// added, **after** the one read that `trust_maintainer` makes of it to check the adoption, N-17),`add-fails` (adding a key fails), `add-noop` (adding a key
    /// says it worked and adds nothing), `list-dies` (the trust list cannot be read), `list-closed` (the list is
    /// refused in the very words prikk 0.61.0 and later use for a format-9 repository whose current branch is closed,
    /// whatever prikk this is: W-3), `check-finds-none` (`check` answers *not adopted* for every id, as over a trust store
    /// that reads as empty) and `swap-public` (the list prints the public key named in the file, `<from> <to>`,
    /// as another one).
    fn faulty(&self) -> (PathBuf, Signer) {
        let ctl = self._tmp.0.join("ctl");
        std::fs::create_dir_all(&ctl).unwrap();
        let script = format!(
            r#"#!/bin/sh
CTL="{ctl}"
REAL="{real}"
if [ "$1 $2 $3" = "trust maintainer add" ]; then
  if [ -e "$CTL/list-dies-after-add" ]; then "$REAL" "$@"; rc=$?; touch "$CTL/added"; exit $rc; fi
  if [ -e "$CTL/add-fails" ]; then echo 'error: precondition not met: injected' >&2; exit 1; fi
  if [ -e "$CTL/add-noop" ]; then exit 0; fi
fi
if [ "$1 $2 $3" = "trust maintainer check" ] && [ -e "$CTL/check-finds-none" ]; then
  printf '{{"schema_version":"trust-check-v1","key_id":"%s","trusted":false,"public_key":null}}\n' "$5"; exit 1
fi
if [ "$1 $2 $3" = "trust maintainer list" ]; then
  if [ -e "$CTL/list-dies" ]; then echo 'error: injected' >&2; exit 2; fi
  if [ -e "$CTL/list-closed" ]; then echo 'error: precondition not met: .prikk/current-branch names heads/main, which is closed; run `prikk branch switch heads/<name>` to a branch that exists and is open, or `prikk branch create` it' >&2; exit 1; fi
  if [ -e "$CTL/added" ] && [ -e "$CTL/list-dies-after-add" ]; then
    if [ -e "$CTL/readback" ]; then echo 'error: injected' >&2; exit 2; fi
    touch "$CTL/readback"
  fi
  if [ -e "$CTL/swap-public" ]; then read FROM TO < "$CTL/swap-public"; "$REAL" "$@" | sed "s/$FROM/$TO/g"; exit 0; fi
fi
if [ "$1 $2 $3" = "trust maintainer remove" ]; then
  if [ -e "$CTL/remove-fails" ]; then echo 'error: precondition not met: injected' >&2; exit 1; fi
  "$REAL" "$@"; rc=$?
  touch "$CTL/removed"
  if [ -e "$CTL/lock-the-key-store" ]; then chmod 500 "{keys}"; fi
  exit $rc
fi
if [ "$1" = verify ]; then
  if [ -e "$CTL/removed" ] && [ -e "$CTL/verify-dies" ]; then echo 'error: injected' >&2; exit 2; fi
  if [ $# -eq 1 ]; then
    out=$("$REAL" verify 2>/dev/null); rc=$?
    if [ -e "$CTL/removed" ] && [ -e "$CTL/disagree" ]; then echo 'verified repository: x'; exit 0; fi
    if [ -e "$CTL/removed" ] && [ -e "$CTL/count-missing-after" ]; then printf '%s\n' "$out" | grep -v '^checked publication trust records:'; exit $rc; fi
    if [ -e "$CTL/removed" ] && [ -e "$CTL/count-differs" ]; then
      printf '%s\n' "$out" | sed 's/^checked publication trust records: .*/checked publication trust records: 99/'; exit $rc
    fi
    if [ -e "$CTL/count-missing" ]; then printf '%s\n' "$out" | grep -v '^checked publication trust records:'; exit $rc; fi
    if [ -e "$CTL/duplicate-block" ]; then
      printf '%s\n' "$out"
      first=$(printf '%s\n' "$out" | grep '^sealed-block ' | head -1); b=${{first#sealed-block }}; b=${{b%%:*}}
      echo "sealed-block $b: someone-else"; exit $rc
    fi
    if [ -e "$CTL/hide-signers" ]; then printf '%s\n' "$out" | grep -v '^sealed-block '; exit $rc; fi
    if [ -e "$CTL/extra-finding" ]; then
      printf '%s\n' "$out"; echo 'ref-publication [PRIKK-VERIFY-INJECTED]: appeared between the two runs'; exit $rc
    fi
    printf '%s\n' "$out"; exit $rc
  fi
  if [ -e "$CTL/halted" ]; then "$REAL" "$@" | sed '0,/"evaluated"/s//"halted"/'; exit 0; fi
fi
exec "$REAL" "$@"
"#,
            ctl = ctl.display(),
            real = self.prikk.display(),
            keys = self.key_dir.display()
        );
        let path = self._tmp.0.join("prikk-faulty");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        (ctl, self.signer_with_prikk(&path))
    }

    fn retire(&self, signer: &Signer) -> Rotation {
        signer
            .rotate_keys(
                &crate::KeyAuthority::for_tests(),
                &self.repo,
                OldKey::Retire,
            )
            .expect("the rotation happened")
    }

    fn finish(&self, signer: &Signer) -> Result<RetirementFinished, SignerError> {
        signer.finish_retirement(&crate::KeyAuthority::for_tests(), &self.repo)
    }

    /// The key record's plain facts.
    fn facts(&self) -> crate::key_store::Meta {
        self.signer.store.status(&self.wiki).unwrap()
    }

    /// The wiki is as a retirement that ended without its record leaves it: the key is out of trust, nothing is
    /// excused, the record holds the state to finish from, and `rotation` says so and names the command.
    fn assert_unfinished(&self, rotation: &Rotation) {
        assert!(
            matches!(&rotation.old_key, OldKeyOutcome::RetiredUnrecorded(why)
                if why.contains(&finish_retirement_command(&self.wiki))),
            "{rotation:?}"
        );
        assert!(!self.verify().0, "the key is out of the trust store");
        let facts = self.facts();
        let retiring = facts.retiring.as_ref().expect("the state to finish from");
        assert_eq!(
            retiring.maintainer_key_id,
            rotation.previous_maintainer_key_id
        );
        let newest = facts.superseded.last().unwrap();
        assert!(!newest.retired && newest.excused.is_empty());
        assert_eq!(
            self.signer.retirement_explains(&self.repo, &self.wiki),
            Ok(None),
            "nothing is excused"
        );
        assert_eq!(
            self.signer.unfinished_retirement(&self.wiki).unwrap(),
            Some(rotation.previous_maintainer_key_id.clone())
        );
    }

    /// The finished retirement: three findings (the block, its ref state and its ref update), recorded, the state
    /// cleared, and the failure is excused.
    fn assert_finished(&self, done: &RetirementFinished, rotation: &Rotation) {
        assert_eq!(done.maintainer_key_id, rotation.previous_maintainer_key_id);
        assert_eq!(done.findings_recorded, 3);
        let facts = self.facts();
        assert!(facts.retiring.is_none());
        let newest = facts.superseded.last().unwrap();
        assert!(newest.retired);
        assert_eq!(newest.excused.len(), 3);
        assert_eq!(self.signer.unfinished_retirement(&self.wiki).unwrap(), None);
        assert!(
            matches!(
                self.signer.retirement_explains(&self.repo, &self.wiki),
                Ok(Some(_))
            ),
            "the failure is the retirement's, and is excused"
        );
        // ... and a rotation is possible again.
        assert!(
            self.signer
                .rotate_keys(&crate::KeyAuthority::for_tests(), &self.repo, OldKey::Keep)
                .is_ok()
        );
    }
}

/// A test's lower limit for the findings a retirement may record, put back when the test is over.
struct RecordLimit;

impl RecordLimit {
    fn set(n: usize) -> Self {
        super::super::retirement::RECORD_LIMIT.with(|c| c.set(Some(n)));
        RecordLimit
    }
}

impl Drop for RecordLimit {
    fn drop(&mut self) {
        super::super::retirement::RECORD_LIMIT.with(|c| c.set(None));
    }
}

#[test]
fn each_way_a_retirement_can_end_without_its_record_ends_in_a_state_finish_retirement_finishes() {
    // (the control file, what it does to the retirement). In each the key IS removed from trust.
    let ways = [
        "verify-dies",
        "disagree",
        "count-differs",
        "count-missing-after",
        "lock-the-key-store",
        "record-limit",
    ];
    for way in ways {
        let Some(w) = for_retirement(world(&format!("q1-{way}"))) else {
            return;
        };
        let (ctl, signer) = w.faulty();
        let limit = (way == "record-limit").then(|| RecordLimit::set(2));
        if way != "record-limit" {
            std::fs::write(ctl.join(way), "").unwrap();
        }
        let rotation = w.retire(&signer);
        drop(limit);
        w.assert_unfinished(&rotation);
        // The cause goes away (the key directory is writable again; the limit and the faults are not in force), and
        // the operation finishes the record from the state the retirement kept.
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&w.key_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let done = w.finish(&w.signer).unwrap_or_else(|e| panic!("{way}: {e}"));
        w.assert_finished(&done, &rotation);
    }
}

#[test]
fn finishing_is_refused_while_the_cause_is_still_there_and_changes_nothing() {
    let Some(w) = for_retirement(world("q1-still-faulty")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    let before = w.facts();
    // The same prikk, still failing: refused, with the reason, and the state is untouched.
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("cannot be finished") && why.contains("could not be run")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    // A text and a verdict that disagree, and a count that changed, are refused the same way.
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    for (flag, said) in [("disagree", "same answer"), ("count-differs", "published")] {
        std::fs::write(ctl.join(flag), "").unwrap();
        let r = w.finish(&signer);
        assert!(
            matches!(&r, Err(SignerError::Refused(why)) if why.contains(said)),
            "{flag}: {r:?}"
        );
        assert_eq!(w.facts(), before, "{flag}");
        std::fs::remove_file(ctl.join(flag)).unwrap();
    }
    // With nothing in the way it is finished, by the very same signer.
    let done = w.finish(&signer).unwrap();
    w.assert_finished(&done, &rotation);
}

#[test]
fn a_write_after_the_failure_makes_finish_retirement_refuse_and_says_why() {
    let Some(w) = for_retirement(world("q1-written-since")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    // A change is sealed meanwhile (with the new keys): nothing is excused, so it is sealed and cannot be confirmed.
    w.seal_with_current_keys("written while the retirement is unfinished\n");
    let before = w.facts();
    let r = w.finish(&w.signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("written") && why.contains("has changed") && why.contains("nothing was changed")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before, "nothing was changed");
    assert!(w.facts().retiring.is_some());
    // The wiki's own answers name the way out, whatever the next step turns out to be.
    assert!(
        w.signer
            .unfinished_retirement_note(&w.wiki)
            .unwrap()
            .contains(&finish_retirement_command(&w.wiki))
    );
}

#[test]
fn nothing_else_is_done_to_the_keys_while_a_retirement_is_unfinished() {
    let Some(w) = for_retirement(world("q1-no-rotation")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    let before = w.facts();
    for old in [OldKey::Keep, OldKey::Retire] {
        let r = w
            .signer
            .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, old);
        assert!(
            matches!(&r, Err(SignerError::Refused(why)) if why.contains(&finish_retirement_command(&w.wiki))),
            "{old:?}: {r:?}"
        );
        assert_eq!(w.facts(), before);
    }
    // And with nothing unfinished there is nothing to finish.
    let Some(other) = for_retirement(world("q1-nothing-to-finish")) else {
        return;
    };
    let r = other.finish(&other.signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("no key retirement")),
        "{r:?}"
    );
}

#[test]
fn a_removal_that_failed_keeps_the_state_and_finishing_does_the_removal_itself() {
    // W2: the key is still trusted (the removal failed, as a kill before the untrust leaves it). `finish-retirement`
    // takes a fresh look, removes the key itself and records what the removal made fail; nothing tells the operator
    // to run prikk by hand.
    let Some(w) = for_retirement(world("w2-remove-fails")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    let OldKeyOutcome::RetireFailed(said) = &rotation.old_key else {
        panic!("{rotation:?}");
    };
    assert!(w.verify().0, "the key is still trusted");
    assert!(w.facts().retiring.is_some());
    assert!(!said.contains("prikk trust maintainer"), "{said}");
    // While the removal keeps failing, finishing says so, keeps the state, and names both ways out.
    let before = w.facts();
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("removing the key") && why.contains(&finish_retirement_command(&w.wiki))
                && why.contains(&abandon_retirement_command(&w.wiki))
                && !why.contains("prikk trust maintainer")),
        "{r:?}"
    );
    assert!(w.verify().0, "the key is still trusted");
    // The state was taken again (it is the same repository, so it is the same state).
    assert_eq!(w.facts().retiring, before.retiring);
    // Once the removal can be done, the command does it, and records the rest.
    std::fs::remove_file(ctl.join("remove-fails")).unwrap();
    let done = w.finish(&signer).unwrap();
    assert!(done.removed_now);
    w.assert_finished(&done, &rotation);
    assert!(
        !w.verify().0,
        "the key was removed from the trust store by the command"
    );
}

#[test]
fn finishing_with_the_key_still_trusted_retakes_the_look_and_does_not_need_the_views_unchanged() {
    // W2: with the key still trusted the state is written again from a fresh `verify`, so a block written since (here
    // with the new keys, outside the signer's acceptance) does not stop the finish, and is not the old key's.
    let Some(w) = for_retirement(world("w2-fresh")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    let stale = w.facts().retiring.unwrap();
    w.seal_with_current_keys("written while the retirement was unfinished\n");
    // The removal still fails: the command refuses, and what it leaves in the key record is the state taken again from
    // the look it took now (a kill here must leave something `finish-retirement` can go on from), not the stale one.
    let r = w.finish(&signer);
    assert!(matches!(&r, Err(SignerError::Refused(_))), "{r:?}");
    let renewed = w.facts().retiring.unwrap();
    assert_ne!(renewed.views, stale.views, "the views are those of now");
    assert_ne!(
        renewed.checked_records, stale.checked_records,
        "the count is the one of now"
    );
    assert_eq!(renewed.views, w.signer.current_tips(&w.repo).unwrap());
    std::fs::remove_file(ctl.join("remove-fails")).unwrap();
    let done = w.finish(&signer).unwrap();
    assert!(done.removed_now);
    assert_eq!(
        done.findings_recorded, 3,
        "the old key's block, ref state and ref update"
    );
    w.assert_finished(&done, &rotation);
    // The retirement was begun again from the look taken now: its counts are not the stale state's.
    assert!(
        stale.views != w.signer.current_tips(&w.repo).unwrap(),
        "the views moved since the stale state"
    );
}

#[test]
fn finishing_with_the_key_still_trusted_needs_a_repository_that_verifies_and_changes_nothing_if_it_does_not()
 {
    // W2: the fresh look must pass, as `rotate` requires. A `verify` that does not run to the end is not a repository
    // known to verify: the key stays trusted, the state stays, and the refusal names both ways out.
    let Some(w) = for_retirement(world("w2-must-pass")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    std::fs::remove_file(ctl.join("remove-fails")).unwrap();
    std::fs::write(ctl.join("halted"), "").unwrap();
    let before = w.facts();
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::NeedsRecovery(why))
            if why.contains("did not run to the end") && why.contains("still trusted")
                && why.contains(&finish_retirement_command(&w.wiki))
                && why.contains(&abandon_retirement_command(&w.wiki))),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    // X3: the refusal does not tell anyone to retire the key afterwards (a rotation is refused meanwhile).
    assert!(
        matches!(&r, Err(SignerError::NeedsRecovery(why))
            if !why.contains("afterwards") && !why.contains("retire the key")),
        "{r:?}"
    );
    assert!(w.verify().0, "the key was not removed");
    std::fs::remove_file(ctl.join("halted")).unwrap();
    let done = w.finish(&signer).unwrap();
    w.assert_finished(&done, &rotation);
}

#[test]
fn a_retirement_begun_with_the_whole_list_is_finished_where_prikk_then_refuses_the_list() {
    // W-3, W5: the retirement began while the list read (a key adopted by hand is in the kept list); the current branch
    // is closed in the window, and prikk refuses the list. Finishing compares the keys the key record knows, which are
    // all that can be seen then, and is not refused for the one it cannot see. A key of the record that is missing is
    // still refused.
    for missing in [false, true] {
        let Some(w) = for_retirement(world(&format!("w3-w5-{missing}"))) else {
            return;
        };
        w.adopt_other_key("second-maintainer");
        let (ctl, signer) = w.faulty();
        if missing {
            // An older key the record knows stays trusted, so that the keys asked about do not all come back unadopted
            // (which is refused before anything is compared, X-1).
            signer
                .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
                .unwrap();
            // The key about to be retired has sealed something, so its removal shows.
            w.seal_with_current_keys("sealed by the second key\n");
        }
        std::fs::write(ctl.join("verify-dies"), "").unwrap();
        let rotation = w.retire(&signer);
        w.assert_unfinished(&rotation);
        std::fs::remove_file(ctl.join("verify-dies")).unwrap();
        std::fs::write(ctl.join("list-closed"), "").unwrap();
        if missing {
            // The current key, removed by hand: the repository no longer trusts what the record says it does.
            let current = w.facts().maintainer_key_id;
            let o = w.prikk(&["trust", "maintainer", "remove", "--key-id", &current]);
            assert!(o.status.success());
        }
        let r = w.finish(&signer);
        if missing {
            assert!(
                matches!(&r, Err(SignerError::Refused(why))
                    if why.contains("outside inklkunn") && why.contains(crate::NARROWED_SENTENCE)),
                "{r:?}"
            );
        } else {
            let done = r.unwrap();
            assert_eq!(done.narrowed, Some(Narrowing::ThisRun), "{done:?}");
            w.assert_finished(&done, &rotation);
        }
    }
}

#[test]
fn a_retirement_begun_over_the_known_keys_is_finished_over_them_though_the_list_now_reads() {
    // Y-1 (X-2's story): a key adopted outside inklkunn long ago is not seen where the retirement begins (prikk would
    // not list), the retirement stops unfinished, and the list reads again. Finishing compares the keys the record
    // knows, says so, and claims no change the begin could not have seen: not for that key, and not for one adopted
    // since. **What it says is the begin's fact** (Z-1): this run listed the store, and says nothing of a closed branch,
    // whether the finish passes or is refused for another cause.
    for since in [false, true] {
        let Some(w) = for_retirement(world(&format!("y1-foreign-{since}"))) else {
            return;
        };
        w.adopt_other_key("long-ago-maintainer");
        let (ctl, signer) = w.faulty();
        std::fs::write(ctl.join("list-closed"), "").unwrap();
        std::fs::write(ctl.join("verify-dies"), "").unwrap();
        let rotation = w.retire(&signer);
        w.assert_unfinished(&rotation);
        assert_eq!(rotation.narrowed, Some(Narrowing::ThisRun), "{rotation:?}");
        let state = w.facts().retiring.unwrap();
        assert!(state.known_keys_only);
        assert!(
            !state
                .trusted_maintainers
                .contains(&"long-ago-maintainer".to_owned()),
            "{state:?}"
        );
        std::fs::remove_file(ctl.join("verify-dies")).unwrap();
        std::fs::remove_file(ctl.join("list-closed")).unwrap();
        if since {
            w.adopt_other_key("since-maintainer");
        }
        // A finish that cannot be made for another cause says what was compared, and claims no change of the keys.
        std::fs::write(ctl.join("count-missing-after"), "").unwrap();
        let r = w.finish(&signer);
        assert!(
            matches!(&r, Err(SignerError::Refused(why))
                if why.contains(crate::NARROWED_AT_BEGIN_SENTENCE)
                    && !why.contains("the current branch is closed")
                    && !why.contains("outside inklkunn")),
            "{r:?}"
        );
        std::fs::remove_file(ctl.join("count-missing-after")).unwrap();
        let done = w.finish(&signer).unwrap();
        assert_eq!(done.narrowed, Some(Narrowing::TheBegin), "{done:?}");
        w.assert_finished(&done, &rotation);
    }
}

#[test]
fn a_known_key_removed_since_a_narrowed_begin_is_still_a_change() {
    // Y-1: over the keys the record knows both looks are whole, so a difference there is a real one.
    let Some(w) = for_retirement(world("y1-known-removed")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    std::fs::remove_file(ctl.join("list-closed")).unwrap();
    // Another key stays in trust (prikk refuses to remove the last), and then the current key goes, by hand.
    w.adopt_other_key("other-maintainer");
    let current = w.facts().maintainer_key_id;
    let o = w.prikk(&["trust", "maintainer", "remove", "--key-id", &current]);
    assert!(o.status.success());
    let before = w.facts();
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("outside inklkunn") && why.contains(crate::NARROWED_AT_BEGIN_SENTENCE)
                && !why.contains("the current branch is closed")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
}

#[test]
fn a_retirement_begun_again_is_marked_by_its_own_look_and_abandoning_clears_it() {
    // Y-1 with W2: with the key still trusted, `finish-retirement` writes the state anew; it is `known_keys_only`
    // exactly when that look was, whatever the one before it was. `abandon-retirement` leaves nothing of it.
    for narrow_first in [true, false] {
        let Some(w) = for_retirement(world(&format!("y1-again-{narrow_first}"))) else {
            return;
        };
        let (ctl, signer) = w.faulty();
        let closed = ctl.join("list-closed");
        let set = |narrow: bool| {
            if narrow {
                std::fs::write(&closed, "").unwrap();
            } else {
                let _ = std::fs::remove_file(&closed);
            }
        };
        set(narrow_first);
        std::fs::write(ctl.join("remove-fails"), "").unwrap();
        let rotation = w.retire(&signer);
        assert_eq!(
            rotation.narrowed,
            narrow_first.then_some(Narrowing::ThisRun)
        );
        assert_eq!(
            w.facts().retiring.unwrap().known_keys_only,
            narrow_first,
            "begun"
        );
        set(!narrow_first);
        let r = w.finish(&signer);
        assert!(matches!(&r, Err(SignerError::Refused(_))), "{r:?}");
        assert_eq!(
            w.facts().retiring.unwrap().known_keys_only,
            !narrow_first,
            "begun again"
        );
        // Given up, the state is gone with its mark.
        let done = w.abandon(&signer).unwrap();
        assert!(!done.restored);
        assert!(w.facts().retiring.is_none());
    }
    // Begun narrowed and begun again where the list reads: nothing is narrowed any more.
    let Some(w) = for_retirement(world("y1-again-whole")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    std::fs::remove_file(ctl.join("list-closed")).unwrap();
    std::fs::remove_file(ctl.join("remove-fails")).unwrap();
    let done = w.finish(&signer).unwrap();
    assert!(done.removed_now && done.narrowed.is_none(), "{done:?}");
    w.assert_finished(&done, &rotation);
}

#[test]
fn the_trusted_keys_must_be_the_ones_the_retirement_began_with_less_the_retired_key() {
    // W5: a maintainer key added or removed outside inklkunn while the retirement is unfinished would have its blocks,
    // ref states and ref updates recorded under this retirement. Finishing requires the trust list to be exactly the
    // kept list without the retired key; otherwise it refuses, changes nothing, and names `abandon-retirement`.
    for removed in [false, true] {
        let Some(w) = for_retirement(world(&format!("w5-trust-list-{removed}"))) else {
            return;
        };
        // A second key, adopted by hand before the retirement is begun (so it is in the kept list).
        w.adopt_other_key("second-maintainer");
        let (ctl, signer) = w.faulty();
        std::fs::write(ctl.join("verify-dies"), "").unwrap();
        let rotation = w.retire(&signer);
        w.assert_unfinished(&rotation);
        let kept = w.facts().retiring.unwrap().trusted_maintainers;
        assert!(kept.contains(&"second-maintainer".to_owned()), "{kept:?}");
        std::fs::remove_file(ctl.join("verify-dies")).unwrap();
        if removed {
            // ... and then removed by hand in the window.
            let o = w.prikk(&[
                "trust",
                "maintainer",
                "remove",
                "--key-id",
                "second-maintainer",
            ]);
            assert!(o.status.success());
        } else {
            w.adopt_other_key("stranger-maintainer");
        }
        let before = w.facts();
        let r = w.finish(&signer);
        assert!(
            matches!(&r, Err(SignerError::Refused(why))
                if why.contains("trusted maintainer keys")
                    && why.contains("outside inklkunn")
                    && why.contains(&abandon_retirement_command(&w.wiki))
                    && why.contains("nothing was changed")),
            "removed={removed}: {r:?}"
        );
        assert_eq!(w.facts(), before, "removed={removed}");
        // The way out the refusal names works: the old key is trusted again, the state is gone.
        let done = w.abandon(&signer).unwrap();
        assert!(done.restored);
        assert!(w.facts().retiring.is_none());
        assert!(w.verify().0, "the history verifies again");
    }
}

// ---- giving a retirement up (handoff 004, W3)

impl World {
    fn abandon(&self, signer: &Signer) -> Result<RetirementAbandoned, SignerError> {
        self.abandon_with(signer, &inklkunn_store::MemoryAudit::new())
    }

    /// Abandon, with this audit trail to ask whether the key's retirement was finished (X2).
    fn abandon_with(
        &self,
        signer: &Signer,
        trail: &dyn inklkunn_store::AuditLog,
    ) -> Result<RetirementAbandoned, SignerError> {
        signer.abandon_retirement(&crate::KeyAuthority::for_tests(), &self.repo, trail)
    }

    /// A key adopted in the repository by hand, as a stranger's (or another operator's) would be: its id and
    /// nothing else of it is kept. Returns its public key.
    fn adopt_other_key(&self, id: &str) -> String {
        let seed = self._tmp.0.join(format!("{id}.seed"));
        let made = Command::new(&self.prikk)
            .args(["key", "generate", "--out"])
            .arg(&seed)
            .current_dir(&self.repo)
            .output()
            .unwrap();
        assert!(made.status.success());
        let public = Command::new(&self.prikk)
            .args(["key", "public", "--seed-file"])
            .arg(&seed)
            .current_dir(&self.repo)
            .output()
            .unwrap();
        let public = String::from_utf8(public.stdout)
            .unwrap()
            .lines()
            .find_map(|l| l.strip_prefix("public key: "))
            .unwrap()
            .trim()
            .to_owned();
        let added = self.prikk(&[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            id,
            "--public-key",
            &public,
        ]);
        assert!(added.status.success());
        public
    }

    /// The maintainer key ids the repository trusts, sorted (the keys the key record knows, where prikk refuses the list
    /// because the current branch is closed: W-3).
    fn trusted_ids(&self) -> Vec<String> {
        self.trusted_ids_by(&self.signer)
    }

    /// As [`World::trusted_ids`], read through `signer`.
    fn trusted_ids_by(&self, signer: &Signer) -> Vec<String> {
        let mut ids = signer.trusted_maintainer_ids(&self.repo).unwrap();
        ids.sort();
        ids
    }
}

#[test]
fn giving_up_a_retirement_whose_key_is_still_trusted_clears_the_state_and_the_rotation_stands() {
    let Some(w) = for_retirement(world("w3-still-trusted")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    assert!(matches!(&rotation.old_key, OldKeyOutcome::RetireFailed(_)));
    let trusted = w.trusted_ids();
    let generation = w.facts().generation;
    let done = w.abandon(&signer).unwrap();
    assert_eq!(done.maintainer_key_id, rotation.previous_maintainer_key_id);
    assert!(!done.restored, "it had never left the trust store");
    let facts = w.facts();
    assert!(facts.retiring.is_none());
    assert_eq!(facts.generation, generation, "the rotation stands");
    let newest = facts.superseded.last().unwrap();
    assert!(
        !newest.retired && newest.excused.is_empty(),
        "as a rotation that kept the old key"
    );
    assert_eq!(w.trusted_ids(), trusted, "the trust list is as it was");
    assert!(w.verify().0);
    assert_eq!(w.signer.unfinished_retirement(&w.wiki).unwrap(), None);
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
    // Nothing is waiting any more.
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("no key retirement")),
        "{r:?}"
    );
}

#[test]
fn giving_up_a_retirement_whose_key_was_removed_adopts_it_again_under_its_own_id_and_key() {
    for way in ["verify-dies", "count-differs"] {
        let Some(w) = for_retirement(world(&format!("w3-removed-{way}"))) else {
            return;
        };
        let old_public = w
            .signer
            .writes
            .trusted_maintainers(&w.repo)
            .unwrap()
            .into_iter()
            .find(|k| k.key_id == w.facts().maintainer_key_id)
            .unwrap()
            .public_key;
        let (ctl, signer) = w.faulty();
        std::fs::write(ctl.join(way), "").unwrap();
        let rotation = w.retire(&signer);
        w.assert_unfinished(&rotation);
        assert!(!w.verify().0, "{way}: the key is out of the trust store");
        let old = rotation.previous_maintainer_key_id.clone();
        assert!(!w.trusted_ids().contains(&old));
        let state = w.facts().retiring.unwrap();
        assert_eq!(
            state.maintainer_public_key, old_public,
            "the public key of the old key was kept"
        );
        let done = w.abandon(&w.signer).unwrap();
        assert!(done.restored, "{way}");
        assert_eq!(done.maintainer_key_id, old);
        assert!(w.trusted_ids().contains(&old));
        let again = w
            .signer
            .writes
            .trusted_maintainers(&w.repo)
            .unwrap()
            .into_iter()
            .find(|k| k.key_id == old)
            .unwrap();
        assert_eq!(
            again.public_key, old_public,
            "{way}: adopted with the public key it had"
        );
        assert!(w.facts().retiring.is_none());
        assert!(
            w.verify().0,
            "{way}: what the old key sealed verifies again"
        );
        let newest = w.facts().superseded.last().cloned().unwrap();
        assert!(!newest.retired && newest.excused.is_empty(), "{way}");
        assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
        assert_eq!(
            w.signer.retirement_explains(&w.repo, &w.wiki),
            Ok(None),
            "nothing is excused, and the repository verifies"
        );
        // A rotation is possible again (and so is a new retirement).
        assert!(
            w.signer
                .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
                .is_ok()
        );
    }
}

#[test]
fn a_refusal_no_later_run_can_cure_names_abandon_retirement_and_one_a_later_run_can_do_not_need_it()
{
    // W3: a count that differs (something was published in between) and a wiki written outside inklkunn are refusals
    // no later run can cure; they name `abandon-retirement`. `verify` that cannot run is one a later run can cure: it
    // says to run `finish-retirement` again.
    let Some(w) = for_retirement(world("w3-incurable-count")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    let OldKeyOutcome::RetiredUnrecorded(first) = &rotation.old_key else {
        panic!("{rotation:?}");
    };
    assert!(
        first.contains(&finish_retirement_command(&w.wiki))
            && first.contains("once the cause is gone"),
        "{first}"
    );
    assert!(!first.contains("no later run"), "{first}");
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    // The cause is now one that cannot be cured.
    std::fs::write(ctl.join("count-differs"), "").unwrap();
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("published in between") && why.contains("no later run")
                && why.contains(&abandon_retirement_command(&w.wiki))
                && why.contains("nothing is retired")
                && why.contains(&format!("wiki keys retire {} --key", w.wiki))),
        "{r:?}"
    );
    // The repository changed outside inklkunn.
    let Some(w) = for_retirement(world("w3-incurable-written")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    w.retire(&signer);
    w.seal_with_current_keys(
        "written outside
",
    );
    let r = w.finish(&w.signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("has changed") && why.contains(&abandon_retirement_command(&w.wiki)) && why.contains("no later run")),
        "{r:?}"
    );
}

#[test]
fn a_finish_that_would_leave_blocks_out_records_nothing_keeps_the_state_and_names_abandon() {
    // W4: the verify before listed nobody as the retired key's signer (the shim hides the lines), so the block the
    // removal made fail would not be the key's as far as the record knows. A record that left it out would look
    // complete and would not be (the wiki stops on it): nothing is recorded, the state stays, and the way out is
    // `abandon-retirement`. Inline (`rotate`) and through `finish-retirement` alike.
    for via_finish in [false, true] {
        let Some(w) = for_retirement(world(&format!("w4-left-out-{via_finish}"))) else {
            return;
        };
        let (ctl, signer) = w.faulty();
        std::fs::write(ctl.join("hide-signers"), "").unwrap();
        if via_finish {
            std::fs::write(ctl.join("verify-dies"), "").unwrap();
        }
        let rotation = w.retire(&signer);
        let abandon = abandon_retirement_command(&w.wiki);
        let finish_text = if via_finish {
            w.assert_unfinished(&rotation);
            std::fs::remove_file(ctl.join("verify-dies")).unwrap();
            let before = w.facts();
            let r = w.finish(&signer);
            assert_eq!(w.facts(), before, "nothing was recorded");
            match r {
                Err(SignerError::Refused(why)) => why,
                other => panic!("{other:?}"),
            }
        } else {
            let OldKeyOutcome::RetiredUnrecorded(why) = &rotation.old_key else {
                panic!("{rotation:?}");
            };
            why.clone()
        };
        assert!(
            finish_text.contains("the key did not seal it") && finish_text.contains(&abandon),
            "via_finish={via_finish}: {finish_text}"
        );
        let facts = w.facts();
        assert!(facts.retiring.is_some(), "the state is kept");
        let newest = facts.superseded.last().unwrap();
        assert!(
            !newest.retired && newest.excused.is_empty(),
            "nothing was recorded"
        );
        assert_eq!(w.signer.retirement_explains(&w.repo, &w.wiki), Ok(None));
        // The way out works.
        let done = w.abandon(&signer).unwrap();
        assert!(done.restored);
        assert!(w.verify().0);
    }
}

#[test]
fn a_retirement_is_paused_not_hidden_the_signer_names_the_command_while_the_state_is_set() {
    // W1 at the signer: `seal_pause` is the one sentence, naming the command and the key, from the key record.
    let Some(w) = for_retirement(world("w1-sentence")) else {
        return;
    };
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    let sentence = w
        .signer
        .seal_pause(&w.wiki)
        .expect("the record is read")
        .expect("a pause");
    assert!(
        sentence.contains(&finish_retirement_command(&w.wiki)),
        "{sentence}"
    );
    // Both ways out are named (the Z7 - Z9 review's note): finishing and giving up.
    assert!(
        sentence.contains(&abandon_retirement_command(&w.wiki)),
        "{sentence}"
    );
    assert!(sentence.contains("finishes it with") && sentence.contains("gives it up with"));
    assert!(sentence.contains(&rotation.previous_maintainer_key_id));
    assert!(sentence.contains("nothing was written"));
    // One sentence: no line break, one full stop at the end.
    assert!(!sentence.contains('\n'));
    std::fs::remove_file(ctl.join("remove-fails")).unwrap();
    let done = w.finish(&signer);
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
}

#[test]
fn a_retirement_is_made_only_from_a_repository_whose_look_is_complete() {
    // Q4 and Q7: the count must be printed, a block must be listed once, and the run must be a whole one. Each
    // refuses the retirement before anything is changed.
    for (flag, said) in [
        ("count-missing", "how many publication trust records"),
        ("duplicate-block", "more than once"),
        ("halted", "did not run to the end"),
    ] {
        let Some(w) = for_retirement(world(&format!("q7-{flag}"))) else {
            return;
        };
        let (ctl, signer) = w.faulty();
        std::fs::write(ctl.join(flag), "").unwrap();
        let before = w.facts();
        let r = signer.rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire);
        assert!(
            matches!(&r, Err(SignerError::NeedsRecovery(why)) if why.contains(said) && why.contains("still trusted")),
            "{flag}: {r:?}"
        );
        assert_eq!(w.facts(), before, "{flag}: nothing was changed");
        assert!(w.verify().0, "{flag}: the key is still trusted");
        // Keeping the old key does not need the look, and is not refused by it.
        std::fs::remove_file(ctl.join(flag)).unwrap();
    }
}

#[test]
fn the_text_of_a_verify_that_names_a_finding_of_another_condition_is_refused() {
    use crate::writes::findings_of_other_conditions as other;
    let id = "ab".repeat(32);
    let trust = format!(
        "publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: block {id} has no trusted MAINTAINER signature\n"
    );
    assert!(other(&trust).is_empty());
    let text = format!(
        "{trust}ref-publication [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: pointer and log agree\nobject-integrity [PRIKK-VERIFY-OBJECT-BAD]: an object\nsealed-block {id}: key\nchecked refs: 1\n"
    );
    assert_eq!(other(&text), ["ref-publication", "object-integrity"]);
    // Lines that only look a little like a finding are not one.
    assert!(
        other(
            "Publication [PRIKK-X]: no\nref-publication [other]: no\nref-publication [PRIKK-X] no\n"
        )
        .is_empty()
    );
}

#[test]
fn prikks_in_flight_publication_is_information_that_no_reader_of_verify_acts_on() {
    // Maintenance M53 (prikk 0.58.0): `PRIKK-VERIFY-REF-PUBLICATION-IN-FLIGHT` is `info` and `verify` exits 0: a
    // publisher is still running, and nothing is to be done but to run `verify` again. The text of such a `verify`
    // carries one more line, of the shape every finding has (the message here is made up: prikk's is its own and
    // decides nothing, and no run of ours could produce the state, since the publisher would have to be somebody
    // else's). No reader of the text finds anything in it, and no code of ours names the id.
    use crate::writes::{
        PublicationTrust, findings_of_other_conditions, parse_publication_trust,
        parse_sealed_blocks, pending_cleanup_findings,
    };
    let text = "verified repository: /srv/r/.prikk\nref publication issues: 0\nref-publication [PRIKK-VERIFY-REF-PUBLICATION-IN-FLIGHT]: tags/t1 is being published by another command (pid 4242)\n";
    assert_eq!(pending_cleanup_findings(text), (0, false));
    assert_eq!(parse_publication_trust(text), PublicationTrust::default());
    assert!(parse_sealed_blocks(text).is_empty());
    // The one reader that would take the line for a finding of another condition is asked only when the verdict
    // *failed* (`verify_run_inner`: `!report.verdict.ok`); an exit 0 never reaches it, and on a failing verdict it
    // refuses and concludes nothing, which is what "run `verify` again when it finishes" asks for.
    assert_eq!(findings_of_other_conditions(text), ["ref-publication"]);
}

#[test]
fn a_finding_of_another_condition_in_the_text_is_refused_even_when_everything_else_is_the_retirements()
 {
    // Q3: the verdict (the first run) says publication trust only; the text (the second) holds a finding of another
    // condition, as damage that appeared between the two runs would leave it. Nothing is concluded, nothing excused.
    let Some(w) = for_retirement(world("q3-extra-finding")) else {
        return;
    };
    w.retire(&w.signer);
    assert!(matches!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(Some(_))
    ));
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("extra-finding"), "").unwrap();
    let r = signer.retirement_explains(&w.repo, &w.wiki);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why)) if why.contains("ref-publication") && why.contains("not publication trust")),
        "{r:?}"
    );
}

// ---- any key that left the service can be retired, by its id (handoff 004, X1)

impl World {
    fn retire_by_id(&self, signer: &Signer, key: &str) -> Result<OldKeyOutcome, SignerError> {
        signer
            .retire_key(&crate::KeyAuthority::for_tests(), &self.repo, key)
            .map(|report| report.old_key)
    }

    fn keep_rotation(&self) -> Rotation {
        self.signer
            .rotate_keys(&crate::KeyAuthority::for_tests(), &self.repo, OldKey::Keep)
            .unwrap()
    }

    /// The superseded entry of `key`.
    fn entry(&self, key: &str) -> crate::key_store::Superseded {
        self.facts()
            .superseded
            .into_iter()
            .find(|s| s.maintainer_key_id == key)
            .expect("the key record knows the key")
    }
}

#[test]
fn a_key_kept_at_rotation_is_retired_later_by_its_id_and_the_record_is_made_on_its_entry() {
    let Some(w) = for_retirement(world("x1-later")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    assert_eq!(w.keep_rotation().old_key, OldKeyOutcome::Kept);
    w.seal_with_current_keys("sealed by the new key\n");
    assert!(w.verify().0, "the old key is still trusted");
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    assert_eq!(outcome, OldKeyOutcome::Retired);
    let facts = w.facts();
    assert!(facts.retiring.is_none());
    let entry = w.entry(&k1);
    assert!(entry.retired, "the key record says the key was retired");
    // The block the old key sealed, its ref state and its ref update; the new key's block is not among them.
    assert_eq!(entry.excused.len(), 3, "{entry:?}");
    assert!(!w.verify().0, "the key is out of the trust store");
    assert!(
        matches!(w.signer.retirement_explains(&w.repo, &w.wiki), Ok(Some(_))),
        "what the retirement made fail is excused"
    );
    // The wiki goes on: the new key seals, and the failure is still the retirement's.
    w.seal_with_current_keys("and on\n");
    assert!(matches!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(Some(_))
    ));
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
}

#[test]
fn a_retirement_abandoned_after_the_removal_is_retired_later_by_its_id_and_the_machinery_is_unchanged()
 {
    for via_finish in [false, true] {
        let Some(w) = for_retirement(world(&format!("x1-after-abandon-{via_finish}"))) else {
            return;
        };
        let (ctl, signer) = w.faulty();
        std::fs::write(ctl.join("verify-dies"), "").unwrap();
        let rotation = w.retire(&signer);
        w.assert_unfinished(&rotation);
        let k1 = rotation.previous_maintainer_key_id.clone();
        // Abandoned after the removal: the old key is trusted again and nothing is retired.
        let done = w.abandon(&signer).unwrap();
        assert!(done.restored);
        assert!(w.verify().0);
        assert!(!w.entry(&k1).retired);
        // Now it is retired by its id.
        if via_finish {
            // ... with a retirement that stops half way: the pause and `finish-retirement` are what they were.
            // (The stand-in forgets the removal it saw, so that its `verify` runs until the key is removed again.)
            std::fs::remove_file(ctl.join("removed")).unwrap();
            let outcome = w.retire_by_id(&signer, &k1).unwrap();
            let OldKeyOutcome::RetiredUnrecorded(why) = &outcome else {
                panic!("{outcome:?}");
            };
            assert!(
                why.contains(&finish_retirement_command(&w.wiki))
                    && why.contains(&abandon_retirement_command(&w.wiki)),
                "{why}"
            );
            assert!(w.signer.seal_pause(&w.wiki).unwrap().is_some());
            assert_eq!(
                w.signer.unfinished_retirement(&w.wiki).unwrap(),
                Some(k1.clone())
            );
            std::fs::remove_file(ctl.join("verify-dies")).unwrap();
            let finished = w.finish(&signer).unwrap();
            assert_eq!(finished.maintainer_key_id, k1);
            assert_eq!(finished.findings_recorded, 3);
        } else {
            let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
            assert_eq!(outcome, OldKeyOutcome::Retired);
        }
        let facts = w.facts();
        assert!(facts.retiring.is_none());
        let entry = w.entry(&k1);
        assert!(entry.retired && entry.excused.len() == 3, "{entry:?}");
        assert!(!w.verify().0);
        assert!(matches!(
            w.signer.retirement_explains(&w.repo, &w.wiki),
            Ok(Some(_))
        ));
        assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
    }
}

#[test]
fn the_current_key_an_unknown_id_a_retired_key_and_a_key_not_trusted_are_refused_and_nothing_changes()
 {
    let Some(w) = for_retirement(world("x1-refusals")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    let k2 = w.keep_rotation().status.maintainer_key_id;
    let before = w.facts();
    // The current key: rotate first.
    let r = w.retire_by_id(&w.signer, &k2);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("current maintainer key") && why.contains("rotate first")
                && why.contains("nothing was changed")),
        "{r:?}"
    );
    // An id the key record does not know (and the ones it does, to choose from).
    for unknown in ["inklkunn-nobody", &w.facts().author_key_id] {
        let r = w.retire_by_id(&w.signer, unknown);
        assert!(
            matches!(&r, Err(SignerError::Refused(why))
                if why.contains("does not know") && why.contains(&k1)
                    && why.contains("nothing was changed")),
            "{unknown}: {r:?}"
        );
    }
    assert_eq!(w.facts(), before);
    assert!(w.verify().0);
    // A key that is not trusted in the repository any more (removed outside inklkunn): nothing to retire.
    let Some(other) = for_retirement(world("x1-refusals-untrusted")) else {
        return;
    };
    let old = other.facts().maintainer_key_id;
    other.keep_rotation();
    let o = other.prikk(&["trust", "maintainer", "remove", "--key-id", &old]);
    assert!(o.status.success());
    let before = other.facts();
    let r = other.retire_by_id(&other.signer, &old);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("not trusted in the repository") && why.contains("nothing was changed")),
        "{r:?}"
    );
    assert_eq!(other.facts(), before);
    // A key already retired.
    assert_eq!(
        w.retire_by_id(&w.signer, &k1).unwrap(),
        OldKeyOutcome::Retired
    );
    let before = w.facts();
    let r = w.retire_by_id(&w.signer, &k1);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("retired already") && why.contains("nothing was changed")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
}

#[test]
fn nothing_is_retired_by_id_while_another_retirement_is_unfinished_and_a_failing_look_changes_nothing()
 {
    let Some(w) = for_retirement(world("x1-unfinished")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    w.keep_rotation();
    w.seal_with_current_keys("sealed by the second key\n");
    let (ctl, signer) = w.faulty();
    // A look that does not pass: the key stays trusted and nothing is written; the refusal says what to do next.
    std::fs::write(ctl.join("halted"), "").unwrap();
    let before = w.facts();
    let r = w.retire_by_id(&signer, &k1);
    assert!(
        matches!(&r, Err(SignerError::NeedsRecovery(why))
            if why.contains("did not run to the end") && why.contains("still trusted")
                && why.contains(&format!("inklkunn wiki recover {}", w.wiki))
                && why.contains(&format!("wiki keys retire {} --key {k1}", w.wiki))),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    assert!(w.verify().0);
    std::fs::remove_file(ctl.join("halted")).unwrap();
    // A rotation that retires and stops half way leaves a retirement unfinished; no other key is retired meanwhile.
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    let before = w.facts();
    let r = w.retire_by_id(&w.signer, &k1);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains(&finish_retirement_command(&w.wiki))
                && why.contains(&abandon_retirement_command(&w.wiki))
                && why.contains("nothing is retired")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
}

#[test]
fn of_two_superseded_keys_the_older_is_retired_by_id_on_its_own_entry() {
    let Some(w) = for_retirement(world("x1-two-keys")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    let k2 = w.keep_rotation().status.maintainer_key_id;
    w.seal_with_current_keys("sealed by the second key\n");
    let k3 = w.keep_rotation().status.maintainer_key_id;
    w.seal_with_current_keys("sealed by the third key\n");
    // The older one first: the entry that gets the record is K1's, not the newest superseded one's.
    assert_eq!(
        w.retire_by_id(&w.signer, &k1).unwrap(),
        OldKeyOutcome::Retired
    );
    let first = w.entry(&k1);
    let second = w.entry(&k2);
    assert!(first.retired && first.excused.len() == 3, "{first:?}");
    assert!(!second.retired && second.excused.is_empty(), "{second:?}");
    let trusted = w.trusted_ids();
    assert!(!trusted.contains(&k1) && trusted.contains(&k2) && trusted.contains(&k3));
    assert!(matches!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(Some(_))
    ));
    // Then the other: its record is its own, and disjoint from the first.
    assert_eq!(
        w.retire_by_id(&w.signer, &k2).unwrap(),
        OldKeyOutcome::Retired
    );
    let second = w.entry(&k2);
    assert!(second.retired && !second.excused.is_empty(), "{second:?}");
    assert_eq!(w.entry(&k1), first, "the first record is untouched");
    assert!(
        second
            .excused
            .blocks
            .iter()
            .all(|b| !first.excused.blocks.contains(b))
    );
    assert!(w.facts().retiring.is_none());
    assert!(matches!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(Some(_))
    ));
}

#[test]
fn a_rotation_that_retires_is_the_rotation_followed_by_the_retirement_of_the_key_it_replaced() {
    // X1, one code path: the entry that gets the record is the replaced key's.
    let Some(w) = for_retirement(world("x1-rotate-path")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    let rotation = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .unwrap();
    assert_eq!(rotation.old_key, OldKeyOutcome::Retired);
    assert_eq!(rotation.previous_maintainer_key_id, k1);
    assert!(w.entry(&k1).retired);
    assert!(w.facts().retiring.is_none());
}

#[test]
fn a_retirement_that_could_not_be_begun_after_the_rotation_is_its_own_outcome_and_names_retire() {
    let Some(w) = for_retirement(world("x1-not-begun")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    let (ctl, signer) = w.faulty();
    // The trust list cannot be read once the new key was adopted, which is where the retirement begins.
    std::fs::write(ctl.join("list-dies-after-add"), "").unwrap();
    let rotation = signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .expect("the rotation happened");
    let OldKeyOutcome::RetireNotBegun(why) = &rotation.old_key else {
        panic!("{rotation:?}");
    };
    assert!(
        why.contains("not begun")
            && why.contains(&format!("wiki keys retire {} --key {k1}", w.wiki)),
        "{why}"
    );
    // The keys rotated, the old key is trusted, nothing is paused.
    assert_eq!(w.facts().generation, 2);
    assert!(w.facts().retiring.is_none());
    assert!(!w.entry(&k1).retired);
    assert!(w.verify().0);
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
    // ... and the command it names retires the key.
    std::fs::remove_file(ctl.join("list-dies-after-add")).unwrap();
    assert_eq!(
        w.retire_by_id(&w.signer, &k1).unwrap(),
        OldKeyOutcome::Retired
    );
    assert!(w.entry(&k1).retired);
}

// ---- abandon never re-trusts a key whose retirement finished (handoff 004, X2)

/// An audit trail that cannot be read.
struct BrokenTrail;

impl inklkunn_store::AuditSink for BrokenTrail {
    fn record(&self, _: &inklkunn_store::AuditEvent) -> inklkunn_store::Result<()> {
        Ok(())
    }
}

impl inklkunn_store::AuditLog for BrokenTrail {
    fn read(&self, _: i64, _: usize) -> inklkunn_store::Result<Vec<inklkunn_store::AuditRecord>> {
        Err(inklkunn_store::StoreError::Backend("injected".to_owned()))
    }
}

fn operator_event(
    wiki: &WikiId,
    action: &str,
    outcome: inklkunn_store::AuditOutcome,
    detail: &str,
) -> inklkunn_store::AuditEvent {
    inklkunn_store::AuditEvent::new(
        1,
        "system:operator-cli",
        action,
        &format!("wiki:{wiki}"),
        outcome,
        detail,
    )
}

#[test]
fn abandon_refuses_to_trust_again_a_key_whose_retirement_the_trail_records_as_finished() {
    use inklkunn_store::{AuditOutcome, AuditSink, MemoryAudit};
    let Some(w) = for_retirement(world("x2-finished")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    let k1 = rotation.previous_maintainer_key_id.clone();
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    let before = w.facts();
    let trusted = w.trusted_ids();
    // The way each command that makes the record says it ended.
    for action in [
        crate::signer::retirement::ACTION_ROTATE,
        crate::signer::retirement::ACTION_RETIRE,
        crate::signer::retirement::ACTION_FINISH_RETIREMENT,
    ] {
        let trail = MemoryAudit::new();
        trail
            .record(&operator_event(
                &w.wiki,
                action,
                AuditOutcome::Allowed,
                &crate::signer::retirement::recorded_detail(&k1, "generation 2; old key retired"),
            ))
            .unwrap();
        let r = w.abandon_with(&signer, &trail);
        assert!(
            matches!(&r, Err(SignerError::Refused(why))
                if why.contains("looks older than the audit trail")
                    && why.contains("restore the key directory from a later backup")
                    && why.contains(&k1)
                    && why.contains("nothing was changed")),
            "{action}: {r:?}"
        );
        assert_eq!(w.facts(), before, "{action}: the key record is untouched");
        assert_eq!(
            w.trusted_ids(),
            trusted,
            "{action}: the key was not adopted"
        );
        assert!(!w.verify().0, "{action}");
    }
    // A trail that cannot be read is no answer: the key is not adopted either.
    let r = w.abandon_with(&signer, &BrokenTrail);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("audit trail could not be read") && why.contains("nothing was changed")
                && why.contains(&abandon_retirement_command(&w.wiki))),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    assert_eq!(w.trusted_ids(), trusted);
}

#[test]
fn what_the_trail_does_not_say_about_this_key_does_not_stop_an_abandon() {
    use inklkunn_store::{AuditOutcome, AuditSink, MemoryAudit};
    let Some(w) = for_retirement(world("x2-unknown")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    let k1 = rotation.previous_maintainer_key_id.clone();
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    let other_wiki = WikiId::new();
    let trail = MemoryAudit::new();
    let record = |e: inklkunn_store::AuditEvent| trail.record(&e).unwrap();
    let finished = |key: &str| crate::signer::retirement::recorded_detail(key, "finished");
    // Another action, a failed or begun act, another wiki, another key whose id this one begins, the id only
    // somewhere in the words, and an older build's wording (no id in the fixed form): each says nothing.
    record(operator_event(
        &w.wiki,
        "keys-abandon-retirement",
        AuditOutcome::Allowed,
        &finished(&k1),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Failed,
        &finished(&k1),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Reported,
        &finished(&k1),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Allowed,
        &format!("begun; {}", finished(&k1)),
    ));
    record(operator_event(
        &other_wiki,
        "keys-finish-retirement",
        AuditOutcome::Allowed,
        &finished(&k1),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Allowed,
        &finished(&format!("{k1}x")),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Allowed,
        &finished(&k1[..k1.len() - 1]),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Allowed,
        &format!("retirement recorded: key other; {k1}"),
    ));
    record(operator_event(
        &w.wiki,
        "keys-finish-retirement",
        AuditOutcome::Allowed,
        &format!("retirement of key {k1} finished; 3 finding(s) recorded"),
    ));
    record(operator_event(
        &w.wiki,
        "keys-rotate",
        AuditOutcome::Allowed,
        "generation 2; old key retired",
    ));
    let done = w.abandon_with(&signer, &trail).unwrap();
    assert!(
        done.restored,
        "nothing says the retirement of the key finished"
    );
    assert!(w.trusted_ids().contains(&k1));
    assert!(w.facts().retiring.is_none());
}

// ---- words (handoff 004, X3) and fail-closed reads (X4)

#[test]
fn abandon_when_the_key_was_added_again_outside_inklkunn_says_what_is_true() {
    let Some(w) = for_retirement(world("x3-readded")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    let k1 = rotation.previous_maintainer_key_id.clone();
    let public = w.facts().retiring.unwrap().maintainer_public_key;
    // Added by hand, with the very public key it had.
    let o = w.prikk(&[
        "trust",
        "maintainer",
        "add",
        "--key-id",
        &k1,
        "--public-key",
        &public,
    ]);
    assert!(o.status.success());
    let done = w.abandon(&signer).unwrap();
    assert!(
        !done.restored,
        "nothing was put back: the key was trusted when abandoning looked"
    );
    assert!(w.facts().retiring.is_none());
}

#[test]
fn abandon_checks_the_public_key_as_well_as_the_id_before_it_calls_the_key_trusted() {
    let Some(w) = for_retirement(world("x4-public-key")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    let rotation = w.retire(&signer);
    assert!(matches!(&rotation.old_key, OldKeyOutcome::RetireFailed(_)));
    let public = w.facts().retiring.unwrap().maintainer_public_key;
    // The repository lists the id with another public key (prikk would never allow it; a changed trust file could).
    std::fs::write(
        ctl.join("swap-public"),
        format!("{public} {}", "ab".repeat(32)),
    )
    .unwrap();
    let before = w.facts();
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("public key is not the one the retirement began with")
                && why.contains("nothing was changed")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before, "the state is kept");
    // With the list as it is, the same call clears the state.
    std::fs::remove_file(ctl.join("swap-public")).unwrap();
    let done = w.abandon(&signer).unwrap();
    assert!(!done.restored);
    assert!(w.facts().retiring.is_none());
}

#[test]
fn every_error_on_abandons_trust_path_names_a_command_or_says_nothing_changed() {
    let Some(w) = for_retirement(world("x3-trust-errors")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    let k1 = rotation.previous_maintainer_key_id.clone();
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    let again = abandon_retirement_command(&w.wiki);
    let trusted = w.trusted_ids();
    let before = w.facts();
    // The trust list cannot be read at all: nothing was changed (and that is true).
    std::fs::write(ctl.join("list-dies"), "").unwrap();
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("could not be read") && why.contains("nothing was changed") && why.contains(&again)),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    std::fs::remove_file(ctl.join("list-dies")).unwrap();
    // Adding the key fails: it may or may not have been added, so that is what is said, and the way out.
    std::fs::write(ctl.join("add-fails"), "").unwrap();
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("back into the repository's trust failed")
                && why.contains("may or may not have been added") && why.contains(&again)
                && !why.contains("nothing was changed")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    std::fs::remove_file(ctl.join("add-fails")).unwrap();
    // The add says it worked and the repository does not list the key: since N-17 the adoption's own read-back says the
    // adoption is damaged, and the retirement says what it may have left and names its way out.
    std::fs::write(ctl.join("add-noop"), "").unwrap();
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("back into the repository's trust failed")
                && why.contains("the adoption of the maintainer key") && why.contains("is damaged")
                && why.contains("does not list it") && why.contains("may or may not have been added")
                && why.contains(&again) && why.contains("looks at the trust list first")
                && !why.contains("nothing was changed")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    // X-4: where the list is refused for a closed current branch, the read-back is `check`'s and the text names it.
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("`trust maintainer check` does not report it adopted")
                && !why.contains("`trust maintainer list` does not")),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    std::fs::remove_file(ctl.join("list-closed")).unwrap();
    std::fs::remove_file(ctl.join("add-noop")).unwrap();
    // The list is unreadable only after the add: the key was added, and the text says so.
    std::fs::write(ctl.join("list-dies-after-add"), "").unwrap();
    let r = w.abandon(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("was added to the repository's trust") && why.contains("could not be read afterwards")
                && why.contains(&again)),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    assert!(w.trusted_ids().contains(&k1), "the add did happen");
    std::fs::remove_file(ctl.join("list-dies-after-add")).unwrap();
    std::fs::remove_file(ctl.join("added")).unwrap();
    std::fs::remove_file(ctl.join("readback")).unwrap();
    // ... and the run the texts name works: the key is trusted, so nothing is put back, and the state is cleared.
    let done = w.abandon(&signer).unwrap();
    assert!(!done.restored);
    assert!(w.trusted_ids().len() > trusted.len());
    assert!(w.facts().retiring.is_none());
    // The finish path says the same when the trust list cannot be read.
    let Some(w) = for_retirement(world("x3-finish-list")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    w.retire(&signer);
    std::fs::write(ctl.join("list-dies"), "").unwrap();
    let before = w.facts();
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why))
            if why.contains("could not be read") && why.contains("nothing was changed")
                && why.contains(&finish_retirement_command(&w.wiki))),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
}

#[test]
fn a_key_record_that_cannot_be_read_refuses_the_seal_it_does_not_count_as_no_retirement() {
    let Some(w) = world("x4-fail-closed") else {
        return;
    };
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
    let path = w.key_dir.join(format!("{}.key.json", w.wiki));
    let good = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, "this is not a key record").unwrap();
    let r = w.signer.seal_pause(&w.wiki);
    assert!(
        matches!(&r, Err(why) if why.contains("key record could not be read") && why.contains("nothing was written")),
        "{r:?}"
    );
    std::fs::write(&path, good).unwrap();
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
}

// ---- a retirement records only what it can trace, or nothing (handoff 004, Z1)

impl World {
    /// K1 kept at a rotation and stolen; the service seals on with the new keys. Gives K1's id, the loot and the
    /// stolen key ids.
    fn kept_and_stolen(&self, tag: &str) -> (String, Dir, (String, String)) {
        let k1 = self.facts().maintainer_key_id;
        let loot = dir(Path::new("/dev/shm"), tag);
        let stolen = self.steal_seeds(&loot.0);
        assert_eq!(self.keep_rotation().old_key, OldKeyOutcome::Kept);
        self.seal_with_current_keys("sealed by the new key\n");
        (k1, loot, stolen)
    }

    /// An act of prikk made with the stolen keys; what it printed (it must have worked).
    fn act_stolen(&self, loot: &Dir, ids: &(String, String), args: &[&str]) -> String {
        let o = Command::new(&self.prikk)
            .args(args)
            .current_dir(&self.repo)
            .env("PRIKK_AUTHOR_KEY_ID", &ids.0)
            .env("PRIKK_AUTHOR_SEED_FILE", loot.0.join("author.seed"))
            .env("PRIKK_MAINTAINER_KEY_ID", &ids.1)
            .env("PRIKK_MAINTAINER_SEED_FILE", loot.0.join("maintainer.seed"))
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    /// The id on the line of prikk's answer that starts with `label` (`RefState: <id>`, `tag object: <id>`).
    fn id_after(said: &str, label: &str) -> String {
        said.lines()
            .find_map(|l| l.strip_prefix(label))
            .unwrap_or_else(|| panic!("no `{label}` in {said}"))
            .trim()
            .to_owned()
    }

    /// The wiki is as a retirement that found something untraceable leaves it: K1 is out of the trust store, the
    /// record holds nothing, the state to finish from is kept and writes are paused, and the refusals of `outcome`,
    /// of `finish-retirement` and of a second key command each name every finding in `named` with the one sentence
    /// and send nobody to `recover`. Gives the text of the outcome.
    fn assert_unfinished_untraceable(
        &self,
        k1: &str,
        outcome: &OldKeyOutcome,
        named: &[&str],
    ) -> String {
        let OldKeyOutcome::RetiredUnrecorded(why) = outcome else {
            panic!("{outcome:?}");
        };
        assert!(
            why.contains(crate::UNTRACEABLE_SENTENCE),
            "the one sentence: {why}"
        );
        for id in named {
            assert!(why.contains(id), "{id} is named: {why}");
        }
        assert!(
            !why.contains("wiki recover"),
            "no text sends the operator to recover for this: {why}"
        );
        // The one sentence is the way out: no "finish it later" is offered beside it.
        assert!(
            !why.contains("no later run") && !why.contains("finished or given up"),
            "{why}"
        );
        assert!(
            !self.trusted_ids().contains(&k1.to_owned()),
            "the key is out of trust"
        );
        let facts = self.facts();
        assert_eq!(
            facts
                .retiring
                .as_ref()
                .map(|r| r.maintainer_key_id.as_str()),
            Some(k1)
        );
        let entry = self.entry(k1);
        assert!(
            !entry.retired && entry.excused.is_empty(),
            "the record gains nothing: {entry:?}"
        );
        assert!(
            self.signer.seal_pause(&self.wiki).unwrap().is_some(),
            "writes are paused"
        );
        assert_eq!(
            self.signer.retirement_explains(&self.repo, &self.wiki),
            Ok(None),
            "nothing is excused"
        );
        // What `status` and recovery read: the same findings, the same sentence.
        let said = self
            .signer
            .untraceable_in_unfinished_retirement(&self.repo)
            .unwrap()
            .expect("the unfinished retirement has untraceable findings");
        assert!(said.contains(crate::UNTRACEABLE_SENTENCE), "{said}");
        for id in named {
            assert!(said.contains(id), "{id}: {said}");
        }
        let note = self
            .signer
            .unfinished_retirement_note(&self.wiki)
            .expect("an unfinished retirement has a note");
        assert!(note.contains(crate::UNTRACEABLE_SENTENCE), "{note}");
        assert!(!note.contains("wiki recover"), "{note}");
        // `finish-retirement` refuses with the same words and records nothing.
        let r = self.finish(&self.signer);
        match &r {
            Err(SignerError::Refused(text)) => {
                assert!(text.contains(crate::UNTRACEABLE_SENTENCE), "{text}");
                for id in named {
                    assert!(text.contains(id), "{id}: {text}");
                }
                assert!(text.contains("nothing was recorded"), "{text}");
                assert!(!text.contains("no later run"), "{text}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(self.facts(), facts, "nothing was recorded");
        // ... and no other key command goes on beside it.
        assert!(matches!(
            self.retire_by_id(&self.signer, k1),
            Err(SignerError::Refused(text)) if text.contains("not finished")
        ));
        assert!(matches!(
            self.signer
                .rotate_keys(&crate::KeyAuthority::for_tests(), &self.repo, OldKey::Keep),
            Err(SignerError::Refused(text)) if text.contains("not finished")
        ));
        why.clone()
    }
}

#[test]
fn a_late_block_ends_the_retirement_unfinished_with_nothing_recorded() {
    let Some(w) = for_retirement(world("z1-late")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-late-loot");
    assert_eq!(w.seal_with_stolen(&loot.0, &stolen), None);
    let forged = w.tip_block();
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    w.assert_unfinished_untraceable(&k1, &outcome, &[forged.as_str()]);
    // The late block is named for what it is.
    let OldKeyOutcome::RetiredUnrecorded(why) = &outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        why.contains(&format!(
            "block {forged} (sealed with the key after it was replaced)"
        )),
        "{why}"
    );
    // Nothing excuses it afterwards either: the wiki's failure is unexplained, and giving the retirement up is the
    // way out that the sentence names.
    assert!(!w.verify().0);
    let done = w.abandon(&w.signer).unwrap();
    assert!(done.restored);
    assert!(w.verify().0, "the key is trusted again");
    assert!(w.signer.seal_pause(&w.wiki).unwrap().is_none());
    // Retired again, it is the same.
    let again = w.retire_by_id(&w.signer, &k1).unwrap();
    w.assert_unfinished_untraceable(&k1, &again, &[forged.as_str()]);
}

#[test]
fn a_branch_closed_by_the_superseded_key_is_untraceable_and_ends_the_retirement_unfinished() {
    let Some(w) = for_retirement(world("z1-close")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-close-loot");
    let said = w.act_stolen(&loot, &stolen, &["branch", "close", "heads/main"]);
    let state = World::id_after(&said, "RefState: ");
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    // No block was made, so C11's check has nothing to say; the ref state is what is named.
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);
    let why = w.assert_unfinished_untraceable(&k1, &outcome, &[state.as_str()]);
    assert!(why.contains(&format!("ref state {state}")), "{why}");
}

#[test]
fn nothing_the_retirement_says_after_a_close_names_a_prikk_command_the_operator_cannot_run() {
    // W-3: prikk's own refusal of a closed current branch advises `prikk branch switch ...`, a command no inklkunn
    // command offers. The retirement does not stop at that refusal, and no text it makes (the outcome, `finish`, the
    // second key command, the note a stop carries) holds it.
    let Some(w) = for_retirement(world("w3-words")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("w3-words-loot");
    w.act_stolen(&loot, &stolen, &["branch", "close", "heads/main"]);
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    let OldKeyOutcome::RetiredUnrecorded(why) = &outcome else {
        panic!("{outcome:?}");
    };
    let mut texts = vec![why.clone()];
    match w.finish(&w.signer) {
        Err(SignerError::Refused(text)) => texts.push(text),
        other => panic!("{other:?}"),
    }
    match w.retire_by_id(&w.signer, &k1) {
        Err(e) => texts.push(e.to_string()),
        other => panic!("{other:?}"),
    }
    texts.extend(w.signer.unfinished_retirement_note(&w.wiki));
    texts.extend(
        w.signer
            .untraceable_in_unfinished_retirement(&w.repo)
            .unwrap(),
    );
    for text in &texts {
        for forbidden in ["branch switch", "branch create", "current-branch"] {
            assert!(!text.contains(forbidden), "{forbidden}: {text}");
        }
    }
}

#[test]
fn the_retirement_given_up_after_a_close_by_the_superseded_key_trusts_the_key_again() {
    // W-3: the way out of the unfinished retirement does not read the list either: the key is adopted again from the
    // public key the state kept, and read back by the check.
    let Some(w) = for_retirement(world("w3-abandon")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("w3-abandon-loot");
    w.act_stolen(&loot, &stolen, &["branch", "close", "heads/main"]);
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    w.assert_unfinished_untraceable(&k1, &outcome, &[]);
    assert!(!w.trusted_ids().contains(&k1));
    let done = w.abandon(&w.signer).unwrap();
    assert!(done.restored);
    assert!(w.trusted_ids().contains(&k1), "the key is trusted again");
    assert!(w.facts().retiring.is_none());
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
}

#[test]
fn where_prikk_refuses_the_list_for_a_closed_branch_the_keys_the_record_knows_are_read_one_by_one()
{
    // W-3: prikk 0.61.0 and later refuse `trust maintainer list` in a format-9 repository whose current branch is
    // closed; the listing is then made from `trust maintainer check` for the keys the key record knows, and says that
    // it was. Where the list is read (an older prikk, format 8) the same keys are found and the list is the whole one.
    // A key adopted outside inklkunn is seen in the whole list and cannot be seen in the other: that is the cost, and it
    // is named by `among`.
    let Some(w) = world("w3-listing") else { return };
    let (k1, loot, stolen) = w.kept_and_stolen("w3-listing-loot");
    let current = w.facts().maintainer_key_id;
    w.adopt_other_key("somebody-else");
    let whole = w.signer.trust_listing(&w.repo).unwrap();
    assert_eq!(whole.among, None, "the branch is open: the whole list");
    let ids = |l: &crate::writes::TrustListing| {
        let mut ids: Vec<String> = l.keys.iter().map(|k| k.key_id.clone()).collect();
        ids.sort();
        ids
    };
    let mut everyone = vec![k1.clone(), current.clone(), "somebody-else".to_owned()];
    everyone.sort();
    assert_eq!(ids(&whole), everyone);
    w.act_stolen(&loot, &stolen, &["branch", "close", "heads/main"]);
    let closed = w.signer.trust_listing(&w.repo).unwrap();
    let mut known = vec![k1.clone(), current.clone()];
    known.sort();
    match &closed.among {
        // The list still reads: prikk before 0.61.0, or a format-8 repository.
        None => assert_eq!(ids(&closed), everyone),
        Some(asked) => {
            assert_eq!(ids(&closed), known, "the foreign key is not seen");
            assert!(asked.contains(&k1) && asked.contains(&current), "{asked:?}");
            assert!(!asked.contains(&"somebody-else".to_owned()), "{asked:?}");
        }
    }
    // The public keys are the ones prikk holds, in either way.
    for key in &whole.keys {
        if let Some(seen) = closed.keys.iter().find(|k| k.key_id == key.key_id) {
            assert_eq!(seen, key);
        }
    }
}

#[test]
fn a_failure_of_the_list_that_is_not_the_closed_branch_is_not_read_another_way() {
    // W-3: the way round is for prikk's one refusal and for nothing else. A list that cannot be read for another
    // reason is that failure, and asking about keys one by one does not hide it.
    let Some(w) = world("w3-other") else { return };
    let ids = vec![w.facts().maintainer_key_id];
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("list-dies"), "").unwrap();
    let r = signer.writes.trusted_maintainers_among(&w.repo, &ids);
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("injected")),
        "{r:?}"
    );
    std::fs::remove_file(ctl.join("list-dies")).unwrap();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    let r = signer
        .writes
        .trusted_maintainers_among(&w.repo, &ids)
        .unwrap();
    assert_eq!(r.among, Some(ids.clone()));
    assert_eq!(r.keys.len(), 1, "{r:?}");
}

#[test]
fn a_retirement_where_prikk_refuses_the_list_ends_as_it_does_where_it_does_not() {
    // W-3, on every prikk: with the list refused in the words of prikk 0.61.0 and later (a stand-in prints them), the
    // retirement of a key that was kept at a rotation is made and recorded as it is where the list reads, and the keys
    // the repository trusts are those the record knows.
    let Some(w) = for_retirement(world("w3-standin")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    let k1 = w.facts().maintainer_key_id;
    let r = signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Keep)
        .unwrap();
    assert_eq!(r.old_key, OldKeyOutcome::Kept);
    w.seal_with_current_keys("sealed by the new key\n");
    assert!(w.trusted_ids_by(&signer).contains(&k1));
    let report = signer
        .retire_key(&crate::KeyAuthority::for_tests(), &w.repo, &k1)
        .unwrap();
    assert_eq!(report.old_key, OldKeyOutcome::Retired);
    // X-3: the retirement says that it looked at less than the whole trust list.
    assert_eq!(report.narrowed, Some(Narrowing::ThisRun));
    assert!(w.facts().retiring.is_none());
    assert!(w.entry(&k1).retired);
    assert!(
        !w.trusted_ids_by(&signer).contains(&k1),
        "out of the trust store"
    );
    assert!(!w.verify().0, "what the key sealed no longer verifies");
}

#[test]
fn a_trust_store_that_prikk_reads_as_empty_is_refused_under_the_fallback() {
    // X-1, with the real prikk's `check`: with every file of the trust store overwritten by a few bytes, `check` says
    // *not adopted* for the key and does not refuse. Under the fallback that is not taken as an answer. At format 10
    // prikk refuses such a store itself (the test below), so this is a format 9 repository at most (M0-7).
    let Some(w) = world_at_format_9("x1-lost") else {
        return;
    };
    prikk_probes::assert_marker_is_below_10(&w.repo);
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    let current = w.facts().maintainer_key_id;
    assert_eq!(w.trusted_ids_by(&signer), [current], "the control");
    let mut damaged = 0;
    let mut dirs = vec![w.repo.join(".prikk/trust")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if std::fs::metadata(&path).unwrap().len() > 0 {
                std::fs::write(&path, "damaged\n").unwrap();
                damaged += 1;
            }
        }
    }
    assert!(damaged > 0, "nothing was damaged");
    let r = signer.trusted_maintainer_ids(&w.repo);
    assert!(
        matches!(&r, Err(SignerError::Damaged(why))
            if why.contains("none of the keys this wiki's key record knows is adopted")),
        "{r:?}"
    );
}

#[test]
fn a_damaged_trust_chain_reaches_the_operator_as_damage_never_as_a_plain_refusal() {
    // M0-7: prikk 0.63.0 makes format 10, and refuses a chain that was lost in its own words before the signer's
    // fallback is reached. The list, the one-key check under it, and a read of a view's history all say so.
    let Some(w) = world_057("x1-chain") else {
        return;
    };
    let current = w.facts().maintainer_key_id;
    assert_eq!(
        w.trusted_ids_by(&w.signer),
        std::slice::from_ref(&current),
        "the control"
    );
    for entry in std::fs::read_dir(w.repo.join(".prikk/trust")).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    let (ctl, faulty) = w.faulty();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    let said = [
        (
            "the list",
            w.signer.trusted_maintainer_ids(&w.repo).map(|_| ()),
        ),
        (
            "the check",
            faulty.trusted_maintainer_ids(&w.repo).map(|_| ()),
        ),
        (
            "the history",
            w.signer.writes.tip(&w.repo, "heads/main").map(|_| ()),
        ),
    ];
    for (what, r) in said {
        prikk_probes::assert_a_damaged_chain_is_said_by_this_prikk(&w.prikk, what, &r);
    }
}

#[test]
fn where_the_check_finds_none_of_the_known_keys_adopted_nothing_is_concluded_and_nothing_adopted() {
    // X-1: over a trust store that reads as empty `check` says *not adopted* for every id, and a closed current branch
    // keeps `list` from saying anything. Neither a retirement nor giving one up goes on from that.
    let Some(w) = for_retirement(world("x1-empty")) else {
        return;
    };
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("verify-dies"), "").unwrap();
    let rotation = w.retire(&signer);
    w.assert_unfinished(&rotation);
    std::fs::remove_file(ctl.join("verify-dies")).unwrap();
    let trusted = w.trusted_ids();
    std::fs::write(ctl.join("list-closed"), "").unwrap();
    std::fs::write(ctl.join("check-finds-none"), "").unwrap();
    let before = w.facts();
    let said = "none of the keys this wiki's key record knows is adopted";
    let r = w.finish(&signer);
    assert!(
        matches!(&r, Err(SignerError::Unavailable(why)) if why.contains(said)),
        "{r:?}"
    );
    let r = w.abandon(&signer);
    assert!(r.is_err() && format!("{r:?}").contains(said), "{r:?}");
    let r = signer.trusted_maintainer_ids(&w.repo);
    assert!(
        matches!(&r, Err(SignerError::Damaged(why)) if why.contains(said)),
        "{r:?}"
    );
    assert_eq!(w.facts(), before);
    assert_eq!(w.trusted_ids(), trusted, "nothing was adopted or removed");
}

#[test]
fn a_branch_created_by_the_superseded_key_is_untraceable_and_ends_the_retirement_unfinished() {
    let Some(w) = for_retirement(world("z1-create")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-create-loot");
    let said = w.act_stolen(
        &loot,
        &stolen,
        &["branch", "create", "heads/stolen", "--from", "heads/main"],
    );
    let state = World::id_after(&said, "RefState: ");
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    assert_eq!(w.signer.seals_by_superseded_keys(&w.repo).unwrap(), vec![]);
    let why = w.assert_unfinished_untraceable(&k1, &outcome, &[state.as_str()]);
    assert!(why.contains(&format!("ref state {state}")), "{why}");
}

#[test]
fn a_tag_made_by_the_superseded_key_is_untraceable_not_a_parse_failure() {
    let Some(w) = for_retirement(world("z1-tag")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-tag-loot");
    let said = w.act_stolen(
        &loot,
        &stolen,
        &["tag", "create", "tags/stolen", "--target", "heads/main"],
    );
    let tag = World::id_after(&said, "tag object: ");
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    let why = w.assert_unfinished_untraceable(&k1, &outcome, &[tag.as_str()]);
    assert!(why.contains(&format!("tag {tag}")), "{why}");
    assert!(
        !why.contains("not a clean publication-trust failure"),
        "a tag is a finding of the known shape: {why}"
    );
}

#[test]
fn the_acts_of_a_thief_beside_the_services_own_are_all_named_and_none_is_recorded() {
    let Some(w) = for_retirement(world("z1-all")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-all-loot");
    assert_eq!(w.seal_with_stolen(&loot.0, &stolen), None);
    let forged = w.tip_block();
    let tag = World::id_after(
        &w.act_stolen(
            &loot,
            &stolen,
            &["tag", "create", "tags/stolen", "--target", "heads/main"],
        ),
        "tag object: ",
    );
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    let why = w.assert_unfinished_untraceable(&k1, &outcome, &[forged.as_str(), tag.as_str()]);
    // The service's own findings are not named: its blocks and ref states up to the recorded tips are traced.
    assert!(why.contains("finding(s) of the key"), "{why}");
}

#[test]
fn a_recorded_tip_the_repository_does_not_show_is_untraceable_in_its_own_words() {
    // Z5. The key record says the key's last block of heads/main was a block the log of heads/main does not hold (a
    // repository older than the record, say). Nothing of that view is known, and the retirement says so; it does not
    // say that the service did not make anything.
    let Some(w) = for_retirement(world("z1-lost")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    assert_eq!(w.keep_rotation().old_key, OldKeyOutcome::Kept);
    let bogus = "9".repeat(64);
    w.signer
        .store
        .update_meta(&w.wiki, |m| {
            for s in &mut m.superseded {
                for tip in &mut s.views {
                    tip.block_id.clone_from(&bogus);
                }
            }
        })
        .unwrap();
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    let why = w.assert_unfinished_untraceable(&k1, &outcome, &[bogus.as_str()]);
    assert!(
        why.contains(&format!(
            "the newest block recorded for heads/main ({bogus}) is not in its history"
        )),
        "{why}"
    );
    assert!(!why.contains("did not make"), "{why}");
}

#[test]
fn the_same_retirement_with_nothing_untraceable_records_everything_and_explains_the_failure_as_before()
 {
    let Some(w) = for_retirement(world("z1-none")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    w.keep_rotation();
    w.seal_with_current_keys("sealed by the new key\n");
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    assert_eq!(outcome, OldKeyOutcome::Retired);
    assert_eq!(w.entry(&k1).excused.len(), 3);
    assert!(w.facts().retiring.is_none());
    assert_eq!(w.signer.seal_pause(&w.wiki), Ok(None));
    assert_eq!(
        w.signer.untraceable_in_unfinished_retirement(&w.repo),
        Ok(None)
    );
    assert!(!w.verify().0);
    assert!(matches!(
        w.signer.retirement_explains(&w.repo, &w.wiki),
        Ok(Some(_))
    ));
    assert!(matches!(
        crate::recover::Recover::verify_after_retirement(&w.signer, &w.wiki),
        Ok(Some(_))
    ));
}

#[test]
fn a_view_the_service_made_and_a_branch_it_sealed_on_are_traced_to_the_keys_own_history() {
    // The ref states of a view the key's service created and sealed on before the rotation are in that view's log, so
    // they are traced; the retirement records them and nothing is untraceable.
    let Some(w) = for_retirement(world("z1-views")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    let seeds = w.signer.seeds(&w.wiki);
    w.signer
        .writes
        .branch_create(&w.repo, &seeds, "heads/side", "heads/main")
        .unwrap();
    assert!(!seeds.left_over());
    w.seal_with_current_keys("on main\n");
    w.keep_rotation();
    w.seal_with_current_keys("after the rotation\n");
    let outcome = w.retire_by_id(&w.signer, &k1).unwrap();
    assert_eq!(outcome, OldKeyOutcome::Retired);
    assert!(w.facts().retiring.is_none());
    assert!(w.entry(&k1).retired);
}

#[test]
fn finishing_traces_the_same_way_when_the_removal_never_happened() {
    // The retirement stops before the removal (it fails), the thief's act is already in the history; finishing
    // removes the key itself and then refuses for the same reason as the retirement would have.
    let Some(w) = for_retirement(world("z1-finish-trusted")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-finish-trusted-loot");
    assert_eq!(w.seal_with_stolen(&loot.0, &stolen), None);
    let forged = w.tip_block();
    let (ctl, signer) = w.faulty();
    std::fs::write(ctl.join("remove-fails"), "").unwrap();
    assert!(matches!(
        w.retire_by_id(&signer, &k1).unwrap(),
        OldKeyOutcome::RetireFailed(_)
    ));
    // The key is still trusted: there is nothing to trace yet.
    assert_eq!(
        w.signer.untraceable_in_unfinished_retirement(&w.repo),
        Ok(None)
    );
    std::fs::remove_file(ctl.join("remove-fails")).unwrap();
    match w.finish(&signer) {
        Err(SignerError::Refused(text)) => {
            assert!(text.contains(crate::UNTRACEABLE_SENTENCE), "{text}");
            assert!(text.contains(&forged), "{text}");
        }
        other => panic!("{other:?}"),
    }
    // The key was removed by that finish, and the wiki is in the state of every other untraceable retirement.
    assert!(!w.trusted_ids().contains(&k1));
    assert!(w.facts().retiring.is_some());
    assert!(w.entry(&k1).excused.is_empty());
    assert!(w.signer.seal_pause(&w.wiki).unwrap().is_some());
}

#[test]
fn a_failure_by_publication_trust_that_no_retirement_recorded_does_not_send_anyone_to_recover() {
    // Z2. K2's key was removed from the repository's trust by hand (`prikk trust maintainer remove`): `verify` fails
    // by publication trust on findings no retirement recorded. `inklkunn wiki recover` does not cure that, and a
    // retirement's refusal must not say it does.
    let Some(w) = for_retirement(world("z2-text")) else {
        return;
    };
    let k1 = w.facts().maintainer_key_id;
    w.keep_rotation();
    let k2 = w.facts().maintainer_key_id;
    w.seal_with_current_keys("sealed by the second key\n");
    w.keep_rotation();
    assert!(w.verify().0);
    let o = w.prikk(&["trust", "maintainer", "remove", "--key-id", &k2]);
    assert!(o.status.success());
    assert!(
        !w.verify().0,
        "the second key's blocks have no trusted signature"
    );
    let r = w.retire_by_id(&w.signer, &k1);
    match &r {
        Err(SignerError::Refused(text)) => {
            assert!(text.contains("does not cure"), "{text}");
            assert!(text.contains("docs/KEYS.md"), "{text}");
            assert!(!text.contains("run `inklkunn wiki recover"), "{text}");
        }
        other => panic!("{other:?}"),
    }
    let rotated = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire);
    match &rotated {
        Err(SignerError::Refused(text)) => {
            assert!(text.contains("does not cure"), "{text}");
            assert!(!text.contains("run `inklkunn wiki recover"), "{text}");
        }
        other => panic!("{other:?}"),
    }
    assert!(w.facts().retiring.is_none(), "nothing was begun");
}

#[test]
fn a_rotation_that_retires_the_replaced_key_does_not_trace_a_kept_keys_acts_to_it() {
    // K1 was kept at the first rotation and a thief sealed with it; the second rotation retires K2, the key it
    // replaces. K2 did nothing untraceable, and K1's late block (K1 is still trusted) is not K2's to name.
    let Some(w) = for_retirement(world("z1-rotate-retire")) else {
        return;
    };
    let (k1, loot, stolen) = w.kept_and_stolen("z1-rotate-retire-loot");
    assert_eq!(w.seal_with_stolen(&loot.0, &stolen), None);
    let k2 = w.facts().maintainer_key_id;
    let rotation = w
        .signer
        .rotate_keys(&crate::KeyAuthority::for_tests(), &w.repo, OldKey::Retire)
        .unwrap();
    assert_eq!(rotation.previous_maintainer_key_id, k2);
    assert_eq!(rotation.old_key, OldKeyOutcome::Retired);
    assert!(w.entry(&k2).retired);
    assert!(!w.entry(&k1).retired, "K1 stays trusted");
}

/// A write that names a **closed** ref is refused by prikk 0.65.0 before its first write, with advice to reopen it (M0-28). The
/// signer says it in its own words (`heads/main`: the closed-`heads/main` error it has; any other view: a closed view), carries
/// none of prikk's advice, and the ref stays closed. The closed ref is reached by the signer's own `commit` directly: the
/// acceptance's own steps (`worktree-status`, `branch switch`) refuse before they get there, so only a ref closed between them
/// and the `commit` meets this sentence.
#[test]
fn a_commit_onto_a_closed_ref_is_said_in_inklkunns_words_without_prikks_advice_and_the_ref_stays_closed()
 {
    let Some(w) = world_065("m28-closed-ref") else {
        return;
    };
    let seeds = w.signer.seeds(&w.wiki);
    w.signer
        .writes
        .branch_create(&w.repo, &seeds, "heads/side", "heads/main")
        .unwrap();
    assert!(!seeds.left_over());
    let loot = dir(&std::env::temp_dir(), "m28-closed-ref-loot");
    let ids = w.steal_seeds(&loot.0);
    let by_hand = |args: &[&str]| {
        let out = Command::new(&w.prikk)
            .args(args)
            .current_dir(&w.repo)
            .env("PRIKK_MAINTAINER_KEY_ID", &ids.1)
            .env("PRIKK_MAINTAINER_SEED_FILE", loot.0.join("maintainer.seed"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "prikk {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let message = Message::system(
        Summary::from_text("A change").unwrap(),
        SystemLabel::inklkunn(),
    )
    .to_text();
    let closed = |view: &str| {
        by_hand(&["branch", "list", "--all"])
            .lines()
            .any(|l| l.contains(&format!("{view} ")) && l.ends_with("(closed)"))
    };
    let commit_onto = |view: &str| {
        std::fs::write(w.repo.join("Other.md"), format!("# {view}\n")).unwrap();
        let seeds = w.signer.seeds(&w.wiki);
        let r = w.signer.writes.commit(&w.repo, &seeds, view, &message, 0);
        assert!(!seeds.left_over());
        r
    };
    // `heads/main` closed, the current branch another (open) one.
    by_hand(&["branch", "switch", "heads/side"]);
    by_hand(&["branch", "close", "heads/main"]);
    let said = match commit_onto("heads/main") {
        Err(e @ SignerError::CurrentBranchClosed { .. }) => e,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        said,
        SignerError::CurrentBranchClosed {
            branch: "heads/main".to_owned()
        }
    );
    let shown = said.to_string();
    assert!(
        shown.starts_with("`heads/main` was closed outside inklkunn")
            && !shown.contains("current branch")
            && shown.contains("inklkunn does not open `heads/main` again")
            && !shown.contains("reopen")
            && !shown.contains("opens it again"),
        "{shown}"
    );
    assert!(closed("heads/main"), "heads/main stays closed");
    // A view closed, the current branch that very view's.
    by_hand(&["branch", "close", "heads/side"]);
    let said = match commit_onto("heads/side") {
        Err(e @ SignerError::ViewClosed { .. }) => e,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        said,
        SignerError::ViewClosed {
            view: "heads/side".to_owned()
        }
    );
    let shown = said.to_string();
    assert!(
        shown.contains("was closed outside inklkunn")
            && !shown.contains("reopen")
            && !shown.contains("opens it again"),
        "{shown}"
    );
    assert!(closed("heads/side"), "heads/side stays closed");
}
