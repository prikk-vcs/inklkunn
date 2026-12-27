//! What an acceptance **through core** comes to over a repository that was changed outside inklkunn: a branch closed by
//! hand (maintenance M0-8) and a trust chain that was cut (M0-9: written to or not by the format), and what recovery
//! then does with a patch that stayed queued (M0-13) and with a seal that could not be confirmed (M0-15). The real prikk, the real signer, driver, records and
//! acceptor; it is here and not in `inklkunn-core` because only this crate may spawn a process (the boundary gate).
//! Self-skips with a visible line when prikk is not on `PATH`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/prikk_probes.rs"]
mod prikk_probes;

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use inklkunn_core::acceptance::words;
use inklkunn_core::proposal::{NewComment, ProposalEdit, ProposalService, QuotaConfig};
use inklkunn_core::{
    AcceptFailure, AcceptStep, AcceptanceParts, Authorizer, CheckOutcome, IdentityAuthority,
    KeyAuthority, LeaseConfig, Principal, ProposalAcceptor, ReadConfig, ReadError, ReadService,
    Recover, Recovery, RecoveryMode, RecoveryOutcome, RecoveryParts, RecoveryReport, Signer,
    SignerConfig, StoreAuthz, StoreLedger, SystemActs, Verifier, WikiLeases, Witnesses,
    WriteLeases, create_wiki,
};
use inklkunn_prikk::{Admission, PrikkCli, Sandbox, Storage};
use inklkunn_store::{
    AcceptanceOutcome, AcceptanceStore, Account, AccountId, AccountStore, ActStore, DisplayName,
    FileChange, NewWiki, ProposalId, ProposalState, Role, RoleGrant, RoleStore, RootLayout, Slug,
    SqliteStore, ViewKind, WikiRecord,
};

const HOME: &str = "---\ntitle: Home\nid: p-home\n---\n\nOne.\n\nTwo.\n\nThree.\n";

fn authority() -> &'static IdentityAuthority {
    static AUTHORITY: std::sync::OnceLock<IdentityAuthority> = std::sync::OnceLock::new();
    AUTHORITY.get_or_init(|| IdentityAuthority::claim().expect("claimed once"))
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir_under(base: &Path, tag: &str) -> Dir {
    let p = base.join(format!("inklkunn-co-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("dir");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("private");
    Dir(p)
}

/// Every file under the repository directory, `.prikk` included, with what it holds. Lock files are left out: a reader
/// makes and removes its own.
fn files_under(repo: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![repo.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_none_or(|e| e != "lock") {
                files.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// A wiki with one page, made through the service's own paths, and the people who write it.
struct World {
    prikk: PathBuf,
    tmp: Dir,
    _shm: Dir,
    store: Arc<SqliteStore>,
    storage: Arc<PrikkCli>,
    signer: Arc<Signer>,
    leases: Arc<WikiLeases>,
    layout: RootLayout,
    reads: Arc<ReadService>,
    proposals: Arc<ProposalService>,
    witnesses: Arc<Witnesses>,
    wiki: WikiRecord,
    repo: PathBuf,
    maintainer: AccountId,
    contributor: AccountId,
}

impl World {
    fn new(prikk: PathBuf, tag: &str) -> Option<World> {
        if !Path::new("/dev/shm").is_dir() {
            println!("skipping: no /dev/shm here");
            return None;
        }
        let tmp = dir_under(&std::env::temp_dir(), tag);
        let shm = dir_under(Path::new("/dev/shm"), tag);
        let secret = tmp.0.join("secret");
        std::fs::write(&secret, "an operator secret long enough for the tests\n").unwrap();
        let layout = RootLayout::new(tmp.0.join("root"));
        let store = Arc::new(SqliteStore::open(&tmp.0.join("store.sqlite")).expect("the store"));
        let write_leases = WriteLeases::new(layout.clone());
        let mut cfg = SignerConfig::new(
            &prikk,
            Sandbox::Unconfined,
            layout.clone(),
            tmp.0.join("keys"),
            &secret,
            &shm.0,
        );
        cfg.cheap_derivation = true;
        let ledger = Arc::new(StoreLedger::new(store.clone(), store.clone()));
        let signer = Arc::new(
            Signer::open_creating_store(cfg, ledger)
                .expect("signer")
                .with_leases(&write_leases),
        );
        let storage = Arc::new(
            PrikkCli::open(
                &prikk,
                Sandbox::Unconfined,
                Admission::new(1 << 30, 64 << 20, Duration::from_millis(500)),
            )
            .expect("prikk at the floor"),
        );
        let leases = WikiLeases::new(
            write_leases,
            store.clone(),
            "parent",
            LeaseConfig::default(),
        );
        let reads = Arc::new(
            ReadService::new(
                storage.clone(),
                store.clone(),
                store.clone(),
                store.clone(),
                layout.clone(),
                ReadConfig::default(),
                None,
            )
            .with_tombstones(Arc::new(inklkunn_core::tombstone::Tombstones::new(
                store.clone(),
                store.clone(),
                store.clone(),
            ))),
        );
        let authorizer = || {
            Authorizer::new(
                Arc::new(StoreAuthz::new(store.clone(), store.clone()).with_rules(reads.clone())),
                store.clone(),
            )
        };
        let proposals = Arc::new(ProposalService::new(
            store.clone(),
            store.clone(),
            store.clone(),
            authorizer(),
            reads.clone(),
            QuotaConfig::default(),
        ));
        let witnesses = Arc::new(Witnesses::new(&prikk, Sandbox::Unconfined, layout.clone()));
        let created = create_wiki(
            &*store,
            &*store,
            &layout,
            &*signer,
            &*storage,
            NewWiki::new(
                Slug::new(tag).unwrap(),
                DisplayName::new(&format!("Wiki {tag}")).unwrap(),
            ),
            "0.0.0",
            &KeyAuthority::for_tests(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let wiki = created.record.clone();
        let person = |name: &str, role: Role| {
            let id = AccountId::new();
            store
                .add_account(&Account {
                    id: id.clone(),
                    display_name: DisplayName::new(name).unwrap().into(),
                    local: None,
                    created_at: 1,
                    disabled: false,
                })
                .unwrap();
            store
                .grant(RoleGrant {
                    account: id.clone(),
                    wiki: wiki.id.clone(),
                    role,
                    granted_by: None,
                    granted_at: 1,
                })
                .unwrap();
            id
        };
        let maintainer = person("Maya Maintainer", Role::Maintainer);
        let contributor = person("Noor Contributor", Role::Contributor);
        // One page, as an import writes it.
        let folder = dir_under(&std::env::temp_dir(), &format!("{tag}-folder"));
        std::fs::create_dir_all(folder.0.join("pages")).unwrap();
        std::fs::write(folder.0.join("pages/Home.md"), HOME).unwrap();
        let acts = SystemActs::new(
            authorizer(),
            store.clone(),
            store.clone(),
            storage.clone(),
            layout.clone(),
            signer.clone(),
            leases.clone(),
        );
        let have =
            inklkunn_core::import::wiki_state(&*storage, &layout, &wiki, &ReadConfig::default())
                .unwrap();
        let plan =
            inklkunn_core::import::plan_folder(&folder.0, &have, false, &ReadConfig::default())
                .unwrap();
        inklkunn_core::import::run_import(&acts, &wiki, &plan).unwrap_or_else(|e| panic!("{e}"));
        let repo = layout.repo_dir(&wiki.id);
        Some(World {
            prikk,
            tmp,
            _shm: shm,
            store,
            storage,
            signer,
            leases,
            layout,
            reads,
            proposals,
            witnesses,
            wiki,
            repo,
            maintainer,
            contributor,
        })
    }

    fn who(&self, id: &AccountId) -> Principal {
        Principal::session(authority(), id.clone())
    }

    fn acceptor(&self) -> ProposalAcceptor {
        ProposalAcceptor::new(AcceptanceParts {
            proposals: self.proposals.clone(),
            acceptances: self.store.clone(),
            acts: self.store.clone(),
            roles: self.store.clone(),
            accounts: self.store.clone(),
            storage: self.storage.clone(),
            layout: self.layout.clone(),
            signer: self.signer.clone(),
            leases: self.leases.clone(),
            reads: self.reads.clone(),
        })
    }

    /// A proposal on `view` that puts `to` in place of `from` in the page, held for review.
    fn propose(&self, view: &str, from: &str, to: &str) -> ProposalId {
        let who = self.who(&self.contributor);
        let edit = ProposalEdit {
            summary: format!("Say {to}"),
            files: vec![FileChange {
                path: "pages/Home.md".to_owned(),
                text: Some(HOME.replace(from, to)),
            }],
            ..ProposalEdit::default()
        };
        let draft = self
            .proposals
            .create(&who, &self.wiki, Some(view), edit)
            .unwrap();
        self.proposals
            .submit(&who, &self.wiki, &draft.id)
            .unwrap()
            .id
    }

    fn accept(&self, proposal: &ProposalId) -> Result<(), AcceptFailure> {
        self.acceptor()
            .accept(&self.who(&self.maintainer), &self.wiki, proposal, 1)
            .map(|_| ())
    }

    fn state(&self, proposal: &ProposalId) -> ProposalState {
        self.proposals
            .get(&self.who(&self.maintainer), &self.wiki, proposal)
            .unwrap()
            .state
    }

    /// The words of the failed acceptances recorded for `proposal`.
    fn recorded(&self, proposal: &ProposalId) -> Vec<String> {
        self.store
            .acceptances_of(proposal, 1)
            .unwrap()
            .into_iter()
            .filter_map(|e| match e.result?.outcome {
                AcceptanceOutcome::Failed { word } => Some(word),
                AcceptanceOutcome::Sealed { .. } => None,
            })
            .collect()
    }

    fn flagged(&self) -> bool {
        self.store.recovery_flag(&self.wiki.id).unwrap().is_some()
    }

    /// A second view, made by the service.
    fn side_view(&self) {
        self.acceptor()
            .create_view(
                &self.who(&self.maintainer),
                &self.wiki,
                "side",
                None,
                ViewKind::Experimental,
            )
            .unwrap_or_else(|e| panic!("{e}"));
        self.reads.forget_wiki(&self.wiki);
    }

    /// `prikk <args>` in the repository, as a person who can write its files runs it: with a maintainer key of their
    /// own, which the first call makes and adopts with no key of the wiki's.
    fn by_hand(&self, args: &[&str]) -> String {
        let seed = self.tmp.0.join("hand.seed");
        let run = |args: &[&str]| {
            let out = Command::new(&self.prikk)
                .args(args)
                .current_dir(&self.repo)
                .env("PRIKK_MAINTAINER_SEED_FILE", &seed)
                .output()
                .expect("prikk runs");
            assert!(
                out.status.success(),
                "prikk {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        if !seed.is_file() {
            let seed_arg = seed.to_str().unwrap();
            run(&["key", "generate", "--out", seed_arg]);
            let public = run(&["key", "public", "--seed-file", seed_arg]);
            let public = public
                .lines()
                .find_map(|l| l.strip_prefix("public key: "))
                .expect("the public key")
                .trim()
                .to_owned();
            let id = std::fs::read_to_string(format!("{seed_arg}.key-id")).unwrap();
            run(&[
                "trust",
                "maintainer",
                "add",
                "--key-id",
                id.trim(),
                "--public-key",
                &public,
            ]);
        }
        let said = run(args);
        self.reads.forget_wiki(&self.wiki);
        said
    }

    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        files_under(&self.repo)
    }

    fn checked(&self) -> inklkunn_core::Checked {
        let verifier = Verifier::new(
            self.storage.clone(),
            self.store.clone(),
            self.layout.clone(),
        );
        verifier.flag_format_markers_in(self.store.clone());
        verifier.check_unthrottled(&self.wiki)
    }

    fn recovery(&self) -> Recovery {
        Recovery::new(RecoveryParts {
            acceptances: self.store.clone(),
            acts: self.store.clone(),
            proposals: self.store.clone(),
            storage: self.storage.clone(),
            witnesses: self.witnesses.clone(),
            signer: self.signer.clone() as Arc<dyn Recover>,
            leases: self.leases.clone(),
            layout: self.layout.clone(),
            audit: self.store.clone(),
        })
    }

    fn recover(&self, mode: RecoveryMode) -> RecoveryReport {
        self.recovery()
            .recover(&self.wiki, mode)
            .expect("recovery answers")
    }

    fn plan(&self) -> Vec<String> {
        self.recover(RecoveryMode::PlanOnly).lines()
    }
}

/// A view that is not the current one, closed by hand: the acceptance says so in a word of its own before the signer
/// is asked, nothing is written, the wiki is not flagged and checks as before, and `recover --plan` tells the operator.
/// With `with_history` the closed view holds a change of its own.
fn a_closed_view(prikk: PathBuf, tag: &str, with_history: bool) {
    let Some(w) = World::new(prikk, tag) else {
        return;
    };
    w.side_view();
    if with_history {
        let first = w.propose("heads/side", "One.", "Uno.");
        w.accept(&first).expect("accepted on the view");
        // Leave the view: the next acceptance switches the worktree back.
        let back = w.propose("heads/main", "Two.", "Dos.");
        w.accept(&back).expect("accepted on the default view");
    }
    let pending = w.propose("heads/side", "Three.", "Tres.");
    w.by_hand(&["branch", "close", "heads/side"]);
    let before = w.files();

    let err = w.accept(&pending).unwrap_err();
    assert!(
        matches!(&err, AcceptFailure::ViewClosed { view, whole_wiki: false } if view == "heads/side"),
        "{err:?}"
    );
    assert_eq!(err.word(), words::VIEW_CLOSED);
    let said = err.to_string();
    assert!(
        said.contains("the view `heads/side` was closed outside inklkunn")
            && said.contains("treat this wiki's maintainer key as exposed"),
        "{said}"
    );
    assert_eq!(w.state(&pending), ProposalState::HeldForReview);
    assert!(w.recorded(&pending).is_empty());
    assert_eq!(w.files(), before, "nothing was written");
    assert!(!w.flagged());

    // The other view still takes changes.
    let other = w.propose("heads/main", "One.", "Eins.");
    w.accept(&other)
        .expect("the default view still takes changes");
    let checked = w.checked();
    assert!(
        matches!(checked.outcome, CheckOutcome::Verified) && !w.flagged(),
        "{:?}",
        checked.outcome
    );
    let plan = w.plan();
    assert!(
        plan.iter()
            .any(|l| l.contains("note: the view `heads/side` was closed outside inklkunn"))
            && plan.iter().any(|l| l.contains("nothing to do")),
        "{plan:#?}"
    );
}

#[test]
fn a_closed_view_has_a_word_of_its_own_on_the_first_prikk_on_path() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    a_closed_view(prikk, "view-first", false);
}

#[test]
fn a_closed_view_with_changes_of_its_own_leaves_the_wiki_checking_on_prikk_0_57_0_and_newer() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    a_closed_view(prikk, "view-057", true);
}

/// The current branch closed by hand: an acceptance on another view reaches the signer and is recorded failed with the
/// word of a history that takes no changes, not *refused*.
fn a_closed_current_branch(prikk: PathBuf, tag: &str) {
    let Some(w) = World::new(prikk, tag) else {
        return;
    };
    w.side_view();
    let first = w.propose("heads/side", "One.", "Uno.");
    w.accept(&first)
        .expect("accepted: the current branch is now the view");
    let pending = w.propose("heads/main", "Two.", "Dos.");
    w.by_hand(&["branch", "close", "heads/side"]);
    let before = w.files();

    let answer = w.accept(&pending);
    prikk_probes::assert_an_acceptance_over_a_closed_current_branch(&w.prikk, answer.is_err());
    // From prikk 0.67.0 the closed current branch is read and the view written is another: the acceptance is sealed, the file is
    // the new one and not `heads/side`'s older text, the wiki checks and is not flagged, and no word of a blocked history is
    // recorded (P67-1).
    let err = match answer {
        Ok(()) => {
            assert_eq!(w.state(&pending), ProposalState::Accepted);
            assert!(w.recorded(&pending).is_empty());
            let home = std::fs::read_to_string(w.repo.join("pages/Home.md")).unwrap();
            assert!(home.contains("Dos.") && !home.contains("Uno."), "{home}");
            assert!(
                matches!(w.checked().outcome, CheckOutcome::Verified) && !w.flagged(),
                "checked"
            );
            return;
        }
        Err(err) => err,
    };
    let AcceptFailure::Failed { word, detail, .. } = &err else {
        panic!("{err:?}");
    };
    assert_eq!(*word, words::HISTORY_BLOCKED, "{detail}");
    assert!(
        detail.contains("current branch, `heads/side`, was closed outside inklkunn")
            && detail.contains("treat this wiki's maintainer key as exposed")
            && detail.contains("Keep what you moved until the wiki takes changes again"),
        "{detail}"
    );
    assert_eq!(w.recorded(&pending), [words::HISTORY_BLOCKED]);
    assert_eq!(w.state(&pending), ProposalState::HeldForReview);
    assert_eq!(w.files(), before, "nothing was written");
    assert!(!w.flagged());
}

#[test]
fn a_closed_current_branch_is_recorded_with_its_own_word_on_the_first_prikk_on_path() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    a_closed_current_branch(prikk, "current-first");
}

#[test]
fn a_closed_current_branch_is_recorded_with_its_own_word_on_prikk_0_57_0_and_newer() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    a_closed_current_branch(prikk, "current-057");
}

/// The default view closed by hand while another branch is current: no change to the wiki can be signed, which is what
/// the acceptor of a change on any view is told.
#[test]
fn a_closed_default_view_blocks_the_whole_wiki() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    let Some(w) = World::new(prikk, "default") else {
        return;
    };
    w.side_view();
    let first = w.propose("heads/side", "One.", "Uno.");
    w.accept(&first)
        .expect("accepted: the current branch is now the view");
    let on_side = w.propose("heads/side", "Two.", "Dos.");
    let on_main = w.propose("heads/main", "Two.", "Zwei.");
    w.by_hand(&["branch", "close", "heads/main"]);
    let before = w.files();
    for pending in [&on_side, &on_main] {
        let err = w.accept(pending).unwrap_err();
        assert_eq!(err.word(), words::HISTORY_BLOCKED, "{err:?}");
        assert_eq!(w.state(pending), ProposalState::HeldForReview);
    }
    assert_eq!(w.files(), before, "nothing was written");
    assert!(!w.flagged());
    // The wiki's pages are the default view's: a reader is served none of them. The other view still reads.
    w.reads.forget_wiki(&w.wiki);
    assert!(matches!(
        w.reads.title_index(&w.wiki, None),
        Err(ReadError::NoSuchView(_))
    ));
    w.reads
        .title_index(&w.wiki, Some("heads/side"))
        .expect("the other view reads");
}

/// A closed default view **with the authorizer the server builds** (maintenance M0-16). The rules are read from the
/// closed view's newest block, so a maintainer's acceptance reaches the acceptor, which says *history blocked*, and a
/// comment is made; before, the rules could not be read, and everyone was refused by role. The rules still decide, and
/// no page of the view is read.
#[test]
fn with_the_wikis_rules_a_closed_default_view_blocks_history_and_refuses_nobody_by_role() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    let Some(w) = World::new(prikk, "served") else {
        return;
    };
    w.side_view();
    let on_main = w.propose("heads/main", "Two.", "Zwei.");
    w.by_hand(&["branch", "close", "heads/main"]);
    w.reads.forget_wiki(&w.wiki);
    let before = w.files();

    w.reads
        .rules_of(&w.wiki)
        .expect("the closed view's rules are read");
    let err = w.accept(&on_main).unwrap_err();
    assert_eq!(err.word(), words::HISTORY_BLOCKED, "{err:?}");
    assert_eq!(w.state(&on_main), ProposalState::HeldForReview);
    let by_the_contributor = w
        .acceptor()
        .accept(&w.who(&w.contributor), &w.wiki, &on_main, 1)
        .map(|_| ())
        .unwrap_err();
    assert_ne!(
        by_the_contributor.word(),
        words::HISTORY_BLOCKED,
        "the rules still decide who may accept: {by_the_contributor:?}"
    );
    w.proposals
        .comment(
            &w.who(&w.contributor),
            &w.wiki,
            &on_main,
            NewComment {
                body: "Waiting for the repair.".to_owned(),
                parent: None,
                anchor: None,
            },
        )
        .expect("a record needs no signature");
    assert_eq!(w.files(), before, "nothing was written to the repository");

    assert!(w.reads.view_is_closed(&w.wiki, "heads/main"));
    assert!(!w.reads.view_is_closed(&w.wiki, "heads/side"));
    assert!(!w.reads.view_is_closed(&w.wiki, "heads/nowhere"));
    assert!(matches!(
        w.reads.title_index(&w.wiki, None),
        Err(ReadError::NoSuchView(_))
    ));
}

/// When the chain is cut, in an acceptance.
#[derive(Debug, Clone, Copy)]
enum Cut {
    /// Before the acceptance begins: core's own read of the view meets it, and the signer is not asked.
    Before,
    /// After core's records are made, just before the signer is asked: the signer's own write sequence meets it.
    UnderTheSigner,
}

fn cut_the_chain(repo: &Path) {
    for entry in std::fs::read_dir(repo.join(".prikk/trust")).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
}

/// A trust chain that is cut (M0-9), met by core's read or by the signer, and the next check flags the wiki. What is
/// written is by the prikk that made the wiki, and asserted in its probe module: nothing where the chain is anchored.
fn an_acceptance_on_a_cut_chain(prikk: PathBuf, tag: &str, cut: Cut) {
    let Some(w) = World::new(prikk, tag) else {
        return;
    };
    let pending = w.propose("heads/main", "One.", "Uno.");
    let at_the_cut = Arc::new(Mutex::new(BTreeMap::new()));
    let mut acceptor = w.acceptor();
    match cut {
        Cut::Before => {
            cut_the_chain(&w.repo);
            w.reads.forget_wiki(&w.wiki);
            *at_the_cut.lock().unwrap() = w.files();
        }
        Cut::UnderTheSigner => {
            let (seen, repo) = (at_the_cut.clone(), w.repo.clone());
            acceptor = acceptor.with_observer(Arc::new(move |at: AcceptStep| {
                if at == AcceptStep::IntentRecorded {
                    cut_the_chain(&repo);
                    *seen.lock().unwrap() = files_under(&repo);
                }
            }));
        }
    }
    let said = acceptor.accept(&w.who(&w.maintainer), &w.wiki, &pending, 1);
    let before = at_the_cut.lock().unwrap().clone();
    assert!(!before.is_empty(), "the chain was cut");
    prikk_probes::assert_an_acceptance_on_a_cut_chain_by_this_prikk(
        &w.prikk,
        &said,
        w.files() == before,
        w.storage.status(&w.repo).unwrap().queue.count,
    );
    assert_eq!(w.state(&pending), ProposalState::HeldForReview);

    let checked = w.checked();
    assert!(w.flagged(), "{:?}", checked.outcome);
}

#[test]
fn an_acceptance_on_a_chain_cut_before_it_flags_the_wiki_and_writes_nothing_on_an_anchored_chain() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    an_acceptance_on_a_cut_chain(prikk, "chain-before", Cut::Before);
}

#[test]
fn an_acceptance_whose_chain_is_cut_under_the_signer_writes_nothing_on_an_anchored_chain() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    an_acceptance_on_a_cut_chain(prikk, "chain-under", Cut::UnderTheSigner);
}

/// **Not *your role*** (M0-17). With the trust chain cut and the server's authorizer reading the wiki's rules (`.with_rules`),
/// a contributor who proposes a change is told the facts could not be read, and that it is damage: before, the rules could not
/// be read, the refusal had no reason, and the page said *your role does not include this*. The same wiki, whose chain is
/// whole, is not told that.
#[test]
fn a_proposal_after_a_cut_chain_is_not_refused_as_a_matter_of_role() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    let Some(w) = World::new(prikk.clone(), "chain-facts") else {
        return;
    };
    let who = w.who(&w.contributor);
    let edit = || ProposalEdit {
        summary: "Say Uno".to_owned(),
        files: vec![FileChange {
            path: "pages/Home.md".to_owned(),
            text: Some(HOME.replace("One.", "Uno.")),
        }],
        ..ProposalEdit::default()
    };
    w.proposals
        .create(&who, &w.wiki, Some("heads/main"), edit())
        .expect("a whole chain: a contributor proposes");
    cut_the_chain(&w.repo);
    w.reads.forget_wiki(&w.wiki);
    let said = w
        .proposals
        .create(&who, &w.wiki, Some("heads/main"), edit())
        .map(|_| ());
    prikk_probes::assert_a_proposal_after_a_cut_chain(&prikk, &said);
}

/// Without `.prikk/cache/`, which a read of prikk's may rewrite and which holds no history, queue or trust.
fn without_prikks_caches(mut files: BTreeMap<PathBuf, Vec<u8>>) -> BTreeMap<PathBuf, Vec<u8>> {
    files.retain(|path, _| !path.to_string_lossy().contains("/.prikk/cache/"));
    files
}

/// A patch queued over a cut chain on a wiki below format 10 (M0-9's row) is never sealed and never dropped (M0-13):
/// recovery stops, names the patch and the proposal, and changes nothing.
fn a_patch_queued_over_a_cut_chain_is_left_queued_and_named(prikk: PathBuf, tag: &str) {
    let Some(w) = World::new(prikk, tag) else {
        return;
    };
    prikk_probes::assert_marker_is_below_10(&w.repo);
    let pending = w.propose("heads/main", "One.", "Uno.");
    cut_the_chain(&w.repo);
    w.reads.forget_wiki(&w.wiki);
    let said = w.accept(&pending);
    let Err(AcceptFailure::Incomplete {
        acceptance,
        flagged: true,
        ..
    }) = &said
    else {
        panic!("{said:?}");
    };
    let queued = w.storage.status(&w.repo).unwrap().queue;
    assert_eq!(queued.count, 1);
    let named = format!(
        "the queued patch {} is the change of proposal {pending} (acceptance {acceptance}); recovery has not sealed it and does not remove it",
        queued.patches.first().expect("one patch").patch_id
    );
    let before = without_prikks_caches(w.files());
    for mode in [RecoveryMode::PlanOnly, RecoveryMode::Run] {
        let report = w.recover(mode);
        let lines = report.lines();
        assert!(report.plan.stop.is_some(), "{lines:#?}");
        assert!(
            report.plan.steps.is_empty() && report.done.is_empty(),
            "{lines:#?}"
        );
        assert!(lines.iter().any(|l| l.contains(&named)), "{lines:#?}");
    }
    assert!(matches!(
        w.recover(RecoveryMode::Run).outcome,
        RecoveryOutcome::Stopped { .. }
    ));
    assert_eq!(
        without_prikks_caches(w.files()),
        before,
        "nothing was written"
    );
    assert_eq!(w.storage.status(&w.repo).unwrap().queue.count, 1);
    assert_eq!(w.state(&pending), ProposalState::HeldForReview);
    assert!(w.flagged());
}

#[test]
fn a_patch_queued_over_a_cut_chain_is_left_queued_and_named_on_a_prikk_before_0_57_0() {
    let Some(prikk) = prikk_probes::prikk_older_than_057() else {
        return;
    };
    a_patch_queued_over_a_cut_chain_is_left_queued_and_named(prikk, "queued-old");
}

#[test]
fn a_patch_queued_over_a_cut_chain_is_left_queued_and_named_on_prikk_0_57_0_and_newer() {
    let dir = dir_under(&std::env::temp_dir(), "queued-new-prikk");
    let Some(stand_in) = prikk_probes::prikk_057_making_a_format_below_10(&dir.0) else {
        return;
    };
    a_patch_queued_over_a_cut_chain_is_left_queued_and_named(stand_in, "queued-new");
}

/// A `commit` that leaves a file out (prikk's modification-time defect: a stand-in puts the old time back on one file
/// just before it), then the seal and its `verify`: the change is signed and not confirmed. Recovery restores nothing
/// over the file that differs, names it and the proposal, and keeps the flag; the plan that is recorded names no path.
/// What it then tells the operator to do ends with a wiki that takes changes again (M0-15).
fn a_left_out_edit_is_not_restored_over(real: PathBuf, tag: &str) {
    let ctl = dir_under(&std::env::temp_dir(), &format!("{tag}-ctl"));
    let stand_in = ctl.0.join("prikk");
    inklkunn_prikk::test_support::write_stand_in(
        &stand_in,
        &format!(
            "#!/bin/sh\nif [ \"$1\" = commit ] && [ -f '{c}/time' ]; then touch -r '{c}/time' pages/Home.md; rm '{c}/time'; fi\nexec '{p}' \"$@\"\n",
            c = ctl.0.display(),
            p = real.display()
        ),
    );
    let Some(w) = World::new(stand_in, tag) else {
        return;
    };
    let edit = ProposalEdit {
        summary: "Two files".to_owned(),
        files: vec![
            FileChange {
                path: "pages/Home.md".to_owned(),
                text: Some(HOME.replace("One.", "Uno.")),
            },
            FileChange {
                path: "pages/Other.md".to_owned(),
                text: Some("---\ntitle: Other\nid: p-other\n---\n\nOther.\n".to_owned()),
            },
        ],
        ..ProposalEdit::default()
    };
    let who = w.who(&w.contributor);
    let draft = w.proposals.create(&who, &w.wiki, None, edit).unwrap();
    let pending = w.proposals.submit(&who, &w.wiki, &draft.id).unwrap().id;
    // The cache holds the page as it is now (0.57.0 and later keep no entry for a file just written, so one is asked
    // for; an older prikk has no such flag, and keeps the entry from its own commit).
    let _ = Command::new(&real)
        .args(["doctor", "--rebuild-caches"])
        .current_dir(&w.repo)
        .output()
        .unwrap();
    let was = std::fs::metadata(w.repo.join("pages/Home.md"))
        .unwrap()
        .modified()
        .unwrap();
    std::fs::File::create(ctl.0.join("time"))
        .unwrap()
        .set_modified(was)
        .unwrap();

    w.accept(&pending).expect("signed");
    prikk_probes::assert_a_left_out_edit_is_flagged_only_before_0_64_0(&real, w.flagged());
    let page = || std::fs::read_to_string(w.repo.join("pages/Home.md")).unwrap();
    let in_history = || {
        let out = Command::new(&real)
            .args(["cat", "--ref", "heads/main", "--path", "pages/Home.md"])
            .current_dir(&w.repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        out.stdout
    };
    if !w.flagged() {
        // From prikk 0.64.0 (the change time and the file's identity are read): the same steps record both files, `verify`
        // confirms them, and there is nothing to restore (M0-24).
        assert!(
            String::from_utf8(in_history()).unwrap().contains("Uno."),
            "the edit is in the history"
        );
        let other = Command::new(&real)
            .args(["cat", "--ref", "heads/main", "--path", "pages/Other.md"])
            .current_dir(&w.repo)
            .output()
            .unwrap();
        assert!(other.status.success(), "{other:?}");
        let verify = Command::new(&real)
            .arg("verify")
            .current_dir(&w.repo)
            .output()
            .unwrap();
        assert!(verify.status.success(), "{verify:?}");
        assert!(w.store.recovery_acts(&w.wiki.id).unwrap().is_empty());
        return;
    }
    assert!(page().contains("Uno."));
    assert_eq!(in_history(), HOME.as_bytes(), "the edit was left out");

    for mode in [RecoveryMode::PlanOnly, RecoveryMode::Run] {
        let report = w.recover(mode);
        let lines = report.lines();
        prikk_probes::assert_the_stop_after_a_left_out_edit(
            &real,
            report.plan.stop.map(|s| s.as_str()),
        );
        assert!(
            report.plan.steps.is_empty() && report.done.is_empty(),
            "{lines:#?}"
        );
        for said in [
            format!("signed and not confirmed: proposal {pending} (acceptance "),
            "differs from heads/main: \"pages/Home.md\" (modified)".to_owned(),
            "`prikk cat --ref heads/main --path <path>`".to_owned(),
        ] {
            assert!(
                lines.iter().any(|l| l.contains(&said)),
                "{said}: {lines:#?}"
            );
        }
    }
    assert!(page().contains("Uno."), "nothing was restored over it");
    assert!(w.flagged());
    let kept = w.store.recovery_acts(&w.wiki.id).unwrap();
    assert!(
        !kept.is_empty() && kept.iter().all(|e| !e.act.plan.contains("pages/Home.md")),
        "{kept:#?}"
    );

    // What the note says to do, done by hand; then the missing part is proposed again.
    std::fs::write(w.repo.join("pages/Home.md"), in_history()).unwrap();
    let report = w.recover(RecoveryMode::Run);
    assert!(
        matches!(report.outcome, RecoveryOutcome::Recovered),
        "{:#?}",
        report.lines()
    );
    assert!(!w.flagged());
    w.reads.forget_wiki(&w.wiki);
    let again = w.propose("heads/main", "One.", "Uno.");
    w.accept(&again).expect("signed");
    assert!(!w.flagged());
    assert!(String::from_utf8(in_history()).unwrap().contains("Uno."));
}

#[test]
fn a_left_out_edit_is_not_restored_over_on_the_first_prikk_on_path() {
    let Some(prikk) = prikk_probes::prikk_first() else {
        return;
    };
    a_left_out_edit_is_not_restored_over(prikk, "left-first");
}

#[test]
fn a_left_out_edit_is_not_restored_over_on_prikk_0_57_0_and_newer() {
    let Some(prikk) = prikk_probes::prikk_057() else {
        return;
    };
    a_left_out_edit_is_not_restored_over(prikk, "left-057");
}
