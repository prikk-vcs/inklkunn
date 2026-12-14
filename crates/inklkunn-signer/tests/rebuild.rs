//! The rebuild entry (RFC 013 D-4; handoff 013 RM-T4) against a real prikk: a wiki made through the signer's own entries and given a
//! few changes by acceptance, then made again beside itself as the act's list says. Self-skips with a visible line when prikk is not
//! on `PATH`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use inklkunn_prikk::sandbox::Sandbox;
use inklkunn_prikk::{Admission, Point, PrikkCli, Storage};
use inklkunn_signer::message::{Actor, BlockId, Message, Summary, SystemLabel};
use inklkunn_signer::{
    Accept, AcceptanceLedger, AcceptanceToken, BoundBlock, ExpectedMessage, LedgerError,
    PreparedChange, PreparedFile, RebuildChange, RebuildError, RebuildOp, RebuildSpec,
    RepositoryBootstrap, Signer, SignerConfig, ViewCreationAct, ViewCreationFacts,
    no_effect_digest,
};
use inklkunn_store::{AccountId, DisplayName, ProposalId, RootLayout, WikiId};

#[path = "support/prikk_probes.rs"]
mod prikk_probes;

const SECRET: &str = "an operator secret for the integration tests, long enough";

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir_under(base: &Path, tag: &str) -> Dir {
    use std::os::unix::fs::PermissionsExt;
    let p = base.join(format!("inklkunn-rb-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("dir");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("private");
    Dir(p)
}

#[derive(Default)]
struct Ledger {
    pending: Mutex<HashMap<String, ExpectedMessage>>,
}

impl AcceptanceLedger for Ledger {
    fn pending(&self, token: &AcceptanceToken) -> Result<Option<ExpectedMessage>, LedgerError> {
        Ok(self.pending.lock().unwrap().get(token.as_str()).cloned())
    }
    fn view_creation(&self, _: &ViewCreationAct) -> Result<Option<ViewCreationFacts>, LedgerError> {
        Ok(None)
    }
}

struct Fixture {
    _tmp: Dir,
    _shm: Dir,
    root: RootLayout,
    wiki: WikiId,
    repo: PathBuf,
    ledger: Arc<Ledger>,
    signer: Signer,
    prikk: PathBuf,
    first: String,
    people: (Actor, Actor),
}

fn account(name: &str) -> Actor {
    Actor::Account {
        id: AccountId::new(),
        name: DisplayName::new(name).expect("name"),
    }
}

const FIRST: [(&str, &str); 4] = [
    (
        "wiki-bundle.yaml",
        "format: portable-wiki-bundle\nversion: '0.4'\n",
    ),
    (
        "pages/Home.md",
        "---\ntitle: Home\nid: home-1\n---\n\nHello.\n",
    ),
    (
        "pages/Edit.md",
        "---\ntitle: Edit\nid: edit-1\n---\n\nbefore\n",
    ),
    (
        "pages/Move.md",
        "---\ntitle: Move\nid: move-1\n---\n\nold name\n",
    ),
];

fn fixture(tag: &str) -> Option<Fixture> {
    let real = prikk_probes::prikk_first()?;
    let tmp = dir_under(&std::env::temp_dir(), tag);
    let shm = dir_under(Path::new("/dev/shm"), tag);
    let root = RootLayout::new(tmp.0.join("root"));
    let secret_file = tmp.0.join("secret");
    std::fs::write(&secret_file, format!("{SECRET}\n")).unwrap();
    let ledger = Arc::new(Ledger::default());
    let mut cfg = SignerConfig::new(
        &real,
        Sandbox::Unconfined,
        root.clone(),
        tmp.0.join("keys"),
        &secret_file,
        &shm.0,
    );
    cfg.cheap_derivation = true;
    let signer = Signer::open_creating_store(cfg, ledger.clone()).expect("signer opens");
    let wiki = WikiId::new();
    let repo = root.prepare(&wiki).expect("directories");
    signer
        .create_repository(&repo, &inklkunn_signer::KeyAuthority::for_tests())
        .expect("repository and keys");
    for (path, text) in FIRST {
        let p = repo.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let first = Message::system(
        Summary::from_text("Create the wiki").unwrap(),
        SystemLabel::inklkunn(),
    );
    let sealed = signer
        .commit_and_seal(&repo, &first.to_text())
        .expect("the first change");
    Some(Fixture {
        _tmp: tmp,
        _shm: shm,
        root,
        wiki,
        repo,
        ledger,
        signer,
        prikk: real,
        first: sealed.block_id,
        people: (account("Aiko Tanaka"), account("Ben")),
    })
}

fn file(path: &str, content: Option<&str>) -> PreparedFile {
    PreparedFile {
        path: PathBuf::from(path),
        content: content.map(|c| c.as_bytes().to_vec()),
    }
}

impl Fixture {
    fn storage(&self) -> PrikkCli {
        PrikkCli::open(
            self.prikk.as_os_str(),
            Sandbox::Unconfined,
            Admission::new(1 << 30, 64 << 20, Duration::from_millis(200)),
        )
        .expect("prikk")
    }

    fn tip(&self, view: &str) -> String {
        self.storage()
            .history(&self.repo, &Point::View(view.to_owned()), Some(1))
            .unwrap()
            .blocks[0]
            .block_id
            .clone()
    }

    /// One acceptance on `heads/main`.
    fn accept(&self, files: Vec<PreparedFile>, renames: &[(&str, &str)]) -> String {
        let proposal = ProposalId::new();
        let base = BlockId::new(&self.tip("heads/main")).unwrap();
        let message = Message::proposal(
            Summary::from_text("Improve the wiki").unwrap(),
            proposal.clone(),
            self.people.0.clone(),
            self.people.1.clone(),
            base.clone(),
        )
        .unwrap();
        let token = AcceptanceToken::new(format!("acceptance-{proposal}"));
        let change = PreparedChange {
            files,
            renames: renames
                .iter()
                .map(|(a, b)| (PathBuf::from(a), PathBuf::from(b)))
                .collect(),
            message: message.to_text(),
        };
        self.ledger.pending.lock().unwrap().insert(
            token.as_str().to_owned(),
            ExpectedMessage {
                wiki: self.wiki.clone(),
                view: "heads/main".to_owned(),
                kind: message.kind(),
                proposal: Some(proposal),
                proposed_by: self.people.0.clone(),
                accepted_by: self.people.1.clone(),
                base: Some(base.clone()),
                imported_from: None,
                source: None,
                notice: None,
                pinned_tip: base,
                change_digest: change.digest(),
            },
        );
        self.signer
            .accept(&self.wiki, "heads/main", &token, &change)
            .expect("accepted")
            .block_id
    }

    /// The new repository's blocks on `view`, oldest first.
    fn new_log(&self, view: &str) -> Vec<String> {
        let mut blocks: Vec<String> = self
            .storage()
            .history(
                &self.root.rebuild_dir(&self.wiki),
                &Point::View(view.to_owned()),
                None,
            )
            .unwrap()
            .blocks
            .into_iter()
            .map(|b| b.block_id)
            .collect();
        blocks.reverse();
        blocks
    }
}

/// A rebuilt change's message: the old one, rebuilt from the old block, naming the old base.
fn rebuilt_message(f: &Fixture, old: &str) -> String {
    let history = f
        .storage()
        .history(&f.repo, &Point::View("heads/main".to_owned()), None)
        .unwrap();
    let block = history.blocks.iter().find(|b| b.block_id == old).unwrap();
    let message = Message::parse(&block.patch_messages[0].message).unwrap();
    let removal = inklkunn_signer::message::Removal::default();
    message
        .rebuilt(
            &removal,
            BlockId::new(old).unwrap(),
            message.base().cloned(),
        )
        .unwrap()
        .to_text()
}

fn bound(f: &Fixture, old: &str, change: &PreparedChange) -> BoundBlock {
    BoundBlock {
        old: old.to_owned(),
        message: rebuilt_message(f, old),
        change_digest: change.digest(),
    }
}

fn change(files: Vec<PreparedFile>, renames: &[(&str, &str)]) -> RebuildChange {
    RebuildChange {
        files,
        renames: renames
            .iter()
            .map(|(a, b)| (PathBuf::from(a), PathBuf::from(b)))
            .collect(),
        no_effect: false,
    }
}

fn prepared(c: &RebuildChange) -> PreparedChange {
    PreparedChange {
        files: c.files.clone(),
        renames: c.renames.clone(),
        message: String::new(),
    }
}

fn run(
    f: &Fixture,
    spec: &RebuildSpec,
    ops: Vec<RebuildOp>,
) -> Result<inklkunn_signer::Built, RebuildError> {
    f.signer
        .rebuild(&f.wiki, spec, &mut ops.into_iter().map(Ok))
}

#[test]
fn a_history_is_made_again_beside_the_live_one_block_by_block_in_the_list_order_with_new_ids_and_one_verify()
 {
    let Some(f) = fixture("rebuild-basic") else {
        return;
    };
    let edit = f.accept(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let moved = f.accept(vec![], &[("pages/Move.md", "pages/Moved.md")]);
    let live_before: Vec<(PathBuf, Vec<u8>)> = {
        let mut v = Vec::new();
        for e in walkdir(&f.repo) {
            v.push((e.clone(), std::fs::read(&e).unwrap()));
        }
        v
    };

    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let c1 = change(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let c2 = change(vec![], &[("pages/Move.md", "pages/Moved.md")]);
    let spec = RebuildSpec {
        format: None,
        bound: vec![
            bound(&f, &f.first, &prepared(&c0)),
            bound(&f, &edit, &prepared(&c1)),
            bound(&f, &moved, &prepared(&c2)),
        ],
        views: vec![("heads/main".to_owned(), false)],
        current: "heads/main".to_owned(),
    };
    let op = |old: &str, c: &RebuildChange| RebuildOp::Seal {
        old: old.to_owned(),
        view: "heads/main".to_owned(),
        change: c.clone(),
    };
    let built = run(
        &f,
        &spec,
        vec![op(&f.first, &c0), op(&edit, &c1), op(&moved, &c2)],
    )
    .expect("rebuilt");
    assert_eq!(built.blocks.len(), 3);
    assert_eq!(
        built
            .blocks
            .iter()
            .map(|(o, _)| o.as_str())
            .collect::<Vec<_>>(),
        vec![f.first.as_str(), edit.as_str(), moved.as_str()]
    );
    // Every block has an id of its own, none the old one.
    for (old, new) in &built.blocks {
        assert_ne!(old, new);
    }
    assert_eq!(f.new_log("heads/main").len(), 3);
    assert_eq!(built.views.len(), 1);
    // The live repository is byte-equal to what it was.
    let live_after: Vec<(PathBuf, Vec<u8>)> = walkdir(&f.repo)
        .into_iter()
        .map(|e| (e.clone(), std::fs::read(&e).unwrap()))
        .collect();
    assert_eq!(live_before, live_after);
}

fn walkdir(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let t = e.file_type().unwrap();
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file() {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_step_that_is_not_what_the_act_recorded_is_refused_before_a_byte_is_written() {
    let Some(f) = fixture("rebuild-bound") else {
        return;
    };
    let edit = f.accept(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let c1 = change(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let spec = RebuildSpec {
        format: None,
        bound: vec![
            bound(&f, &f.first, &prepared(&c0)),
            bound(&f, &edit, &prepared(&c1)),
        ],
        views: vec![("heads/main".to_owned(), false)],
        current: "heads/main".to_owned(),
    };
    let seal = |old: &str, c: &RebuildChange| RebuildOp::Seal {
        old: old.to_owned(),
        view: "heads/main".to_owned(),
        change: c.clone(),
    };
    // Out of order.
    let refused = run(&f, &spec, vec![seal(&edit, &c1)]).unwrap_err();
    assert!(
        matches!(&refused, RebuildError::Refused(m) if m.contains("has") && m.contains("next")),
        "{refused}"
    );
    // Another change than the one recorded.
    let other = change(vec![file("pages/Edit.md", Some("something else\n"))], &[]);
    let _ = std::fs::remove_dir_all(f.root.rebuild_dir(&f.wiki));
    std::fs::create_dir_all(f.root.rebuild_dir(&f.wiki)).unwrap();
    let refused = run(&f, &spec, vec![seal(&f.first, &other)]).unwrap_err();
    assert!(
        matches!(&refused, RebuildError::Refused(m) if m.contains("not the one the act recorded")),
        "{refused}"
    );
    // A schedule that stops short.
    let _ = std::fs::remove_dir_all(f.root.rebuild_dir(&f.wiki));
    std::fs::create_dir_all(f.root.rebuild_dir(&f.wiki)).unwrap();
    let refused = run(&f, &spec, vec![seal(&f.first, &c0)]).unwrap_err();
    assert!(
        matches!(&refused, RebuildError::Refused(m) if m.contains("sealed 1 of the act's 2")),
        "{refused}"
    );
}

/// The one `verify` at the end must pass, and a rebuild that does not pass it is **not** a rebuild (the live repository is untouched):
/// the sibling is damaged just before the end (a byte in the middle of each of its blob, patch and block containers is changed, as a disk
/// fault would), and the rebuild says that prikk's verify reported failed conditions. A rebuild that skipped its verify would end well.
#[test]
fn a_new_repository_that_does_not_verify_is_not_a_rebuild() {
    let Some(f) = fixture("rebuild-verify-fails") else {
        return;
    };
    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let spec = RebuildSpec {
        format: None,
        bound: vec![bound(&f, &f.first, &prepared(&c0))],
        views: vec![("heads/main".to_owned(), false)],
        current: "heads/main".to_owned(),
    };
    let sibling = f.root.rebuild_dir(&f.wiki);
    let mut steps = vec![RebuildOp::Seal {
        old: f.first.clone(),
        view: "heads/main".to_owned(),
        change: c0,
    }]
    .into_iter();
    let mut ops = std::iter::from_fn(|| match steps.next() {
        Some(op) => Some(Ok(op)),
        None => {
            // The end of the list: damage what was written, then let the rebuild go on to its verify.
            for kind in ["blob", "patch", "block"] {
                let file = sibling
                    .join(".prikk/containers")
                    .join(kind)
                    .join("a.container");
                let mut bytes = std::fs::read(&file).unwrap();
                let middle = bytes.len() / 2;
                if let Some(byte) = bytes.get_mut(middle) {
                    *byte ^= 0xff;
                }
                std::fs::write(&file, bytes).unwrap();
            }
            None
        }
    });
    let said = f.signer.rebuild(&f.wiki, &spec, &mut ops);
    assert!(matches!(said, Err(RebuildError::VerifyFailed)), "{said:?}");
}

#[test]
fn a_change_with_nothing_left_keeps_its_place_as_two_patches_and_verify_passes() {
    let Some(f) = fixture("rebuild-no-effect") else {
        return;
    };
    let edit = f.accept(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let nothing = RebuildChange {
        files: vec![],
        renames: vec![],
        no_effect: true,
    };
    let mut b1 = bound(&f, &edit, &prepared(&nothing));
    b1.change_digest = no_effect_digest();
    let spec = RebuildSpec {
        format: None,
        bound: vec![bound(&f, &f.first, &prepared(&c0)), b1],
        views: vec![("heads/main".to_owned(), false)],
        current: "heads/main".to_owned(),
    };
    let ops = vec![
        RebuildOp::Seal {
            old: f.first.clone(),
            view: "heads/main".to_owned(),
            change: c0,
        },
        RebuildOp::Seal {
            old: edit.clone(),
            view: "heads/main".to_owned(),
            change: nothing,
        },
    ];
    let built = run(&f, &spec, ops).expect("rebuilt");
    assert_eq!(f.new_log("heads/main").len(), 2, "the place is kept");
    let tip = f
        .storage()
        .history(
            &f.root.rebuild_dir(&f.wiki),
            &Point::View("heads/main".to_owned()),
            Some(1),
        )
        .unwrap();
    assert_eq!(tip.blocks[0].patch_count, 2, "two patches");
    assert_eq!(built.blocks.len(), 2);
}

#[test]
fn a_view_is_made_from_its_fork_point_and_a_closed_one_comes_back_closed_with_the_current_branch_the_olds()
 {
    let Some(f) = fixture("rebuild-views") else {
        return;
    };
    let edit = f.accept(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let c1 = change(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter\n"),
        )],
        &[],
    );
    let spec = RebuildSpec {
        format: None,
        bound: vec![
            bound(&f, &f.first, &prepared(&c0)),
            bound(&f, &edit, &prepared(&c1)),
        ],
        // `heads/side` was made from the first change and closed; `heads/main` is current and open.
        views: vec![
            ("heads/main".to_owned(), false),
            ("heads/side".to_owned(), true),
        ],
        current: "heads/main".to_owned(),
    };
    let seal = |old: &str, c: &RebuildChange| RebuildOp::Seal {
        old: old.to_owned(),
        view: "heads/main".to_owned(),
        change: c.clone(),
    };
    // The right order: the child is made after its fork point and **before** it is closed.
    let ops = vec![
        seal(&f.first, &c0),
        RebuildOp::CreateView {
            name: "heads/side".to_owned(),
            from: "heads/main".to_owned(),
        },
        RebuildOp::Close {
            view: "heads/side".to_owned(),
        },
        seal(&edit, &c1),
    ];
    let built = run(&f, &spec, ops).expect("rebuilt");
    assert_eq!(built.views.len(), 2);
    let side = built.views.iter().find(|v| v.name == "heads/side").unwrap();
    // A view's log is its own ref updates: made at the first block and closed there, two entries at one block.
    let first_new = built.blocks[0].1.clone();
    assert_eq!(
        side.blocks
            .iter()
            .map(|(b, _)| b.as_str())
            .collect::<Vec<_>>(),
        vec![first_new.as_str(), first_new.as_str()]
    );
    assert_ne!(
        side.blocks[0].1, side.blocks[1].1,
        "each ref update has a state of its own"
    );

    // A view that is left open where the old one was closed is caught before the swap, read from the list.
    let _ = std::fs::remove_dir_all(f.root.rebuild_dir(&f.wiki));
    std::fs::create_dir_all(f.root.rebuild_dir(&f.wiki)).unwrap();
    let ops = vec![
        seal(&f.first, &c0),
        RebuildOp::CreateView {
            name: "heads/side".to_owned(),
            from: "heads/main".to_owned(),
        },
        seal(&edit, &c1),
    ];
    let refused = run(&f, &spec, ops).unwrap_err();
    assert!(matches!(refused, RebuildError::ViewsDiffer(_)), "{refused}");

    // A current branch that is not the old one's.
    let _ = std::fs::remove_dir_all(f.root.rebuild_dir(&f.wiki));
    std::fs::create_dir_all(f.root.rebuild_dir(&f.wiki)).unwrap();
    let mut other = spec.clone();
    other.current = "heads/side".to_owned();
    let ops = vec![
        seal(&f.first, &c0),
        RebuildOp::CreateView {
            name: "heads/side".to_owned(),
            from: "heads/main".to_owned(),
        },
        RebuildOp::Close {
            view: "heads/side".to_owned(),
        },
        seal(&edit, &c1),
    ];
    let refused = run(&f, &other, ops).unwrap_err();
    assert!(
        matches!(refused, RebuildError::ViewsDiffer(ref m) if m.contains("current branch")),
        "{refused}"
    );
}

/// **A wiki whose maintainer key was rotated is made again on the keys it has now** (RFC 013 D-7): every block of the new repository
/// is sealed by the current key, the new repository verifies, and the key record, reset, says so and keeps every key. Where this prikk
/// lets a key be retired (before 0.66.0) the old key is **retired** by the rotation; where it does not (0.66.0 and later, which
/// refuse a retirement), it is kept: the rebuild is the same on both.
#[test]
fn a_wiki_whose_key_was_rotated_is_made_again_on_its_current_key_and_its_key_record_is_reset_once()
{
    let Some(f) = fixture("rebuild-rotated") else {
        return;
    };
    let old_key = if f.signer.retirement_refused_here(&f.repo).is_some() {
        inklkunn_signer::OldKey::Keep
    } else {
        inklkunn_signer::OldKey::Retire
    };
    f.signer
        .rotate_keys(
            &inklkunn_signer::KeyAuthority::for_tests(),
            &f.repo,
            old_key,
        )
        .expect("rotation");
    let edit = f.accept(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter the rotation\n"),
        )],
        &[],
    );
    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let c1 = change(
        vec![file(
            "pages/Edit.md",
            Some("---\ntitle: Edit\nid: edit-1\n---\n\nafter the rotation\n"),
        )],
        &[],
    );
    let spec = RebuildSpec {
        format: None,
        bound: vec![
            bound(&f, &f.first, &prepared(&c0)),
            bound(&f, &edit, &prepared(&c1)),
        ],
        views: vec![("heads/main".to_owned(), false)],
        current: "heads/main".to_owned(),
    };
    let op = |old: &str, c: &RebuildChange| RebuildOp::Seal {
        old: old.to_owned(),
        view: "heads/main".to_owned(),
        change: c.clone(),
    };
    let built = run(&f, &spec, vec![op(&f.first, &c0), op(&edit, &c1)])
        .expect("rebuilt on the current key");
    assert_eq!(built.blocks.len(), 2);
    assert!(
        f.storage()
            .verify(&f.root.rebuild_dir(&f.wiki))
            .unwrap()
            .verdict
            .ok,
        "the new repository verifies on the current key alone"
    );
    // The record's reset: staged beside the live one, put in place once, every key kept.
    let before = f.signer.key_status(&f.wiki).expect("status");
    let kept = f
        .signer
        .stage_key_reset(&f.wiki, 1_700_000_000)
        .expect("staged");
    assert!(f.signer.key_reset_staged(&f.wiki));
    assert!(
        !f.signer.key_record_rebuilt(&f.wiki).unwrap(),
        "the live record is untouched until phase 4"
    );
    assert!(f.signer.commit_key_reset(&f.wiki, 1_700_000_000).unwrap());
    assert!(
        !f.signer.commit_key_reset(&f.wiki, 1_700_000_000).unwrap(),
        "idempotent for the removal that staged it"
    );
    assert!(
        f.signer.commit_key_reset(&f.wiki, 1_700_000_001).is_err(),
        "and not for a time that is not the live record's last reset (another removal's, RM-H8)"
    );
    assert!(f.signer.key_record_rebuilt(&f.wiki).unwrap());
    let _ = (before, kept);
}

/// **A rebuild for an act asks the store** (RM-H13): where the store holds no open act with that id (it was never recorded, or it
/// has ended), nothing is sealed and nothing is written, whatever list the caller holds.
#[test]
fn a_rebuild_for_an_act_the_store_does_not_hold_open_seals_nothing() {
    let Some(f) = fixture("rebuild-no-act") else {
        return;
    };
    let c0 = change(FIRST.iter().map(|(p, t)| file(p, Some(t))).collect(), &[]);
    let spec = RebuildSpec {
        format: None,
        bound: vec![bound(&f, &f.first, &prepared(&c0))],
        views: vec![("heads/main".to_owned(), false)],
        current: "heads/main".to_owned(),
    };
    let mut ops = vec![Ok(RebuildOp::Seal {
        old: f.first.clone(),
        view: "heads/main".to_owned(),
        change: c0,
    })]
    .into_iter();
    let store = inklkunn_store::MemoryStore::new();
    let said = f
        .signer
        .rebuild_act(&f.wiki, "no-such-act", &store, &spec, &mut ops);
    assert!(matches!(said, Err(RebuildError::Refused(_))), "{said:?}");
    assert!(
        !f.root.rebuild_dir(&f.wiki).join(".prikk").exists(),
        "no sibling repository was made"
    );
}
