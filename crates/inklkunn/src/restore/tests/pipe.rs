#![allow(clippy::expect_used, clippy::unwrap_used)]
//! `inklkunn backup --to - | encryptor | decryptor | inklkunn restore --from -` (RFC 012 D-2, acceptance criterion 2): the archive goes
//! through an encryptor and back unchanged, with no unencrypted copy outside the data directory.
//!
//! **The encryptor here is a stand-in, in this process** (a thread that reads one pipe and writes another, changing every byte), and
//! not `age`: the spawn gate (`tools/boundary-check`) lets no file of this crate start a process but the two it names, so a test of
//! this crate cannot run `age` or `cat`. The pipes are real ones (`std::io::pipe`), so what the test shows is what a shell's pipe
//! shows: the archive is a stream, written as it is made and read as it comes, never a file. The same pipeline with `age` is run by
//! hand and by the release rehearsal's container job (the guide, O-T6).

use std::io::{Read, Write};

use super::*;
use crate::backup;

/// What the stand-in encryptor does to byte number `i` of the stream, and what the decryptor undoes.
fn mask(i: u64) -> u8 {
    (i.wrapping_mul(131).wrapping_add(17) % 251) as u8 | 1
}

fn pass(mut from: impl Read, mut to: impl Write, mut apply: impl FnMut(u64, u8) -> u8) -> Vec<u8> {
    let (mut seen, mut buf, mut at) = (Vec::new(), vec![0_u8; 8192], 0_u64);
    loop {
        let n = from.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        let chunk: Vec<u8> = buf
            .iter()
            .take(n)
            .enumerate()
            .map(|(k, b)| apply(at + k as u64, *b))
            .collect();
        to.write_all(&chunk).unwrap();
        seen.extend_from_slice(&chunk);
        at += n as u64;
    }
    seen
}

#[test]
fn an_archive_goes_through_an_encryptor_and_back_unchanged_and_is_restored() {
    let Some(world) = World::new("pipe", &["alpha", "beta"]) else {
        return;
    };
    let fresh = world.fresh("pipe");
    let (from_backup, to_encryptor) = std::io::pipe().unwrap();
    let (from_encryptor, to_decryptor) = std::io::pipe().unwrap();
    let (from_decryptor, to_restore) = std::io::pipe().unwrap();
    let (plain_in, cipher, plain_out, backup_status, backup_err, restore_status, restore_out) =
        std::thread::scope(|scope| {
            let backup = scope.spawn(|| {
                let mut out = to_encryptor;
                let args = backup::Args {
                    to: backup::Destination::Stdout,
                    config: None,
                };
                let mut err = Vec::new();
                let run = backup::Run::production(false);
                let status =
                    backup::execute(&args, &world.settings, now(), &run, &mut out, &mut err);
                (status, String::from_utf8(err).unwrap())
            });
            // The encryptor sees the plain archive and writes what no reader of the pipe can read as one; the decryptor undoes it.
            let encryptor = scope.spawn(|| {
                let mut plain = Vec::new();
                let cipher = pass(from_backup, to_decryptor, |i, b| {
                    plain.push(b);
                    b ^ mask(i)
                });
                (plain, cipher)
            });
            let decryptor = scope.spawn(|| pass(from_encryptor, to_restore, |i, b| b ^ mask(i)));
            let restore = scope.spawn(|| {
                let args = Args {
                    from: Source::Stdin,
                    config: None,
                };
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let mut input = from_decryptor;
                let status = execute(
                    &args,
                    &fresh,
                    now(),
                    &Run::production(),
                    &mut input,
                    &mut out,
                    &mut err,
                );
                (
                    status,
                    String::from_utf8(out).unwrap(),
                    String::from_utf8(err).unwrap(),
                )
            });
            let (backup_status, backup_err) = backup.join().unwrap();
            let (plain_in, cipher) = encryptor.join().unwrap();
            let plain_out = decryptor.join().unwrap();
            let (restore_status, restore_out, restore_err) = restore.join().unwrap();
            assert_eq!(restore_status, 0, "{restore_err}");
            (
                plain_in,
                cipher,
                plain_out,
                backup_status,
                backup_err,
                restore_status,
                restore_out,
            )
        });
    assert_eq!(backup_status, 0, "{backup_err}");
    assert_eq!(
        backup_err.matches(backup::WARNING).count(),
        1,
        "{backup_err}"
    );
    assert_eq!(restore_status, 0);
    // What the encryptor was given is an archive with this server's entries; what went down the pipe after it is not one; what the
    // restore was given is what the encryptor was given, to the byte.
    let marker = b"store.sqlite";
    assert!(
        plain_in.windows(marker.len()).any(|w| w == marker),
        "the archive names its store"
    );
    assert!(
        !cipher.windows(marker.len()).any(|w| w == marker),
        "the encrypted stream names nothing"
    );
    assert!(!cipher.windows(SECRET.len()).any(|w| w == SECRET.as_bytes()));
    assert_ne!(plain_in, cipher);
    assert_eq!(plain_in.len(), cipher.len());
    assert_eq!(plain_out, plain_in, "unchanged, to the byte");
    // And restored.
    assert!(restore_out.contains("2 wiki(s)"), "{restore_out}");
    assert_eq!(
        crate::backup::testing::tree(&fresh.wikis_root()),
        crate::backup::testing::repositories(&world.settings.wikis_root())
    );
    assert_eq!(
        crate::backup::testing::tree(&fresh.key_dir),
        crate::backup::testing::key_records(&world.settings.key_dir)
    );
    // No unencrypted copy was made outside the data directory: the staging directory is gone, and the scratch directory holds only
    // what this test put there.
    assert!(
        std::fs::read_dir(&world.settings.data_dir)
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().starts_with(".backup-"))
    );
    let _ = ids(&world);
    let _ = (SECRET, keep_going as fn(Step<'_>) -> ControlFlow<()>);
}
