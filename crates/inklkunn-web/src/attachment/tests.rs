#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

#[test]
fn a_sidecars_licence_attribution_and_source_are_text_a_line_each() {
    let facts = sidecar_facts(
        "filename: tray.png\nlicense: CC-BY-4.0\nattribution: Ann Gardener <https://ann.example>\nsource: https://example.org/tray\n",
    )
    .unwrap();
    assert_eq!(facts.license.as_deref(), Some("CC-BY-4.0"));
    // An address in a value is text as it was written: nothing here makes it a link.
    assert_eq!(
        facts.attribution.as_deref(),
        Some("Ann Gardener <https://ann.example>")
    );
    assert_eq!(facts.source.as_deref(), Some("https://example.org/tray"));
}

#[test]
fn the_author_stands_in_for_an_attribution_the_sidecar_does_not_state() {
    let facts = sidecar_facts("author: a person who put it in the public domain\n").unwrap();
    assert_eq!(
        facts.attribution.as_deref(),
        Some("a person who put it in the public domain")
    );
    let both = sidecar_facts("author: Ben\nattribution: Ann\n").unwrap();
    assert_eq!(both.attribution.as_deref(), Some("Ann"));
}

#[test]
fn what_is_not_text_or_is_not_there_says_nothing_and_a_sidecar_the_wiki_cannot_read_is_none() {
    // The BookStack converter writes no licence: the sidecar says none, and the page says the wiki's.
    let bookstack =
        sidecar_facts("filename: tray.png\nmedia_type: image/png\nsize: 69\nalt: A seed tray\n")
            .unwrap();
    assert_eq!(bookstack, SidecarFacts::default());
    // A value that is a number, a list or empty is no line.
    let odd = sidecar_facts("license: 42\nattribution: [a, b]\nsource:\n").unwrap();
    assert_eq!(odd, SidecarFacts::default());
    // A text that is not a mapping, or is not in the plain YAML the wiki reads, is no facts at all.
    assert_eq!(sidecar_facts("- a\n- b\n"), Some(SidecarFacts::default()));
    assert_eq!(sidecar_facts("license: &anchor CC0\n"), None);
}

#[test]
fn a_value_is_one_line_of_bounded_length_with_no_control_character() {
    let long = "x".repeat(MAX_VALUE_CHARS + 50);
    let facts = sidecar_facts(&format!(
        "license: \"CC0\\n<script>alert(1)</script>\\u0007\"\nattribution: {long}\n"
    ))
    .unwrap();
    assert_eq!(
        facts.license.as_deref(),
        Some("CC0 <script>alert(1)</script>"),
        "its markup is left for the template to escape; a line break and a control character are spaces"
    );
    let attribution = facts.attribution.unwrap();
    assert_eq!(attribution.chars().count(), MAX_VALUE_CHARS + 1);
    assert!(attribution.ends_with('…'));
}

/// L-1: a value is a line a reader reads left to right: a bidirectional control or any other invisible format character is no part of it.
#[test]
fn a_value_has_no_bidirectional_control_and_no_other_invisible_format_character() {
    let facts = sidecar_facts(
        "license: \"CC0\\u202E 1.0 \\u200Bgnp\\u2066x\\u2069\\u200E\\u200F\\u061C\\u2060\\uFEFF\\u00AD end\"\n",
    )
    .unwrap();
    assert_eq!(facts.license.as_deref(), Some("CC0 1.0 gnpx end"));
}

#[test]
fn the_addresses_encode_the_path_and_keep_its_folders() {
    assert_eq!(
        page_path("handbook", "sub/a b.png"),
        "/handbook/-/attachment/sub/a%20b.png"
    );
    assert_eq!(
        hide_path("handbook", "tray.png"),
        "/handbook/-/attachment-hide/tray.png"
    );
    assert_eq!(
        remove_path("handbook", "t#ray.png"),
        "/handbook/-/attachment-remove/t%23ray.png"
    );
}

#[test]
fn the_type_is_what_the_name_says_and_only_an_image_name_is_previewed() {
    use crate::file::media_type_of_name;
    assert_eq!(media_type_of_name("tray.PNG"), ("image/png", true));
    assert_eq!(media_type_of_name("a.jpeg"), ("image/jpeg", true));
    assert_eq!(media_type_of_name("plan.svg"), ("image/svg+xml", true));
    assert_eq!(media_type_of_name("notes.txt"), ("text/plain", false));
    assert_eq!(media_type_of_name("plan.pdf"), ("application/pdf", false));
    assert_eq!(
        media_type_of_name("page.html"),
        ("application/octet-stream", false),
        "a page of HTML is a download, whatever its name"
    );
    assert_eq!(
        media_type_of_name("README"),
        ("application/octet-stream", false)
    );
}
