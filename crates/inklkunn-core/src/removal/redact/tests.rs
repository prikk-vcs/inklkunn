#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn a_string_is_replaced_wherever_it_stands_without_regard_to_case_and_the_rest_is_kept() {
    let said = replace_folded(
        "Cyd Hidden wrote it; CYD HIDDEN, again; cyd hidden's page",
        "cyd hidden",
    );
    assert_eq!(said.matches(REMOVED_TEXT).count(), 3, "{said}");
    assert!(!said.to_lowercase().contains("cyd"), "{said}");
    assert!(
        said.contains(" wrote it; ") && said.ends_with("'s page"),
        "{said}"
    );
    // Characters whose lower case is longer, and an empty needle.
    assert_eq!(
        replace_folded("İ and İ", "i̇"),
        format!("{REMOVED_TEXT} and {REMOVED_TEXT}")
    );
    assert_eq!(replace_folded("abc", ""), "abc");
}

#[test]
fn a_removed_line_is_replaced_whole_in_plain_text_and_left_alone_in_json() {
    let removed = [RemovedLines::added(
        "Cyd's private remark.\nAnother of hers.\n",
        None,
    )];
    let text = "kept\n  Cyd's private remark.  \nkept too\nAnother of hers.";
    let said = scrub(text, &removed, &[], true);
    assert_eq!(
        said,
        format!("kept\n{REMOVED_TEXT}\nkept too\n{REMOVED_TEXT}")
    );
    assert_eq!(scrub(text, &removed, &[], false), text);
}

#[test]
fn a_name_is_replaced_as_a_word_and_never_inside_another() {
    let said = replace_folded("Kim skimmed it; Kimono, (Kim), KIM's", "kim");
    assert_eq!(said.matches(REMOVED_TEXT).count(), 3, "{said}");
    assert!(
        said.contains("skimmed") && said.contains("Kimono"),
        "{said}"
    );
    // Read the way the measure reads it: decomposed, with a zero-width space, with a doubled space.
    let said = replace_folded(
        "by Zoe\u{301}  Hidden and Zo\u{e9}\u{200B} Hidden",
        "zo\u{e9} hidden",
    );
    assert_eq!(said.matches(REMOVED_TEXT).count(), 2, "{said}");
    assert!(said.starts_with("by ") && said.contains(" and "), "{said}");
}

#[test]
fn lines_are_found_across_line_ends_normal_forms_and_case() {
    let removed = [RemovedLines::added("Cafe\u{301} Owner said it.\n", None)];
    let text = "kept\r\n  CAF\u{c9}  owner   said it.  \rkept too";
    let said = scrub(text, &removed, &[], true);
    assert_eq!(said, format!("kept\r\n{REMOVED_TEXT}\rkept too"));
}

// ---- RM-I1, RM-I3, RM-I13 ----

#[test]
fn a_cell_of_json_is_read_as_the_shape_it_is_written_in_and_its_texts_are_redacted() {
    let removed = [RemovedLines::added("Cyd's private remark.\n", None)];
    // A proposal's sources: an array of strings; the line goes, the rest stays.
    let sources = rewrite_json(
        "proposals",
        "sources",
        r#"["kept","Cyd's private remark."]"#,
        &removed,
        false,
    )
    .expect("sources");
    assert_eq!(sources, format!(r#"["kept","{REMOVED_TEXT}"]"#));
    // Whole: every text of it goes.
    let whole = rewrite_json("proposals", "sources", r#"["kept"]"#, &removed, true).unwrap();
    assert_eq!(whole, format!(r#"["{REMOVED_TEXT}"]"#));
    // A comment's anchor: the quote only; the page, the block's id and the ordinal are no one's words.
    let anchor = rewrite_json(
        "proposal_comments",
        "anchor",
        r#"{"page":"notes/cyd","block_id":"ab12","quote":{"exact":"Cyd's private remark.","prefix":"before","suffix":"after"},"ordinal":2}"#,
        &removed,
        false,
    )
    .expect("anchor");
    assert!(anchor.contains(REMOVED_TEXT), "{anchor}");
    assert!(
        anchor.contains(r#""page":"notes/cyd""#)
            && anchor.contains(r#""block_id":"ab12""#)
            && anchor.contains(r#""ordinal":2"#),
        "{anchor}"
    );
    assert!(
        anchor.contains(r#""prefix":"before""#) && !anchor.contains("private remark"),
        "{anchor}"
    );
    let hidden = rewrite_json(
        "proposal_comments",
        "anchor",
        r#"{"page":"notes/cyd","block_id":"ab12","quote":{"exact":"Cyd","prefix":"p","suffix":"s"},"ordinal":0}"#,
        &removed,
        true,
    )
    .unwrap();
    assert!(!hidden.contains(r#""exact":"Cyd""#) && hidden.contains(r#""page":"notes/cyd""#));
    // An overlap's texts: base, theirs and ours.
    let overlaps = rewrite_json(
        "proposal_overlaps",
        "texts",
        r#"[{"page":"p","place":"1","base":"Cyd's private remark.","theirs":"x","ours":"Cyd's private remark."}]"#,
        &removed,
        false,
    )
    .expect("overlaps");
    assert_eq!(overlaps.matches(REMOVED_TEXT).count(), 2, "{overlaps}");
    assert!(overlaps.contains(r#""page":"p""#), "{overlaps}");
    // A shape it does not know is no success: the plan refuses the cell.
    assert!(rewrite_json("proposals", "sources", r#"{"a":1}"#, &removed, false).is_none());
    assert!(rewrite_json("proposals", "sources", r#"[1]"#, &removed, false).is_none());
    assert!(rewrite_json("proposal_comments", "anchor", "not json", &removed, false).is_none());
    assert!(
        rewrite_json(
            "proposal_comments",
            "anchor",
            r#"{"quote":{"exact":3}}"#,
            &removed,
            false
        )
        .is_none()
    );
    assert!(rewrite_json("proposal_overlaps", "texts", r#"[3]"#, &removed, false).is_none());
    assert!(rewrite_json("some_table", "some_column", "[]", &removed, false).is_none());
}

#[test]
fn every_line_end_ends_a_line_when_a_text_is_scrubbed_and_a_crlf_is_kept_whole() {
    let removed = [RemovedLines::added("Cyd's private remark.\n", None)];
    for end in [
        "\u{2028}", "\u{2029}", "\u{85}", "\u{0B}", "\u{0C}", "\r\n", "\r", "\n",
    ] {
        let text = format!("kept{end}Cyd's private remark.{end}kept too");
        let said = scrub(&text, &removed, &[], true);
        assert_eq!(
            said,
            format!("kept{end}{REMOVED_TEXT}{end}kept too"),
            "{end:?}"
        );
    }
}

#[test]
fn a_name_is_replaced_in_compatibility_form_and_a_hangul_syllable_written_in_jamo_is_one_cluster() {
    // Full-width Ｋｉｍ is Kim (the needle is the fold of the name).
    let said = replace_folded("by Ｋｉｍ today", &super::super::measure::fold_name("Kim"));
    assert!(
        said.contains(REMOVED_TEXT) && !said.contains('Ｋ'),
        "{said}"
    );
    // Half-width katakana: a name that runs into the words around it.
    let said = replace_folded(
        "ﾀﾅｶさんが書いた",
        &super::super::measure::fold_name("タナカ"),
    );
    assert!(said.contains(REMOVED_TEXT) && !said.contains('ﾀ'), "{said}");
    // The syllable 김 written as jamo (ᄀ ᅵ ᆷ) is the same name.
    let said = replace_folded(
        "\u{1100}\u{1175}\u{11B7}가 썼다",
        &super::super::measure::fold_name("김"),
    );
    assert!(said.contains(REMOVED_TEXT), "{said}");
}

/// **RM-U1: only the trailer lines are left out of what a copy is compared by, never the summary.** A summary that reads `Base: fix`
/// (`Summary::new` accepts it) is compared like any other; the `Base:` trailer of a proposal is not.
#[test]
fn what_a_copy_is_compared_by_leaves_out_the_trailer_lines_and_never_the_summary() {
    use crate::message::{Actor, BlockId, Message, Summary, SystemLabel};
    use inklkunn_store::{AccountId, DisplayName, ProposalId};
    let label = SystemLabel::new("test").unwrap();
    let said = |summary: &str| {
        rebuilt_content(&Message::system(
            Summary::from_text(summary).unwrap(),
            label.clone(),
        ))
    };
    assert_ne!(said("Base: fix"), said("Base: another"));
    assert_ne!(said("Rebuilt-From: x"), said("Rebuilt-From: y"));
    assert!(
        said("Base: fix").starts_with("Base: fix\n\n"),
        "{}",
        said("Base: fix")
    );
    // The `Base:` trailer is left out: two proposals that differ only by their base are the same content.
    let by = |base: &str| {
        let who = |id: &str, name: &str| Actor::Account {
            id: AccountId::parse(id).unwrap(),
            name: DisplayName::new(name).unwrap(),
        };
        rebuilt_content(
            &Message::proposal(
                Summary::from_text("Fix").unwrap(),
                ProposalId::parse("019a0000-0000-7000-8000-0000000000b1").unwrap(),
                who("019a0000-0000-7000-8000-0000000000a3", "Kim"),
                who("019a0000-0000-7000-8000-0000000000a4", "Ben"),
                BlockId::new(base).unwrap(),
            )
            .unwrap(),
        )
    };
    let b = |c: char| c.to_string().repeat(64);
    assert_eq!(by(&b('a')), by(&b('b')));
    assert!(!by(&b('a')).contains("Base: "), "{}", by(&b('a')));
}
