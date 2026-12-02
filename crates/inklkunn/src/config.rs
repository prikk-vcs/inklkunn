//! What the operator sets, from the environment and, for `serve`, a file. Every refusal names the setting
//! and says what is wanted, so a misconfigured start never has to be guessed at.
//!
//! | Variable | Meaning | Default |
//! |---|---|---|
//! | `INKLKUNN_DATA_DIR` | holds `store.sqlite` and `wikis/` (absolute). **It must be on a filesystem where `flock` works between the processes that share it** (a local filesystem, or a bind mount of one): the key store, the per-wiki write lock, and the scratch extracts of the read path, the import and the export are all held by it. A network filesystem (NFS, SMB, anything mounted with `local_lock`) is **unsupported** for it: there `flock` may be per process or local to one host, and nothing here detects that | **required** |
//! | `INKLKUNN_SECRET_FILE` | the file with the operator's secret that opens every wiki's keys (absolute, 16 to 1024 bytes) | **required** |
//! | `INKLKUNN_KEY_DIR` | the sealed key records (mode 0700) | `<data dir>/keys` |
//! | `INKLKUNN_SEED_DIR` | a directory on a tmpfs where a signing call's keys live for that call | `/dev/shm/inklkunn` |
//! | `INKLKUNN_PRIKK` | the prikk binary | `prikk` (found on `PATH`) |
//! | `INKLKUNN_BIND` | (`serve`) where to listen | `127.0.0.1:8080` |
//! | `INKLKUNN_APP_ORIGIN` | (`serve`) the origin pages and the API are served from, e.g. `https://wiki.example` | **required** |
//! | `INKLKUNN_CONTENT_ORIGIN` | (`serve`) the origin wiki-authored bytes are served from, a different host when reachable | **required** |
//! | `INKLKUNN_ADMISSION_BUDGET_MIB` | (`serve`) the memory the prikk calls share | `1024` |
//! | `INKLKUNN_ADMISSION_WAIT_MS` | (`serve`) how long a read waits for budget before it is told the service is busy | `2000` |
//! | `INKLKUNN_TIP_TTL_SECS` | (`serve`) how long a view's newest state is held before prikk is asked again; a change made a moment ago may take this long to show on a page | `5` |
//! | `INKLKUNN_INDEX_MAX_MIB` | (`serve`, and `wiki import-folder`: from the environment, or from `--config FILE`) the largest wiki, in MiB of everything it holds (attachments too), the title index is built from; a larger one is "could not be read now" until this is raised. **The build extracts the whole wiki into `<data dir>/wikis/…/scratch` for a moment, so the data directory needs that much free disk.** | `4096` |
//! | `INKLKUNN_INDEX_MAX_FILES` | (`serve`, and `wiki import-folder`: from the environment, or from `--config FILE`) the most files the title index is built from | `200000` |
//! | `INKLKUNN_PAGE_MAX_KIB` | (`serve`, and `wiki import-folder`: from the environment, or from `--config FILE`) the largest page source read, in KiB | `1024` |
//! | `INKLKUNN_IMPORT_MAX_REVISIONS` | (`wiki import-bundle`: from the environment, or from `--config FILE`) the most revisions of a bundle that are replayed, one block each (RFC 007 D-2). A bundle with more is refused at the plan, with its count and the cap; `--no-history` imports its pages as they are, in one change. **The default is set from the measured cost of replaying a history (500 blocks: 270 s; about nine minutes for 1,000), and moves only on a measurement** | `1000` |
//! | `INKLKUNN_IMPORT_MAX_HISTORY_MIB` | (`wiki import-bundle`: from the environment, or from `--config FILE`) the most MiB of `history/` a bundle may hold (RFC 007 D-5; threat model C-5e). A bundle with more is refused, and `--no-history` is the way on | `256` |
//! | `INKLKUNN_FILE_MAX_BYTES` | (`serve`) the largest attachment the content origin serves, in bytes (RFC 011 D-2); a larger file answers *This file is too large to be served.* (`413`) and none of it is read. **The setting can lower the limit and cannot raise it** (its maximum is its default). **The server holds a file's bytes in memory while it answers, and the file route may hold at most a quarter of `INKLKUNN_ADMISSION_BUDGET_MIB` at once** (beyond it a request is told the server is busy, and no page read is) | `536870912` (512 MiB, the most one change can carry) |
//! | `INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS` | (`serve`) `knowledge.review_after` (RFC 005 part 2 D-10): how many days after a person last reviewed a source it is listed on the health list *Sources to review*; a source marked unavailable, or never reviewed, is listed whatever this says. The wiki fetches nothing: a person looks at a source and says so in a proposal | `1096` (three years) |
//! | `INKLKUNN_GOVERNANCE_ENTRY_MAX` | (`serve`) the platform constitution's first limit (RFC 006 D-3): the highest `entry` rung a wiki's policy may give every signed-in account without a grant: `none`, `observer`, `questioner` or `contributor`. A policy above it is refused when it is accepted; if the operator lowers it later, a wiki above it is read as if it were at the limit, and its policy page says so | `contributor` |
//! | `INKLKUNN_GOVERNANCE_LIMIT_DAYS` | (`serve`) the platform constitution's second limit (RFC 006 D-3): the longest a temporary protection or restriction may last, in days (1 to 3650) | `90` |
//! | `INKLKUNN_APPEAL_PER_PERSON_PER_DAY` | (`serve`) the first limit on appeals (RFC 006 D-9, RFC 004 D-11): the most appeals one person may file in one wiki in a rolling day (1 to 100). The refusal names the limit (`appeals-per-day-per-principal`) and says when the next one fits | `3` |
//! | `INKLKUNN_APPEAL_OPEN_PER_PERSON` | (`serve`) the most appeals one person may hold open (waiting for a decision) in one wiki at once (1 to 50), so that a few accounts cannot fill the wiki's open appeals. The refusal names the limit (`open-appeals-per-person`) and says it clears when one of that person's own appeals is decided | `5` |
//! | `INKLKUNN_APPEAL_OPEN_PER_WIKI` | (`serve`) the second limit on appeals: the most appeals one wiki may hold open at once, whoever filed them, so that they cannot flood the rung that decides them (1 to 200). The refusal names the limit (`open-appeals-per-wiki`) and says it clears when an open appeal is decided | `50` |
//! | `INKLKUNN_JOIN` | (`serve`) who may make an account without an invitation: `off` (accounts come only from invitations), `provider` (a first sign-in through the configured OpenID Connect provider makes one; **a public provider makes this open registration**) or `anyone` (also a local account with a password) | `off` |
//! | `INKLKUNN_OIDC_ISSUER` | (`serve`) the OpenID Connect provider's issuer, an `https` address exactly as the provider publishes it (its discovery document is at `<issuer>/.well-known/openid-configuration`); switches provider sign-in on. Needs `curl`, the system CA bundle, `prlimit` and bubblewrap on the host | none (no provider) |
//! | `INKLKUNN_OIDC_CLIENT_ID` | (`serve`) the client id registered at the provider; required with the issuer | none |
//! | `INKLKUNN_OIDC_CLIENT_SECRET_FILE` | (`serve`) the file with the client secret (absolute; read once at start, trailing line breaks dropped, never printed); none for a public client (the PKCE proof alone) | none |
//! | `INKLKUNN_OIDC_SCOPES` | (`serve`) the scopes to ask besides `openid`, which is always asked; separated by spaces or commas. Only the provider's `iss` and `sub` are ever read, so the default asks for nothing more | `openid` only |
//! | `INKLKUNN_TRUSTED_PROXIES` | (`serve`) the reverse proxies whose `X-Forwarded-For` is believed: comma-separated addresses (or networks) **of the proxies themselves, never a network clients are in** (a client inside it would choose its own address): `127.0.0.1`; none by default | none |
//!
//! `serve --config FILE` (and `wiki import-folder … --config FILE`, so that an import is judged under the limits the server
//! reads under) reads the same names from a file, one `NAME=value` per line (`#` comments); the
//! environment wins over the file, and a name that is not a setting is refused with its line number.
//!
//! prikk is confined with bubblewrap unless the command line starts with `--dev-unconfined`, which is for
//! development and tests, prints a banner, and is a flag rather than a variable so that it cannot be left
//! set in a service's environment by accident.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use inklkunn_auth::JoinPolicy;
use inklkunn_core::appeal::{
    AppealLimits, OPEN_PER_PERSON_DEFAULT, OPEN_PER_PERSON_MAX, OPEN_PER_WIKI_DEFAULT,
    OPEN_PER_WIKI_MAX, PER_DAY_DEFAULT, PER_DAY_MAX,
};
use inklkunn_core::governance::{
    Entry, LIMIT_DAYS_MAX, LIMIT_DAYS_MIN, PlatformLimits, defaults as governance_defaults,
};
use inklkunn_core::read::ReadConfig;
use inklkunn_prikk::sandbox::{BwrapConfig, Sandbox, probe_bwrap};

/// A setting that cannot be used, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// The operator's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// `INKLKUNN_DATA_DIR`.
    pub data_dir: PathBuf,
    /// `INKLKUNN_KEY_DIR`.
    pub key_dir: PathBuf,
    /// `INKLKUNN_SECRET_FILE`.
    pub secret_file: PathBuf,
    /// `INKLKUNN_SEED_DIR`.
    pub seed_dir: PathBuf,
    /// `INKLKUNN_PRIKK`.
    pub prikk: OsString,
    /// Started with `--dev-unconfined`.
    pub dev_unconfined: bool,
}

/// A setting that must be an absolute, UTF-8 path.
pub(crate) fn absolute_setting(name: &str, value: &OsStr) -> Result<PathBuf, ConfigError> {
    let path = PathBuf::from(value);
    if value.is_empty() || !path.is_absolute() {
        return Err(ConfigError(format!(
            "{name} must be an absolute path (it is `{}`)",
            path.display()
        )));
    }
    if path.to_str().is_none() {
        return Err(ConfigError(format!("{name} must be a UTF-8 path")));
    }
    Ok(path)
}

impl Settings {
    /// Read the settings through `get` (the process environment in the binary, a map in a test).
    pub fn load(
        get: impl Fn(&str) -> Option<OsString>,
        dev_unconfined: bool,
    ) -> Result<Self, ConfigError> {
        let required = |name: &str| {
            get(name)
                .ok_or_else(|| ConfigError(format!("{name} is not set; it is required")))
                .and_then(|v| absolute_setting(name, &v))
        };
        let data_dir = required("INKLKUNN_DATA_DIR")?;
        let secret_file = required("INKLKUNN_SECRET_FILE")?;
        let key_dir = match get("INKLKUNN_KEY_DIR") {
            Some(v) => absolute_setting("INKLKUNN_KEY_DIR", &v)?,
            None => data_dir.join("keys"),
        };
        let seed_dir = match get("INKLKUNN_SEED_DIR") {
            Some(v) => absolute_setting("INKLKUNN_SEED_DIR", &v)?,
            None => PathBuf::from("/dev/shm/inklkunn"),
        };
        let prikk = match get("INKLKUNN_PRIKK") {
            Some(v) if v.is_empty() => {
                return Err(ConfigError("INKLKUNN_PRIKK is set but empty".to_owned()));
            }
            Some(v) => v,
            None => OsString::from("prikk"),
        };
        Ok(Settings {
            data_dir,
            key_dir,
            secret_file,
            seed_dir,
            prikk,
            dev_unconfined,
        })
    }

    /// `<data dir>/store.sqlite`.
    pub fn store_path(&self) -> PathBuf {
        self.data_dir.join("store.sqlite")
    }

    /// `<data dir>/wikis`: the root layout's root.
    pub fn wikis_root(&self) -> PathBuf {
        self.data_dir.join("wikis")
    }

    /// How prikk is confined. Bubblewrap unless `--dev-unconfined`, and bubblewrap must work here: a host
    /// that cannot make the confinement refuses to run prikk at all rather than run it unconfined.
    pub fn sandbox(&self) -> Result<Sandbox, ConfigError> {
        self.sandbox_probed(&probe_bwrap)
    }

    /// [`Settings::sandbox`], with the question "can this `bwrap` confine a process here?" put to `probe` instead of
    /// to the host: the production answer is [`probe_bwrap`], a test's is whatever it wants to show (so the refusal
    /// of a host that cannot confine is shown on every host, and no test depends on what the runner allows). Under
    /// `--dev-unconfined` the probe is not asked.
    pub fn sandbox_probed(
        &self,
        probe: &dyn Fn(&OsStr) -> Result<(), String>,
    ) -> Result<Sandbox, ConfigError> {
        if self.dev_unconfined {
            return Ok(Sandbox::Unconfined);
        }
        let bwrap = BwrapConfig::default();
        probe(&bwrap.bwrap).map_err(|why| {
            // bubblewrap's own `execvp <program>: No such file or directory` is not a refusal of namespaces: it ran, made
            // them, and found no program to start, so the advice is about the host's loader and libraries.
            let advice = if loader_not_found(&why) {
                "the host's dynamic loader and libraries are not where the sandbox looks for them (SECURITY.md, \
                 \"What a host needs for confinement\": #what-a-host-needs-for-confinement)"
            } else {
                "install bubblewrap and allow user namespaces"
            };
            // The probe's own reason already says `bubblewrap cannot confine a process here (…)`: say it once.
            let said = if why.contains("bubblewrap cannot confine") {
                why
            } else {
                format!("bubblewrap cannot confine prikk here ({why})")
            };
            ConfigError(format!(
                "{said}; {advice}, \
                 or, for development only, start with --dev-unconfined"
            ))
        })?;
        Ok(Sandbox::Bwrap(bwrap))
    }
}

/// Is this reason bubblewrap's own `execvp <program>: No such file or directory`: the sandbox was made and the program it
/// starts, or the loader that program names, was not in it (IS-19)?
fn loader_not_found(why: &str) -> bool {
    why.contains("execvp") && why.contains("No such file or directory")
}

/// The settings `serve` adds: where it listens and what its two origins are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSettings {
    /// `INKLKUNN_BIND`, default `127.0.0.1:8080`.
    pub bind: String,
    /// `INKLKUNN_APP_ORIGIN`, required.
    pub app_origin: String,
    /// `INKLKUNN_CONTENT_ORIGIN`, required.
    pub content_origin: String,
    /// `INKLKUNN_ADMISSION_BUDGET_MIB`: the memory budget the prikk calls share, default 1024.
    pub admission_budget_mib: u64,
    /// `INKLKUNN_ADMISSION_WAIT_MS`: how long a read waits for budget before it is told the service is busy,
    /// default 2000.
    pub admission_wait_ms: u64,
    /// What the read service holds and reads.
    pub read: ReadSettings,
    /// `INKLKUNN_TRUSTED_PROXIES`: networks of reverse proxies, as written (validated at start).
    pub trusted_proxies: Vec<String>,
    /// `INKLKUNN_JOIN`: who may make an account without an invitation. **Off unless the operator says
    /// otherwise.**
    pub join: JoinPolicy,
    /// `INKLKUNN_OIDC_*`: the OpenID Connect provider, if the operator configured one.
    pub oidc: Option<OidcSettings>,
    /// `INKLKUNN_GOVERNANCE_ENTRY_MAX` and `INKLKUNN_GOVERNANCE_LIMIT_DAYS`: what the operator allows any wiki's rules
    /// (RFC 006 D-3). A value outside what the settings allow is a start-up error.
    pub governance: PlatformLimits,
    /// `INKLKUNN_APPEAL_PER_PERSON_PER_DAY`, `INKLKUNN_APPEAL_OPEN_PER_PERSON` and `INKLKUNN_APPEAL_OPEN_PER_WIKI`: the limits on
    /// appeals (RFC 006 D-9). A value
    /// outside the range is a start-up error.
    pub appeals: AppealLimits,
}

/// The OpenID Connect provider the operator configured (`INKLKUNN_OIDC_*`). All or nothing: the issuer and the
/// client id come together, and the secret file and the scopes mean nothing without them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OidcSettings {
    /// `INKLKUNN_OIDC_ISSUER`: an `https` address, no query or fragment.
    pub issuer: String,
    /// `INKLKUNN_OIDC_CLIENT_ID`.
    pub client_id: String,
    /// `INKLKUNN_OIDC_CLIENT_SECRET_FILE`: where the client secret is read from at start (never the secret
    /// itself: a setting is printed, logged and put in a process listing; a file is a file).
    pub client_secret_file: Option<PathBuf>,
    /// `INKLKUNN_OIDC_SCOPES`: besides `openid`.
    pub scopes: Vec<String>,
}

/// Is `s` a scope token (RFC 6749 section 3.3): one or more of `%x21 / %x23-5B / %x5D-7E`?
fn is_scope_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b == 0x21 || (0x23..=0x5B).contains(&b) || (0x5D..=0x7E).contains(&b))
}

impl OidcSettings {
    /// Read the provider settings through `get`: `None` when no `INKLKUNN_OIDC_*` is set.
    fn load(get: &dyn Fn(&str) -> Option<OsString>) -> Result<Option<Self>, ConfigError> {
        const ISSUER: &str = "INKLKUNN_OIDC_ISSUER";
        const CLIENT: &str = "INKLKUNN_OIDC_CLIENT_ID";
        const SECRET: &str = "INKLKUNN_OIDC_CLIENT_SECRET_FILE";
        const SCOPES: &str = "INKLKUNN_OIDC_SCOPES";
        let text = |name: &str| -> Result<Option<String>, ConfigError> {
            get(name)
                .map(|v| {
                    v.into_string()
                        .map_err(|_| ConfigError(format!("{name} must be UTF-8 text")))
                })
                .transpose()
        };
        let (issuer, client_id) = (text(ISSUER)?, text(CLIENT)?);
        let (secret, scopes) = (get(SECRET), text(SCOPES)?);
        let (Some(issuer), Some(client_id)) = (issuer, client_id) else {
            // Half a provider is a mistake to name, not a provider to switch on or off silently.
            let present = [
                (ISSUER, get(ISSUER).is_some()),
                (CLIENT, get(CLIENT).is_some()),
                (SECRET, secret.is_some()),
                (SCOPES, scopes.is_some()),
            ];
            return match present.iter().find(|(_, set)| *set) {
                None => Ok(None),
                Some((name, _)) => Err(ConfigError(format!(
                    "{name} is set, but a provider needs both {ISSUER} and {CLIENT}"
                ))),
            };
        };
        let issuer = issuer.trim().to_owned();
        let bad_issuer = issuer
            .strip_prefix("https://")
            .is_none_or(|rest| rest.is_empty() || rest.starts_with('/'))
            || issuer.len() > 512
            || issuer.chars().any(|c| c.is_control() || c.is_whitespace())
            || issuer.contains(['?', '#']);
        if bad_issuer {
            return Err(ConfigError(format!(
                "{ISSUER} must be an https address with no query or fragment, like https://accounts.example.org (it is `{issuer}`)"
            )));
        }
        let client_id = client_id.trim().to_owned();
        if client_id.is_empty() || client_id.len() > 256 || client_id.chars().any(char::is_control)
        {
            return Err(ConfigError(format!(
                "{CLIENT} must be the client id the provider gave, one line of up to 256 characters"
            )));
        }
        let client_secret_file = secret.map(|v| absolute_setting(SECRET, &v)).transpose()?;
        let scopes: Vec<String> = scopes
            .unwrap_or_default()
            .split([' ', ','])
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect();
        if scopes.len() > 16 || scopes.iter().any(|t| !is_scope_token(t)) {
            return Err(ConfigError(format!(
                "{SCOPES} must be up to 16 scopes separated by spaces or commas, like `profile groups`"
            )));
        }
        Ok(Some(OidcSettings {
            issuer,
            client_id,
            client_secret_file,
            scopes,
        }))
    }
}

/// The read service's settings (RFC 003 D-2; handoff 003 T4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadSettings {
    /// `INKLKUNN_TIP_TTL_SECS`, default 5.
    pub tip_ttl_secs: u64,
    /// `INKLKUNN_INDEX_MAX_MIB`, default 4096.
    pub index_max_mib: u64,
    /// `INKLKUNN_INDEX_MAX_FILES`, default 200,000.
    pub index_max_files: u64,
    /// `INKLKUNN_PAGE_MAX_KIB`, default 1024.
    pub page_max_kib: u64,
    /// `INKLKUNN_FILE_MAX_BYTES`, default the most one change can carry (512 MiB).
    pub file_max_bytes: u64,
    /// `INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS`, default 1096 (`knowledge.review_after`, three years).
    pub knowledge_review_after_days: u64,
}

impl Default for ReadSettings {
    fn default() -> Self {
        ReadSettings {
            tip_ttl_secs: 5,
            index_max_mib: 4096,
            index_max_files: 200_000,
            page_max_kib: 1024,
            file_max_bytes: ReadConfig::default().file_max_bytes,
            knowledge_review_after_days: 1096,
        }
    }
}

/// A setting that is UTF-8 text, when it is set.
fn text_setting(
    get: &dyn Fn(&str) -> Option<OsString>,
    name: &str,
) -> Result<Option<String>, ConfigError> {
    get(name)
        .map(|v| {
            v.into_string()
                .map_err(|_| ConfigError(format!("{name} must be UTF-8 text")))
        })
        .transpose()
}

/// A setting that is a whole number from `min` to `max`, `default` when it is not set.
fn number_setting(
    get: &dyn Fn(&str) -> Option<OsString>,
    name: &str,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, ConfigError> {
    match text_setting(get, name)? {
        None => Ok(default),
        Some(t) => t
            .parse::<u64>()
            .ok()
            .filter(|n| (min..=max).contains(n))
            .ok_or_else(|| {
                ConfigError(format!(
                    "{name} must be a whole number from {min} to {max} (it is `{t}`)"
                ))
            }),
    }
}

impl ReadSettings {
    /// Read the read service's settings through `get`: the one reading of them, for `serve` and for the commands that
    /// build a read service of their own (`wiki import-folder` judges with the operator's limits, not the defaults).
    pub fn load(get: &dyn Fn(&str) -> Option<OsString>) -> Result<Self, ConfigError> {
        let number = |name: &str, default: u64, min: u64, max: u64| {
            number_setting(get, name, default, min, max)
        };
        Ok(ReadSettings {
            tip_ttl_secs: number("INKLKUNN_TIP_TTL_SECS", 5, 0, 3600)?,
            index_max_mib: number("INKLKUNN_INDEX_MAX_MIB", 4096, 1, 1_048_576)?,
            index_max_files: number("INKLKUNN_INDEX_MAX_FILES", 200_000, 1, 100_000_000)?,
            page_max_kib: number("INKLKUNN_PAGE_MAX_KIB", 1024, 1, 1_048_576)?,
            file_max_bytes: number(
                "INKLKUNN_FILE_MAX_BYTES",
                ReadConfig::default().file_max_bytes,
                1,
                ReadConfig::default().file_max_bytes,
            )?,
            knowledge_review_after_days: number(
                "INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS",
                1096,
                1,
                36_500,
            )?,
        })
    }

    /// The limits a read service holds and reads under.
    pub fn read_config(&self) -> ReadConfig {
        ReadConfig {
            tip_ttl: Duration::from_secs(self.tip_ttl_secs),
            page_max_bytes: self.page_max_kib << 10,
            index_max_bytes: self.index_max_mib << 20,
            index_max_files: self.index_max_files,
            file_max_bytes: self.file_max_bytes,
        }
    }
}

/// The bundle import's two caps (RFC 007 D-2, D-5; threat model C-5e).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportSettings {
    /// `INKLKUNN_IMPORT_MAX_REVISIONS`, default 1,000.
    pub max_revisions: u64,
    /// `INKLKUNN_IMPORT_MAX_HISTORY_MIB`, default 256.
    pub max_history_mib: u64,
}

impl ImportSettings {
    /// Read the bundle import's settings through `get`.
    pub fn load(get: &dyn Fn(&str) -> Option<OsString>) -> Result<Self, ConfigError> {
        Ok(ImportSettings {
            max_revisions: number_setting(
                get,
                "INKLKUNN_IMPORT_MAX_REVISIONS",
                inklkunn_core::import::bundle::DEFAULT_MAX_REVISIONS,
                1,
                1_000_000,
            )?,
            max_history_mib: number_setting(
                get,
                "INKLKUNN_IMPORT_MAX_HISTORY_MIB",
                inklkunn_core::import::bundle::DEFAULT_MAX_HISTORY_BYTES >> 20,
                1,
                65_536,
            )?,
        })
    }
}

/// Read the platform constitution's two limits (RFC 006 D-3) through `get`: `INKLKUNN_GOVERNANCE_ENTRY_MAX` and
/// `INKLKUNN_GOVERNANCE_LIMIT_DAYS`, the defaults where they are not set. A value that is not one of the words, or not
/// in the range, is a start-up error that names the variable.
/// `serve` reads them at start ([`WebSettings::governance`]), so that a bad value is a start-up error and never a wiki's
/// surprise; the read service reads each wiki's rules under them and acceptance judges a policy against them.
pub fn platform_limits(
    get: &dyn Fn(&str) -> Option<OsString>,
) -> Result<PlatformLimits, ConfigError> {
    const ENTRY_MAX: &str = "INKLKUNN_GOVERNANCE_ENTRY_MAX";
    const LIMIT_DAYS: &str = "INKLKUNN_GOVERNANCE_LIMIT_DAYS";
    let entry_max = match text_setting(get, ENTRY_MAX)? {
        None => governance_defaults::PLATFORM_ENTRY_MAX,
        Some(t) => Entry::parse(&t).ok_or_else(|| {
            ConfigError(format!(
                "{ENTRY_MAX} must be none, observer, questioner or contributor (it is `{t}`)"
            ))
        })?,
    };
    let days = number_setting(
        get,
        LIMIT_DAYS,
        u64::from(governance_defaults::PLATFORM_LIMIT_DAYS),
        u64::from(LIMIT_DAYS_MIN),
        u64::from(LIMIT_DAYS_MAX),
    )?;
    Ok(PlatformLimits {
        entry_max,
        limit_days: u32::try_from(days).unwrap_or(LIMIT_DAYS_MAX),
    })
}

/// Read the three limits on appeals (RFC 006 D-9, RFC 004 D-11) through `get`: `INKLKUNN_APPEAL_PER_PERSON_PER_DAY` (1 to 100),
/// `INKLKUNN_APPEAL_OPEN_PER_PERSON` (1 to 50) and `INKLKUNN_APPEAL_OPEN_PER_WIKI` (1 to 200), the defaults where they are not set. A value that is not a whole number in its
/// range is a start-up error that names the variable.
pub fn appeal_limits(get: &dyn Fn(&str) -> Option<OsString>) -> Result<AppealLimits, ConfigError> {
    Ok(AppealLimits {
        per_person_per_day: number_setting(
            get,
            "INKLKUNN_APPEAL_PER_PERSON_PER_DAY",
            PER_DAY_DEFAULT,
            1,
            PER_DAY_MAX,
        )?,
        open_per_person: number_setting(
            get,
            "INKLKUNN_APPEAL_OPEN_PER_PERSON",
            OPEN_PER_PERSON_DEFAULT,
            1,
            OPEN_PER_PERSON_MAX,
        )?,
        open_per_wiki: number_setting(
            get,
            "INKLKUNN_APPEAL_OPEN_PER_WIKI",
            OPEN_PER_WIKI_DEFAULT,
            1,
            OPEN_PER_WIKI_MAX,
        )?,
    })
}

impl WebSettings {
    /// Read the web settings through `get`.
    pub fn load(get: &dyn Fn(&str) -> Option<OsString>) -> Result<Self, ConfigError> {
        let text = |name: &str| text_setting(get, name);
        let required = |name: &str| {
            text(name)?.ok_or_else(|| ConfigError(format!("{name} is not set; it is required")))
        };
        let number = |name: &str, default: u64, min: u64, max: u64| {
            number_setting(get, name, default, min, max)
        };
        Ok(WebSettings {
            bind: text("INKLKUNN_BIND")?.unwrap_or_else(|| "127.0.0.1:8080".to_owned()),
            app_origin: required("INKLKUNN_APP_ORIGIN")?,
            content_origin: required("INKLKUNN_CONTENT_ORIGIN")?,
            admission_budget_mib: number("INKLKUNN_ADMISSION_BUDGET_MIB", 1024, 256, 1_048_576)?,
            admission_wait_ms: number("INKLKUNN_ADMISSION_WAIT_MS", 2000, 10, 600_000)?,
            read: ReadSettings::load(get)?,
            join: match text("INKLKUNN_JOIN")? {
                None => JoinPolicy::Off,
                Some(t) => JoinPolicy::parse(&t).ok_or_else(|| {
                    ConfigError(format!(
                        "INKLKUNN_JOIN must be off, provider or anyone (it is `{t}`)"
                    ))
                })?,
            },
            oidc: OidcSettings::load(get)?,
            governance: platform_limits(get)?,
            appeals: appeal_limits(get)?,
            trusted_proxies: match text("INKLKUNN_TRUSTED_PROXIES")? {
                None => Vec::new(),
                Some(list) => list
                    .split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
                    .collect(),
            },
        })
    }
}

/// Every setting there is, for the configuration file: a name not in this list is a typo and is refused.
pub const KNOWN: &[&str] = &[
    "INKLKUNN_DATA_DIR",
    "INKLKUNN_SECRET_FILE",
    "INKLKUNN_KEY_DIR",
    "INKLKUNN_SEED_DIR",
    "INKLKUNN_PRIKK",
    "INKLKUNN_BIND",
    "INKLKUNN_APP_ORIGIN",
    "INKLKUNN_CONTENT_ORIGIN",
    "INKLKUNN_ADMISSION_BUDGET_MIB",
    "INKLKUNN_ADMISSION_WAIT_MS",
    "INKLKUNN_TIP_TTL_SECS",
    "INKLKUNN_INDEX_MAX_MIB",
    "INKLKUNN_INDEX_MAX_FILES",
    "INKLKUNN_PAGE_MAX_KIB",
    "INKLKUNN_FILE_MAX_BYTES",
    "INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS",
    "INKLKUNN_IMPORT_MAX_REVISIONS",
    "INKLKUNN_IMPORT_MAX_HISTORY_MIB",
    "INKLKUNN_GOVERNANCE_ENTRY_MAX",
    "INKLKUNN_GOVERNANCE_LIMIT_DAYS",
    "INKLKUNN_APPEAL_PER_PERSON_PER_DAY",
    "INKLKUNN_APPEAL_OPEN_PER_PERSON",
    "INKLKUNN_APPEAL_OPEN_PER_WIKI",
    "INKLKUNN_TRUSTED_PROXIES",
    "INKLKUNN_JOIN",
    "INKLKUNN_OIDC_ISSUER",
    "INKLKUNN_OIDC_CLIENT_ID",
    "INKLKUNN_OIDC_CLIENT_SECRET_FILE",
    "INKLKUNN_OIDC_SCOPES",
];

/// Read a configuration file: one `NAME=value` per line, `#` comments and blank lines allowed, no quoting, no
/// expansion. A name that is not a setting, a name given twice, or a line that is not `NAME=value` is refused
/// with its line number: a misspelt setting must not silently mean its default.
pub fn read_file(text: &str) -> Result<HashMap<String, OsString>, ConfigError> {
    let mut out = HashMap::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = n + 1;
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| ConfigError(format!("line {at}: expected NAME=value")))?;
        let name = name.trim();
        if !KNOWN.contains(&name) {
            return Err(ConfigError(format!("line {at}: `{name}` is not a setting")));
        }
        if out
            .insert(name.to_owned(), OsString::from(value.trim()))
            .is_some()
        {
            return Err(ConfigError(format!("line {at}: `{name}` is set twice")));
        }
    }
    Ok(out)
}

/// Read the configuration file at `path` (`serve --config FILE`, and `wiki import-folder --config FILE`).
pub fn load_file(path: &str) -> Result<HashMap<String, OsString>, ConfigError> {
    std::fs::read_to_string(path)
        .map_err(|e| {
            ConfigError(format!(
                "the configuration file {path} could not be read ({})",
                e.kind()
            ))
        })
        .and_then(|text| read_file(&text).map_err(|e| ConfigError(format!("{path}: {e}"))))
}

/// The settings the environment gives, then the file's for what the environment leaves out.
pub fn layered<'a>(
    env: &'a dyn Fn(&str) -> Option<OsString>,
    file: &'a HashMap<String, OsString>,
) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |name| env(name).or_else(|| file.get(name).cloned())
}

/// The banner `--dev-unconfined` prints on every start.
pub const UNCONFINED_BANNER: &str = "inklkunn: --dev-unconfined — prikk runs WITHOUT its sandbox. For development and tests only; \
never run a service this way.";

#[cfg(test)]
mod tests;
