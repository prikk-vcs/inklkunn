//! What a reader is told of what a removal took out (RFC 013; handoff 013 RM-T2).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use inklkunn_core::read::{ImportedRevision, Said, SourceName, Who};
use inklkunn_store::{AccountId, is_former_member_form};

use super::{former_member, imported_sentence, who_text};
use crate::catalog::{EN, Key, Lang, T};

fn languages() -> [T; 2] {
    [T::new(EN), T::new(Lang::from_tag("ja").expect("Japanese"))]
}

fn revision(author: Said<SourceName>, summary: Said<String>) -> ImportedRevision {
    ImportedRevision {
        rev: "r1".to_owned(),
        at: 1_234_567_890,
        author,
        summary,
        minor: false,
        automated: false,
    }
}

#[test]
fn a_taken_out_name_of_an_imported_author_is_said_to_be_this_wikis_doing() {
    let t = T::new(EN);
    let summary = Said::Given("Fix a typo".to_owned());
    let said = imported_sentence(t, &revision(Said::NameRemoved, summary));
    assert!(
        said.starts_with(
            "Imported. Originally by an author whose name this wiki's operator removed, "
        ),
        "{said}"
    );
    assert!(said.ends_with(": Fix a typo"), "{said}");
    let without = imported_sentence(t, &revision(Said::NameRemoved, Said::NotGiven));
    assert!(
        without.contains("whose name this wiki's operator removed")
            && without.ends_with("(originally)")
            && !without.contains('{'),
        "{without}"
    );
    for t in languages() {
        let said = imported_sentence(t, &revision(Said::NameRemoved, Said::NotGiven));
        assert!(!said.contains('{'), "{said}");
    }
}

/// The words a former member is shown with are the words no one may take as a name, in every language there is.
#[test]
fn what_a_former_member_is_shown_as_cannot_be_a_display_name() {
    let id = AccountId::parse("019a0000-0000-7000-8000-0000000000a1").expect("id");
    for t in languages() {
        let shown = former_member(t, &id);
        assert!(shown.ends_with("000000a1"), "{shown}");
        assert_eq!(who_text(t, &Who::Former { id: id.clone() }), shown);
        assert!(is_former_member_form(&shown), "{shown}");
        assert!(is_former_member_form(&shown.to_uppercase()), "{shown}");
        assert!(!t.get(Key::AccountFormNameReserved).contains('{'));
    }
}
