#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::AtomicI64;

use super::*;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn data_dir(tag: &str) -> Dir {
    let p = std::env::temp_dir().join(format!("inklkunn-statusfile-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    Dir(p)
}

fn snapshot(at: i64) -> Snapshot {
    Snapshot {
        format: FORMAT.to_owned(),
        written_at: at,
        pid: 4242,
        counters: Counters {
            admissions: 7,
            refusals: Refusals {
                busy: 2,
                too_large: 1,
            },
            acceptances: 3,
            builder_queue: 1,
            prikk_calls: 40,
        },
        building: vec!["0192f3a0-7b1c-7000-8000-00000000abcd".to_owned()],
    }
}

/// The file is the counters and nothing else, owner-only, and written without leaving its temporary file.
#[test]
fn the_file_is_written_owner_only_through_a_temporary_file_and_read_back() {
    let dir = data_dir("roundtrip");
    write(&dir.0, &snapshot(1_000)).unwrap();
    let mode = std::fs::metadata(dir.0.join(FILE))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(!dir.0.join(TEMPORARY).exists(), "the temporary is moved");
    assert_eq!(read(&dir.0), Ok(Some(snapshot(1_000))));
    // A second write replaces it whole.
    write(&dir.0, &snapshot(1_010)).unwrap();
    assert_eq!(read(&dir.0).unwrap().unwrap().written_at, 1_010);
    // Nothing in it but numbers, the format, the server's process id and a wiki's id.
    let text = std::fs::read_to_string(dir.0.join(FILE)).unwrap();
    for key in [
        "\"admissions\"",
        "\"refusals\"",
        "\"acceptances\"",
        "\"builder_queue\"",
        "\"prikk_calls\"",
    ] {
        assert!(text.contains(key), "{text}");
    }
}

/// A temporary file a killed write left is not trusted and not appended to: the next write replaces it, and the start removes it.
#[test]
fn a_temporary_file_left_by_a_killed_write_is_replaced_and_cleared_at_start() {
    let dir = data_dir("stale-temporary");
    std::fs::write(dir.0.join(TEMPORARY), b"half a fi").unwrap();
    write(&dir.0, &snapshot(5)).unwrap();
    assert_eq!(read(&dir.0).unwrap().unwrap().written_at, 5);
    std::fs::write(dir.0.join(TEMPORARY), b"half a fi").unwrap();
    remove_stale_temporary(&dir.0);
    assert!(!dir.0.join(TEMPORARY).exists());
}

#[test]
fn a_file_that_is_absent_is_none_and_one_that_is_not_a_status_file_is_refused() {
    let dir = data_dir("unreadable");
    assert_eq!(read(&dir.0), Ok(None));
    std::fs::write(dir.0.join(FILE), b"not json").unwrap();
    assert_eq!(read(&dir.0), Err(Unreadable::NotAStatusFile));
    let mut other = snapshot(1);
    other.format = "something-else/9".to_owned();
    std::fs::write(dir.0.join(FILE), serde_json::to_vec(&other).unwrap()).unwrap();
    assert_eq!(read(&dir.0), Err(Unreadable::NotAStatusFile));
    std::fs::write(dir.0.join(FILE), vec![b' '; (MAX_BYTES as usize) + 10]).unwrap();
    assert_eq!(read(&dir.0), Err(Unreadable::TooLarge));
}

/// Older than a minute is stale; a minute is not; a clock that moved back is not older than nothing.
#[test]
fn a_file_older_than_a_minute_is_stale_and_the_boundary_is_the_minute() {
    let s = snapshot(1_000);
    assert_eq!(age(&s, 1_000), Age::Current(0));
    assert_eq!(age(&s, 1_060), Age::Current(60));
    assert_eq!(age(&s, 1_061), Age::Stale(61));
    assert_eq!(age(&s, 9_000), Age::Stale(8_000));
    assert_eq!(age(&s, 900), Age::Current(0));
}

struct Moving(Arc<AtomicU64>);

impl Sources for Moving {
    fn read(&self) -> (Counters, Vec<String>) {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        (
            Counters {
                admissions: n,
                ..Counters::default()
            },
            Vec::new(),
        )
    }
}

static CLOCK: AtomicI64 = AtomicI64::new(100);

fn tick() -> i64 {
    CLOCK.fetch_add(1, Ordering::SeqCst)
}

/// The writer writes at once and then at every beat, and at a clean stop removes the file (a file left behind is a server that was
/// killed, and its age says so).
#[test]
fn the_writer_writes_at_once_and_at_each_beat_and_removes_the_file_when_it_stops() {
    let dir = data_dir("writer");
    // A temporary file left by a killed server is gone as soon as the writer starts.
    std::fs::write(dir.0.join(TEMPORARY), b"half").unwrap();
    let beats = Arc::new(AtomicU64::new(0));
    let writer = Writer::start(
        dir.0.clone(),
        Moving(beats.clone()),
        tick,
        Duration::from_millis(20),
    );
    let started = std::time::Instant::now();
    loop {
        let admissions = read(&dir.0)
            .ok()
            .flatten()
            .map_or(0, |s| s.counters.admissions);
        if admissions >= 3 {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the writer did not beat"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    // The writer is still beating every 20 ms, and every beat creates this very temporary file, writes it and renames it
    // away, so "the file does not exist" is not a thing a running writer promises at any instant (a slow runner can
    // catch the writer between its create and its rename). What cannot race is **whose** file it is: the writer's own
    // temporary is always created fresh, so it never holds the leftover planted above. A temporary that exists now is
    // either empty, partly written or whole JSON from a beat, and never `half`.
    assert_ne!(
        std::fs::read(dir.0.join(TEMPORARY)).ok().as_deref(),
        Some(&b"half"[..]),
        "the leftover of a killed server is gone"
    );
    drop(writer);
    // `drop` joined the writer's thread, so no write is in flight: nothing can create the temporary any more, and the
    // assertion that none is left cannot race.
    assert!(
        !dir.0.join(TEMPORARY).exists(),
        "a clean stop leaves no temporary file"
    );
    assert_eq!(read(&dir.0), Ok(None), "a clean stop removes the file");
}

#[test]
fn the_process_counters_are_prikks_the_acceptances_and_the_queues_length() {
    let before = acceptances();
    count_acceptance();
    count_acceptance();
    let (counters, building) = process_counters(vec!["a".to_owned(), "b".to_owned()]);
    assert!(counters.acceptances >= before + 2);
    assert_eq!(counters.builder_queue, 2);
    assert_eq!(building, ["a", "b"]);
}
