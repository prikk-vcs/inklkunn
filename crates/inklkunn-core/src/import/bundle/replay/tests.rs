#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use crate::import::bundle::{Author, time::Instant};

fn revision(author: Option<Author>) -> Revision {
    Revision {
        rev: "r1".to_owned(),
        at: Instant {
            secs: 1_700_000_000,
            nanos: 0,
        },
        step: Step::Delete,
        author,
        summary: None,
        hidden: Vec::new(),
        minor: false,
        automated: false,
        path: None,
    }
}

fn author(id: Option<&str>, name: Option<&str>, kind: Option<&str>) -> Author {
    Author {
        id: id.map(str::to_owned),
        name: name.map(str::to_owned),
        kind: kind.map(str::to_owned),
        anonymous: false,
        label: None,
    }
}

/// An author the source gave an id and nothing to call them by is not named: the id is never shown as a name (RM-F2 ruling).
#[test]
fn an_id_is_never_shown_as_a_name() {
    let users = BTreeMap::new();
    // What an account the source deleted is exported as: its id and kind alone.
    let deleted = revision(Some(author(Some("u-4821-secret-id"), None, Some("person"))));
    assert_eq!(author_of(&deleted, &users), None);
    let source = source_of(&deleted, &users).unwrap();
    assert!(source.author().is_none());
    assert!(!format!("{source:?}").contains("u-4821-secret-id"));
    // A user list that has the id but names it nothing: the same.
    let users = BTreeMap::from([("u-1".to_owned(), (String::new(), "person".to_owned()))]);
    let listed = revision(Some(author(Some("u-1"), None, None)));
    let named = author_of(&listed, &users).map(|(_, n)| n);
    assert_ne!(named.as_deref(), Some("u-1"));
}

/// What names an author still does: the record's name, a label, the user list's name.
#[test]
fn the_record_the_label_and_the_user_list_still_name_an_author() {
    let users = BTreeMap::from([("u-2".to_owned(), ("Ann".to_owned(), "person".to_owned()))]);
    let by_record = revision(Some(author(Some("u-2"), Some("Bea"), None)));
    assert_eq!(author_of(&by_record, &users).unwrap().1, "Bea");
    let mut labelled = author(Some("u-3"), None, None);
    labelled.label = Some("A visitor".to_owned());
    assert_eq!(
        author_of(&revision(Some(labelled)), &users).unwrap().1,
        "A visitor"
    );
    let by_list = revision(Some(author(Some("u-2"), None, None)));
    assert_eq!(author_of(&by_list, &users).unwrap().1, "Ann");
}
