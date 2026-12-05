//! Helpers the integration tests share: a scratch directory, stand-in scripts, a request.
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use inklkunn_fetch::{CurlError, CurlFetcher, CurlRequest, FetchTarget};

pub const SECRET_AUTH: &str = "Basic c2VjcmV0LWNsaWVudC1pZDpzZWNyZXQtY2xpZW50LXNlY3JldA==";
pub const SECRET_FORM: &str =
    "grant_type=authorization_code&code=SECRETCODE&code_verifier=SECRETVERIFIER";
pub const SECRET_PIECES: &[&str] = &[
    "c2VjcmV0LWNsaWVudC1pZDpzZWNyZXQtY2xpZW50LXNlY3JldA==",
    "SECRETCODE",
    "SECRETVERIFIER",
    "authorization_code",
];

/// The line a script that is to be **settled** carries first (after its `#!`): run with `INKLKUNN_SETTLE` set, it ends at once
/// and does nothing else.
pub const SETTLED: &str = "[ -n \"$INKLKUNN_SETTLE\" ] && exit 0\n";

/// **Wait until `script` can be executed** (M0-20). A test writes a script and the code under test runs it a moment later,
/// while other test threads start processes. A process started by *fork* holds a copy of every descriptor of its parent until it
/// execs, so a script whose descriptor was open for writing at that moment is, for the kernel, still being written, and
/// executing it fails with *text file busy* (`ETXTBSY`), which the code under test reports as a program that cannot be started
/// (or, where a test ignores the error, as a program that never ran: the args of the recording `prlimit` empty). The writer has
/// closed its descriptor, so every copy is released at the child's exec, and **an execution that succeeds proves that none is left,
/// and none can come after**. A script that is not busy is run once, with `INKLKUNN_SETTLE` set, and ends at its first line.
pub fn settle(script: &std::path::Path) {
    for _ in 0..5000 {
        let busy = std::process::Command::new(script)
            .env("INKLKUNN_SETTLE", "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_err_and(|e| e.raw_os_error() == Some(26));
        if !busy {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("{} stayed busy for five seconds", script.display());
}

/// A scratch directory under the system temporary directory, removed on drop.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new(tag: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("inklkunn-fetch-{}-{n}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("scratch dir");
        Dir(p)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    /// An executable script `name` in this directory. Its first lines record the arguments
    /// (`<name>.argv`) and the standard input (`<name>.stdin`) into this directory; `body` follows.
    pub fn script(&self, name: &str, body: &str) -> PathBuf {
        let rec = self.0.display();
        let text = format!(
            "#!/bin/sh\n{SETTLED}printf '%s\\n' \"$@\" > '{rec}/{name}.argv'\ncat > '{rec}/{name}.stdin'\n{body}\n"
        );
        self.raw_script(name, &text, 0o755)
    }

    /// A file with exactly `text` and mode `mode`. **A script that begins with [`SETTLED`] is settled** before it is
    /// returned ([`settle`]): the test that runs it cannot meet *text file busy*.
    pub fn raw_script(&self, name: &str, text: &str, mode: u32) -> PathBuf {
        let p = self.path(name);
        std::fs::write(&p, text).expect("write script");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).expect("chmod");
        if text.starts_with("#!/bin/sh\n") && text.contains(SETTLED) {
            settle(&p);
        }
        p
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A request to `host` (which the guard would have pinned to `ip`), with the secrets set or not.
pub fn request(host: &str, port: u16, ip: &str, with_secrets: bool) -> CurlRequest {
    let url = if port == 443 {
        format!("https://{host}/token")
    } else {
        format!("https://{host}:{port}/token")
    };
    CurlRequest {
        target: FetchTarget {
            url,
            host: host.to_owned(),
            port,
            addrs: vec![ip.parse().unwrap()],
        },
        form: with_secrets.then(|| SECRET_FORM.to_owned()),
        authorization: with_secrets.then(|| SECRET_AUTH.to_owned()),
    }
}

/// `fetch`, retrying while the kernel says the script we just wrote is still open for writing in a
/// concurrently forked child (`ETXTBSY`), which parallel tests that write scripts can provoke.
pub fn fetch(f: &CurlFetcher, r: &CurlRequest) -> Result<Vec<u8>, CurlError> {
    for _ in 0..50 {
        match f.fetch(r) {
            Err(CurlError::Spawn(e)) if e.contains("busy") => {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            other => return other,
        }
    }
    f.fetch(r)
}

/// Nothing secret appears in the error's text or `Debug`.
pub fn assert_no_secret(e: &CurlError) {
    let shown = format!("{e} || {e:?} || {e:#?}");
    for piece in SECRET_PIECES {
        assert!(!shown.contains(piece), "secret fragment {piece} in {shown}");
    }
}
