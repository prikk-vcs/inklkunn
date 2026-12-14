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
