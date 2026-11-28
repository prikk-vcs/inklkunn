#![allow(clippy::expect_used, clippy::unwrap_used)]
//! What an independent read of `restore` found (O13 follow-up): the bounds on what an archive may make the reader do before its tag is
//! checked (a time that cannot be added, a header of many megabytes, a million entries, no room left over), a restored store looked at
//! before it is trusted, and a key directory that would be moved over.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;

use super::read::{self, Fault};
use super::*;

fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "inklkunn-restore-hardening-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn entry(builder: &mut tar::Builder<Vec<u8>>, kind: tar::EntryType, path: &str, data: &[u8]) {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(data.len() as u64);
    header.set_mode(0o600);
    builder.append_data(&mut header, path, data).unwrap();
}

/// A reader that says how much of it was read.
struct Counting<'a> {
    bytes: &'a [u8],
    read: usize,
}

impl Read for Counting<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self
            .bytes
            .get(self.read..)
            .unwrap_or_default()
            .len()
            .min(buf.len());
        let from = self.read;
        for (slot, byte) in buf.iter_mut().zip(self.bytes.iter().skip(from).take(n)) {
            *slot = *byte;
        }
        self.read += n;
        Ok(n)
    }
}

#[test]
fn a_time_in_a_header_that_cannot_be_added_to_the_epoch_does_not_panic_the_reader() {
    let dir = scratch("mtime");
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Regular);
    header.set_size(2);
    header.set_mode(0o600);
    header.set_mtime(u64::MAX);
    builder
        .append_data(&mut header, "store.sqlite", &b"ok"[..])
        .unwrap();
    let bytes = builder.into_inner().unwrap();
    // (The header's time is read as a number of seconds; one that does not fit a time is left alone.)
    let read = read::read_archive(
        &mut &bytes[..],
        &dir,
        1 << 20,
        archive::MAX_ENTRIES,
        &mut |_| true,
    )
    .unwrap();
    assert!(read.entries.contains_key("store.sqlite"));
    assert_eq!(std::fs::read(dir.join("store.sqlite")).unwrap(), b"ok");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_header_that_extends_without_end_is_refused_after_a_header_s_worth_and_not_read_into_memory() {
    let dir = scratch("header");
    let mut builder = tar::Builder::new(Vec::new());
    // A GNU long-name entry carries the name as data, which the tar crate reads into memory before it hands the entry over.
    entry(
        &mut builder,
        tar::EntryType::Regular,
        &"n".repeat(300_000),
        b"x",
    );
    let bytes = builder.into_inner().unwrap();
    assert!(bytes.len() > 300_000);
    let mut counting = Counting {
        bytes: &bytes,
        read: 0,
    };
    let refused = read::read_archive(
        &mut counting,
        &dir,
        1 << 30,
        archive::MAX_ENTRIES,
        &mut |_| true,
    )
    .unwrap_err();
    assert_eq!(refused, Fault::HeaderTooLong);
    assert!(
        (counting.read as u64) <= read::HEADER_BUDGET + 4096,
        "{} bytes of a header were read",
        counting.read
    );
    // A name as long as a name may be is within the budget.
    let dir2 = scratch("header-ok");
    let id = "01939d33-1111-7222-8333-444444444444";
    let mut builder = tar::Builder::new(Vec::new());
    for p in [
        "wikis".to_owned(),
        format!("wikis/{}", &id[..2]),
        format!("wikis/{}/{id}", &id[..2]),
    ] {
        entry(&mut builder, tar::EntryType::Directory, &p, b"");
    }
    let mut at = format!("wikis/{}/{id}", &id[..2]);
    while at.len() < archive::MAX_PATH_BYTES - 300 {
        at.push_str(&format!("/{}", "d".repeat(200)));
        entry(&mut builder, tar::EntryType::Directory, &at, b"");
    }
    let bytes = builder.into_inner().unwrap();
    assert!(
        read::read_archive(
            &mut &bytes[..],
            &dir2,
            1 << 20,
            archive::MAX_ENTRIES,
            &mut |_| true
        )
        .is_ok()
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn the_number_of_entries_is_bounded_directories_and_empty_files_count() {
    let dir = scratch("count");
    let id = "01939d33-1111-7222-8333-444444444444";
    let mut builder = tar::Builder::new(Vec::new());
    for p in [
        "wikis".to_owned(),
        format!("wikis/{}", &id[..2]),
        format!("wikis/{}/{id}", &id[..2]),
    ] {
        entry(&mut builder, tar::EntryType::Directory, &p, b"");
    }
    for n in 0..5 {
        entry(
            &mut builder,
            tar::EntryType::Regular,
            &format!("wikis/{}/{id}/empty{n}", &id[..2]),
            b"",
        );
    }
    let bytes = builder.into_inner().unwrap();
    assert_eq!(
        read::read_archive(&mut &bytes[..], &dir, 1 << 20, 3, &mut |_| true).unwrap_err(),
        Fault::TooMany
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_key_directory_that_would_be_moved_over_is_refused_before_anything_is_written() {
    let root = scratch("keydir");
    let data = root.join("data");
    let secret = root.join("operator.secret");
    std::fs::write(&secret, "a-secret-that-is-long-enough-0123").unwrap();
    let archive = root.join("never.tar");
    std::fs::write(&archive, b"").unwrap();
    for keys in [
        data.join("wikis"),
        data.join(".restoring"),
        data.join("store.sqlite"),
        root.clone(),
        data.clone(),
    ] {
        let settings = Settings {
            key_dir: keys.clone(),
            data_dir: data.clone(),
            secret_file: secret.clone(),
            seed_dir: root.join("seeds"),
            prikk: OsString::from("prikk"),
            dev_unconfined: true,
        };
        let (status, out, err) = restore_file(&settings, &archive);
        assert_eq!(status, 1, "{}: {err}", keys.display());
        assert!(out.is_empty() && err.contains("INKLKUNN_KEY_DIR"), "{err}");
        assert!(!data.exists(), "{}: something was made", keys.display());
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// An authentic archive whose store file was changed by its maker (who holds the secret), as a test of what restore does with a store.
fn with_store(world: &World, archive: &Path, name: &str, change: impl FnOnce(&Path)) -> PathBuf {
    let mut p = parts(world, archive);
    let scratch_file = world.tmp.0.join(format!("{name}.sqlite"));
    std::fs::write(&scratch_file, &p.entry_mut("store.sqlite").3).unwrap();
    change(&scratch_file);
    p.entry_mut("store.sqlite").3 = std::fs::read(&scratch_file).unwrap();
    p.refresh();
    let to = world.tmp.0.join(format!("{name}.tar"));
    p.write_sealed(&to, &authenticator(world));
    to
}

#[test]
fn a_store_in_an_authentic_archive_is_looked_at_before_it_is_trusted() {
    let Some(world) = World::new("untrusted-store", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("store.tar");
    for (name, sql, words) in [
        (
            "trigger",
            "CREATE TRIGGER evil AFTER INSERT ON accounts BEGIN SELECT 1; END",
            "holds a trigger",
        ),
        (
            "view",
            "CREATE VIEW seen AS SELECT id_hash FROM sessions",
            "holds a view",
        ),
        ("table", "CREATE TABLE smuggled (x TEXT)", "holds a table"),
    ] {
        let to = with_store(&world, &archive, name, |db| {
            rusqlite::Connection::open(db)
                .unwrap()
                .execute_batch(sql)
                .unwrap();
        });
        let fresh = world.fresh(name);
        let (status, out, err) = restore_file(&fresh, &to);
        assert_eq!(status, 1, "{name}: {out}{err}");
        assert!(
            err.contains("the backup's store is not sound") && err.contains(words),
            "{name}: {err}"
        );
        as_found(&fresh);
        assert!(!fresh.data_dir.join(DIR).exists());
    }
    // Pages of the file overwritten (SQLite's own check finds it).
    let to = with_store(&world, &archive, "torn", |db| {
        let mut bytes = std::fs::read(db).unwrap();
        let from = bytes.len() / 2;
        for b in bytes.iter_mut().skip(from).take(8192) {
            *b = 0xA5;
        }
        std::fs::write(db, bytes).unwrap();
    });
    let fresh = world.fresh("torn");
    let (status, _, err) = restore_file(&fresh, &to);
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("not sound") || err.contains("could not be read"),
        "{err}"
    );
    as_found(&fresh);
}

#[test]
fn the_room_the_archive_may_fill_leaves_a_margin_of_the_file_system() {
    let Some(world) = World::new("headroom", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("room.tar");
    let total: u64 = parts(&world, &archive)
        .entries
        .iter()
        .map(|e| e.3.len() as u64)
        .sum();
    let attempt = |free: u64, tag: &str| {
        let fresh = world.fresh(tag);
        let run = Run {
            observe: &keep_going,
            free_space: Some(free),
        };
        let args = Args {
            from: Source::File(archive.clone()),
            config: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = execute(
            &args,
            &fresh,
            now(),
            &run,
            &mut std::io::empty(),
            &mut out,
            &mut err,
        );
        (status, String::from_utf8(err).unwrap(), fresh)
    };
    // Exactly the archive's bytes and a megabyte: fits, but not with a margin: refused, and nothing is left.
    let (status, err, fresh) = attempt(total + (1 << 20), "tight");
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("more than the data directory has room for"),
        "{err}"
    );
    as_found(&fresh);
    // With the margin (the greater of a tenth and 64 MiB) it fits.
    let (status, err, _) = attempt(total + (128 << 20), "roomy");
    assert_eq!(status, 0, "{err}");
    let _ = std::fs::Permissions::from_mode(0o700);
}

#[test]
fn a_manifest_that_the_writer_would_not_have_made_is_refused_by_the_same_judge_even_when_its_tag_is_right()
 {
    let Some(world) = World::new("manifest-shape", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("shape.tar");
    let auth = authenticator(&world);
    // The maker holds the secret, so the tag is right; the manifest says a directory has a set-id bit (the header says 0755 and the
    // masked comparison agrees), which is not a manifest this program writes.
    let mut p = parts(&world, &archive);
    p.manifest
        .entries
        .iter_mut()
        .find(|e| e.path == "wikis")
        .unwrap()
        .mode = 0o4755;
    let to = world.tmp.0.join("shape-mode.tar");
    p.write_sealed(&to, &auth);
    let fresh = world.fresh("shape-mode");
    let (status, _, err) = restore_file(&fresh, &to);
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("permission bits") && err.contains("nothing was restored"),
        "{err}"
    );
    as_found(&fresh);
    // A file with no checksum in the manifest.
    let mut p = parts(&world, &archive);
    p.manifest
        .entries
        .iter_mut()
        .find(|e| e.path == "store.sqlite")
        .unwrap()
        .sha256 = None;
    let to = world.tmp.0.join("shape-sha.tar");
    p.write_sealed(&to, &auth);
    let fresh = world.fresh("shape-sha");
    let (status, _, err) = restore_file(&fresh, &to);
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("not described as an entry of its kind is"),
        "{err}"
    );
    as_found(&fresh);
}
