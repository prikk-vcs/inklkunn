//! The rebuilt forms of a message (RFC 013 D-5; handoff 013 RM-T2): each is read back byte for byte, and only with its
//! entry in `Removed:`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use inklkunn_store::{AccountId, DisplayName, ProposalId};

use super::{Removal, RemovedParts};
use crate::message::{
    Actor, BlockId, ChecksState, ImportNotice, ImportSource, LicenseWord, Message, MessageError,
    SourceAuthorKind, SourceRevision, Summary, SystemLabel,
};

const A: &str = "019a0000-0000-7000-8000-0000000000a1";
const B: &str = "019a0000-0000-7000-8000-0000000000a2";

fn id(s: &str) -> AccountId {
    AccountId::parse(s).expect("id")
}

fn block(n: u32) -> BlockId {
    BlockId::new(&format!("{n:064x}")).expect("block")
}

fn person(account: &str, name: &str) -> Actor {
    Actor::Account {
        id: id(account),
        name: DisplayName::new(name).expect("name"),
    }
}

fn proposal(by: Actor, accepted: Actor) -> Message {
    Message::proposal(
        Summary::new("Correct the opening").expect("summary"),
        ProposalId::parse("019a0000-0000-7000-8000-00000000aaaa").expect("id"),
        by,
        accepted,
        block(1),
    )
    .expect("a message")
}

fn imported() -> Message {
    Message::import_of_bundle(
        Summary::new("A summary of the source's").expect("summary"),
        SystemLabel::inklkunn(),
        ImportSource::new("sha256:00").expect("source"),
        ImportNotice::new(1_700_000_000, ChecksState::None, LicenseWord::Manifest).expect("notice"),
        Some(
            SourceRevision::new("r1", 1_234_567_890)
                .expect("revision")
                .with_author(SourceAuthorKind::Person, "Somebody (at the source)")
                .with_summary("A summary of the source's"),
        ),
    )
}

/// Rebuild `original`, hold the text to `trailers` at its end, and read the same message back from it.
fn rebuilt(original: &Message, removal: &Removal<'_>) -> (Message, String) {
    let base = original.base().map(|_| block(2));
    let message = original
        .rebuilt(removal, block(9), base)
        .expect("a rebuilt message");
    let text = message.to_text();
    assert_eq!(Message::parse(&text), Ok(message.clone()), "{text}");
    (message, text)
}

fn refused_without(text: &str, line: &str) {
    assert!(text.contains(line), "{text}");
    let without = text.replacen(line, "", 1);
    assert!(Message::parse(&without).is_err(), "accepted:\n{without}");
}

#[test]
fn a_change_nothing_is_taken_from_gets_the_two_ids_and_nothing_else() {
    let original = proposal(person(A, "Mika"), person(B, "Ren"));
    let (message, text) = rebuilt(&original, &Removal::default());
    let expected = original.to_text().replace(
        &format!("Base: {}", block(1).as_str()),
        &format!("Base: {}", block(2).as_str()),
    ) + &format!("Rebuilt-From: {}\n", block(9).as_str());
    assert_eq!(text, expected);
    assert!(message.removed().is_empty());
    assert_eq!(message.rebuilt_from(), Some(&block(9)));
    // A message with a base gets a new one, and one without gets none.
    assert!(
        original
            .rebuilt(&Removal::default(), block(9), None)
            .is_err()
    );
}

#[test]
fn a_removed_summary_leaves_an_empty_first_line() {
    let original = proposal(person(A, "Mika"), person(B, "Ren"));
    let removal = Removal {
        summary: true,
        ..Removal::default()
    };
    let (message, text) = rebuilt(&original, &removal);
    assert!(text.starts_with("\n\nProposal: "), "{text}");
    assert!(!text.contains("opening"), "{text}");
    assert_eq!(message.summary().as_str(), "");
    refused_without(&text, "Removed: summary\n");
}

#[test]
fn a_removed_author_is_a_word_and_takes_the_acceptance_only_of_the_same_account() {
    let removal = Removal {
        author: true,
        ..Removal::default()
    };
    // Another account accepted it, under the same display name.
    let (message, text) = rebuilt(&proposal(person(A, "Mika"), person(B, "Mika")), &removal);
    assert!(text.contains("Proposed-By: removed\n"), "{text}");
    assert_eq!(message.accepted_by(), &person(B, "Mika"));
    refused_without(&text, "Removed: author\n");
    // The same account accepted it, its name changed in between.
    let (message, text) = rebuilt(&proposal(person(A, "Mika"), person(A, "M.")), &removal);
    assert_eq!(message.accepted_by(), &Actor::Removed);
    assert!(!text.contains("Mika") && !text.contains("M.)"), "{text}");
    // The acceptance is never removed without the person it repeats.
    let odd = text.replace("Proposed-By: removed", &format!("Proposed-By: {B} (Ren)"));
    assert!(Message::parse(&odd).is_err(), "{odd}");
}

#[test]
fn a_deleted_account_keeps_its_id_and_loses_its_name() {
    let gone = id(A);
    let removal = Removal {
        deleted: Some(&gone),
        ..Removal::default()
    };
    let (message, text) = rebuilt(&proposal(person(A, "Mika"), person(A, "Mika")), &removal);
    assert!(
        text.contains(&format!("Proposed-By: {A} deleted\n")),
        "{text}"
    );
    assert!(
        text.contains(&format!("Accepted-By: {A} deleted\n")),
        "{text}"
    );
    assert!(!text.contains("Mika"), "{text}");
    assert_eq!(message.proposed_by(), &Actor::Deleted(gone.clone()));
    refused_without(&text, "Removed: name\n");
    // Another account's change is left as it was.
    let (message, _) = rebuilt(&proposal(person(B, "Ren"), person(B, "Ren")), &removal);
    assert!(message.removed().is_empty());
}

#[test]
fn an_imported_change_loses_what_the_source_said_and_nothing_is_said_in_its_place() {
    let (_, text) = rebuilt(
        &imported(),
        &Removal {
            imported_name: Some("Somebody (at the source)"),
            ..Removal::default()
        },
    );
    assert!(text.contains("Imported-Author: person\n"), "{text}");
    assert!(!text.contains("Somebody"), "{text}");
    refused_without(&text, "Removed: name\n");
    // Another name is not this one.
    let (message, _) = rebuilt(
        &imported(),
        &Removal {
            imported_name: Some("Somebody"),
            ..Removal::default()
        },
    );
    assert!(message.removed().is_empty());

    let (message, text) = rebuilt(
        &imported(),
        &Removal {
            author: true,
            summary: true,
            ..Removal::default()
        },
    );
    assert!(
        !text.contains("Imported-Author") && !text.contains("Imported-Summary"),
        "{text}"
    );
    assert!(
        !text.contains("Imported-Hidden"),
        "nothing is said for the source: {text}"
    );
    assert!(text.contains("Removed: summary, author\n"), "{text}");
    // The service signed it, and still says so.
    assert_eq!(
        message.proposed_by(),
        &Actor::System(SystemLabel::inklkunn())
    );
}

#[test]
fn a_second_removal_names_the_block_just_before_and_the_union_of_what_was_taken() {
    let original = proposal(person(A, "Mika"), person(B, "Ren"));
    let (first, _) = rebuilt(
        &original,
        &Removal {
            content: true,
            author: true,
            ..Removal::default()
        },
    );
    let second = first
        .rebuilt(
            &Removal {
                summary: true,
                ..Removal::default()
            },
            block(10),
            Some(block(3)),
        )
        .expect("rebuilt again");
    let text = second.to_text();
    assert!(
        text.ends_with(&format!(
            "Removed: content, summary, author\nRebuilt-From: {}\n",
            block(10).as_str()
        )),
        "{text}"
    );
    assert_eq!(text.matches("Rebuilt-From").count(), 1);
    assert_eq!(Message::parse(&text), Ok(second));
}

#[test]
fn the_trailers_are_read_strictly() {
    let (_, text) = rebuilt(
        &proposal(person(A, "Mika"), person(B, "Ren")),
        &Removal {
            content: true,
            summary: true,
            ..Removal::default()
        },
    );
    for bad in [
        "Removed: summary, content\n",
        "Removed: content, content\n",
        "Removed: content,summary\n",
        "Removed: content, words\n",
    ] {
        let wrong = text.replace("Removed: content, summary\n", bad);
        assert!(Message::parse(&wrong).is_err(), "accepted: {bad}");
    }
    assert_eq!(
        Message::parse(&text.replace(&format!("Rebuilt-From: {}\n", block(9).as_str()), "")),
        Err(MessageError::Missing("Rebuilt-From"))
    );
    assert_eq!(
        RemovedParts::parse("content, summary, author, name").map(|r| r.to_string()),
        Ok("content, summary, author, name".to_owned())
    );
}

/// The reserved path of a change with nothing left to write is refused to every writer.
#[test]
fn no_writer_of_a_change_may_name_the_reserved_path() {
    assert!(crate::check_change_path(crate::NO_EFFECT_PATH).is_err());
    assert!(crate::check_change_path(&format!("pages/{}", crate::NO_EFFECT_PATH)).is_err());
}
