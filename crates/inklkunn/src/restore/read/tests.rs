#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Reading an archive as untrusted input: every refusal names the entry, nothing is written outside the staging directory, sizes are
//! bounded as they are read, and an archive cut short is not an archive.

use std::os::unix::fs::PermissionsExt;

use super::*;

const ID: &str = "01939d33-1111-7222-8333-444444444444";

struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(tag: &str) -> Dir {
    let p = std::env::temp_dir().join(format!("inklkunn-read-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("staging")).unwrap();
    Dir(p)
}

fn staging(d: &Dir) -> std::path::PathBuf {
    d.0.join("staging")
}

/// An entry as the tests craft it: a name's raw bytes (so that a name the safe API would refuse can be made), a type, the bytes.
struct Raw<'a> {
    name: &'a [u8],
    kind: tar::EntryType,
    data: &'a [u8],
    mode: u32,
}

fn file<'a>(name: &'a str, data: &'a [u8]) -> Raw<'a> {
    Raw {
        name: name.as_bytes(),
        kind: tar::EntryType::Regular,
        data,
        mode: 0o640,
    }
}

fn directory(name: &str) -> Raw<'_> {
    Raw {
        name: name.as_bytes(),
        kind: tar::EntryType::Directory,
        data: b"",
        mode: 0o750,
    }
}

fn typed<'a>(name: &'a str, kind: tar::EntryType) -> Raw<'a> {
    Raw {
        name: name.as_bytes(),
        kind,
        data: b"",
        mode: 0o600,
    }
}

fn tar_of(entries: &[Raw<'_>]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for e in entries {
        let mut header = tar::Header::new_gnu();
        {
            let old = header.as_old_mut();
            old.name = [0; 100];
            for (slot, byte) in old.name.iter_mut().zip(e.name) {
                *slot = *byte;
            }
        }
        header.set_entry_type(e.kind);
        header.set_mode(e.mode);
        header.set_size(e.data.len() as u64);
        header.set_mtime(1_700_000_000);
        header.set_cksum();
        builder.append(&header, e.data).unwrap();
    }
    builder.into_inner().unwrap()
}

fn read_it(d: &Dir, bytes: &[u8], allowance: u64) -> Result<Contents, Fault> {
    read_archive(
        &mut &bytes[..],
        &staging(d),
        allowance,
        archive::MAX_ENTRIES,
        &mut |_| true,
    )
}

fn good() -> Vec<u8> {
    tar_of(&[
        file("store.sqlite", b"the store"),
        directory("keys"),
        file("keys/store.json", b"{}"),
        directory("wikis"),
        directory(&format!("wikis/{}", &ID[..2])),
        directory(&format!("wikis/{}/{ID}", &ID[..2])),
        file(&format!("wikis/{}/{ID}/Help.md", &ID[..2]), b"# Help\n"),
        file("manifest.json", b"{\"the\":\"manifest\"}"),
    ])
}

#[test]
fn a_good_archive_is_staged_as_it_is_with_its_hashes_and_the_manifest_is_held_in_memory() {
    let d = dir("good");
    let read = read_it(&d, &good(), 1 << 20).unwrap();
    assert_eq!(
        read.manifest.as_deref(),
        Some(&b"{\"the\":\"manifest\"}"[..])
    );
    let names: Vec<&str> = read.entries.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "keys",
            "keys/store.json",
            "store.sqlite",
            "wikis",
            &format!("wikis/{}", &ID[..2]),
            &format!("wikis/{}/{ID}", &ID[..2]),
            &format!("wikis/{}/{ID}/Help.md", &ID[..2]),
        ]
    );
    let help = read
        .entries
        .get(&format!("wikis/{}/{ID}/Help.md", &ID[..2]))
        .unwrap();
    assert_eq!(help.size, 7);
    assert_eq!(help.mode, 0o640);
    assert_eq!(
        help.sha256.as_deref(),
        Some(
            stage::copy_hashing(&mut &b"# Help\n"[..], &mut std::io::sink())
                .unwrap()
                .1
                .as_str()
        )
    );
    // On disk: the bytes, the mode of the header, the time of the header; a directory is private until it is time to set its own.
    let on_disk = staging(&d).join(format!("wikis/{}/{ID}/Help.md", &ID[..2]));
    assert_eq!(std::fs::read(&on_disk).unwrap(), b"# Help\n");
    assert_eq!(
        std::fs::metadata(&on_disk).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert_eq!(
        std::fs::metadata(&on_disk)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        1_700_000_000
    );
    assert_eq!(
        std::fs::metadata(staging(&d).join("keys"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    // The manifest is not written.
    assert!(!staging(&d).join("manifest.json").exists());
}

fn refused(tag: &str, entries: &[Raw<'_>], names: &str, why: &str) {
    let d = dir(tag);
    match read_it(&d, &tar_of(entries), 1 << 20) {
        Err(Fault::Entry { name, why: said }) => {
            assert!(name.contains(names), "{tag}: {name}");
            assert!(said.contains(why), "{tag}: {said}");
        }
        other => panic!("{tag}: {other:?}"),
    }
    // Whatever was refused, nothing but the staging directory was written to.
    let outside: Vec<String> = std::fs::read_dir(&d.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(outside, vec!["staging".to_owned()], "{tag}");
}

#[test]
fn an_entry_that_escapes_is_refused_naming_it_and_nothing_is_written_outside() {
    refused(
        "absolute",
        &[file("/tmp/inklkunn-escape", b"x")],
        "inklkunn-escape",
        "absolute",
    );
    refused("dotdot", &[file("../escape", b"x")], "escape", "..");
    refused(
        "dotdot-inside",
        &[directory("keys"), file("keys/../../escape", b"x")],
        "escape",
        "..",
    );
    refused(
        "empty-part",
        &[directory("keys"), file("keys//x", b"x")],
        "keys",
        "empty",
    );
    refused(
        "a-newline",
        &[file("store\n.sqlite", b"x")],
        "store",
        "plain text",
    );
    refused(
        "a-name-the-layout-does-not-know",
        &[file(&"y".repeat(99), b"x")],
        "yyyy",
        "part of what a backup holds",
    );
}

#[test]
fn a_link_a_device_or_a_fifo_is_refused_naming_it() {
    refused(
        "symlink",
        &[typed("store.sqlite", tar::EntryType::Symlink)],
        "store.sqlite",
        "symbolic link",
    );
    refused(
        "hardlink",
        &[typed("store.sqlite", tar::EntryType::Link)],
        "store.sqlite",
        "hard link",
    );
    refused(
        "char",
        &[typed("store.sqlite", tar::EntryType::Char)],
        "store.sqlite",
        "device",
    );
    refused(
        "block",
        &[typed("store.sqlite", tar::EntryType::Block)],
        "store.sqlite",
        "device",
    );
    refused(
        "fifo",
        &[typed("store.sqlite", tar::EntryType::Fifo)],
        "store.sqlite",
        "fifo",
    );
    refused(
        "continuous",
        &[typed("store.sqlite", tar::EntryType::Continuous)],
        "store.sqlite",
        "neither a regular file nor a directory",
    );
}

#[test]
fn a_duplicate_a_stranger_and_an_entry_without_its_directory_are_refused() {
    refused(
        "duplicate",
        &[file("store.sqlite", b"one"), file("store.sqlite", b"two")],
        "store.sqlite",
        "twice",
    );
    refused(
        "duplicate-dir",
        &[directory("keys"), directory("keys")],
        "keys",
        "twice",
    );
    refused(
        "status",
        &[file("status.json", b"{}")],
        "status.json",
        "part of what a backup holds",
    );
    refused(
        "the-secret",
        &[file("operator.secret", b"hunter2 hunter2 hunter2")],
        "operator.secret",
        "part of what a backup holds",
    );
    refused(
        "no-directory",
        &[file("keys/store.json", b"{}")],
        "keys/store.json",
        "directory is not in the archive",
    );
    refused(
        "a-file-where-a-directory-goes",
        &[file("keys", b"x"), file("keys/store.json", b"{}")],
        "keys",
        "part of what a backup holds",
    );
    refused(
        "a-directory-with-content",
        &[Raw {
            data: b"x",
            ..directory("keys")
        }],
        "keys",
        "content",
    );
    refused(
        "after-the-manifest",
        &[file("manifest.json", b"{}"), file("store.sqlite", b"x")],
        "store.sqlite",
        "after the manifest",
    );
}

#[test]
fn sizes_are_bounded_as_they_are_read() {
    let d = dir("bound");
    let archive = tar_of(&[
        file("store.sqlite", &[1_u8; 3000]),
        directory("keys"),
        file("keys/store.json", &[2_u8; 3000]),
        file("manifest.json", b"{}"),
    ]);
    // 5,999 bytes of room: the second file does not fit, and it is not written.
    assert_eq!(read_it(&d, &archive, 5_999).unwrap_err(), Fault::TooLarge);
    assert!(!staging(&d).join("keys/store.json").exists());
    // 6,000 fits.
    let d = dir("bound-ok");
    assert!(read_it(&d, &archive, 6_000).is_ok());
    // A manifest beyond its own bound is refused before it is read.
    let d = dir("bound-manifest");
    let mut header = tar::Header::new_gnu();
    header.as_old_mut().name[..13].copy_from_slice(b"manifest.json");
    header.set_entry_type(tar::EntryType::Regular);
    header.set_mode(0o600);
    header.set_size(archive::MAX_MANIFEST_BYTES + 1);
    header.set_cksum();
    let mut huge = Vec::new();
    huge.extend_from_slice(header.as_bytes());
    match read_it(&d, &huge, 1 << 30) {
        Err(Fault::Entry { why, .. }) => assert!(why.contains("larger than a manifest"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_archive_cut_short_is_refused_wherever_it_is_cut() {
    let whole = good();
    // Cut inside a file's bytes, inside a header, and between entries: never read as a good archive.
    for (what, at) in [
        ("inside the store's bytes", 512 + 4),
        ("inside a header", 512 * 2 + 100),
        ("after the first entry", 512 * 2),
    ] {
        let d = dir("cut");
        let cut = whole.get(..at).unwrap();
        match read_it(&d, cut, 1 << 20) {
            Err(Fault::CutShort) => {}
            // A cut between entries is a shorter archive, and a shorter archive has no manifest: the caller refuses that.
            Ok(read) => assert!(read.manifest.is_none(), "{what}: a manifest was found"),
            other => panic!("{what}: {other:?}"),
        }
    }
    // Cut before the manifest: no manifest.
    let d = dir("cut-manifest");
    let entries = [file("store.sqlite", b"the store"), directory("keys")];
    let read = read_it(&d, &tar_of(&entries), 1 << 20).unwrap();
    assert!(read.manifest.is_none());
    // Cut inside the manifest.
    let d = dir("cut-inside-manifest");
    let archive = tar_of(&[file("manifest.json", &[b'x'; 2000])]);
    assert_eq!(
        read_it(&d, archive.get(..512 + 700).unwrap(), 1 << 20).unwrap_err(),
        Fault::CutShort
    );
    // Not an archive at all.
    let d = dir("garbage");
    assert!(read_it(&d, &[0x41; 2000], 1 << 20).is_err());
}

#[test]
fn the_observer_hears_each_entry_and_can_stop_the_read_as_a_kill_would() {
    let d = dir("observe");
    let mut heard = Vec::new();
    let archive = good();
    let stopped = read_archive(
        &mut &archive[..],
        &staging(&d),
        1 << 20,
        archive::MAX_ENTRIES,
        &mut |name: &str| {
            heard.push(name.to_owned());
            heard.len() < 3
        },
    );
    assert_eq!(stopped.unwrap_err(), Fault::Stopped);
    assert_eq!(heard, ["store.sqlite", "keys", "keys/store.json"]);
    // What was staged stays (a kill clears nothing); what was not read is not there.
    assert!(staging(&d).join("keys/store.json").exists());
    assert!(!staging(&d).join("wikis").exists());
}
