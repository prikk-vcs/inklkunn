use super::*;

const PARENT: &str = "# Harbour\n\nThe tide table is kept at the north gauge.\n";

fn added() -> RemovedLines {
    RemovedLines::added(
        "# Harbour\n\nThe tide table is kept at the north gauge.\nA private remark about the neighbour at number nine, said twice over.\n  \nSecond added line.\n",
        Some(PARENT),
    )
}

#[test]
fn the_lines_a_change_added_are_the_trimmed_non_blank_ones_its_parent_lacked() {
    let a = added();
    assert_eq!(a.count(), 2);
    assert!(a.each_line().any(|l| l == "Second added line."));
    assert!(!a.each_line().any(|l| l.contains("tide table")));
    assert!(RemovedLines::added("", None).is_empty());
}

#[test]
fn a_text_holds_it_when_strictly_more_than_half_of_the_added_lines_are_in_it_whole() {
    let a = added();
    let half = compare(&a, "Second added line.\nsomething else\n");
    assert!(!half.holds, "exactly half does not hold");
    assert_eq!((half.present, half.shared.clone()), (1, vec![6]));
    let all = compare(
        &a,
        "Second added line.\n  A private remark about the neighbour at number nine, said twice over.  \n",
    );
    assert!(all.holds);
    assert_eq!(all.shared, vec![4, 6]);
    assert!(!compare(&a, "nothing alike\n").is_any());
}

#[test]
fn an_edited_copy_is_a_near_copy_by_a_run_of_eight_words_and_never_when_the_line_is_whole() {
    let a = added();
    let near = compare(
        &a,
        "Overheard: a private remark about the neighbour at number nine, but less.\n",
    );
    assert!(!near.holds && near.shared.is_empty());
    assert_eq!(
        near.near,
        vec![4],
        "the line it came from, in the removed revision"
    );
    // Seven words in a row are not a run.
    assert!(!compare(&a, "a private remark about the neighbour at\n").is_any());
    // The whole line is shared, and then it is not also a near copy.
    let whole = compare(
        &a,
        "A private remark about the neighbour at number nine, said twice over.\n",
    );
    assert_eq!((whole.shared, whole.near), (vec![4], Vec::new()));
}

#[test]
fn a_found_value_holds_numbers_and_counts_and_never_a_line() {
    let found = compare(&added(), "Second added line.\n");
    assert!(!format!("{found:?}").contains("Second added"));
}

#[test]
fn a_string_is_found_without_regard_to_case() {
    assert!(has_folded("Written by ANN Hidden", &fold(" ann hidden ")));
    assert!(!has_folded("anything", ""));
}

#[test]
fn bytes_are_matched_by_their_digest() {
    assert_eq!(digest_of(b"x"), digest_of(b"x"));
    assert_ne!(digest_of(b"x"), digest_of(b"y"));
    assert_eq!(digest_of(b"").len(), 64);
}
