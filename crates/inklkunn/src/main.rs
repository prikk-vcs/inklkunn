#![forbid(unsafe_code)]
//! The `inklkunn` binary. What exists in this release: `--version`, which names the build's commit and the
//! prikk floor it was built for and the prikk it finds, so an operator can tell what they run; `wiki keys`, a
//! wiki's keys over time (RFC 002 D-8); `wiki create`, `wiki import-folder` and `wiki export`, the acts that
//! bring a wiki into being, fill it and copy it out (RFC 003 D-11, D-12); and `serve`, which checks everything,
//! removes the creations that were killed, refreshes prikk's checkpoint records and serves (RFC 003; its pages
//! arrive task by task).

mod account;
mod admin;
mod audit;
// The backup and the restore of a server's whole state (RFC 012 D-1 – D-4).
mod backup;
mod cli;
mod config;
// The checks behind `/-/health` and the one question about key records (RFC 012 D-5, D-6).
mod health;
mod keys;
// What the process does about itself before anything else (no core dumps; the sign-in handoff's A1).
mod hardening;
// Outbound HTTPS for OpenID Connect (handoff 002 C8): the provider `serve` builds when one is configured.
mod outbound;
// Permanent removal of what moderation hid, and account deletion (RFC 013).
mod remove;
mod restore;
mod serve;
// `inklkunn status` and the status file the running server writes (RFC 012 D-6, D-8).
mod status;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input = std::io::stdin().lock();
    let status = cli::run_attached(
        &args,
        &|name| std::env::var_os(name),
        inklkunn_store::record::now_secs(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
        &mut cli::Attached {
            out_is_terminal: std::io::IsTerminal::is_terminal(&std::io::stdout()),
            input: &mut input,
            stdout_file: stdout_file(),
        },
    );
    std::process::exit(status);
}

/// Standard output, when it is a regular file: a handle on the open file (a duplicate of descriptor 1) and where `/proc` says it is.
fn stdout_file() -> Option<backup::StdoutFile> {
    use std::os::fd::AsFd;
    let owned = std::io::stdout().as_fd().try_clone_to_owned().ok()?;
    let file = std::fs::File::from(owned);
    file.metadata().ok()?.is_file().then(|| backup::StdoutFile {
        path: std::fs::read_link("/proc/self/fd/1").ok(),
        file,
    })
}
