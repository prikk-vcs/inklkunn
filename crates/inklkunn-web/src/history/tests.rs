//! What a reader is told of what a removal took out (RFC 013; handoff 013 RM-T2).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use inklkunn_core::read::{ImportedRevision, Said, SourceName, Who};
use inklkunn_store::{AccountId, is_former_member_form};

use super::{account_name, former_member_text, imported_sentence, who_text};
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
            "Imported. Originally by an author (name removed by the person who runs this server), "
        ),
        "{said}"
    );
    assert!(said.ends_with(": Fix a typo"), "{said}");
    let without = imported_sentence(t, &revision(Said::NameRemoved, Said::NotGiven));
    assert!(
        without.contains("(name removed by the person who runs this server)")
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
        let shown = former_member_text(t, "000000a1");
        assert!(shown.ends_with("000000a1"), "{shown}");
        assert_eq!(
            who_text(
                t,
                &Who::Former {
                    id: id.clone(),
                    tag: "000000a1".to_owned()
                }
            ),
            shown
        );
        assert!(is_former_member_form(&shown), "{shown}");
        assert!(is_former_member_form(&shown.to_uppercase()), "{shown}");
        assert!(!t.get(Key::AccountFormNameReserved).contains('{'));
    }
}

fn look_alike(label: &str) -> String {
    // Each Latin letter that has a Cyrillic twin put in its place (а е о с р х і у).
    label
        .chars()
        .map(|c| match c {
            'a' => '\u{430}',
            'e' => '\u{435}',
            'o' => '\u{43e}',
            'c' => '\u{441}',
            'p' => '\u{440}',
            'x' => '\u{445}',
            'i' => '\u{456}',
            'y' => '\u{443}',
            other => other,
        })
        .collect()
}

/// A living account whose display name looks like the label (Cyrillic letters for Latin ones) is a person, named as it named itself;
/// the deleted account is the label, a status. They read alike and are told apart by what they are: the kind and the id the history
/// keeps. No page links a person to an account, so what is checked is that the one is a name and the other is never one (RFC 013
/// RM-G1 (d)); the API's name field is checked in the API's tests.
#[test]
fn a_name_that_looks_like_the_former_members_label_is_a_name_and_the_former_member_is_never_one() {
    let living = AccountId::parse("019a0000-0000-7000-8000-0000000000b2").expect("id");
    let gone = AccountId::parse("019a0000-0000-7000-8000-0000000000a1").expect("id");
    let t = T::new(EN);
    let label = former_member_text(t, "000000a1");
    let twin = look_alike(&label);
    assert_ne!(twin, label, "{label}");
    // Not the reserved form (it is not the label: its letters are not the Latin ones), so an account may take the name.
    assert!(!is_former_member_form(&twin), "{twin}");
    let alive = Who::Person {
        id: living,
        name: twin.clone(),
    };
    let dead = Who::Former {
        id: gone,
        tag: "000000a1".to_owned(),
    };
    assert_eq!(who_text(t, &alive), twin);
    assert_eq!(who_text(t, &dead), label);
    // Who is who is decided by the id: neither takes the other's place, whatever they look like.
    assert!(!alive.is_same_person(&dead) && !dead.is_same_person(&alive));
}

/// **RM-M3: the store holds no words for a deleted account, and every surface says it in its reader's language.** A name is words as the
/// person wrote them; a former member is the tag of the mark, said as the page's own language says it.
#[test]
fn an_account_name_is_words_or_a_former_member_said_in_the_readers_language() {
    use inklkunn_store::{AccountName, DisplayName};
    let named = AccountName::Named(DisplayName::new("Mira").expect("a name"));
    let gone = AccountName::FormerMember {
        tag: "0000a1b2".to_owned(),
    };
    let [english, japanese] = languages();
    assert_eq!(account_name(english, &named), "Mira");
    assert_eq!(account_name(japanese, &named), "Mira");
    let (en, ja) = (account_name(english, &gone), account_name(japanese, &gone));
    assert!(
        en.ends_with("0000a1b2") && en.starts_with("former member"),
        "{en}"
    );
    assert!(
        ja.ends_with("0000a1b2") && !ja.contains("former member"),
        "{ja}"
    );
    assert_ne!(en, ja);
    assert!(!en.contains('{') && !ja.contains('{'));
}
