//! For tests only (the `test-knobs` feature, never enabled by a product crate; the boundary gate fails if one does): the one place a
//! test writes a stand-in program (a shell script that plays `prikk`, a wrapper, a spy) and makes it ready to run (maintenance M0-23).
#![allow(clippy::expect_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// What a script carries first, after its `#!` line, that ends it at once when [`SETTLE_VARIABLE`] is set.
const SETTLED_LINE: &str = "[ -n \"$INKLKUNN_SETTLE\" ] && exit 0\n";
/// The variable the one settling run sets; a script that is run for any other reason never sees it.
pub const SETTLE_VARIABLE: &str = "INKLKUNN_SETTLE";

/// Write `script` (a shell script: its first line is the `#!`) to `path`, **executable and settled** (M0-20, M0-22, M0-23).
///
/// A test writes a stand-in and the code under test runs it a moment later, while other test threads start processes. A process
/// started by fork holds a copy of every descriptor of its parent until it execs, so a stand-in whose descriptor was open for writing
/// at that moment is, for the kernel, still being written, and executing it fails with *text file busy* (`ETXTBSY`), which the code
/// under test reports as a program that cannot be started. The writer has closed its descriptor, so every copy is released at the
/// child's exec: **an execution that succeeds proves that none is left, and none can come after**. The line this puts after the `#!`
/// ends the script at once when `INKLKUNN_SETTLE` is set, and that is the one run made here; the script's own first effect comes after it.
///
/// # Panics
/// When the file cannot be written, or stays busy for five seconds.
pub fn write_stand_in(path: &Path, script: &str) {
    let (shebang, rest) = script.split_once('\n').unwrap_or((script, ""));
    std::fs::write(path, format!("{shebang}\n{SETTLED_LINE}{rest}")).expect("write stand-in");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    for _ in 0..5000 {
        let busy = Command::new(path)
            .env(SETTLE_VARIABLE, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err_and(|e| e.raw_os_error() == Some(26));
        if !busy {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("{} stayed busy for five seconds", path.display());
}
