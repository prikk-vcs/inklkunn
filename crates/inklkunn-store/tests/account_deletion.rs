//! Step 1 of an account's deletion (RFC 013 D-9; handoff 013 RM-T6, review RM-M3, RM-M4, RM-M6, RM-M15): **one transaction** in the store,
//! and an account that was deleted stays deleted whoever asks.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use inklkunn_store::access::Role;
use inklkunn_store::{
    Account, AccountDeleteStep, AccountId, AccountStore, DisplayName, Doer, ExternalIdentity,
    InboxEventKind, InboxStore, LocalCredential, LoginName, ProposalOp, ProposalState,
    ProposalStore, RoleGrant, RoleStore, SessionRecord, SessionStore, SqliteStore, StoreError,
    TokenId, TokenRecord, TokenStore, WikiId,
};
use support::{account, open_draft, submit, wiki};

const HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQ$aGFzaGhhc2hoYXNoaGFzaGhhc2hoYXNoaGFzaGg";
const ACCEPT: Role = Role::Maintainer;

/// What core's authorizer would answer if everyone could read: every person who held an open proposal of `account`.
fn everyone(store: &SqliteStore, account: &AccountId) -> inklkunn_store::Readers {
    store
        .holders_of_open_proposals(account, ACCEPT)
        .unwrap()
        .into_iter()
        .flat_map(|(_, proposal, who)| who.into_iter().map(move |w| (proposal.clone(), w)))
        .collect()
}

/// An account that can sign in (it has a sign-in name and a password).
fn signs_in(store: &SqliteStore, login: &str) -> AccountId {
    let id = account(store);
    store
        .set_local_credential(
            &id,
            Some(&LocalCredential {
                login: LoginName::parse(login).unwrap(),
                password_hash: HASH.to_owned(),
            }),
        )
        .unwrap();
    id
}

fn grant(store: &SqliteStore, who: &AccountId, wiki: &WikiId, role: Role) {
    store
        .grant(RoleGrant {
            account: who.clone(),
            wiki: wiki.clone(),
            role,
            granted_by: None,
            granted_at: 2,
        })
        .unwrap();
}

/// **RM-M4: the last-administrator check is made in the transaction**, on the roles held at that moment. Two administrators, each of
/// whom a plan found *not the last* (the other one stands): the first deletion runs, and the second finds itself the last and is refused
/// with nothing changed.
#[test]
fn two_deletions_cannot_take_a_wikis_last_two_administrators() {
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (a, b) = (signs_in(&store, "alice"), signs_in(&store, "bruno"));
    grant(&store, &a, &w.id, Role::Admin);
    grant(&store, &b, &w.id, Role::Admin);

    let first = store
        .delete_account(&a, 10, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    assert!(matches!(first, AccountDeleteStep::Done(_)), "{first:?}");
    // The second one's plan was made while the first still stood; the transaction reads what is held now.
    let second = store
        .delete_account(&b, 11, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    assert_eq!(second, AccountDeleteStep::LastAdministrator(w.id.clone()));
    assert_eq!(store.account_deletion(&b).unwrap(), None, "no mark");
    assert_eq!(store.role(&b, &w.id).unwrap(), Some(Role::Admin));
    assert!(store.can_sign_in(&b).unwrap());
    assert!(!store.can_sign_in(&a).unwrap());
}

/// **RM-M4: every role held at that moment is taken away**, not the plan's snapshot (a role given in between goes too), and each is
/// recorded as the operator's decision.
#[test]
fn every_role_held_at_that_moment_is_taken_away() {
    let store = SqliteStore::open_in_memory().unwrap();
    let (w1, w2) = (wiki(&store, "one"), wiki(&store, "two"));
    let (admin, a) = (signs_in(&store, "admin"), signs_in(&store, "alice"));
    grant(&store, &admin, &w1.id, Role::Admin);
    grant(&store, &admin, &w2.id, Role::Admin);
    grant(&store, &a, &w1.id, Role::Reviewer);
    grant(&store, &a, &w2.id, Role::Contributor);
    let AccountDeleteStep::Done(step) = store
        .delete_account(&a, 10, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap()
    else {
        panic!("deleted");
    };
    assert_eq!(step.roles.len(), 2);
    assert_eq!(store.role(&a, &w1.id).unwrap(), None);
    assert_eq!(store.role(&a, &w2.id).unwrap(), None);
}

/// **RM-M6: an account that was deleted is not brought back**, by any call that could: enabling it, giving it a sign-in name, linking an
/// identity, granting it a role, giving it a name, a session or a token. Each is refused by the store, with nothing changed.
#[test]
fn a_deleted_account_cannot_be_enabled_linked_named_granted_or_given_a_session() {
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (admin, gone) = (signs_in(&store, "admin"), signs_in(&store, "gone"));
    grant(&store, &admin, &w.id, Role::Admin);
    assert!(matches!(
        store
            .delete_account(&gone, 10, ACCEPT, &inklkunn_store::Readers::new())
            .unwrap(),
        AccountDeleteStep::Done(_)
    ));
    let refused = |what: &str, result: Result<(), StoreError>| {
        assert_eq!(result, Err(StoreError::AccountDeleted), "{what}");
    };
    refused("enable", store.set_disabled(&gone, false));
    refused(
        "a sign-in name",
        store.set_local_credential(
            &gone,
            Some(&LocalCredential {
                login: LoginName::parse("again").unwrap(),
                password_hash: HASH.to_owned(),
            }),
        ),
    );
    refused(
        "an identity",
        store.link_identity(
            &gone,
            &ExternalIdentity::new("https://idp.example", "sub-x").unwrap(),
            11,
        ),
    );
    refused(
        "a role",
        store.grant(RoleGrant {
            account: gone.clone(),
            wiki: w.id.clone(),
            role: Role::Observer,
            granted_by: None,
            granted_at: 12,
        }),
    );
    refused(
        "a name",
        store.set_display_name(&gone, &DisplayName::new("Back again").unwrap()),
    );
    refused(
        "a session",
        store.add_session(&SessionRecord {
            id_hash: "sha256$aa".to_owned(),
            account: gone.clone(),
            csrf: "c".to_owned(),
            created_at: 13,
            expires_at: 4_000_000_000,
        }),
    );
    refused(
        "a token",
        store.add_token(&TokenRecord {
            id: TokenId::new(),
            hash: "sha256$bb".to_owned(),
            account: gone.clone(),
            scope: inklkunn_store::access::Scope::Read,
            label: String::new(),
            created_at: 14,
            expires_at: None,
            revoked_at: None,
        }),
    );
    // Nothing of it came back.
    let read = store.account(&gone).unwrap().unwrap();
    assert!(read.disabled && read.local.is_none());
    assert_eq!(read.display_name.named(), None);
    assert_eq!(store.role(&gone, &w.id).unwrap(), None);
    assert!(!store.can_sign_in(&gone).unwrap());
    // A new account cannot be added in its place under its id, or as a former member.
    assert!(
        store
            .add_account(&Account {
                id: AccountId::new(),
                display_name: inklkunn_store::AccountName::FormerMember {
                    tag: "abcd1234".to_owned()
                },
                local: None,
                created_at: 1,
                disabled: false,
            })
            .is_err()
    );
}

/// **RM-M4, RM-M15: the open proposals are withdrawn in the transaction, as the operator's act with no reason in words, and those who hold a
/// say in each are told, with no actor** (as a withdrawal tells them; a person is not named). The deleted account is told nothing.
#[test]
fn open_proposals_are_withdrawn_by_the_operator_and_the_people_who_decide_are_told() {
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (author, maintainer, contributor) = (
        signs_in(&store, "author"),
        signs_in(&store, "maya"),
        signs_in(&store, "connor"),
    );
    grant(&store, &maintainer, &w.id, Role::Maintainer);
    grant(&store, &contributor, &w.id, Role::Contributor);
    grant(&store, &author, &w.id, Role::Contributor);
    let draft = open_draft(&store, &w.id, &author, 3);
    let sent = submit(&store, &draft, 4);
    let AccountDeleteStep::Done(step) = store
        .delete_account(&author, 10, ACCEPT, &everyone(&store, &author))
        .unwrap()
    else {
        panic!("deleted");
    };
    assert_eq!(step.withdrawn, vec![(w.id.clone(), sent.id.clone())]);
    let read = store.proposal(&sent.id, None).unwrap().unwrap();
    assert_eq!(read.state, ProposalState::Withdrawn);
    let steps = store.transitions(&sent.id, None).unwrap();
    let last = steps.last().unwrap();
    assert_eq!(last.op, ProposalOp::Withdraw);
    assert_eq!(
        last.actor,
        Doer::Operator,
        "the operator's act, not the deleted account's"
    );
    assert_eq!(last.reason, None, "no words are stored");
    // The maintainer is told; the contributor, who holds no say, is not; the author is not.
    let told = store.inbox(&maintainer, false, 10).unwrap();
    assert_eq!(told.len(), 1, "{told:?}");
    let event = told.first().unwrap();
    assert_eq!(event.kind, InboxEventKind::WithdrawnAccountDeleted);
    assert_eq!(event.actor, None);
    assert_eq!(event.proposal.as_ref(), Some(&sent.id));
    assert!(store.inbox(&contributor, false, 10).unwrap().is_empty());
    assert!(store.inbox(&author, false, 10).unwrap().is_empty());
    assert_eq!(step.told, 1);
}

/// **RM-N6: one rule, D-9's**: the account is refused only while **it** is the last administrator who can sign in. A disabled sole
/// administrator is not one (the operator can still grant another); the plan's question and step 1's are the same question.
#[test]
fn a_disabled_sole_administrator_is_not_the_last_administrator_who_can_sign_in() {
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (sole, other) = (signs_in(&store, "sole"), signs_in(&store, "other"));
    grant(&store, &sole, &w.id, Role::Admin);
    // Enabled and alone: the last. With a second who can sign in: not.
    assert!(store.is_last_administrator(&sole, &w.id).unwrap());
    grant(&store, &other, &w.id, Role::Admin);
    assert!(!store.is_last_administrator(&sole, &w.id).unwrap());
    assert!(!store.is_last_administrator(&other, &w.id).unwrap());
    store
        .delete_account(&other, 9, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    // The sole administrator is disabled: it cannot sign in, so it is not *the last administrator who can sign in*, and neither plan nor
    // step 1 refuses it.
    store.set_disabled(&sole, true).unwrap();
    assert!(!store.is_last_administrator(&sole, &w.id).unwrap());
    let step = store
        .delete_account(&sole, 10, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    assert!(matches!(step, AccountDeleteStep::Done(_)), "{step:?}");
}

/// **RM-N7: a write that was authorised before step 1 does not land after it.** The store refuses, for an account that was deleted, a proposal,
/// a comment and a watch (a role, a session and a token already were refused), and an acceptance of a proposal that is no longer held for
/// review (the deletion withdrew it).
#[test]
fn nothing_is_written_for_an_account_that_was_deleted_and_a_withdrawn_proposal_is_not_accepted() {
    use inklkunn_store::{
        AcceptanceId, AcceptanceRecord, AcceptanceStore, CommentId, CommentRecord, InboxStore,
        WatchRecord, WatchTarget,
    };
    use support::{content, draft_record, step};
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (admin, gone, other) = (
        signs_in(&store, "admin"),
        signs_in(&store, "gone"),
        signs_in(&store, "other"),
    );
    grant(&store, &admin, &w.id, Role::Admin);
    let theirs = open_draft(&store, &w.id, &other, 5);
    let held = submit(&store, &theirs, 6);
    let mine = open_draft(&store, &w.id, &gone, 7);
    let sent = submit(&store, &mine, 8);
    assert!(matches!(
        store
            .delete_account(&gone, 10, ACCEPT, &inklkunn_store::Readers::new())
            .unwrap(),
        AccountDeleteStep::Done(_)
    ));
    // A proposal (a session that read the account before the deletion and writes after it).
    let record = draft_record(&w.id, &gone, 11);
    let created = step(
        &record.id,
        ProposalOp::Create,
        None,
        ProposalState::Draft,
        &gone,
        None,
        11,
    );
    assert_eq!(
        store.create_proposal(&record, &content(1, "text"), &created),
        Err(StoreError::AccountDeleted)
    );
    // A comment, on a proposal that is another person's and held.
    let comment = CommentRecord {
        id: CommentId::new(),
        proposal: held.id.clone(),
        revision: 1,
        author: gone.clone().into(),
        parent: None,
        body: "Why this word?".to_owned(),
        anchor: None,
        created_at: 12,
    };
    assert_eq!(
        store.add_comment(&comment, &[ProposalState::HeldForReview]),
        Err(StoreError::AccountDeleted)
    );
    // A watch.
    assert_eq!(
        store.watch(&WatchRecord {
            account: gone.clone(),
            wiki: w.id.clone(),
            target: WatchTarget::Page("pages/Home.md".to_owned()),
            created_at: 13,
        }),
        Err(StoreError::AccountDeleted)
    );
    assert!(store.watches_of(&gone).unwrap().is_empty());
    // An acceptance of the proposal the deletion withdrew begins nothing; one of a proposal still held does.
    let acceptance = |p: &inklkunn_store::ProposalRecord, proposer: &AccountId| AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: p.id.clone(),
        revision: 1,
        wiki: w.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: admin.clone(),
        acceptor_role: Role::Admin,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: proposer.clone().into(),
        digest: "0".repeat(64),
        bytes: 1,
        created_at: 14,
    };
    assert_eq!(
        store.proposal(&sent.id, None).unwrap().unwrap().state,
        ProposalState::Withdrawn
    );
    assert_eq!(
        store.begin_acceptance(&acceptance(&sent, &gone)),
        Err(StoreError::StateChanged)
    );
    assert_eq!(
        store.begin_acceptance(&acceptance(&held, &other)),
        Ok(inklkunn_store::AcceptanceBegin::Started)
    );
}

/// **RM-N9: no path brings a deleted account back.** Not an insert that replaces its row, a token that was revoked made live again, nor a
/// session, token or identity moved to it.
#[test]
fn no_statement_brings_a_deleted_account_back_or_moves_something_to_it() {
    let tmp = support::temp("deleted-fence");
    let db = tmp.0.join("store.sqlite");
    let store = SqliteStore::open(&db).unwrap();
    let (gone, other) = (signs_in(&store, "gone"), signs_in(&store, "other"));
    let w = wiki(&store, "fence");
    let theirs = open_draft(&store, &w.id, &other, 5);
    store
        .add_token(&TokenRecord {
            id: TokenId::new(),
            hash: "sha256$cc".to_owned(),
            account: gone.clone(),
            scope: inklkunn_store::access::Scope::Read,
            label: "ci".to_owned(),
            created_at: 1,
            expires_at: None,
            revoked_at: None,
        })
        .unwrap();
    store
        .add_session(&SessionRecord {
            id_hash: "sha256$dd".to_owned(),
            account: other.clone(),
            csrf: "c".to_owned(),
            created_at: 1,
            expires_at: 4_000_000_000,
        })
        .unwrap();
    store
        .link_identity(
            &other,
            &ExternalIdentity::new("https://idp.example", "sub-y").unwrap(),
            2,
        )
        .unwrap();
    assert!(matches!(
        store
            .delete_account(&gone, 10, ACCEPT, &inklkunn_store::Readers::new())
            .unwrap(),
        AccountDeleteStep::Done(_)
    ));
    let raw = rusqlite::Connection::open(&db).unwrap();
    raw.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
    let id = gone.as_str();
    for (what, sql) in [
        (
            "an insert that replaces the row",
            format!(
                "INSERT OR REPLACE INTO accounts (id, display_name, created_at, disabled) VALUES ('{id}', 'Back', 1, 0)"
            ),
        ),
        (
            "a token made live again",
            format!("UPDATE api_tokens SET revoked_at = NULL WHERE account_id = '{id}'"),
        ),
        (
            "a session moved to it",
            format!("UPDATE sessions SET account_id = '{id}'"),
        ),
        (
            "an identity moved to it",
            format!("UPDATE account_identities SET account_id = '{id}'"),
        ),
        // **RM-O7: the proposal's own trigger**, a row alone (the revision trigger would refuse the first revision of a real one).
        (
            "a proposal row alone, written for it",
            format!(
                "INSERT INTO proposals (id, seq, wiki_id, view, state, author, summary, sources, created_at, updated_at) \
                 VALUES ('00000000-0000-7000-8000-00000000f001', 99, '{}', 'heads/main', 'draft', '{id}', 's', '[]', 1, 1)",
                w.id.as_str()
            ),
        ),
        (
            "a proposal moved to it",
            format!(
                "UPDATE proposals SET author = '{id}' WHERE id = '{}'",
                theirs.id.as_str()
            ),
        ),
        (
            "a token moved to another account",
            format!(
                "UPDATE api_tokens SET account_id = '{}' WHERE account_id = '{id}'",
                other.as_str()
            ),
        ),
    ] {
        let why = raw.execute_batch(&sql).expect_err(what).to_string();
        assert!(why.contains("the account was deleted"), "{what}: {why}");
    }
    let read = store.account(&gone).unwrap().unwrap();
    assert!(read.disabled && read.local.is_none());
}

/// **RM-N8: the people told of a withdrawal are those who may read the proposal**, as the notifier asks before every other event: in a wiki
/// that is restricted, a person who held a say but holds no role there now (a commenter whose role was taken away) is not told.
#[test]
fn only_those_who_may_read_the_proposal_are_told_of_a_withdrawal() {
    use inklkunn_store::{CommentId, CommentRecord, NewWiki, Slug, Visibility, WikiStore};
    let store = SqliteStore::open_in_memory().unwrap();
    let mut new = NewWiki::new(
        Slug::new("vault").unwrap(),
        DisplayName::new("vault").unwrap(),
    );
    new.visibility = Visibility::Restricted;
    let w = store.create(new).unwrap();
    let (author, maintainer, gone_member) = (
        signs_in(&store, "author"),
        signs_in(&store, "maya"),
        signs_in(&store, "left"),
    );
    grant(&store, &maintainer, &w.id, Role::Maintainer);
    grant(&store, &author, &w.id, Role::Contributor);
    grant(&store, &gone_member, &w.id, Role::Questioner);
    let sent = submit(&store, &open_draft(&store, &w.id, &author, 3), 4);
    store
        .add_comment(
            &CommentRecord {
                id: CommentId::new(),
                proposal: sent.id.clone(),
                revision: 1,
                author: gone_member.clone().into(),
                parent: None,
                body: "A question.".to_owned(),
                anchor: None,
                created_at: 5,
            },
            &[ProposalState::HeldForReview],
        )
        .unwrap();
    // Their role is taken away (the wiki is restricted: they read nothing there now).
    store.revoke(&gone_member, &w.id).unwrap();
    // The store offers every person who held a say; **core decides who may read** and the store tells only those it names (RM-O8): here
    // the authorizer's answer is the maintainer, and a person who held nothing (a stranger) in the set is told nothing either.
    let candidates = store.holders_of_open_proposals(&author, ACCEPT).unwrap();
    let who: Vec<&AccountId> = candidates.iter().flat_map(|(_, _, who)| who).collect();
    assert!(
        who.contains(&&maintainer) && who.contains(&&gone_member),
        "the store only offers those who held a say: {who:?}"
    );
    let stranger = signs_in(&store, "stranger");
    let readers: inklkunn_store::Readers = [
        (sent.id.clone(), maintainer.clone()),
        (sent.id.clone(), stranger.clone()),
    ]
    .into_iter()
    .collect();
    let AccountDeleteStep::Done(step) =
        store.delete_account(&author, 10, ACCEPT, &readers).unwrap()
    else {
        panic!("deleted");
    };
    assert_eq!(step.told, 1, "only the maintainer");
    assert!(store.inbox(&stranger, false, 10).unwrap().is_empty());
    assert_eq!(store.inbox(&maintainer, false, 10).unwrap().len(), 1);
    assert!(store.inbox(&gone_member, false, 10).unwrap().is_empty());
}

/// **RM-O2: step 1 never withdraws a proposal whose acceptance is under way or sealed.** The change is then sealed (or may be) and its proposal
/// would read *withdrawn*. The proposal is left open and named; a later withdrawal (`withdraw_open_after_deletion`) takes it once the
/// acceptance ended *failed*, and a new acceptance of a deleted account's proposal begins nothing.
#[test]
fn a_proposal_with_an_acceptance_under_way_is_not_withdrawn_until_the_acceptance_failed() {
    use inklkunn_store::{
        AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult, AcceptanceStore,
    };
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (admin, gone) = (signs_in(&store, "admin"), signs_in(&store, "gone"));
    grant(&store, &admin, &w.id, Role::Admin);
    grant(&store, &gone, &w.id, Role::Contributor);
    let draft = open_draft(&store, &w.id, &gone, 3);
    let sent = submit(&store, &draft, 4);
    let other = open_draft(&store, &w.id, &gone, 5);
    let other_sent = submit(&store, &other, 6);
    let acceptance = |p: &inklkunn_store::ProposalRecord| AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: p.id.clone(),
        revision: 1,
        wiki: w.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: admin.clone(),
        acceptor_role: Role::Admin,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: gone.clone().into(),
        digest: "0".repeat(64),
        bytes: 1,
        created_at: 7,
    };
    let under_way = acceptance(&sent);
    store.begin_acceptance(&under_way).unwrap();
    let AccountDeleteStep::Done(step) = store
        .delete_account(&gone, 10, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap()
    else {
        panic!("deleted");
    };
    assert_eq!(step.withdrawn, vec![(w.id.clone(), other_sent.id.clone())]);
    assert_eq!(step.kept, vec![(w.id.clone(), sent.id.clone())]);
    let state =
        |p: &inklkunn_store::ProposalRecord| store.proposal(&p.id, None).unwrap().unwrap().state;
    assert_eq!(state(&sent), ProposalState::HeldForReview, "left as it is");
    assert_eq!(state(&other_sent), ProposalState::Withdrawn);
    // While the acceptance is under way a later withdrawal keeps it too.
    let (withdrawn, kept, _) = store
        .withdraw_open_after_deletion(&gone, 11, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    assert!(
        withdrawn.is_empty() && kept.len() == 1,
        "{withdrawn:?} {kept:?}"
    );
    assert_eq!(state(&sent), ProposalState::HeldForReview);
    // Ended without a seal: the proposal is withdrawn, and the people who held it are told. (A new acceptance of it begins nothing.)
    store
        .finish_acceptance(&AcceptanceResult {
            acceptance: under_way.id.clone(),
            outcome: AcceptanceOutcome::Failed {
                word: "acceptance.failed".to_owned(),
            },
            at: 12,
        })
        .unwrap();
    let (withdrawn, kept, _) = store
        .withdraw_open_after_deletion(&gone, 13, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    assert_eq!(withdrawn, vec![(w.id.clone(), sent.id.clone())]);
    assert!(kept.is_empty());
    assert_eq!(state(&sent), ProposalState::Withdrawn);
    let last = store.transitions(&sent.id, None).unwrap().pop().unwrap();
    assert_eq!(
        (last.op, last.actor),
        (ProposalOp::Withdraw, Doer::Operator)
    );
    assert_eq!(
        store.begin_acceptance(&acceptance(&sent)),
        Err(StoreError::StateChanged)
    );
    // An account that is not deleted has nothing withdrawn this way.
    let (alive, _) = (signs_in(&store, "alive"), ());
    assert!(
        store
            .withdraw_open_after_deletion(&alive, 14, ACCEPT, &inklkunn_store::Readers::new())
            .is_err()
    );
}

/// **RM-O2: a sealed acceptance keeps its proposal open**: neither step 1 nor a later withdrawal takes it.
#[test]
fn a_proposal_whose_acceptance_sealed_is_never_withdrawn() {
    use inklkunn_store::{
        AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult, AcceptanceStore,
    };
    let store = SqliteStore::open_in_memory().unwrap();
    let w = wiki(&store, "notes");
    let (admin, gone) = (signs_in(&store, "admin"), signs_in(&store, "gone"));
    grant(&store, &admin, &w.id, Role::Admin);
    grant(&store, &gone, &w.id, Role::Contributor);
    let draft = open_draft(&store, &w.id, &gone, 3);
    let sent = submit(&store, &draft, 4);
    let record = AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: sent.id.clone(),
        revision: 1,
        wiki: w.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: admin.clone(),
        acceptor_role: Role::Admin,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: gone.clone().into(),
        digest: "0".repeat(64),
        bytes: 1,
        created_at: 7,
    };
    store.begin_acceptance(&record).unwrap();
    store
        .finish_acceptance(&AcceptanceResult {
            acceptance: record.id.clone(),
            outcome: AcceptanceOutcome::Sealed {
                block_id: "a".repeat(64),
                patch_id: "b".repeat(64),
            },
            at: 8,
        })
        .unwrap();
    let AccountDeleteStep::Done(step) = store
        .delete_account(&gone, 10, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap()
    else {
        panic!("deleted");
    };
    assert!(
        step.withdrawn.is_empty() && step.kept.len() == 1,
        "{step:?}"
    );
    let (withdrawn, kept, _) = store
        .withdraw_open_after_deletion(&gone, 11, ACCEPT, &inklkunn_store::Readers::new())
        .unwrap();
    assert!(withdrawn.is_empty() && kept.len() == 1);
}
