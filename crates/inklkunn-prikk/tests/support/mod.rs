//! What the integration tests of this crate share: a stand-in prikk that is written executable and **settled** (M0-22).
#![allow(dead_code, clippy::expect_used)]

/// Write `script` (a shell script: its first line is the `#!`) to `path`, **executable and settled** (M0-20, M0-22). A test
/// writes a stand-in and the code under test runs it a moment later, while other test threads start processes. A process
/// started by fork holds a copy of every descriptor of its parent until it execs, so a stand-in whose descriptor was open for
/// writing at that moment is, for the kernel, still being written, and executing it fails with *text file busy* (`ETXTBSY`),
/// which the code under test reports as a program that cannot be started. The writer has closed its descriptor, so every copy is
/// released at the child's exec: **an execution that succeeds proves that none is left, and none can come after**. The line
/// this puts after the `#!` ends the script at once when `INKLKUNN_SETTLE` is set, and that is the one run made here.
pub fn write_stand_in(path: &std::path::Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let (shebang, rest) = script.split_once('\n').unwrap_or((script, ""));
    std::fs::write(
        path,
        format!("{shebang}\n[ -n \"$INKLKUNN_SETTLE\" ] && exit 0\n{rest}"),
    )
    .expect("write stand-in");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    for _ in 0..5000 {
        let busy = std::process::Command::new(path)
            .env("INKLKUNN_SETTLE", "1")
            .stdin(std::process::Stdio::null())
            .status()
            .is_err_and(|e| e.raw_os_error() == Some(26));
        if !busy {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("{} stayed busy for five seconds", path.display());
}
