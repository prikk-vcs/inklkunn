#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

#[test]
fn links_and_images_are_found_with_their_line_and_code_is_not_a_link() {
    let body = "First ![tray](../attachments/tray.png) and [the notes](../attachments/notes.txt).\n\
                \n\
                ```\n![code](../attachments/not.png)\n```\n\
                \n\
                Inline `![code](x.png)` and [a page](Other) and <https://example.org/a>.\n";
    let found = destinations(body, 100);
    let shown: Vec<(&str, bool, usize)> = found
        .iter()
        .map(|d| (d.dest.as_str(), d.image, d.line))
        .collect();
    assert_eq!(
        shown,
        vec![
            ("../attachments/tray.png", true, 1),
            ("../attachments/notes.txt", false, 1),
            ("Other", false, 7),
            ("https://example.org/a", false, 7),
        ]
    );
}

#[test]
fn the_most_asked_for_are_given() {
    let body = "[a](1) [b](2) [c](3)\n";
    assert_eq!(destinations(body, 2).len(), 2);
    assert!(destinations(body, 0).is_empty());
}
