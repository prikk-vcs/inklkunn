#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;

fn layout() -> (crate::read::testing::TempDir, RootLayout, WikiId) {
    let dir = crate::read::testing::TempDir::new("swap");
    let wiki = WikiId::parse("0194b6a0-7d8e-7f3a-9c1d-2b4e6f8a0c1e").unwrap();
    let layout = RootLayout::new(dir.0.clone());
    fs::create_dir_all(layout.removal_marker(&wiki).parent().unwrap()).unwrap();
    (dir, layout, wiki)
}

#[test]
fn a_marker_is_written_whole_read_back_and_removed_and_none_is_none() {
    let (_dir, layout, wiki) = layout();
    assert_eq!(read_marker(&layout, &wiki), Ok(None));
    assert!(!marker_stands(&layout, &wiki));
    let marker = Marker {
        act: "0194b6a0-7d8e-7f3a-9c1d-2b4e6f8a0c1f".to_owned(),
        since: 1_765_000_000,
    };
    write_marker(&layout, &wiki, &marker).unwrap();
    assert_eq!(read_marker(&layout, &wiki), Ok(Some(marker.clone())));
    assert!(marker_stands(&layout, &wiki));
    // Written again (a run that began again) it is replaced whole, and nothing is left beside it.
    write_marker(&layout, &wiki, &marker).unwrap();
    let left: Vec<_> = fs::read_dir(layout.removal_marker(&wiki).parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
    remove_marker(&layout, &wiki).unwrap();
    assert!(!marker_stands(&layout, &wiki));
    remove_marker(&layout, &wiki).unwrap();
}

/// A wiki is left alone when it is in doubt: a marker nobody can read, or that is not a file, **stands**.
#[test]
fn a_marker_that_cannot_be_read_still_stands() {
    let (_dir, layout, wiki) = layout();
    let path = layout.removal_marker(&wiki);
    for garbage in [
        "",
        "inklkunn-removal/2\nact x\nsince 1\n",
        "inklkunn-removal/1\nact a b\nsince 1\n",
        "inklkunn-removal/1\nact ../x\nsince 1\n",
        "inklkunn-removal/1\nact x\nsince one\n",
    ] {
        fs::write(&path, garbage).unwrap();
        assert_eq!(
            read_marker(&layout, &wiki),
            Err(MarkerError::Unreadable),
            "{garbage:?}"
        );
        assert!(marker_stands(&layout, &wiki));
    }
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(marker_stands(&layout, &wiki));
}
