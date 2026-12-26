//! **A wiki under a removal accepts no write but the removal's own** (RFC 013 D-11; handoff 013 RM-H12, ruling 3): every family
//! of per-wiki write is refused with [`StoreError::UnderRemoval`] from the removal's first write until its act ends, and
//! accepted again after; another wiki is not touched; the removal's own rewrite passes.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use inklkunn_store::{
    AccountId, ClaimCommentRecord, ClaimThreadStore, CommentId, CommentRecord, DerivedStore,
    ProposalOp, ProposalState, ProposalStore, RebuildAct, RebuildBlock, RebuildEnd, Role,
    RoleGrant, RoleStore, SqliteStore, StoreError, WikiId,
};
use rusqlite::Connection;
use support::{TempDir, account, content, open_draft, step, temp, wiki};

const DIGEST: &str = "00000000000000000000000000000000000000000000000000000000000000ff";

struct World {
    dir: TempDir,
    store: SqliteStore,
    wiki: WikiId,
    other: WikiId,
    who: AccountId,
}

fn world(tag: &str) -> World {
    let dir = temp(tag);
    let store = SqliteStore::open(&dir.0.join("store.sqlite")).unwrap();
    let wiki = wiki(&store, "guarded").id;
    let other = self::wiki(&store, "beside").id;
    let who = account(&store);
    World {
        dir,
        store,
        wiki,
        other,
        who,
    }
}

impl World {
    fn act(&self, id: &str) -> RebuildAct {
        RebuildAct {
            id: id.to_owned(),
            wiki: self.wiki.clone(),
            plan_digest: DIGEST.to_owned(),
            repo_name: "wiki.rebuild".to_owned(),
            keys_name: "wiki.key.rebuild".to_owned(),
            created_at: 5,
            blocks: vec![RebuildBlock {
                old_block: format!("{:064x}", 1),
                states: vec![inklkunn_store::RebuildState {
                    view: "heads/main".to_owned(),
                    old_state: format!("{:064x}", 0x51),
                }],
                message: "a message".to_owned(),
                change_digest: format!("{:064x}", 0x71),
                no_effect: false,
            }],
        }
    }

    /// Every family of per-wiki write the store takes, each by its own method of the traits; `Err` is what the store said.
    fn writes(&self, wiki: &WikiId, tag: u64) -> Vec<(&'static str, Result<(), StoreError>)> {
        let s = &self.store;
        let mut out: Vec<(&'static str, Result<(), StoreError>)> = Vec::new();
        // A proposal of the wiki, open before the removal (the comment, draft and revision families need one).
        out.push((
            "grant",
            s.grant(RoleGrant {
                account: self.who.clone(),
                wiki: wiki.clone(),
                role: Role::Contributor,
                granted_by: None,
                granted_at: 1,
            }),
        ));
        let record = support::draft_record(wiki, &self.who, 10 + tag as i64);
        let created = step(
            &record.id,
            ProposalOp::Create,
            None,
            ProposalState::Draft,
            &self.who,
            None,
            10,
        );
        out.push((
            "create proposal",
            s.create_proposal(&record, &content(1, "draft text"), &created),
        ));
        out.push((
            "claim comment",
            s.add_claim_comment(&ClaimCommentRecord {
                id: CommentId::new(),
                wiki: wiki.clone(),
                claim: "01939b3e-0000-7000-8000-000000000001".to_owned(),
                author: self.who.clone().into(),
                parent: None,
                body: "a comment".to_owned(),
                created_at: 11,
            }),
        ));
        out.push((
            "title index",
            s.put_title_index(wiki, &format!("{:064x}", 7), &[], 12),
        ));
        out
    }

    /// The writes that need a proposal that was there before the removal.
    fn proposal_writes(
        &self,
        draft: &inklkunn_store::ProposalRecord,
        held: &inklkunn_store::ProposalRecord,
    ) -> Vec<(&'static str, Result<(), StoreError>)> {
        let s = &self.store;
        vec![
            (
                "save draft",
                s.save_draft(&draft.id, "a summary", &[], &content(2, "more"), 20),
            ),
            (
                "comment",
                s.add_comment(
                    &CommentRecord {
                        id: CommentId::new(),
                        proposal: held.id.clone(),
                        revision: 1,
                        author: self.who.clone().into(),
                        parent: None,
                        body: "a comment".to_owned(),
                        anchor: None,
                        created_at: 21,
                    },
                    &[ProposalState::Draft, ProposalState::HeldForReview],
                ),
            ),
            (
                "withdraw (a transition)",
                s.change_proposal(&inklkunn_store::ProposalChange {
                    transition: step(
                        &held.id,
                        ProposalOp::Withdraw,
                        Some(ProposalState::HeldForReview),
                        ProposalState::Withdrawn,
                        &self.who,
                        Some("a reason"),
                        22,
                    ),
                    text: None,
                    revision: None,
                    superseded_by: None,
                })
                .map(|_| ()),
            ),
        ]
    }
}

fn refused(results: &[(&'static str, Result<(), StoreError>)]) -> Vec<&'static str> {
    results
        .iter()
        .filter(|(_, r)| matches!(r, Err(StoreError::UnderRemoval)))
        .map(|(name, _)| *name)
        .collect()
}

fn other_failures(results: &[(&'static str, Result<(), StoreError>)]) -> Vec<String> {
    results
        .iter()
        .filter_map(|(name, r)| match r {
            Err(StoreError::UnderRemoval) | Ok(()) => None,
            Err(e) => Some(format!("{name}: {e}")),
        })
        .collect()
}

#[test]
fn every_family_of_write_is_refused_while_a_removal_is_open_and_accepted_when_it_has_ended() {
    let w = world("families");
    let draft = open_draft(&w.store, &w.wiki, &w.who, 3);
    let held = open_draft(&w.store, &w.wiki, &w.who, 3);
    support::submit(&w.store, &held, 4);
    let beside = open_draft(&w.store, &w.other, &w.who, 3);
    w.store.record_rebuild(&w.act("act-1")).unwrap();

    // Phase 1: what people wrote is refused already, what reads cache is not yet.
    let mut during = w.writes(&w.wiki, 1);
    during.extend(w.proposal_writes(&draft, &held));
    assert!(
        other_failures(&during).is_empty(),
        "{:?}",
        other_failures(&during)
    );
    let names = refused(&during);
    for family in [
        "grant",
        "create proposal",
        "claim comment",
        "save draft",
        "comment",
        "withdraw (a transition)",
    ] {
        assert!(
            names.contains(&family),
            "{family} was not refused: {names:?}"
        );
    }
    assert!(
        !names.contains(&"title index"),
        "a cache row is dropped by the rewrite, so it is not refused before the pause of reads"
    );

    // From phase 2, reads are paused and a cache row is refused as well.
    w.store.record_rebuild_phase("act-1", 1, 6).unwrap();
    w.store.record_rebuild_phase("act-1", 2, 6).unwrap();
    let paused = w.writes(&w.wiki, 2);
    assert!(refused(&paused).contains(&"title index"), "{paused:?}");

    // Another wiki is not touched, and a read of this one is not a write.
    let beside_writes = w.writes(&w.other, 3);
    assert!(refused(&beside_writes).is_empty(), "{beside_writes:?}");
    assert!(other_failures(&beside_writes).is_empty());
    let _ = beside;
    assert!(w.store.grants_in(&w.wiki).unwrap().is_empty());

    // The act ends; the same writes are accepted.
    w.store
        .end_rebuild("act-1", RebuildEnd::Abandoned, 7)
        .unwrap();
    let after = w.writes(&w.wiki, 4);
    assert!(refused(&after).is_empty(), "{after:?}");
    assert!(
        other_failures(&after).is_empty(),
        "{:?}",
        other_failures(&after)
    );
    let after = w.proposal_writes(&draft, &held);
    assert!(refused(&after).is_empty(), "{after:?}");
    assert!(
        other_failures(&after).is_empty(),
        "{:?}",
        other_failures(&after)
    );
    drop(w.dir);
}

#[test]
fn a_write_the_guard_refuses_changes_nothing() {
    let w = world("nothing");
    w.store.record_rebuild(&w.act("act-1")).unwrap();
    let before = counts(&w);
    let _ = w.writes(&w.wiki, 1);
    assert_eq!(counts(&w), before);
}

/// How many rows the wiki's content tables hold.
fn counts(w: &World) -> Vec<i64> {
    let conn = Connection::open(w.dir.0.join("store.sqlite")).unwrap();
    [
        "proposals",
        "role_grants",
        "claim_comments",
        "proposal_comments",
        "proposal_revisions",
    ]
    .iter()
    .map(|t| {
        conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
            .unwrap()
    })
    .collect()
}

#[test]
fn the_guard_is_in_the_database_so_another_connection_is_refused_too() {
    let w = world("other-connection");
    w.store.record_rebuild(&w.act("act-1")).unwrap();
    let conn = Connection::open(w.dir.0.join("store.sqlite")).unwrap();
    let err = conn
        .execute(
            "INSERT INTO claim_comments (id, wiki_id, claim_id, seq, author, body, created_at) VALUES ('x', ?1, '01939b3e-0000-7000-8000-000000000001', 1, ?2, 'b', 1)",
            rusqlite::params![w.wiki.as_str(), w.who.as_str()],
        )
        .unwrap_err();
    assert!(
        err.to_string().contains("under a permanent removal"),
        "{err}"
    );
    // A write of another wiki is not refused by the guard (it fails, if at all, on something else).
    let other = conn.execute(
        "INSERT INTO claim_comments (id, wiki_id, claim_id, seq, author, body, created_at) VALUES ('y', ?1, '01939b3e-0000-7000-8000-000000000001', 1, ?2, 'b', 1)",
        rusqlite::params![w.other.as_str(), w.who.as_str()],
    );
    if let Err(e) = other {
        assert!(!e.to_string().contains("under a permanent removal"), "{e}");
    }
}

/// **A bypass names its wiki** (RM-I14): a row of the bypass table lets the writes of **that** wiki's rows through, and a row for
/// another wiki lets none of this one's.
#[test]
fn a_bypass_row_lets_through_the_writes_of_its_own_wiki_and_no_other() {
    let w = world("bypass-names-wiki");
    w.store.record_rebuild(&w.act("act-1")).unwrap();
    let conn = Connection::open(w.dir.0.join("store.sqlite")).unwrap();
    let insert = |wiki: &WikiId, id: &str| {
        conn.execute(
            "INSERT INTO claim_comments (id, wiki_id, claim_id, seq, author, body, created_at) VALUES (?1, ?2, '01939b3e-0000-7000-8000-000000000001', 1, ?3, 'b', 1)",
            rusqlite::params![id, wiki.as_str(), w.who.as_str()],
        )
    };
    conn.execute(
        "INSERT INTO removal_bypass (wiki_id) VALUES (?1)",
        [w.other.as_str()],
    )
    .unwrap();
    let err = insert(&w.wiki, "x").unwrap_err();
    assert!(
        err.to_string().contains("under a permanent removal"),
        "another wiki's bypass row does not let this wiki's write through: {err}"
    );
    conn.execute(
        "INSERT INTO removal_bypass (wiki_id) VALUES (?1)",
        [w.wiki.as_str()],
    )
    .unwrap();
    // It passes the guard (it may fail on something else: the claim need not exist).
    if let Err(e) = insert(&w.wiki, "y") {
        assert!(!e.to_string().contains("under a permanent removal"), "{e}");
    }
}

/// **The guard has a version, and a store whose guard is older gets the triggers made again** (RM-I14).
#[test]
fn a_store_whose_guard_is_of_another_version_gets_the_triggers_made_again() {
    let w = world("guard-version");
    w.store.record_rebuild(&w.act("act-1")).unwrap();
    let path = w.dir.0.join("store.sqlite");
    let conn = Connection::open(&path).unwrap();
    let version = |c: &Connection| -> Option<String> {
        c.query_row(
            "SELECT value FROM schema_meta WHERE key = 'removal_guard_version'",
            [],
            |r| r.get(0),
        )
        .ok()
    };
    let before = version(&conn).expect("the guard has a version");
    // An older guard: one trigger gone and another changed to say nothing, the version older.
    conn.execute_batch(
        "DROP TRIGGER removal_guard_insert_claim_comments;
         UPDATE schema_meta SET value = '1' WHERE key = 'removal_guard_version';",
    )
    .unwrap();
    // The next act made on this store puts the guard right.
    w.store
        .end_rebuild("act-1", RebuildEnd::Abandoned, 6)
        .unwrap();
    w.store.record_rebuild(&w.act("act-2")).unwrap();
    assert_eq!(version(&conn), Some(before));
    let present: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND name = 'removal_guard_insert_claim_comments'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(present, 1, "the trigger is made again");
}
