#![allow(clippy::expect_used, clippy::unwrap_used)]
//! `--to -` into a reader that stalls (a slow pipe, a network, an encryptor that waits): the backup holds no lease while it streams,
//! so a write of the server's succeeds with the pipe blocked, and the archive that comes out when the reader goes on is whole.

use std::io::Write;
use std::sync::{Condvar, Mutex};

use super::*;

/// A standard output that blocks on its first write until it is let go, and keeps what it is given afterwards.
struct Stalled<'a> {
    state: &'a (Mutex<State>, Condvar),
    kept: Vec<u8>,
}

/// Lets the pipe go when the test ends, however it ends: a failed assertion must not leave the backup blocked and the scope waiting.
struct LetGo<'a>(&'a (Mutex<State>, Condvar));

impl Drop for LetGo<'_> {
    fn drop(&mut self) {
        let (lock, changed) = self.0;
        lock.lock().unwrap_or_else(|e| e.into_inner()).released = true;
        changed.notify_all();
    }
}

#[derive(Default)]
struct State {
    blocked: bool,
    released: bool,
}

impl Write for Stalled<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let (lock, changed) = self.state;
        let mut state = lock.lock().unwrap();
        if !state.released {
            state.blocked = true;
            changed.notify_all();
            while !state.released {
                state = changed.wait(state).unwrap();
            }
        }
        self.kept.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_reader_that_stalls_holds_no_lease_and_the_archive_is_whole_when_it_goes_on() {
    let Some(world) = World::new("stalled", &["alpha", "beta"]) else {
        return;
    };
    let state = (Mutex::new(State::default()), Condvar::new());
    let (status, kept, err) = std::thread::scope(|scope| {
        let backup = scope.spawn(|| {
            let mut out = Stalled {
                state: &state,
                kept: Vec::new(),
            };
            let mut err = Vec::new();
            let run = Run::production(false);
            let args = Args {
                to: Destination::Stdout,
                config: None,
            };
            let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
            (status, out.kept, String::from_utf8(err).unwrap())
        });
        // Wait until the pipe is blocked: the archive is being written, nothing before it is left to do.
        let _let_go = LetGo(&state);
        let (lock, changed) = &state;
        let mut guard = lock.lock().unwrap();
        let waited = Instant::now();
        while !guard.blocked {
            let (next, _) = changed
                .wait_timeout(guard, Duration::from_millis(100))
                .unwrap();
            guard = next;
            assert!(
                waited.elapsed() < Duration::from_secs(120),
                "the backup never reached the pipe"
            );
        }
        drop(guard);
        // With the pipe blocked: a write of the server's takes each wiki's lease at once, and the staging directory is still there
        // (the archive is written from it) while no wiki is held for it.
        for id in ids(&world) {
            assert_eq!(
                server_write(&world, &id),
                Ok(()),
                "a lease is held while the archive streams"
            );
        }
        assert_eq!(
            staging_directories(&world).len(),
            1,
            "the archive is written from staging"
        );
        lock.lock().unwrap().released = true;
        changed.notify_all();
        backup.join().unwrap()
    });
    assert_eq!(status, 0, "{err}");
    // Whole: written to a file and read back as an archive of this server's, it has every entry, and the staging is gone.
    let path = world.tmp.0.join("stalled.tar");
    std::fs::write(&path, &kept).unwrap();
    let manifest = manifest_of(&path);
    assert_eq!(manifest.wikis.len(), 2);
    assert!(staging_directories(&world).is_empty());
    assert_eq!(err.matches(WARNING).count(), 1);
}
