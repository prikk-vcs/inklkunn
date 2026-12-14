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
