#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Names longer than a tar header holds, which an archive says with a GNU long-name entry: read as they are said, and judged as any
//! name is.

use super::*;

const ID: &str = "01939d33-1111-7222-8333-444444444444";

fn staging(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("inklkunn-long-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn entry(builder: &mut tar::Builder<Vec<u8>>, kind: tar::EntryType, path: &str, data: &[u8]) {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(data.len() as u64);
    header.set_mode(0o700);
    builder.append_data(&mut header, path, data).unwrap();
}

#[test]
fn a_name_beyond_the_bound_is_refused_whichever_way_the_archive_says_it() {
    let dir = staging("bound");
    let mut builder = tar::Builder::new(Vec::new());
    entry(
        &mut builder,
        tar::EntryType::Regular,
        &"x".repeat(archive::MAX_PATH_BYTES + 10),
        b"",
    );
    let bytes = builder.into_inner().unwrap();
    match read_archive(
        &mut &bytes[..],
        &dir,
        1 << 20,
        archive::MAX_ENTRIES,
        &mut |_| true,
    ) {
        Err(Fault::Entry { why, .. }) => assert!(why.contains("longer than a path"), "{why}"),
        other => panic!("{other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_name_within_the_bound_and_the_layout_is_read_as_it_is_said() {
    // An archive of this program's own has them: a repository's paths run past a header's hundred bytes.
    let dir = staging("ok");
    let shard = ID.get(..2).unwrap();
    let mut builder = tar::Builder::new(Vec::new());
    for path in [
        "wikis".to_owned(),
        format!("wikis/{shard}"),
        format!("wikis/{shard}/{ID}"),
    ] {
        entry(&mut builder, tar::EntryType::Directory, &path, b"");
    }
    let mut nested = format!("wikis/{shard}/{ID}");
    for _ in 0..12 {
        nested.push_str("/a-directory-with-a-long-name");
        entry(&mut builder, tar::EntryType::Directory, &nested, b"");
    }
    let deep = format!("{nested}/file.md");
    assert!(deep.len() > 300);
    entry(&mut builder, tar::EntryType::Regular, &deep, b"ok");
    let bytes = builder.into_inner().unwrap();
    let read = read_archive(
        &mut &bytes[..],
        &dir,
        1 << 20,
        archive::MAX_ENTRIES,
        &mut |_| true,
    )
    .unwrap();
    assert!(read.entries.contains_key(&deep));
    assert_eq!(std::fs::read(dir.join(&deep)).unwrap(), b"ok");
    let _ = std::fs::remove_dir_all(&dir);
}
