#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use super::*;
use crate::removal::history::{Block, Op, ViewLog, Whole};

fn block(id: &str, parent: Option<&str>, ops: Vec<Op>) -> Block {
    Block {
        id: id.to_owned(),
        parent: parent.map(str::to_owned),
        kind: "Normal".to_owned(),
        numbers: BTreeMap::new(),
        states: BTreeMap::new(),
        messages: Vec::new(),
        ops,
    }
}

fn whole(views: &[(&str, &[&str])], blocks: Vec<Block>) -> Whole {
    Whole {
        views: views
            .iter()
            .map(|(name, ids)| ViewLog {
                entries: Vec::new(),
                name: (*name).to_owned(),
                closed: false,
                current: false,
                state: String::new(),
                blocks: ids.iter().map(|s| (*s).to_owned()).collect(),
            })
            .collect(),
        blocks: blocks.into_iter().map(|b| (b.id.clone(), b)).collect(),
    }
}

fn w(p: &str) -> Op {
    Op::Write(p.to_owned())
}

fn digests(rows: &[(&str, &str, Option<&str>)]) -> Digests {
    rows.iter()
        .map(|(b, p, d)| ((b.to_string(), p.to_string()), d.map(str::to_owned)))
        .collect()
}

fn removal(rows: &[(&str, &str)]) -> Removal {
    let mut r = Removal::default();
    for (b, p) in rows {
        r.add_content(b, p);
    }
    r
}

#[test]
fn nothing_removed_writes_every_change_as_it_was() {
    let wh = whole(
        &[("heads/main", &["a", "b"])],
        vec![
            block("a", None, vec![w("pages/One.md")]),
            block("b", Some("a"), vec![w("pages/One.md"), w("pages/Two.md")]),
        ],
    );
    let d = digests(&[
        ("a", "pages/One.md", Some("1")),
        ("b", "pages/One.md", Some("2")),
        ("b", "pages/Two.md", Some("3")),
    ]);
    let out = rebuilt(&wh, &Removal::default(), &d);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].writes, vec!["pages/One.md"]);
    assert_eq!(out[1].writes, vec!["pages/One.md", "pages/Two.md"]);
    assert!(out.iter().all(|c| !c.no_effect));
}

#[test]
fn a_removed_edit_writes_the_parents_text_and_a_change_left_with_nothing_keeps_its_place() {
    let wh = whole(
        &[("heads/main", &["a", "b", "c"])],
        vec![
            block("a", None, vec![w("pages/One.md")]),
            block("b", Some("a"), vec![w("pages/One.md")]),
            block("c", Some("b"), vec![w("pages/Two.md")]),
        ],
    );
    let d = digests(&[
        ("a", "pages/One.md", Some("1")),
        ("b", "pages/One.md", Some("2")),
        ("c", "pages/Two.md", Some("3")),
    ]);
    let out = rebuilt(&wh, &removal(&[("b", "pages/One.md")]), &d);
    assert_eq!(out.len(), 3, "every change keeps its place");
    assert!(out[1].no_effect && out[1].writes.is_empty());
    assert!(!out[0].no_effect && !out[2].no_effect);
}

#[test]
fn a_change_that_only_restored_what_the_removed_one_changed_has_no_effect_either() {
    // b vandalised One, c put the old text back (its digest is a's).
    let wh = whole(
        &[("heads/main", &["a", "b", "c"])],
        vec![
            block("a", None, vec![w("pages/One.md")]),
            block("b", Some("a"), vec![w("pages/One.md")]),
            block("c", Some("b"), vec![w("pages/One.md")]),
        ],
    );
    let d = digests(&[
        ("a", "pages/One.md", Some("1")),
        ("b", "pages/One.md", Some("2")),
        ("c", "pages/One.md", Some("1")),
    ]);
    let out = rebuilt(&wh, &removal(&[("b", "pages/One.md")]), &d);
    assert!(out[1].no_effect);
    assert!(out[2].no_effect, "the restore writes what is already there");
}

#[test]
fn a_removed_file_is_written_by_neither_path_and_a_later_rename_of_it_is_dropped() {
    let wh = whole(
        &[("heads/main", &["a", "b", "c"])],
        vec![
            block("a", None, vec![w("pages/One.md")]),
            block(
                "b",
                Some("a"),
                vec![w("attachments/pic.png"), w("attachments/pic.png.meta.yaml")],
            ),
            block(
                "c",
                Some("b"),
                vec![
                    Op::Rename {
                        from: "attachments/pic.png".into(),
                        to: "attachments/picture.png".into(),
                    },
                    Op::Delete("attachments/pic.png.meta.yaml".into()),
                ],
            ),
        ],
    );
    let d = digests(&[
        ("a", "pages/One.md", Some("1")),
        ("b", "attachments/pic.png", Some("9")),
        ("b", "attachments/pic.png.meta.yaml", Some("8")),
        ("c", "attachments/picture.png", None),
    ]);
    // The sidecar goes with its file.
    let removed = removal(&[("b", "attachments/pic.png")]);
    assert_eq!(removed.content.len(), 2);
    let out = rebuilt(&wh, &removed, &d);
    assert!(out[1].no_effect, "{:?}", out[1]);
    assert!(out[2].no_effect, "{:?}", out[2]);
}

#[test]
fn a_rename_keeps_its_identity_and_what_the_tree_lacks_is_written_as_recorded() {
    let wh = whole(
        &[("heads/main", &["a", "b", "c"])],
        vec![
            block("a", None, vec![w("pages/One.md")]),
            block(
                "b",
                Some("a"),
                vec![Op::Rename {
                    from: "pages/One.md".into(),
                    to: "pages/Uno.md".into(),
                }],
            ),
            block("c", Some("b"), vec![w("pages/Uno.md")]),
        ],
    );
    let d = digests(&[
        ("a", "pages/One.md", Some("1")),
        ("b", "pages/Uno.md", Some("1")),
        ("c", "pages/Uno.md", Some("2")),
    ]);
    let out = rebuilt(&wh, &Removal::default(), &d);
    assert_eq!(
        out[1].renames,
        vec![("pages/One.md".to_owned(), "pages/Uno.md".to_owned())]
    );
    assert!(out[1].writes.is_empty(), "the rename carries the bytes");
    // The creation is removed: the rename has no source and is dropped, and the file is written as the change recorded it.
    let out = rebuilt(&wh, &removal(&[("a", "pages/One.md")]), &d);
    assert!(out[0].no_effect);
    assert!(out[1].renames.is_empty());
    assert_eq!(out[1].writes, vec!["pages/Uno.md"]);
}

#[test]
fn a_fork_starts_from_the_tree_of_its_fork_point_and_every_block_is_once_in_the_order() {
    let wh = whole(
        &[
            ("heads/main", &["a", "b", "d"]),
            ("heads/x", &["a", "b", "c"]),
        ],
        vec![
            block("a", None, vec![w("pages/One.md")]),
            block("b", Some("a"), vec![w("pages/One.md")]),
            block("c", Some("b"), vec![w("pages/One.md")]),
            block("d", Some("b"), vec![w("pages/One.md")]),
        ],
    );
    assert_eq!(order(&wh), vec!["a", "b", "d", "c"]);
    let d = digests(&[
        ("a", "pages/One.md", Some("1")),
        ("b", "pages/One.md", Some("2")),
        ("c", "pages/One.md", Some("3")),
        ("d", "pages/One.md", Some("2")),
    ]);
    let out = rebuilt(&wh, &Removal::default(), &d);
    // d wrote what b left, in the view that continues; c wrote its own text on the other view.
    assert!(out[1].writes.contains(&"pages/One.md".to_owned()));
    assert!(out[2].no_effect, "d, after b");
    assert_eq!(out[3].writes, vec!["pages/One.md"], "c, from b's tree");
}
