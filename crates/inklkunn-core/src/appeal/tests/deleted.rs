//! An appeal of an account that was deleted (RFC 013 D-9; review RM-M17): **it stays open, can be decided, and names the former member by the
//! mark's tag** (the account row and its id stay, so the appeal has someone to point at; nothing is withdrawn but the proposals).

use inklkunn_store::{AccountName, AppealState, AppealedKind, Role};

use super::scenes::scene;
use super::support::{Kind, World};
use crate::appeal::Outcome;

const WORDS: &str = "That was not me.";
const WHY: &str = "The record supports it.";

#[test]
fn an_open_appeal_of_a_deleted_account_stays_open_names_a_former_member_and_can_be_decided() {
    let w = World::new(Kind::Sqlite);
    let admin = w.person("Dee", Some(Role::Admin));
    let s = scene(&w, AppealedKind::Decline);
    let filed = w
        .appeals
        .file(&s.appellant.principal, &w.wiki, &s.contest, WORDS)
        .unwrap();
    // The administrator can sign in (so the deletion is not of a last one), and the appellant's account is deleted.
    let sqlite = w.sqlite.as_ref().expect("a SQLite world");
    sqlite
        .delete_account(
            &s.appellant.id,
            50,
            Role::Maintainer,
            &inklkunn_store::Readers::new(),
        )
        .unwrap();

    assert_eq!(
        w.appeal(&filed.id).state,
        AppealState::Open,
        "it stays open"
    );
    let queue = w.appeals.appeals(&admin.principal, &w.wiki).unwrap();
    let [queued] = queue.open.as_slice() else {
        panic!("one open appeal: {queue:?}");
    };
    let tag = &s.appellant.id.as_str()[s.appellant.id.as_str().len() - 8..];
    assert_eq!(
        queued.row.appellant_name,
        AccountName::FormerMember {
            tag: tag.to_owned()
        },
        "the former member, by the tag of the mark: no name, and no words"
    );
    assert_eq!(queued.blocked, None, "and it can be decided");
    w.appeals
        .decide(&admin.principal, &w.wiki, &filed.id, Outcome::Upheld, WHY)
        .unwrap();
    let decided = w.appeal(&filed.id);
    assert!(
        matches!(decided.state, AppealState::Upheld(_)),
        "{:?}",
        decided.state
    );
    let queue = w.appeals.appeals(&admin.principal, &w.wiki).unwrap();
    assert!(queue.open.is_empty());
    let [row] = queue.decided.as_slice() else {
        panic!("one decided appeal: {queue:?}");
    };
    assert_eq!(
        row.appellant_name,
        AccountName::FormerMember {
            tag: tag.to_owned()
        }
    );
    assert_eq!(
        row.decision.as_ref().map(|d| d.by.named_str()),
        Some(Some("Dee"))
    );
}

/// **RM-N16: nothing is given back to an account that was deleted.** Overturning the decision that changed its role, or the decline of its
/// proposal, is refused by name (*the account was deleted*), nothing is written, and the appeal can still be decided as any other.
#[test]
fn the_overturn_of_an_action_about_a_deleted_account_is_refused_by_name_and_the_appeal_can_still_be_decided()
 {
    use crate::appeal::{AppealError, OverturnRefusal};
    for (kind, what) in [
        (AppealedKind::Grant, "a role is not given back"),
        (AppealedKind::Decline, "a proposal is not reopened"),
    ] {
        let w = World::new(Kind::Sqlite);
        let admin = w.person("Dee", Some(Role::Admin));
        let s = scene(&w, kind);
        let filed = w
            .appeals
            .file(&s.appellant.principal, &w.wiki, &s.contest, WORDS)
            .unwrap();
        let sqlite = w.sqlite.as_ref().expect("a SQLite world");
        sqlite
            .delete_account(
                &s.appellant.id,
                50,
                Role::Maintainer,
                &inklkunn_store::Readers::new(),
            )
            .unwrap();
        let before = (
            w.grant_of(&s.appellant),
            w.store
                .grant_decisions(&w.wiki.id, Some(&s.appellant.id), 10)
                .unwrap()
                .len(),
        );
        assert_eq!(
            w.appeals
                .decide(
                    &admin.principal,
                    &w.wiki,
                    &filed.id,
                    Outcome::Overturned,
                    WHY
                )
                .unwrap_err(),
            AppealError::Overturn(OverturnRefusal::AccountDeleted),
            "{what}"
        );
        assert_eq!(w.appeal(&filed.id).state, AppealState::Open, "{what}");
        assert_eq!(
            before,
            (
                w.grant_of(&s.appellant),
                w.store
                    .grant_decisions(&w.wiki.id, Some(&s.appellant.id), 10)
                    .unwrap()
                    .len()
            ),
            "nothing was written: {what}"
        );
        w.appeals
            .decide(&admin.principal, &w.wiki, &filed.id, Outcome::Upheld, WHY)
            .expect("the appeal is decided as any other");
    }
}
