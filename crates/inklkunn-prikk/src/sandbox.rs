//! Confinement of the prikk subprocess (RFC 001 D-4; threat model INV-3, C-4c). The shape is planeter's,
//! whose investigations settled it (planeter RFC 011 D-2, D-5; its IS-37 and I3), with one difference:
//! inklkunn's driver only reads, so **the repository is bound read-only**; the only writable mount is the
//! call's scratch directory, and only for `extract`.
//!
//! - **`bwrap` is the server's direct child.** `--die-with-parent` ties the whole namespace to the server;
//!   the wall-time bound is kept by the server ([`Sandbox::run_mounts`] sends `SIGKILL` at the deadline).
//! - **Spawn and wait happen on one thread.** `--die-with-parent` is `PR_SET_PDEATHSIG` on the parent
//!   *thread*: a child handed to another thread, or spawned from a thread that then exits, is killed while
//!   healthy (planeter's investigation I3). The runner never moves the child.
//! - **The memory ceiling is `prlimit --data=<N> --` in front of the vector**: set before `bwrap` is
//!   exec'd and inherited by everything under it. A call that hits it is reported as a ceiling hit by the
//!   driver, never as a verdict. bwrap, as pid 1 of its namespace, reports an inner death by signal as exit
//!   `128 + n`; the driver reads that shape.
//! - **The environment is cleared** for prikk and for the wrappers. No `HOME`, so no key directory is ever
//!   visible to a read (the signer crate mounts seeds for a write call on its own terms, RFC 002).
//! - **Every mount is canonical.** Mount paths are resolved on the host before they are handed to bwrap,
//!   so a symlink cannot make a scratch or key directory land inside the repository.
//! - **Output is bounded.** The server reads at most the caller's cap from the child; past it the child is
//!   killed and the call reported as exceeding its output bound, never as a truncated value.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The memory-ceiling wrapper (util-linux): a runtime prerequisite.
pub const PRLIMIT: &str = "prlimit";
/// The sandbox binary: a runtime prerequisite.
pub const BWRAP: &str = "bwrap";
/// How long after stdout closes the runner waits for the exit before treating the call as hung.
const EXIT_GRACE: Duration = Duration::from_secs(2);

/// The variable prikk 0.59.0 reads for how long a writer waits for a lock whose holder appears to be running (a whole
/// number of seconds from 0 to 300; the default is five). Named here once: [`Mounts::without_lock_wait`] sets it to `0`.
pub const LOCK_WAIT_VARIABLE: &str = "PRIKK_LOCK_WAIT_SECONDS";

/// Per-call limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallLimits {
    /// `RLIMIT_DATA` for the call, in bytes; `None` = no ceiling.
    pub data_ceiling: Option<u64>,
    /// The most bytes of stdout the server keeps; past it the child is killed.
    pub max_output: u64,
}

impl Default for CallLimits {
    fn default() -> Self {
        CallLimits {
            data_ceiling: None,
            max_output: 64 << 20,
        }
    }
}

/// What a bounded run produced.
#[derive(Debug)]
pub struct Run {
    /// The child's exit status (a deadline kill shows the `SIGKILL` status; see `timed_out`).
    pub status: ExitStatus,
    /// Captured stdout (empty after a kill).
    pub stdout: Vec<u8>,
    /// Captured stderr (empty after a kill).
    pub stderr: Vec<u8>,
    /// The wall-time bound fired.
    pub timed_out: bool,
    /// The output bound fired.
    pub output_exceeded: bool,
}

impl Run {
    /// Did the process die of its memory ceiling (`RLIMIT_DATA`)? Only meaningful for a run that had one.
    ///
    /// How a process dies under `RLIMIT_DATA` depends on where the first refused allocation lands: Rust's
    /// allocator aborts ("memory allocation of … failed", SIGABRT, 134); the dynamic loader exits 127 with
    /// "Cannot allocate memory", "cannot allocate TLS", "cannot map zero-fill pages" or, when it is a library's
    /// segment that cannot be mapped, "failed to map segment from shared object" (it names whichever library
    /// came first: on Debian and Ubuntu bwrap's own `libpcre2-8`, CI run 44077152844); glibc's early TLS setup
    /// can fault (SIGSEGV) before any message, which is what GitHub's runners showed and what bwrap reports as
    /// exit 139 (a death by signal inside the sandbox is exit 128 + n); bwrap itself, short of memory while
    /// setting the namespace up, says only "Out of memory" and exits 1 (ledger PK-9). prikk itself never dies
    /// by a signal and the server's own kill is `timed_out`, so under a ceiling *any* death by signal is read
    /// as the ceiling.
    ///
    /// The loader rule is a list of its memory sentences, not "any exit 127 under a ceiling": a loader that
    /// cannot *find* a library (`cannot open shared object file`, the IS-19 shape) fails the same way with no
    /// ceiling involved, and reading that as the ceiling would send an operator to raise a limit when the
    /// host's libraries are what is missing. Measured here on glibc under ceilings from 16 KiB to 2 MiB
    /// (bwrap, curl, git, python): the loader's only memory sentences were "cannot map zero-fill pages" and
    /// "failed to map segment from shared object".
    ///
    /// This is the one classifier: the read driver and the signer's write verbs both use it.
    pub fn died_of_ceiling(&self) -> bool {
        use std::os::unix::process::ExitStatusExt;
        let stderr = String::from_utf8_lossy(&self.stderr);
        let stderr = stderr.trim();
        let by_signal =
            self.status.signal().is_some() || matches!(self.status.code(), Some(129..=192));
        let alloc_failed = stderr.contains("memory allocation of") && stderr.contains("failed");
        let loader_failed = self.status.code() == Some(127)
            && (stderr.contains("Cannot allocate memory")
                || stderr.contains("cannot allocate")
                || stderr.contains("cannot map")
                || stderr.contains("failed to map segment"));
        let sandbox_oom = self.status.code() == Some(1) && stderr.starts_with("Out of memory");
        by_signal || alloc_failed || loader_failed || sandbox_oom
    }
}

/// How the prikk subprocess is confined.
#[derive(Debug, Clone)]
pub enum Sandbox {
    /// Bubblewrap: the production default.
    Bwrap(BwrapConfig),
    /// **Development and tests only:** prikk runs directly, with a cleared environment. A hosting binary
    /// must refuse this policy unless started with an explicit development flag (RFC 003's handoff T1).
    Unconfined,
}

impl Default for Sandbox {
    fn default() -> Self {
        Sandbox::Bwrap(BwrapConfig::default())
    }
}

/// Tunables for bubblewrap.
#[derive(Debug, Clone)]
pub struct BwrapConfig {
    /// The `bwrap` binary.
    pub bwrap: OsString,
    /// The `prlimit` binary.
    pub prlimit: OsString,
}

impl Default for BwrapConfig {
    fn default() -> Self {
        BwrapConfig {
            bwrap: OsString::from(BWRAP),
            prlimit: OsString::from(PRLIMIT),
        }
    }
}

/// Why a mount set was refused before anything ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MountError {
    /// A path is not absolute or contains `.` or `..` components.
    InvalidPath(PathBuf),
    /// A path does not exist or could not be resolved on the host.
    Unresolvable(PathBuf, String),
    /// Two mounts overlap once resolved (one is inside the other, or they are the same place).
    Overlap(PathBuf, PathBuf),
}

impl std::fmt::Display for MountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MountError::InvalidPath(p) => write!(
                f,
                "a sandbox mount must be an absolute path without `.` or `..` (got {})",
                p.display()
            ),
            MountError::Unresolvable(p, e) => {
                write!(
                    f,
                    "a sandbox mount could not be resolved: {} ({e})",
                    p.display()
                )
            }
            MountError::Overlap(a, b) => write!(
                f,
                "sandbox mounts must not overlap ({} and {})",
                a.display(),
                b.display()
            ),
        }
    }
}

impl std::error::Error for MountError {}

fn check_shape(p: &Path) -> Result<(), MountError> {
    if !p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir | std::path::Component::CurDir
            )
        })
    {
        return Err(MountError::InvalidPath(p.to_path_buf()));
    }
    Ok(())
}

fn canonical(p: &Path) -> Result<PathBuf, MountError> {
    check_shape(p)?;
    p.canonicalize()
        .map_err(|e| MountError::Unresolvable(p.to_path_buf(), e.to_string()))
}

/// What a call may see and touch. Built only through the constructors: [`Mounts::read`] for the driver,
/// [`Mounts::write`] and [`Mounts::dir_writable`] for the signer. Nothing else is ever mounted, and the
/// boundary gate keeps the two writable constructors out of every crate but the signer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mounts {
    repo: PathBuf,
    repo_writable: bool,
    scratch: Option<PathBuf>,
    key_dir: Option<PathBuf>,
    env: Vec<(String, String)>,
}

impl Mounts {
    /// A read: the repository read-only, an optional scratch directory read-write (`extract`).
    pub fn read(repo: &Path, scratch: Option<&Path>) -> Self {
        Mounts {
            repo: repo.to_path_buf(),
            repo_writable: false,
            scratch: scratch.map(Path::to_path_buf),
            key_dir: None,
            env: Vec::new(),
        }
    }

    /// A write: the repository writable, a key directory read-only when the verb signs (`None` for a verb that
    /// needs no seed), variables for prikk (`PRIKK_*_SEED_FILE`, `PRIKK_*_KEY_ID`: paths and ids, never a seed).
    pub fn write(repo: &Path, key_dir: Option<&Path>, env: Vec<(String, String)>) -> Self {
        Mounts {
            repo: repo.to_path_buf(),
            repo_writable: true,
            scratch: None,
            key_dir: key_dir.map(Path::to_path_buf),
            env,
        }
    }

    /// The signer's **keyless writable mode** (handoff 003 T7, IS-8): the repository writable, **no key
    /// directory and no seed variable**, and one output directory, read-write and disjoint from the repository,
    /// for the file `archive export` writes. For nothing but the two operations of `Maintenance`.
    pub fn write_keyless_with_output(repo: &Path, output_dir: &Path) -> Self {
        Mounts {
            repo: repo.to_path_buf(),
            repo_writable: true,
            scratch: Some(output_dir.to_path_buf()),
            key_dir: None,
            env: Vec::new(),
        }
    }

    /// One directory, writable, as the working directory and the only mount (key generation, which needs
    /// no repository).
    pub fn dir_writable(dir: &Path) -> Self {
        Mounts {
            repo: dir.to_path_buf(),
            repo_writable: true,
            scratch: None,
            key_dir: None,
            env: Vec::new(),
        }
    }

    /// The same mounts, with the one variable that tells prikk 0.59.0 and later **not to wait** for a lock or a
    /// publication whose holder appears to be running ([`LOCK_WAIT_VARIABLE`] set to `0`: the old timing, a refusal at
    /// once; maintenance M69 (c)). The signer's calls all run under inklkunn's write lease, which already serializes
    /// inklkunn's writers, so a lock that is held then belongs to a dead or foreign holder, which recovery decides:
    /// waiting would only delay that answer by five seconds each time. Older prikk ignore the variable. This is the one
    /// variable that can be added to mounts after the constructors, and it can only be this one, set to this value.
    #[must_use]
    pub fn without_lock_wait(mut self) -> Self {
        self.env.retain(|(name, _)| name != LOCK_WAIT_VARIABLE);
        self.env
            .push((LOCK_WAIT_VARIABLE.to_owned(), "0".to_owned()));
        self
    }

    /// The working directory of the call (the repository, or the one directory).
    pub fn repo(&self) -> &Path {
        &self.repo
    }

    /// Is the working directory bound writable?
    pub fn is_writable(&self) -> bool {
        self.repo_writable
    }

    /// The environment variables set inside the sandbox.
    pub fn env(&self) -> &[(String, String)] {
        &self.env
    }

    /// Resolve every mount on the host and check the set: absolute, no `.`/`..`, existing, and no two of
    /// the repository, the scratch and the key directory overlapping once resolved. Returns the canonical
    /// set, which is what runs.
    pub fn validate(&self) -> Result<Mounts, MountError> {
        let repo = canonical(&self.repo)?;
        let scratch = self.scratch.as_deref().map(canonical).transpose()?;
        let key_dir = self.key_dir.as_deref().map(canonical).transpose()?;
        let mut seen: Vec<&Path> = vec![repo.as_path()];
        for p in [scratch.as_deref(), key_dir.as_deref()]
            .into_iter()
            .flatten()
        {
            for other in &seen {
                if p.starts_with(other) || other.starts_with(p) {
                    return Err(MountError::Overlap(p.to_path_buf(), other.to_path_buf()));
                }
            }
            seen.push(p);
        }
        Ok(Mounts {
            repo,
            repo_writable: self.repo_writable,
            scratch,
            key_dir,
            env: self.env.clone(),
        })
    }
}

impl Sandbox {
    /// The [`Command`] for `prikk_binary <args>` over `mounts` (already validated), with `limits` applied in
    /// front of the whole vector. The environment of every process in the vector is cleared.
    pub(crate) fn command_mounts(
        &self,
        prikk_binary: &OsStr,
        mounts: &Mounts,
        args: &[&str],
        limits: CallLimits,
    ) -> Command {
        let (inner, prlimit) = match self {
            Sandbox::Unconfined => {
                // The environment is cleared, so a bare name must be resolved here, not by the shell's PATH.
                let mut c = Command::new(resolve_binary(prikk_binary));
                c.current_dir(&mounts.repo).args(args);
                c.env_clear().env("PATH", "/usr/bin:/bin");
                for (k, v) in &mounts.env {
                    c.env(k, v);
                }
                (c, OsString::from(PRLIMIT))
            }
            Sandbox::Bwrap(cfg) => (cfg.command(prikk_binary, mounts, args), cfg.prlimit.clone()),
        };
        match limits.data_ceiling {
            None => inner,
            Some(bytes) => with_data_ceiling(inner, &prlimit, bytes),
        }
    }

    /// Run one call to completion over `mounts`: validate and resolve the mounts, spawn, collect stdout and
    /// stderr up to `limits.max_output`, and enforce `deadline` in the server (`SIGKILL`, `timed_out: true`).
    /// Spawn and wait both happen on the calling thread; see the module docs. **Blocks** the caller for up
    /// to the deadline plus a short grace.
    pub fn run_mounts(
        &self,
        prikk_binary: &OsStr,
        mounts: &Mounts,
        args: &[&str],
        limits: CallLimits,
        deadline: Option<Duration>,
    ) -> std::io::Result<Run> {
        let mounts = mounts
            .validate()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        // Counted for the status file (RFC 012 D-8): one per prikk process this server starts, read or write.
        crate::counters::called();
        run_bounded(
            self.command_mounts(prikk_binary, &mounts, args, limits),
            deadline,
            limits.max_output,
        )
    }

    /// Is this the confined policy?
    pub fn is_confined(&self) -> bool {
        matches!(self, Sandbox::Bwrap(_))
    }
}

impl BwrapConfig {
    fn command(&self, prikk_binary: &OsStr, mounts: &Mounts, args: &[&str]) -> Command {
        self.command_in(Path::new("/"), prikk_binary, mounts, args)
    }

    /// [`BwrapConfig::command`] over the root `root` (the real root, `/`, in production; a test plants one, so that the layout is
    /// the one [`root_layout`] reads from it).
    fn command_in(
        &self,
        root: &Path,
        prikk_binary: &OsStr,
        mounts: &Mounts,
        args: &[&str],
    ) -> Command {
        let prikk = bind_target(&resolve_binary(prikk_binary));
        let repo = mounts.repo.as_path();
        let mut c = Command::new(&self.bwrap);
        c.env_clear().env("PATH", "/usr/bin:/bin");
        // A read-only view of the system, laid out as the host's own root is (see [`root_layout`]).
        c.args(root_layout(root));
        // The prikk binary itself, wherever it lives: the file it leads to, as a link is no mount point.
        c.arg("--ro-bind").arg(&prikk).arg(&prikk);
        c.arg("--proc").arg("/proc");
        c.arg("--dev").arg("/dev");
        // The repository: read-only for every verb of this driver (STO-5); writable only for the signer.
        c.arg(if mounts.repo_writable {
            "--bind"
        } else {
            "--ro-bind"
        })
        .arg(repo)
        .arg(repo);
        // The scratch directory, read-write, only when the call has one (`extract`).
        if let Some(s) = &mounts.scratch {
            c.arg("--bind").arg(s).arg(s);
        }
        // The key directory, read-only, only for the signer's write calls.
        if let Some(k) = &mounts.key_dir {
            c.arg("--ro-bind").arg(k).arg(k);
        }
        c.arg("--chdir").arg(repo);
        c.arg("--unshare-all");
        c.arg("--die-with-parent");
        c.arg("--new-session");
        c.arg("--clearenv");
        c.arg("--setenv").arg("PATH").arg("/usr/bin");
        for (k, v) in &mounts.env {
            c.arg("--setenv").arg(k).arg(v);
        }
        c.arg("--").arg(&prikk).args(args);
        c
    }
}

/// What a reader thread reports when it stops reading.
enum ReadEnd {
    Eof,
    Exceeded,
}

/// The child, killed and reaped if the runner leaves while it is still armed.
struct Reap {
    child: Child,
    armed: bool,
}

impl Drop for Reap {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// A short, unconfined probe (`prikk --version` at open): bounded in time and output.
pub(crate) fn run_probe(cmd: Command, deadline: Duration) -> std::io::Result<Run> {
    run_bounded(cmd, Some(deadline), 64 << 10)
}

/// Spawn `cmd`, collect its output up to `max_output`, kill it at `deadline` or when the output bound is
/// passed. Spawn and wait on this thread (module docs).
fn run_bounded(cmd: Command, deadline: Option<Duration>, max_output: u64) -> std::io::Result<Run> {
    run_bounded_with_input(cmd, None, deadline, max_output)
}

/// Run an already-built command (its sandbox, mounts and cleared environment are the caller's) with the
/// driver's bounds: `input` (if any) is written to its standard input and closed, stdout and stderr are
/// kept up to `max_output` each, and the child is killed at `deadline` or when stdout passes the bound.
/// Spawn and wait happen on the calling thread (module docs). This is how `inklkunn-fetch` runs its
/// confined `curl` without a second copy of the runner; `input` must be small (it is written before the
/// exit is awaited, and a child that exits without reading it is not an error here).
pub fn run_command(
    cmd: Command,
    input: Option<&[u8]>,
    deadline: Option<Duration>,
    max_output: u64,
) -> std::io::Result<Run> {
    run_bounded_with_input(cmd, input, deadline, max_output)
}

fn run_bounded_with_input(
    mut cmd: Command,
    input: Option<&[u8]>,
    deadline: Option<Duration>,
    max_output: u64,
) -> std::io::Result<Run> {
    cmd.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut guard = Reap {
        child: cmd.spawn()?,
        armed: true,
    };
    let started = Instant::now();
    let (Some(out), Some(err)) = (guard.child.stdout.take(), guard.child.stderr.take()) else {
        return Err(std::io::Error::other(
            "stdout and stderr were requested as pipes",
        ));
    };
    let (end_tx, end_rx) = mpsc::channel::<ReadEnd>();
    let out_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut limited = out.take(max_output.saturating_add(1));
        let _ = limited.read_to_end(&mut buf);
        let end = if u64::try_from(buf.len()).unwrap_or(u64::MAX) > max_output {
            ReadEnd::Exceeded
        } else {
            ReadEnd::Eof
        };
        let _ = end_tx.send(end);
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut limited = err.take(max_output.saturating_add(1));
        let _ = limited.read_to_end(&mut buf);
        buf
    });
    // The input goes in after the readers are running, so a child that answers before it has read all of
    // it cannot stall on a full pipe; a closed pipe (the child is already gone) is the exit's to report.
    if let (Some(bytes), Some(mut stdin)) = (input, guard.child.stdin.take()) {
        use std::io::Write;
        let _ = stdin.write_all(bytes);
    }
    // 1. Wait for stdout to end (or the deadline, or the output bound).
    let end = match deadline {
        None => end_rx.recv().ok(),
        Some(d) => match end_rx.recv_timeout(d) {
            Ok(end) => Some(end),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => Some(ReadEnd::Eof),
        },
    };
    match end {
        Some(ReadEnd::Eof) => {
            // 2. The exit normally follows at once; wait for it up to the deadline plus a short grace.
            let limit = deadline.map(|d| d + EXIT_GRACE);
            let mut pause = Duration::from_micros(50);
            loop {
                if let Some(status) = guard.child.try_wait()? {
                    guard.armed = false;
                    let stdout = out_reader.join().unwrap_or_default();
                    let stderr = err_reader.join().unwrap_or_default();
                    return Ok(Run {
                        status,
                        stdout,
                        stderr,
                        timed_out: false,
                        output_exceeded: false,
                    });
                }
                if limit.is_some_and(|l| started.elapsed() >= l) {
                    break;
                }
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(5));
            }
            Ok(killed(&mut guard, true, false))
        }
        Some(ReadEnd::Exceeded) => Ok(killed(&mut guard, false, true)),
        None => Ok(killed(&mut guard, true, false)),
    }
}

/// SIGKILL the direct child (`--die-with-parent` takes the namespace with it) and reap it. The reader
/// threads finish by themselves when the pipes close; nothing waits on them.
fn killed(guard: &mut Reap, timed_out: bool, output_exceeded: bool) -> Run {
    let _ = guard.child.kill();
    let status = guard.child.wait().unwrap_or_else(|_| {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(9)
    });
    guard.armed = false;
    Run {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
        timed_out,
        output_exceeded,
    }
}

/// `prlimit --data=<bytes> -- <inner>`: `inner` with a data-segment ceiling set in front of it, before it is
/// exec'd and inherited by everything under it. `prlimit` passes its environment through, so it gets exactly the
/// inner command's (cleared) one, and the working directory is kept. **One copy for every vector that runs under
/// a ceiling**: the driver's here, and the fetcher's `curl` (handoff 002's F3).
pub fn with_data_ceiling(inner: Command, prlimit: &OsStr, bytes: u64) -> Command {
    let mut c = Command::new(prlimit);
    c.arg(format!("--data={bytes}"))
        .arg("--")
        .arg(inner.get_program())
        .args(inner.get_args());
    if let Some(dir) = inner.get_current_dir() {
        c.current_dir(dir);
    }
    c.env_clear();
    for (k, v) in inner.get_envs() {
        if let Some(v) = v {
            c.env(k, v);
        }
    }
    c
}

/// `<binary> --version` runs: the check for `prlimit` at start.
pub fn probe_prlimit(binary: &OsStr) -> Result<(), String> {
    match Command::new(binary)
        .arg("--version")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(st) if st.success() => Ok(()),
        Ok(st) => Err(format!(
            "`{} --version` exited with {st}",
            binary.to_string_lossy()
        )),
        Err(e) => Err(format!("`{}` could not run: {e}", binary.to_string_lossy())),
    }
}

/// The entries of the root directory that a dynamically linked program finds its loader and libraries through, in the
/// order they are laid out.
const ROOT_ENTRIES: [&str; 5] = ["bin", "sbin", "lib", "lib64", "lib32"];

/// The bubblewrap arguments that lay out the sandbox's root from the host's own, **the one place every bubblewrap use
/// takes its layout from** (the probe, prikk's sandbox, `curl`'s vector; IS-19). `/usr` is bound read-only; then, for
/// each of `/bin`, `/sbin`, `/lib`, `/lib64` and `/lib32`, the host's own entry under `root` (the real root, `/`, in
/// production; a planted one in a test) is read: a symbolic link is recreated with **its own target** (so a host whose
/// `/lib64` is `usr/lib64` gets that, and one whose is `usr/lib` gets that), a real directory is bound read-only, and
/// an entry that is absent (or neither) is left out. Nothing here assumes one distribution's layout: the loader a
/// binary names, such as `/lib64/ld-linux-x86-64.so.2`, is found where the host finds it.
pub fn root_layout(root: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["--ro-bind".into(), root.join("usr").into(), "/usr".into()];
    for name in ROOT_ENTRIES {
        let host = root.join(name);
        let inside = Path::new("/").join(name);
        let Ok(meta) = std::fs::symlink_metadata(&host) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            if let Ok(target) = std::fs::read_link(&host) {
                args.extend(["--symlink".into(), target.into(), inside.into()]);
            }
        } else if meta.is_dir() {
            args.extend(["--ro-bind".into(), host.into(), inside.into()]);
        }
    }
    args
}

/// The most characters of bubblewrap's own words a probe's reason carries.
const MAX_REASON: usize = 200;

/// Is `c` a format character (Unicode general category Cf, Unicode 16.0): a zero-width space or joiner, a direction
/// mark or override, a soft hyphen, a word joiner, a byte-order mark, a tag? None of them is seen, and each can make a
/// line read as another or split a word so that a search for it fails. **The set for text that is shown as one line
/// and must not hide a secret:** [`probe_bwrap`]'s reason here, and `inklkunn-fetch`'s scrub of `curl`'s standard
/// error (that crate depends on this one, so it reuses the set). The standard library has no general-category
/// table, so the set is written out; a test holds it to the 170 code points of the category.
///
/// **This set is wider than the signer's `is_direction_or_format`, on purpose.** That one is what the knowledge files
/// *refuse* to hold (twelve direction characters), and it must not be widened to Cf: Cf holds the zero-width
/// non-joiner and joiner (U+200C, U+200D), which Persian and Indic text and emoji sequences need, the soft hyphen, the
/// Arabic number signs and the tag characters, and refusing them would refuse legitimate knowledge text. Here nothing is
/// refused: the characters are dropped **for display only**, from a line shown to a person and from what is compared
/// with a secret, where the text is somebody else's and not kept.
pub fn is_format_character(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

/// The first line of a program's standard error that says anything, for an error text: control characters, the line
/// separators U+2028 and U+2029 and format characters dropped, white space trimmed, at most [`MAX_REASON`]
/// characters. Only the first line: the rest of a tool's output is not a reason and may be long.
fn first_line_of(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    text.lines()
        .map(|l| {
            let kept: String = l
                .chars()
                .filter(|c| {
                    !(c.is_control()
                        || matches!(c, '\u{2028}' | '\u{2029}')
                        || is_format_character(*c))
                })
                .collect();
            kept.trim().to_owned()
        })
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .chars()
        .take(MAX_REASON)
        .collect()
}

/// A minimal confined `true` runs: the check for `bwrap` (and for user namespaces being permitted) at start. When it
/// does not, the error carries bubblewrap's own reason, the first line of its standard error (cleaned, at most 200
/// characters), or its exit status when it said nothing, so a refusal and a test's skip line say *why*. **Every error
/// begins `bubblewrap cannot confine a process here`**, a `bwrap` that is not there included (the fragment CI's with-prikk
/// run fails on, so a missing bubblewrap is never a silent skip).
pub fn probe_bwrap(binary: &OsStr) -> Result<(), String> {
    probe_bwrap_in(Path::new("/"), binary)
}

/// [`probe_bwrap`] over the root `root` (the real root, `/`, in production; a test plants one and a stand-in `bwrap` that
/// records what it was given, so that the layout is the one [`root_layout`] reads from it).
fn probe_bwrap_in(root: &Path, binary: &OsStr) -> Result<(), String> {
    match Command::new(binary)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args(root_layout(root))
        .args(["--proc", "/proc", "--dev", "/dev"])
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--",
            "/usr/bin/true",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            let reason = first_line_of(&o.stderr);
            let name = binary.to_string_lossy();
            Err(if reason.is_empty() {
                format!(
                    "bubblewrap cannot confine a process here (`{name}`): it exited with {} and said nothing",
                    o.status
                )
            } else {
                format!("bubblewrap cannot confine a process here (`{name}`): {reason}")
            })
        }
        // A `bwrap` that cannot even be started cannot confine either: the line says so in the same words, so that every
        // test's skip line for it carries the fragment CI's with-prikk run fails on (dropping bubblewrap from the
        // runner's packages must be a red run, not a silent skip).
        Err(e) => Err(format!(
            "bubblewrap cannot confine a process here (`{}` could not run: {e})",
            binary.to_string_lossy()
        )),
    }
}

/// The file a bubblewrap bind of a program must name: `binary` with every link resolved (the path itself when it cannot
/// be resolved, so the program's own error is the one that is reported). bubblewrap follows the source of a bind, but
/// not its destination: `--ro-bind <link> <link>` is refused (`Can't mount on symlink destination`) wherever the link
/// lies inside a tree that is already mounted, such as `/usr/bin/prikk -> /etc/alternatives/prikk` or
/// `/usr/local/bin/prikk -> /opt/prikk/bin/prikk` under the sandbox's `/usr`, and `/etc` is not in any sandbox. The
/// resolved file is bound at its own path and run there. Used for prikk's binary here and `curl` in the fetch crate's
/// vector; the CA bundle's path is resolved the same way.
pub fn bind_target(binary: &Path) -> PathBuf {
    binary
        .canonicalize()
        .unwrap_or_else(|_| binary.to_path_buf())
}

/// Resolve a binary to an absolute path: a bare name through `PATH` (bwrap must bind it), a relative path
/// against the current directory; absolute paths pass through.
pub fn resolve_binary(binary: &OsStr) -> PathBuf {
    let p = Path::new(binary);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    if p.components().count() > 1 {
        return std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(binary);
            if candidate.is_file() {
                return std::path::absolute(&candidate).unwrap_or(candidate);
            }
        }
    }
    p.to_path_buf()
}

#[cfg(test)]
mod tests;
