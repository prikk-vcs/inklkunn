#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use super::*;
use crate::removal::history::{Block, Op, ViewLog, Whole};

fn block(id: &str, parent: Option<&str>) -> Block {
    Block {
        id: id.to_owned(),
        parent: parent.map(str::to_owned),
        kind: if parent.is_none() { "Root" } else { "Normal" }.to_owned(),
        numbers: BTreeMap::new(),
        states: BTreeMap::from([("heads/main".to_owned(), vec![format!("s-{id}")])]),
        messages: Vec::new(),
        ops: vec![Op::Write("pages/A.md".to_owned())],
    }
}

fn view(name: &str, closed: bool, current: bool, blocks: &[&str]) -> ViewLog {
    ViewLog {
        name: name.to_owned(),
        closed,
        current,
        state: String::new(),
        blocks: blocks.iter().map(|s| (*s).to_owned()).collect(),
        entries: Vec::new(),
    }
}

/// `main`: r a b c; `early` made at r (closed); `side` made at a (closed) with s1 s2; `leaf` made at s1 from `side` (closed) with l1.
fn forest(current: &str, closed: &[&str]) -> Whole {
    let blocks = [
        ("r", None),
        ("a", Some("r")),
        ("b", Some("a")),
        ("c", Some("b")),
        ("s1", Some("a")),
        ("s2", Some("s1")),
        ("l1", Some("s1")),
    ];
    let v =
        |name: &str, blocks: &[&str]| view(name, closed.contains(&name), name == current, blocks);
    Whole {
        views: vec![
            v("heads/main", &["r", "a", "b", "c"]),
            v("heads/early", &["r"]),
            v("heads/side", &["a", "s1", "s2"]),
            v("heads/leaf", &["s1", "l1"]),
        ],
        blocks: blocks
            .iter()
            .map(|(id, p)| ((*id).to_owned(), block(id, *p)))
            .collect(),
    }
}

#[test]
fn views_are_made_depth_first_each_right_after_its_fork_point() {
    let steps = schedule(&forest("heads/main", &[])).unwrap();
    let words: Vec<String> = steps
        .iter()
        .map(|s| match s {
            Step::Seal { old, view } => format!("seal {old} on {view}"),
            Step::CreateView { name, from } => format!("create {name} from {from}"),
            Step::Switch { view } => format!("switch {view}"),
            Step::Close { view } => format!("close {view}"),
        })
        .collect();
    assert_eq!(
        words,
        [
            "seal r on heads/main",
            "create heads/early from heads/main",
            "seal a on heads/main",
            "create heads/side from heads/main",
            "seal s1 on heads/side",
            "create heads/leaf from heads/side",
            "seal l1 on heads/leaf",
            "seal s2 on heads/side",
            "seal b on heads/main",
            "seal c on heads/main",
            "switch heads/main",
        ]
    );
    // Every block once, in the list the act is made from.
    assert_eq!(sealed_order(&steps), ["r", "a", "s1", "l1", "s2", "b", "c"]);
}

/// The one property the signer cannot check for itself, because prikk accepts a `branch create` from a closed view and, on the
/// floor, reopens a closed view that is written to (RM-T0 (d)): **every close comes after the last write and the last `branch
/// create` of its view**, and every view is closed or open as it was.
#[test]
fn every_close_comes_after_the_last_write_and_the_last_branch_create_of_its_view() {
    for (current, closed) in [
        (
            "heads/main",
            vec!["heads/early", "heads/side", "heads/leaf"],
        ),
        ("heads/main", vec!["heads/main", "heads/side"]),
        (
            "heads/leaf",
            vec!["heads/leaf", "heads/main", "heads/side", "heads/early"],
        ),
        ("heads/side", vec![]),
    ] {
        let whole = forest(current, &closed);
        let steps = schedule(&whole).unwrap();
        let last_use = |view: &str| {
            steps.iter().rposition(|s| match s {
                Step::Seal { view: v, .. } => v == view,
                Step::CreateView { from, .. } => from == view,
                _ => false,
            })
        };
        let mut closes = Vec::new();
        for (at, s) in steps.iter().enumerate() {
            if let Step::Close { view } = s {
                assert!(
                    last_use(view).is_none_or(|used| used < at),
                    "{view} is closed at {at} and used at {:?}: {steps:?}",
                    last_use(view)
                );
                closes.push(view.as_str());
            }
        }
        let mut want: Vec<&str> = closed.to_vec();
        want.sort_unstable();
        closes.sort_unstable();
        assert_eq!(closes, want, "closed as the old ones were");
        // The current branch is made current first, and closed last if it was.
        let switch = steps
            .iter()
            .position(|s| matches!(s, Step::Switch { view } if view == current))
            .unwrap();
        assert!(
            steps[..switch]
                .iter()
                .all(|s| !matches!(s, Step::Close { .. }))
        );
        if closed.contains(&current) {
            assert!(
                matches!(steps.last(), Some(Step::Close { view }) if view == current),
                "{steps:?}"
            );
        }
    }
}

#[test]
fn a_view_made_at_a_block_no_view_lists_or_from_itself_is_refused() {
    let mut whole = forest("heads/main", &[]);
    whole.views.push(view("heads/odd", false, false, &["c2"]));
    whole.blocks.insert("c2".to_owned(), block("c2", Some("c")));
    assert!(matches!(schedule(&whole), Err(BuildError::Views(_))));
    // No current branch.
    let mut whole = forest("heads/main", &[]);
    whole.views[0].current = false;
    assert!(matches!(schedule(&whole), Err(BuildError::Views(m)) if m.contains("current")));
}
