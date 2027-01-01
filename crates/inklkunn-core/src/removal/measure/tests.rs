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
    assert!(a.each_line().any(|l| l == "second added line."));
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

// ---- RM-H2: a name is found as a word, never as a part of one ----

#[test]
fn a_name_is_a_whole_word_in_a_script_with_spaces_and_a_substring_in_one_without() {
    let kim = fold("Kim");
    assert!(has_folded("Edited by Kim.", &kim));
    assert!(has_folded("kim's page, KIM, (Kim)", &kim));
    assert!(!has_folded("a skim of the Kimono", &kim), "inside a word");
    assert!(!has_folded("Kimberly", &kim));
    assert!(!has_folded("Kim2", &kim), "a digit is part of a word");
    // Scripts that write no spaces between words are found anywhere.
    assert!(has_folded("山田太郎さんの編集", &fold("山田太郎")));
    assert!(has_folded("ありがとう山田さん", &fold("山田")));
    assert!(has_folded("ขอบคุณสมชายครับ", &fold("สมชาย")));
    // A name whose edge is of a spaced script and whose other edge is not.
    assert!(has_folded("by 山田 Kim", &fold("山田 Kim")));
    assert!(!has_folded("by 山田 Kimono", &fold("山田 Kim")));
}

// ---- RM-H5: text is read the way a person reads it ----

fn found_in(text: &str) -> Found {
    compare(&RemovedLines::added(REMARK, None), text)
}

const REMARK: &str = "A private remark about the neighbour at number nine, said twice over.\n";

#[test]
fn a_copy_that_differs_only_in_how_it_is_written_is_the_same_copy() {
    let nfc = RemovedLines::added("Caf\u{e9} owner said it twice over\n", None);
    // Decomposed (NFD).
    assert!(compare(&nfc, "Cafe\u{301} owner said it twice over\n").holds);
    // Line ends: CRLF, a lone CR.
    let two = RemovedLines::added("first removed line\nsecond removed line\n", None);
    let crlf = compare(&two, "first removed line\r\nsecond removed line\r\n");
    assert!(crlf.holds, "{crlf:?}");
    assert_eq!(crlf.shared, vec![1, 2]);
    let cr = compare(&two, "first removed line\rsecond removed line\r");
    assert_eq!(cr.shared, vec![1, 2], "a lone CR ends a line");
    // A zero-width space, a soft hyphen, a byte order mark, a bidirectional mark.
    assert!(
        found_in("A private remark\u{200B} about the neighbour at number nine, said twice over.\n")
            .holds
    );
    assert!(
        found_in(
            "\u{FEFF}A private re\u{AD}mark about the neighbour at number nine, said twice over.\n"
        )
        .holds
    );
    assert!(found_in("\u{202E}A private remark about the neighbour at number nine, said twice over.\u{202C}\n").holds);
    // Doubled spaces and tabs.
    assert!(
        found_in("A  private\tremark about   the neighbour at number nine,  said twice over.\n")
            .holds
    );
    // Different case.
    assert!(
        found_in("A PRIVATE REMARK ABOUT THE NEIGHBOUR AT NUMBER NINE, SAID TWICE OVER.\n").holds
    );
}

#[test]
fn a_paragraph_set_again_is_found_across_its_line_breaks_with_the_removed_revisions_numbers() {
    let removed = RemovedLines::added(
        "Heading\nA private remark about the neighbour at number nine,\nsaid twice over, and then a third time besides.\n",
        None,
    );
    // The same words, broken into other lines.
    let found = compare(
        &removed,
        "Overheard:\na private remark about\nthe neighbour at number nine, said\ntwice over, and then a\nthird time besides\n",
    );
    assert!(!found.holds && found.shared.is_empty());
    assert_eq!(
        found.near,
        vec![2, 3],
        "the removed revision's lines, whichever way the copy is wrapped"
    );
    // Seven words in a row, joined across a break, are not a run.
    assert!(!compare(&removed, "a private remark about the\nneighbour at\n").is_any());
}

#[test]
fn a_run_does_not_cross_a_line_that_was_not_added_or_a_blank_one() {
    let removed = RemovedLines::added(
        "one two three four\nkept line\nfive six seven eight\n",
        Some("kept line\n"),
    );
    // Eight words in a row in the copy, but the removed text had a line between them that it did not add.
    assert!(!compare(&removed, "one two three four five six seven eight\n").is_any());
}

#[test]
fn bytes_are_matched_by_their_digest() {
    assert_eq!(digest_of(b"x"), digest_of(b"x"));
    assert_ne!(digest_of(b"x"), digest_of(b"y"));
    assert_eq!(digest_of(b"").len(), 64);
}

// ---- RM-I6, RM-I13: wrapped again; other line ends; other scripts; names in compatibility form ----

#[test]
fn a_whole_copy_set_again_at_another_width_is_a_holder_and_not_only_a_near_copy() {
    let removed = RemovedLines::added(
        "A private remark about the neighbour at number nine,\nsaid twice over, and then a third time besides.\n",
        None,
    );
    let found = compare(
        &removed,
        "Overheard: a private remark about\nthe neighbour at number nine, said\ntwice over, and then a\nthird time besides.\n",
    );
    assert!(found.holds, "{found:?}");
    assert_eq!(found.shared, vec![1, 2]);
    // Edited at one end: not whole, so listed and not a holder.
    let edited = compare(
        &removed,
        "a private remark about\nthe neighbour at number nine, said\ntwice over, and then a\nfourth time\n",
    );
    assert!(!edited.holds && edited.shared.is_empty(), "{edited:?}");
    assert!(!edited.near.is_empty(), "{edited:?}");
}

const JA: &str =
    "田中さんの住所は東京都千代田区一丁目にあります。\nこれは削除される予定の文章です。\n";

#[test]
fn a_japanese_paragraph_set_again_is_a_holder_and_one_edited_at_an_end_is_listed() {
    let removed = RemovedLines::added(JA, None);
    // The same sentences with the breaks elsewhere (and none where a Japanese line has no spaces to break at).
    let again =
        "田中さんの住所は東京都千代田\n区一丁目にあります。これは削除される予定の文章です。\n";
    let found = compare(&removed, again);
    assert!(found.holds, "{found:?}");
    assert_eq!(found.shared, vec![1, 2]);
    // The first sentence whole and the second changed at its end: a run of twenty characters is in it, the whole is not.
    let edited = compare(
        &removed,
        "田中さんの住所は東京都千代田区一丁目にあります。\nこれは別の文章です。\n",
    );
    assert!(
        !edited.shared.is_empty(),
        "the first line is whole: {edited:?}"
    );
    let tail = compare(
        &removed,
        "田中さんの住所は東京都千代田区一丁目にあります、とのことです。\n",
    );
    assert!(!tail.holds && tail.shared.is_empty(), "{tail:?}");
    assert_eq!(tail.near, vec![1], "a run of letters, listed: {tail:?}");
    // Nineteen letters are not a run.
    assert!(!compare(&removed, "田中さんの住所は東京都千代田区一丁目に\n").is_any());
}

#[test]
fn every_line_end_ends_a_line_and_crlf_is_one() {
    let two = RemovedLines::added("first removed line\nsecond removed line\n", None);
    for end in [
        "\u{2028}", "\u{2029}", "\u{85}", "\u{0B}", "\u{0C}", "\r\n", "\r", "\n",
    ] {
        let text = format!("first removed line{end}second removed line{end}");
        let found = compare(&two, &text);
        assert_eq!(found.shared, vec![1, 2], "{end:?}: {found:?}");
    }
    assert_eq!(lines_of("a\r\nb"), vec!["a", "b"]);
    assert_eq!(lines_of("a\u{2028}\u{2028}b"), vec!["a", "", "b"]);
}

#[test]
fn a_name_is_read_in_compatibility_form_and_found_in_half_width_katakana_and_hangul_as_a_substring()
{
    assert_eq!(fold_name("Ｋｉｍ"), "kim");
    assert_eq!(
        fold("Ｋｉｍ"),
        "ｋｉｍ",
        "a text is not read in compatibility form where it is compared by lines"
    );
    assert!(has_folded(
        &fold_name("said by ｋｉｍ today"),
        &fold_name("Kim")
    ));
    // Half-width katakana: ﾀﾅｶ is タナカ in compatibility form, and runs into the words around it.
    assert!(has_folded(
        &fold_name("ﾀﾅｶさんが書いた"),
        &fold_name("タナカ")
    ));
    // Hangul runs into its particles: a name is a substring.
    assert!(has_folded(
        &fold_name("김철수가 썼다"),
        &fold_name("김철수")
    ));
    // A word of a script with spaces is whole words only.
    assert!(!has_folded(&fold_name("a skimmer"), &fold_name("Kim")));
}

#[test]
fn a_needle_that_stands_twice_overlapping_is_found_and_the_places_are_one_range() {
    // Han has no word edges, so the second place (it begins inside the first) is found, and the two are one range.
    assert_eq!(mentions_in("田中田中田", "田中田"), vec![(0, 15)]);
    // In a script with spaces the whole-word rule holds at both edges.
    assert!(mentions_in("ababa", "aba").is_empty());
    assert_eq!(mentions_in("aba aba", "aba"), vec![(0, 3), (4, 7)]);
}
