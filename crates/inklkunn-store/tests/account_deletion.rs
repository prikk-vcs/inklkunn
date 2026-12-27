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

    let first = store.delete_account(&a, 10, ACCEPT).unwrap();
    assert!(matches!(first, AccountDeleteStep::Done(_)), "{first:?}");
    // The second one's plan was made while the first still stood; the transaction reads what is held now.
    let second = store.delete_account(&b, 11, ACCEPT).unwrap();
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
    let AccountDeleteStep::Done(step) = store.delete_account(&a, 10, ACCEPT).unwrap() else {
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
        store.delete_account(&gone, 10, ACCEPT).unwrap(),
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
    let AccountDeleteStep::Done(step) = store.delete_account(&author, 10, ACCEPT).unwrap() else {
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
    store.delete_account(&other, 9, ACCEPT).unwrap();
    // The sole administrator is disabled: it cannot sign in, so it is not *the last administrator who can sign in*, and neither plan nor
    // step 1 refuses it.
    store.set_disabled(&sole, true).unwrap();
    assert!(!store.is_last_administrator(&sole, &w.id).unwrap());
    let step = store.delete_account(&sole, 10, ACCEPT).unwrap();
    assert!(matches!(step, AccountDeleteStep::Done(_)), "{step:?}");
}
