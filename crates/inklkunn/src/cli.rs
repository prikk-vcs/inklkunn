//! The command line: which command, with which settings. `main` only hands it the process's arguments,
//! environment, clock and streams, so everything here is exercised in-process.

use std::ffi::OsString;
use std::io::Write;

use inklkunn_prikk::sandbox::Sandbox;
use inklkunn_prikk::{Admission, MIN_PRIKK_VERSION, PrikkCli};

use crate::config::{self, Settings, WebSettings};
use crate::{account, admin, audit, backup, keys, remove, restore, serve, status};

/// The commit the release workflow built from (`INKLKUNN_COMMIT` at build time), or `unknown`.
const COMMIT: &str = match option_env!("INKLKUNN_COMMIT") {
    Some(c) => c,
    None => "unknown",
};

/// The prikk this host would use and what it says, for `--version`: the version found, or why none is.
fn found_prikk(get_env: &dyn Fn(&str) -> Option<OsString>) -> String {
    let prikk = get_env("INKLKUNN_PRIKK").unwrap_or_else(|| OsString::from("prikk"));
    match PrikkCli::open(
        &prikk,
        Sandbox::Unconfined,
        Admission::new(1 << 30, 64 << 20, std::time::Duration::from_millis(200)),
    ) {
        Ok(cli) => format!("found {}", cli.version()),
        Err(e) => format!("no usable prikk: {e}"),
    }
}

/// What `--version` prints: the build, the floor it needs, and the prikk found here.
pub(crate) fn version_text(get_env: &dyn Fn(&str) -> Option<OsString>) -> String {
    format!(
        "inklkunn {} (commit {COMMIT}; requires prikk >= {MIN_PRIKK_VERSION}, bubblewrap, prlimit; {})",
        env!("CARGO_PKG_VERSION"),
        found_prikk(get_env)
    )
}

/// What the process is attached to besides the two streams a command writes: whether standard output is a terminal (`backup --to -`
/// is refused then) and what standard input is (`restore --from -` reads it).
pub(crate) struct Attached<'a> {
    /// Is standard output a terminal?
    pub(crate) out_is_terminal: bool,
    /// Standard input.
    pub(crate) input: &'a mut dyn std::io::Read,
    /// Standard output, when it is a regular file (`inklkunn backup --to - > backup.tar`).
    pub(crate) stdout_file: Option<crate::backup::StdoutFile>,
}

/// Run the command line and return the exit status: 0, 1 for a refusal or failure, 2 for a command line
/// that was not understood. Attached to nothing: standard output is no terminal and standard input is empty (the tests', and
/// every command that reads neither).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn run(
    args: &[String],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    run_attached(
        args,
        get_env,
        now,
        out,
        err,
        &mut Attached {
            out_is_terminal: false,
            input: &mut std::io::empty(),
            stdout_file: None,
        },
    )
}

/// [`run`], with what the process is attached to.
pub(crate) fn run_attached(
    args: &[String],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
    attached: &mut Attached<'_>,
) -> i32 {
    // Before anything is read or opened: no core dump and no ptrace attach can hold what the process will hold.
    crate::hardening::no_core_dumps(err);
    let (dev_unconfined, args) = match args.split_first() {
        Some((first, rest)) if first == "--dev-unconfined" => (true, rest),
        _ => (false, args),
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version" | "-V"] | [] if !dev_unconfined => {
            let _ = writeln!(out, "{}", version_text(get_env));
            0
        }
        ["serve", rest @ ..] => serve_command(rest, get_env, dev_unconfined, err),
        ["backup", rest @ ..] => backup::command(
            rest,
            get_env,
            dev_unconfined,
            now,
            &backup::Run::production(attached.out_is_terminal)
                .with_stdout_file(attached.stdout_file.take()),
            out,
            err,
        ),
        ["restore", rest @ ..] => restore::command(
            rest,
            get_env,
            dev_unconfined,
            now,
            &restore::Run::production(),
            attached.input,
            out,
            err,
        ),
        ["compact"] => compact_command(get_env, dev_unconfined, now, out, err),
        ["status", rest @ ..] => status::command(rest, get_env, dev_unconfined, now, out, err),
        ["audit", "export"] => audit::export(get_env, out, err),
        ["account", "delete", rest @ ..] => {
            account_delete_command(rest, get_env, dev_unconfined, now, out, err)
        }
        ["account", rest @ ..] => account::run(rest, get_env, now, out, err),
        ["wiki", "keys", ..] => {
            let rest: Vec<String> = args.iter().skip(2).cloned().collect();
            let command = match keys::parse(&rest) {
                Ok(c) => c,
                Err(keys::Usage(why)) => {
                    let _ = writeln!(err, "inklkunn: {why}");
                    return 2;
                }
            };
            let settings = match Settings::load(get_env, dev_unconfined) {
                Ok(s) => s,
                Err(e) => {
                    let _ = writeln!(err, "inklkunn: {e}");
                    return 1;
                }
            };
            // Not over a restore that did not finish (as `serve` and `backup` are not): the directory is not yet a server's.
            if let Err(why) = crate::restore::refuse_unfinished(&settings.data_dir) {
                let _ = writeln!(err, "inklkunn: {why}");
                return 1;
            }
            keys::execute(&command, &settings, now, out, err)
        }
        ["wiki", "remove", rest @ ..] => {
            remove_command(rest, get_env, dev_unconfined, now, attached.input, out, err)
        }
        [
            "wiki",
            "create" | "import-folder" | "import-bundle" | "discard-unfinished" | "export"
            | "recover" | "metrics",
            ..,
        ] => {
            let rest: Vec<String> = args.iter().skip(1).cloned().collect();
            let command = match admin::parse(&rest) {
                Ok(c) => c,
                Err(admin::Usage(why)) => {
                    let _ = writeln!(err, "inklkunn: {why}");
                    return 2;
                }
            };
            // `import-folder --config FILE` reads the file `serve --config FILE` reads, the environment over it, so the
            // import is judged under the limits the server reads under (K57).
            let file = match command.config_file() {
                None => std::collections::HashMap::new(),
                Some(path) => match config::load_file(path) {
                    Ok(f) => f,
                    Err(e) => {
                        let _ = writeln!(err, "inklkunn: {e}");
                        return 1;
                    }
                },
            };
            let get = config::layered(get_env, &file);
            let settings = match Settings::load(&get, dev_unconfined) {
                Ok(s) => s,
                Err(e) => {
                    let _ = writeln!(err, "inklkunn: {e}");
                    return 1;
                }
            };
            if let Err(why) = crate::restore::refuse_unfinished(&settings.data_dir) {
                let _ = writeln!(err, "inklkunn: {why}");
                return 1;
            }
            admin::execute(&command, &settings, &get, now, out, err)
        }
        other => {
            let _ = writeln!(
                err,
                "inklkunn: unknown command `{}`; there are `--version`, `serve`, `backup`, `restore`, `compact`, `status`, `audit export`, `account`, `wiki keys`, `wiki remove`, `wiki create`, `wiki import-folder`, `wiki import-bundle`, `wiki export`, `wiki recover` and `wiki metrics`\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
                other.join(" "),
                SERVE_USAGE,
                backup::USAGE,
                restore::USAGE,
                status::USAGE,
                keys::USAGE,
                remove::USAGE,
                admin::USAGE
            );
            let _ = writeln!(err, "{}", account::USAGE);
            2
        }
    }
}

/// `compact`: the search index merged and the store written again without its free pages (RFC 013 D-10), offline.
fn compact_command(
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let settings = match Settings::load(get_env, dev_unconfined) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "inklkunn: {e}");
            return 1;
        }
    };
    if let Err(why) = crate::restore::refuse_unfinished(&settings.data_dir) {
        let _ = writeln!(err, "inklkunn: {why}");
        return 1;
    }
    remove::compact::command(&settings, now, out, err)
}

/// `wiki remove`: the operator's permanent removal (RFC 013). Like `wiki keys`, never over a restore that did not finish.
fn remove_command(
    rest: &[&str],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    now: i64,
    input: &mut dyn std::io::Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let rest: Vec<String> = rest.iter().map(|s| (*s).to_owned()).collect();
    let command = match remove::parse(&rest) {
        Ok(c) => c,
        Err(remove::Usage(why)) => {
            let _ = writeln!(err, "inklkunn: {why}");
            return 2;
        }
    };
    let settings = match Settings::load(get_env, dev_unconfined) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "inklkunn: {e}");
            return 1;
        }
    };
    if let Err(why) = crate::restore::refuse_unfinished(&settings.data_dir) {
        let _ = writeln!(err, "inklkunn: {why}");
        return 1;
    }
    remove::execute(&command, &settings, now, input, out, err)
}

/// `account delete <account> --plan | --plan-digest <digest>` (RFC 013 D-9): the settings, then the plan or the run.
fn account_delete_command(
    rest: &[&str],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let rest: Vec<String> = rest.iter().map(|s| (*s).to_owned()).collect();
    let command = match remove::delete::parse(&rest) {
        Ok(c) => c,
        Err(remove::delete::Usage(why)) => {
            let _ = writeln!(err, "inklkunn: {why}");
            return 2;
        }
    };
    let settings = match Settings::load(get_env, dev_unconfined) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "inklkunn: {e}");
            return 1;
        }
    };
    if let Err(why) = crate::restore::refuse_unfinished(&settings.data_dir) {
        let _ = writeln!(err, "inklkunn: {why}");
        return 1;
    }
    remove::delete::execute(&command, &settings, now, out, err)
}

const SERVE_USAGE: &str = "usage: inklkunn [--dev-unconfined] serve [--config FILE]";

/// `serve [--config FILE]`: the settings (the file, then the environment over it), the checks, the server.
fn serve_command(
    rest: &[&str],
    get_env: &dyn Fn(&str) -> Option<OsString>,
    dev_unconfined: bool,
    err: &mut dyn Write,
) -> i32 {
    let config_path = match rest {
        [] => None,
        ["--config", path] => Some(*path),
        _ => {
            let _ = writeln!(
                err,
                "inklkunn: serve takes only --config FILE\n{SERVE_USAGE}"
            );
            return 2;
        }
    };
    let fail = |err: &mut dyn Write, why: &dyn std::fmt::Display| {
        let _ = writeln!(err, "inklkunn: {why}");
        1
    };
    let file = match config_path {
        None => std::collections::HashMap::new(),
        Some(path) => match config::load_file(path) {
            Ok(f) => f,
            Err(e) => return fail(err, &e),
        },
    };
    let get = config::layered(get_env, &file);
    let settings = match Settings::load(&get, dev_unconfined) {
        Ok(s) => s,
        Err(e) => return fail(err, &e),
    };
    let web = match WebSettings::load(&get) {
        Ok(w) => w,
        Err(e) => return fail(err, &e),
    };
    if dev_unconfined {
        let _ = writeln!(err, "{}", config::UNCONFINED_BANNER);
    }
    // The process's one right to say who a request is, claimed here and nowhere else (corrections handoff C7).
    let Some(authority) = inklkunn_core::IdentityAuthority::claim() else {
        return fail(err, &"the identity authority was claimed already");
    };
    let prepared = match serve::prepare(&settings, &web, authority) {
        Ok(p) => p,
        Err(e) => return fail(err, &e),
    };
    match serve::run(
        prepared,
        inklkunn_web::serve::Shutdown::on_signal(),
        err,
        |_| {},
    ) {
        Ok(()) => 0,
        Err(e) => fail(err, &e),
    }
}

#[cfg(test)]
mod tests;
