//! Drafts (RFC 004 D-1, PR-10): unsent, visible to their author only, kept as a working copy that survives
//! a restart (and, since it belongs to the account and not to a session, a session's expiry).

use std::sync::Arc;

use inklkunn_store::{ProposalFilter, ProposalState, SqliteStore};

use super::support::{Bases, Env, T0, edit, on_both, set_now};
use crate::authorize::Principal;
use crate::proposal::{NewComment, ProposalError, QuotaConfig};

#[test]
fn a_draft_is_invisible_to_every_other_account_and_to_visitors() {
    on_both(|e| {
        let (w, s) = (&e.wiki, &e.service);
        let d = e.draft(&e.author, "Secret plans", "pages/a.md");
        // The author sees it, resumes it, and finds it in their list.
        assert_eq!(
            s.get(&e.author.principal, w, &d.id).unwrap().state,
            ProposalState::Draft
        );
        assert_eq!(
            s.draft(&e.author.principal, w, &d.id).unwrap().files.len(),
            1
        );
        assert_eq!(
            s.list(&e.author.principal, w, &ProposalFilter::default())
                .unwrap()
                .len(),
            1
        );
        // Everyone else, whatever their role, finds nothing: not "forbidden", absent.
        for who in [
            &e.reviewer,
            &e.maintainer,
            &e.admin,
            &e.observer,
            &e.outsider,
        ] {
            let p = &who.principal;
            assert_eq!(s.get(p, w, &d.id), Err(ProposalError::NotFound), "get");
            assert_eq!(s.draft(p, w, &d.id), Err(ProposalError::NotFound), "draft");
            assert_eq!(
                s.revisions(p, w, &d.id),
                Err(ProposalError::NotFound),
                "revisions"
            );
            assert_eq!(
                s.comments(p, w, &d.id),
                Err(ProposalError::NotFound),
                "comments"
            );
            assert_eq!(
                s.decisions(p, w, &d.id),
                Err(ProposalError::NotFound),
                "decisions"
            );
            assert_eq!(
                s.transitions(p, w, &d.id),
                Err(ProposalError::NotFound),
                "transitions"
            );
            let note = NewComment {
                body: "hello".into(),
                ..NewComment::default()
            };
            // Acts are authorized first: those who may not do the act are told so (a fact about them), and
            // those who may find the draft absent.
            let may_comment = [&e.reviewer, &e.maintainer, &e.admin]
                .iter()
                .any(|x| x.id == who.id);
            assert_eq!(
                s.comment(p, w, &d.id, note),
                Err(if may_comment {
                    ProposalError::NotFound
                } else {
                    ProposalError::NotAllowed
                }),
                "comment"
            );
            let may_accept = [&e.maintainer, &e.admin].iter().any(|x| x.id == who.id);
            assert_eq!(
                s.decline(p, w, &d.id, "no"),
                Err(if may_accept {
                    ProposalError::NotFound
                } else {
                    ProposalError::NotAllowed
                }),
                "decline"
            );
        }
        assert_eq!(
            s.get(&Principal::Anonymous, w, &d.id),
            Err(ProposalError::NotFound)
        );
        // It is in nobody's list, and in no count of what the wiki holds.
        for who in [&e.reviewer, &e.maintainer, &e.admin, &e.outsider] {
            assert!(
                s.list(&who.principal, w, &ProposalFilter::default())
                    .unwrap()
                    .is_empty()
            );
        }
        // A withdrawn draft was never sent: it stays the author's alone.
        s.withdraw(&e.author.principal, w, &d.id, "Changed my mind.")
            .unwrap();
        assert_eq!(
            s.get(&e.reviewer.principal, w, &d.id),
            Err(ProposalError::NotFound)
        );
        assert_eq!(
            s.get(&e.author.principal, w, &d.id).unwrap().state,
            ProposalState::Withdrawn
        );
        // Submitted, it is everyone's to see.
        let sent = e.held(&e.author, "Public plans", "pages/b.md");
        assert_eq!(
            s.get(&e.outsider.principal, w, &sent.id).unwrap().id,
            sent.id
        );
    });
}

#[test]
fn a_draft_is_saved_and_resumed_as_often_as_wanted_without_becoming_a_revision() {
    on_both(|e| {
        let (w, s, a) = (&e.wiki, &e.service, &e.author);
        let d = e.draft(a, "First words", "pages/a.md");
        for (n, text) in ["one", "two", "three"].iter().enumerate() {
            set_now(T0 + 1 + i64::try_from(n).unwrap());
            let saved = s
                .save_draft(
                    &a.principal,
                    w,
                    &d.id,
                    edit(&format!("Words {n}"), "pages/a.md", text),
                )
                .unwrap();
            assert_eq!(saved.summary, format!("Words {n}"));
        }
        let resumed = s.draft(&a.principal, w, &d.id).unwrap();
        assert_eq!(
            resumed.files.first().and_then(|f| f.text.as_deref()),
            Some("three")
        );
        assert!(
            s.revisions(&a.principal, w, &d.id).unwrap().is_empty(),
            "saving a draft makes no revision: three saves do not use up the revision quota"
        );
        assert_eq!(
            s.transitions(&a.principal, w, &d.id).unwrap().len(),
            1,
            "only the creation is a step"
        );
        // Once sent, there is no draft to save.
        s.submit(&a.principal, w, &d.id).unwrap();
        assert_eq!(
            s.save_draft(&a.principal, w, &d.id, edit("Late", "pages/a.md", "x")),
            Err(ProposalError::NotInThisState {
                op: inklkunn_store::ProposalOp::SaveDraft,
                state: ProposalState::HeldForReview
            })
        );
        assert_eq!(s.revisions(&a.principal, w, &d.id).unwrap().len(), 1);
        assert_eq!(
            s.revisions(&a.principal, w, &d.id)
                .unwrap()
                .first()
                .and_then(|r| r.content.files.first().and_then(|f| f.text.clone())),
            Some("three".to_owned()),
            "revision 1 is the last working copy"
        );
    });
}

struct TempDir(std::path::PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The records survive the process: a service built again over the reopened database finds the draft where
/// its author left it, nobody else sees it, and the author goes on. (A draft belongs to the account, not to a
/// session: its survival of a session's expiry is this, and the page's half is handoff 004 T3.)
#[test]
fn a_draft_survives_a_restart_and_is_still_its_authors_alone() {
    let dir = TempDir(std::env::temp_dir().join(format!(
        "inklkunn-drafts-{}-{}",
        std::process::id(),
        inklkunn_store::AccountId::new()
    )));
    std::fs::create_dir_all(&dir.0).unwrap();
    let db = dir.0.join("store.sqlite");
    let (author_id, stranger_id, wiki, proposal) = {
        let store = Arc::new(SqliteStore::open(&db).unwrap());
        let e = Env::over(store, QuotaConfig::default());
        let d = e.draft(&e.author, "Half a thought", "pages/a.md");
        e.service
            .save_draft(
                &e.author.principal,
                &e.wiki,
                &d.id,
                edit("Most of a thought", "pages/a.md", "saved text"),
            )
            .unwrap();
        (
            e.author.id.clone(),
            e.reviewer.id.clone(),
            e.wiki.clone(),
            d.id,
        )
    };

    // A new process: the store reopened, a new service over it, the same accounts signed in again.
    let store = Arc::new(SqliteStore::open(&db).unwrap());
    let bases = Arc::new(Bases::default());
    bases.move_to(1);
    set_now(T0 + 100_000);
    let service = Env::service_over(&store, &bases, QuotaConfig::default());
    let authority = crate::authorize::IdentityAuthority::for_tests();
    let author = Principal::session(&authority, author_id);
    let stranger = Principal::session(&authority, stranger_id);

    let draft = service.get(&author, &wiki, &proposal).unwrap();
    assert_eq!(draft.state, ProposalState::Draft);
    assert_eq!(draft.summary, "Most of a thought");
    let content = service.draft(&author, &wiki, &proposal).unwrap();
    assert_eq!(
        content.files.first().and_then(|f| f.text.as_deref()),
        Some("saved text")
    );
    assert_eq!(
        service.get(&stranger, &wiki, &proposal),
        Err(ProposalError::NotFound)
    );
    // And it goes on to be sent.
    let sent = service.submit(&author, &wiki, &proposal).unwrap();
    assert_eq!(sent.state, ProposalState::HeldForReview);
    assert_eq!(
        service.get(&stranger, &wiki, &proposal).unwrap().id,
        proposal
    );
}

/// **A base the client sent before a permanent removal is moved to the new history's ids, or refused, and never stored as it came**
/// (RFC 013 D-11; RM-H12): a form that was open across the removal sends the state and the block of a history that is gone.
#[test]
fn a_base_sent_from_before_a_removal_is_moved_to_the_new_history_or_refused() {
    use inklkunn_store::{RebuildAct, RebuildBlock, RebuildState, Rewrite};
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let e = Env::over(Arc::clone(&store), QuotaConfig::default());
    let d = e.draft(&e.author, "Half a thought", "pages/a.md");
    let was = e
        .service
        .draft(&e.author.principal, &e.wiki, &d.id)
        .unwrap()
        .base;
    let (new_block, new_state) = (format!("{:064x}", 0xaaaa), format!("{:064x}", 0xbbbb));
    let act = RebuildAct {
        id: "act-1".to_owned(),
        wiki: e.wiki.id.clone(),
        plan_digest: format!("{:064x}", 0xff),
        repo_name: "wiki.rebuild".to_owned(),
        keys_name: "wiki.key.rebuild".to_owned(),
        created_at: 5,
        blocks: vec![RebuildBlock {
            old_block: was.block_id.clone(),
            states: vec![RebuildState {
                view: "heads/main".to_owned(),
                old_state: was.state_id.clone(),
            }],
            message: "a message".to_owned(),
            change_digest: format!("{:064x}", 0x71),
            no_effect: false,
        }],
    };
    store.record_rebuild(&act).unwrap();
    store.record_rebuild_phase("act-1", 1, 5).unwrap();
    store.record_rebuild_phase("act-1", 2, 5).unwrap();
    store
        .rewrite_for_removal(&Rewrite {
            wiki: e.wiki.id.clone(),
            act: "act-1".to_owned(),
            plan_digest: act.plan_digest.clone(),
            blocks: vec![(was.block_id.clone(), new_block.clone())],
            states: vec![(was.state_id.clone(), new_state.clone())],
            redactions: Vec::new(),
            contents: Vec::new(),
            was: Vec::new(),
            hides: Vec::new(),
            unlinks: Vec::new(),
            at: 6,
        })
        .unwrap();
    store.record_rebuild_phase("act-1", 4, 7).unwrap();
    let done = store
        .clean_up_after_removal("act-1", std::time::Duration::from_secs(5), 7)
        .unwrap();
    assert!(done.done);
    store
        .end_rebuild("act-1", inklkunn_store::RebuildEnd::Finished, 8)
        .unwrap();

    // The form that was open sends the old pair: the draft is based on the new one.
    let mut sent = edit("Most of a thought", "pages/a.md", "saved text");
    sent.base = Some(was.clone());
    e.service
        .save_draft(&e.author.principal, &e.wiki, &d.id, sent)
        .unwrap();
    let now = e
        .service
        .draft(&e.author.principal, &e.wiki, &d.id)
        .unwrap()
        .base;
    assert_eq!(now.block_id, new_block);
    assert_eq!(now.state_id, new_state);
    // A pair that names the old block and the new state is no pair any view had.
    let mut mixed = edit("Most of a thought", "pages/a.md", "again");
    mixed.base = Some(inklkunn_store::Base {
        state_id: new_state.clone(),
        block_id: was.block_id.clone(),
    });
    assert_eq!(
        e.service
            .save_draft(&e.author.principal, &e.wiki, &d.id, mixed)
            .unwrap_err(),
        ProposalError::Invalid(crate::proposal::Invalid::BadBase)
    );
    // And the stored draft is as it was.
    let kept = e
        .service
        .draft(&e.author.principal, &e.wiki, &d.id)
        .unwrap()
        .base;
    assert_eq!((kept.block_id, kept.state_id), (new_block, new_state));
}
