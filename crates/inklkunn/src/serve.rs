//! `inklkunn [--dev-unconfined] serve [--config FILE]`: check everything, then serve. A server that cannot
//! do its job says so at start, naming the setting or the tool, before it opens a socket.

use std::ffi::OsStr;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use inklkunn_auth::{AuthConfig, Authenticator, ProxyPolicy};
use inklkunn_core::proposal::{ProposalService, QuotaConfig};
use inklkunn_core::read::{ReadError, ReadService};
use inklkunn_core::{
    Authorizer, IdentityAuthority, Inbox, Notifier, PeopleService, StoreAuthz, Verifier,
};
use inklkunn_prikk::sandbox::{Sandbox, probe_bwrap};
use inklkunn_prikk::{Admission, PrikkCli, SizeHints, Storage};
use inklkunn_store::{AuditSink, RootLayout, SqliteStore, WikiRecord, WikiStore};
use inklkunn_web::logline::Line;
use inklkunn_web::logline::vocabulary::{event, field, sentence};
use inklkunn_web::serve::{Shutdown, run_blocking};
use inklkunn_web::{AuthIdentity, Services, Site, WebConfig, routes};

use crate::admin;
use crate::config::{ConfigError, Settings, WebSettings};
use crate::outbound;

mod acceptor;
mod counted;
mod follow_up;
mod index_warm;
pub(crate) mod removal_gate;
#[cfg(test)]
mod test_ports;
#[cfg(test)]
mod writes_on;

/// Everything `serve` checked and built, ready to bind.
pub(crate) struct Prepared {
    web: WebConfig,
    site: Site,
    /// What the start-up printed first: what is configured and found.
    pub banner: Vec<Line>,
    /// Whether the operator declared a trusted proxy (`INKLKUNN_TRUSTED_PROXIES`): the warning below depends
    /// on it, and the sign-in's per-address throttle will read the policy.
    trusted_proxies_declared: bool,
    /// What the start-up work did or could not do (unfinished creations removed, checkpoint records
    /// refreshed), one line each. None of it stops the server.
    pub notes: Vec<Line>,
    /// Where the status file goes and what the counters read the builder's queue from (RFC 012 D-8): started by [`run`] and stopped
    /// when it ends.
    status: StatusPlan,
    // Held so what `prepare` checked stays true while serving: the services the pages ask hold these too.
    _services: Arc<Services>,
}

/// What the status file is written from.
struct StatusPlan {
    /// The data directory: the file is `<data>/status.json`.
    data_dir: std::path::PathBuf,
    /// The background build of the writes indexes, whose queue the counters name.
    warmer: Arc<index_warm::IndexWarmer>,
}

/// The status file's numbers: the process's counters and the wikis in the builder's queue.
struct ServerNumbers(Arc<index_warm::IndexWarmer>);

impl crate::status::file::Sources for ServerNumbers {
    fn read(&self) -> (crate::status::file::Counters, Vec<String>) {
        crate::status::file::process_counters(
            self.0
                .queued()
                .into_iter()
                .map(|id| id.as_str().to_owned())
                .collect(),
        )
    }
}

fn refusal(e: ConfigError) -> String {
    e.to_string()
}

/// Validate the settings, find prikk at the floor, open the store, build the site. `authority` is the process's
/// one right to say who a request is (`IdentityAuthority::claim`, made once by the caller, corrections handoff
/// C7): the authenticator takes it and keeps it, so no other code can build an account principal.
pub(crate) fn prepare(
    settings: &Settings,
    web: &WebSettings,
    authority: IdentityAuthority,
) -> Result<Prepared, String> {
    prepare_with(
        settings,
        web,
        authority,
        Arc::new(|line| {
            let _ = writeln!(std::io::stderr(), "{line}");
        }),
    )
}

/// [`prepare`], with the operator's log going to `log` (a test hears it).
fn prepare_with(
    settings: &Settings,
    web: &WebSettings,
    authority: IdentityAuthority,
    log: Arc<dyn Fn(&str) + Send + Sync>,
) -> Result<Prepared, String> {
    prepare_probing(settings, web, authority, log, &probe_bwrap)
}

/// [`prepare_with`], with the question "can bubblewrap confine a process here?" put to `probe` (the host's answer in
/// production; a test's own, so the refusal of a host that cannot confine is shown on every host).
fn prepare_probing(
    settings: &Settings,
    web: &WebSettings,
    authority: IdentityAuthority,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    probe: &dyn Fn(&OsStr) -> Result<(), String>,
) -> Result<Prepared, String> {
    let config = WebConfig::new(&web.bind, &web.app_origin, &web.content_origin)
        .map_err(|e| e.to_string())?;
    let sandbox = settings.sandbox_probed(probe).map_err(refusal)?;
    let confined = !matches!(sandbox, Sandbox::Unconfined);
    let admission = Admission::new(
        web.admission_budget_mib << 20,
        64 << 20,
        Duration::from_millis(web.admission_wait_ms),
    );
    // The networks of the trusted proxies are checked now, so a typo stops the start; the policy is what the
    // sign-in's per-address throttle counts addresses by.
    let proxy_networks: Vec<&str> = web.trusted_proxies.iter().map(String::as_str).collect();
    let proxies = ProxyPolicy::trusting(&proxy_networks).map_err(|e| {
        format!(
            "INKLKUNN_TRUSTED_PROXIES must be the addresses of your proxies themselves, like 127.0.0.1 ({e})"
        )
    })?;
    // The provider (its secret read, its vector probed) is checked now too, before anything is opened.
    let provider = outbound::provider_if_configured(web)?;
    let hints = SizeHints::new();
    let storage = PrikkCli::open(&settings.prikk, sandbox.clone(), admission)
        .map_err(|e| {
            format!(
                "prikk is not usable ({e}); install prikk {} or later",
                inklkunn_prikk::MIN_PRIKK_VERSION
            )
        })?
        .with_size_hints(hints.clone());
    std::fs::create_dir_all(&settings.data_dir)
        .map_err(|e| format!("INKLKUNN_DATA_DIR could not be made ({})", e.kind()))?;
    // A restore that was killed half-way leaves `.restoring/` (RFC 012 D-3): a server over a half-restored directory would serve
    // what is not yet a server's state, so it does not start until `inklkunn restore` is run again.
    crate::restore::refuse_unfinished(&settings.data_dir)?;
    // A backup that was killed leaves a staging directory with a copy of the store in it; one that is not held is removed (D-1).
    for _removed in
        crate::backup::stage::sweep_stale(&settings.data_dir, inklkunn_store::record::now_secs())
    {
        Line::warn(event::BACKUP_STAGING_REMOVED)
            .says(sentence::STAGING_REMOVED)
            .emit(&*log);
    }
    let store_is_new = !settings.store_path().is_file();
    let store = Arc::new(SqliteStore::open(&settings.store_path()).map_err(|e| {
        format!(
            "the store at {} could not be opened: {e}",
            settings.store_path().display()
        )
    })?);
    // Before anything is served: remove the creations that were killed, refresh prikk's checkpoint records
    // where the prikk version changed or a refresh was asked for (handoff 003 T7; IS-8, IS-9, IS-13).
    let notes = admin::start_up(
        &store,
        settings,
        &sandbox,
        &storage,
        store_is_new,
        inklkunn_store::record::now_secs(),
    );
    // A removal that stopped after the store was rewritten is completed before anything is read; any other is held (RFC 013 D-11).
    let removal_notes =
        crate::remove::settle_on_start(settings, inklkunn_store::record::now_secs());
    // A wiki the start could not read the removals of is held, with no marker to say so (RM-K5): the gate and the pause below hold it.
    let held: std::collections::BTreeSet<inklkunn_store::WikiId> = removal_notes
        .iter()
        .filter(|(_, s)| matches!(s, crate::remove::Settled::Unreadable))
        .map(|(w, _)| w.clone())
        .collect();
    let version = storage.version().to_owned();
    let layout = RootLayout::new(settings.wikis_root());
    let storage: Arc<dyn Storage> = Arc::new(storage);
    // A wiki under a permanent removal is not read (its marker), and a wiki whose ids moved is forgotten (RFC 013 D-11).
    let gate = removal_gate::RemovalGate::new(storage, store.clone(), held.clone());
    let storage: Arc<dyn Storage> = gate.clone();
    let verifier = Arc::new(Verifier::new(
        storage.clone(),
        store.clone(),
        layout.clone(),
    ));
    verifier.flag_format_markers_in(store.clone());
    // What moderation hides (RFC 006 D-8; INV-13): every service that shows a revision, a proposal or a comment asks the
    // same reader, over the moderation records and the acceptance records that tie a proposal's revision to its change.
    let tombstones = Arc::new(
        inklkunn_core::tombstone::// A tombstone of a hide that a permanent removal removed says *removed* (RFC 013 D-8).
        Tombstones::new(store.clone(), store.clone(), store.clone()),
    );
    // The index of who wrote each path is built in the background while a content hide is in force (0.4.0 correction P-5): one worker
    // thread, asked by the hide, by this start and by a reader that finds the index short; it ends with the service.
    let index_warmer = Arc::new(index_warm::IndexWarmer::start(
        index_warm::Pacing::default(),
        log.clone(),
    ));
    let read = Arc::new(
        ReadService::new(
            storage.clone(),
            store.clone(),
            store.clone(),
            layout.clone(),
            web.read.read_config(),
            Some(hints),
        )
        .with_tombstones(tombstones.clone())
        .with_removals(store.clone())
        .with_accounts(store.clone())
        // A wiki whose removal's marker stands is read from nothing, **memory included**: a held tip or index is not served (RM-H11).
        .with_pause({
            let layout = layout.clone();
            let held = held.clone();
            Arc::new(move |wiki: &inklkunn_store::WikiId| {
                held.contains(wiki) || inklkunn_core::removal::swap::marker_stands(&layout, wiki)
            })
        })
        // The flags of accepted changes (minor, machine-assisted) are the proposal records' (RFC 004 D-10).
        .with_revision_flags(store.clone())
        // `knowledge.review_after` (RFC 005 part 2 D-10): the operator's setting, in days; the config bounds it. A wiki's
        // own policy overrides it for that wiki (RFC 006 D-2, D-14).
        .with_review_after_days(
            u32::try_from(web.read.knowledge_review_after_days).unwrap_or(u32::MAX),
        )
        // The rules of each wiki, read from its default view's tip and kept as a derived row (RFC 006 D-5), under the
        // operator's two limits (D-3).
        .with_governance_snapshots(store.clone())
        .with_platform_limits(web.governance)
        .with_writes_background(index_warmer.clone())
        // The one origin a page's image may be loaded from (RFC 011 D-3), and what the file route may hold of the admission budget at
        // once: a quarter of it (D-2), so that images can never make a page read answer busy.
        .with_content_origin(&config.content_origin.to_string())
        .with_file_share((web.admission_budget_mib << 20) / 4),
    );
    {
        let weak = Arc::downgrade(&read);
        let wikis = store.clone();
        gate.on_raised(Box::new(move |id| {
            if let (Some(read), Ok(record)) = (weak.upgrade(), wikis.get(id)) {
                read.forget_after_removal(&record);
            }
        }));
    }
    let weak_read = Arc::downgrade(&read);
    let builder: std::sync::Weak<dyn index_warm::Build> = weak_read;
    index_warmer.bind(builder);
    // `authorize()` reads the rules of a wiki through the read service, and only through it: a handler cannot pass one.
    let authorizer = Arc::new(
        Authorizer::new(
            Arc::new(
                StoreAuthz::new(store.clone(), store.clone())
                    .with_rules(read.clone())
                    // A restriction caps the account it is on at observer in the wiki it is in (RFC 006 D-7), until its end.
                    .with_restrictions(store.clone()),
            ),
            store.clone() as Arc<dyn AuditSink>,
        )
        // The temporary protections of the `moderate` rung are kept in the same store, and last no longer than the operator's limit.
        .with_protections(store.clone(), web.governance),
    );
    // Who holds which rung, and who is restricted: web-only acts (RFC 006 D-12), over the same authorizer and the same
    // store, under the operator's longest restriction (D-3).
    let people = Arc::new(PeopleService::new(
        (*authorizer).clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        store.clone() as Arc<dyn AuditSink>,
        web.governance,
    ));
    let inbox = Arc::new(
        Inbox::new(
            store.clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            (*authorizer).clone(),
        )
        .with_tombstones(tombstones.clone()),
    );
    let notifier = Arc::new(Notifier::new(
        store.clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        (*authorizer).clone(),
    ));
    let proposals = Arc::new(
        ProposalService::new(
            store.clone(),
            store.clone(),
            store.clone(),
            (*authorizer).clone(),
            read.clone(),
            QuotaConfig::default(),
        )
        .with_notifier(notifier.clone())
        .with_tombstones(tombstones.clone())
        // The people who could give the approvals the rules ask for, for the warning on a proposal's page (RFC 006 D-4).
        .with_roles(store.clone())
        // A claim's own discussion (RFC 005 part 2 D-11) is kept in the same store, under the same limits.
        .with_claim_threads(store.clone(), read.clone()),
    );
    // Hide, unhide and show hidden content: web-only acts of the `moderate` rung (RFC 006 D-8, D-12), over the same stores.
    let moderation = Arc::new(
        inklkunn_core::tombstone::ModerationService::new(
            (*authorizer).clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            read.clone(),
            tombstones.clone(),
            store.clone() as Arc<dyn AuditSink>,
        )
        .with_notifier(notifier),
    );
    // Appeals against a decline, a hiding, a restriction, a protection or a lowered role (RFC 006 D-9): web-only acts, over the
    // same stores, under the operator's two limits (`INKLKUNN_APPEAL_*`).
    let appeals = Arc::new(inklkunn_core::appeal::AppealService::new(
        (*authorizer).clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        tombstones,
        store.clone() as Arc<dyn AuditSink>,
        web.appeals,
    ));
    let auth = Arc::new(outbound::attach(
        Authenticator::new(
            store.clone(),
            AuthConfig {
                proxies,
                join: web.join,
                ..AuthConfig::default()
            },
            authority,
        )
        .map_err(|e| format!("sign-in could not be set up ({e})"))?
        .with_audit(store.clone() as Arc<dyn AuditSink>),
        provider,
    ));
    // The acceptor comes last among the parts and only after `admin::start_up` ran above: recovery has looked at
    // every wiki that needed it before anything can be accepted (a wiki it could not recover stays flagged and
    // refuses writes). Without the secret file the server still serves reads (RR-1; handoff U5).
    let signing = acceptor::assemble(acceptor::Parts {
        settings: settings.clone(),
        sandbox: sandbox.clone(),
        layout: layout.clone(),
        store: store.clone(),
        storage: storage.clone(),
        read: read.clone(),
        proposals: proposals.clone(),
        verifier: verifier.clone(),
        lease: acceptor::lease_config(),
        log: log.clone(),
    });
    let mut notes = notes;
    // Each line names its wiki (RM-H13): with two wikis under removal the operator must be told which one.
    for (wiki, settled) in removal_notes {
        notes.push(match settled {
            crate::remove::Settled::Finished => Line::warn(event::REMOVAL_FINISHED_AT_START)
                .wiki(&wiki)
                .says(sentence::REMOVAL_FINISHED_AT_START),
            crate::remove::Settled::Abandoned => Line::warn(event::REMOVAL_ABANDONED_AT_START)
                .wiki(&wiki)
                .says(sentence::REMOVAL_ABANDONED_AT_START),
            crate::remove::Settled::MarkerOfFinished => {
                Line::warn(event::REMOVAL_FINISHED_MARKER_REMOVED)
                    .wiki(&wiki)
                    .says(sentence::REMOVAL_FINISHED_MARKER_REMOVED)
            }
            crate::remove::Settled::Begun => Line::warn(event::REMOVAL_BEGUN_NOT_REWRITTEN)
                .wiki(&wiki)
                .says(sentence::REMOVAL_BEGUN_NOT_REWRITTEN),
            crate::remove::Settled::Held => Line::warn(event::REMOVAL_WIKI_HELD)
                .wiki(&wiki)
                .says(sentence::REMOVAL_WIKI_HELD),
            crate::remove::Settled::Unreadable => Line::warn(event::REMOVAL_STATE_UNREADABLE)
                .wiki(&wiki)
                .says(sentence::REMOVAL_STATE_UNREADABLE),
        });
    }
    notes.extend(signing.notes);
    // The key of the content origin's signed addresses (RFC 011 D-4): derived from the same secret, with a label of its own, once, here.
    // Without it a restricted wiki's images and page sources are not served on the content origin (the pages still read).
    let content_addresses = match inklkunn_core::ContentAddressKey::open(&settings.secret_file) {
        Ok(key) => Some(Arc::new(key)),
        Err(_) => {
            notes.push(
                Line::warn(event::START_CONTENT_ADDRESSES_OFF)
                    .says(sentence::CONTENT_ADDRESSES_OFF),
            );
            None
        }
    };
    // A restart goes on where the last run stopped, and asks the background build for every wiki (T-1): see `start_up_notes`.
    notes.extend(start_up_notes(store.list(), &*read));
    let services = Arc::new(Services {
        wikis: store.clone(),
        read,
        verifier,
        authorizer,
        inbox,
        proposals,
        accounts: store.clone(),
        people,
        moderation,
        appeals,
        acceptances: store.clone(),
        acts: store.clone(),
        // The acceptor of RFC 004 D-4 over the same lease as the command line, or `NoSigner` when this server was
        // started without the means to sign (then every change to the history is refused with one sentence).
        acceptor: Some(signing.acceptor),
        // A request is who its credential says: a session cookie (a write only with the session's CSRF token), or
        // a bearer token judged alone (the sign-in handoff's U4).
        identity: Arc::new(AuthIdentity::new(
            auth.clone(),
            store.clone(),
            inklkunn_store::record::now_secs,
            log.clone(),
        )),
        auth: Some(auth),
        content_addresses,
        log: log.clone(),
        clock: inklkunn_store::record::now_secs,
    });
    // `/-/health`: the store, prikk and (when this server can sign) the key records, checked at most every ten seconds (RFC 012 D-5).
    let listed = store.clone();
    let health = Arc::new(inklkunn_web::probe::Gate::new(
        Arc::new(crate::health::ServerChecks::new(
            Arc::new(move || listed.list().ok()),
            settings.prikk.clone(),
            signing.signing.then(|| settings.key_dir.clone()),
            log.clone(),
        )),
        inklkunn_web::probe::process_clock(),
        Some(log.clone()),
    ));
    let site = routes::site_with_health(&config, Some(services.clone()), Some(health))
        .map_err(|e| format!("the routes are inconsistent: {e}"))?;
    notes.extend(join_note(web.join));
    notes.extend(outbound::start_notes(web));
    let signing_on = signing.signing;
    // The one line a start says about itself (RFC 012 D-7; N-13): **fields, not text.** The address is the one the server binds
    // (a socket address holds digits and nothing else), prikk's version is read as three numbers, the floor is the program's own,
    // and the origins, the store's path and the key directory (settings, which the operator knows and a log need not repeat) are
    // not in it. A server that is not confined says so at the warning level.
    let mut started = if confined {
        Line::info(event::START_SERVER)
    } else {
        Line::warn(event::START_SERVER)
    }
    .word(field::VERSION, env!("CARGO_PKG_VERSION"))
    .address(field::BIND, config.bind)
    .word(
        field::CONFINED,
        if confined { field::YES } else { field::NO },
    )
    .word(
        field::SIGNING,
        if signing_on { field::YES } else { field::NO },
    )
    .word(field::FLOOR, inklkunn_prikk::MIN_PRIKK_VERSION);
    if let Some(numbers) = inklkunn_prikk::parse_version(&version) {
        started = started.version(field::PRIKK, numbers);
    }
    if let Ok(wikis) = store.list() {
        started = started.size(field::WIKIS, wikis.len());
    }
    let banner = vec![started];
    Ok(Prepared {
        web: config,
        site,
        banner,
        trusted_proxies_declared: !web.trusted_proxies.is_empty(),
        notes,
        status: StatusPlan {
            data_dir: settings.data_dir.clone(),
            warmer: index_warmer,
        },
        _services: services,
    })
}

/// What the start says about who may join, or `None` when joining is off (the default, which needs no word). An
/// open door is the operator's choice and is said at every start, so it is never forgotten.
pub(crate) fn join_note(policy: inklkunn_auth::JoinPolicy) -> Option<Line> {
    use inklkunn_auth::JoinPolicy;
    match policy {
        JoinPolicy::Off => None,
        JoinPolicy::Provider => Some(
            Line::warn(event::START_JOIN_OPEN)
                .word(field::JOIN, field::JOIN_PROVIDER)
                .says(sentence::JOIN_PROVIDER),
        ),
        JoinPolicy::Anyone => Some(
            Line::warn(event::START_JOIN_OPEN)
                .word(field::JOIN, field::JOIN_ANYONE)
                .says(sentence::JOIN_ANYONE),
        ),
    }
}

/// The warning for a server that has no trusted proxy declared (handoff 002 C10; corrections G1), or `None`
/// once one is. Behind a reverse proxy that is not declared trusted, every client is the proxy's address, so
/// the sign-in's per-address throttle (30 failures, `inklkunn_auth::ThrottlePolicy::PER_ADDRESS`) counts every
/// failed attempt by anyone against one key and thirty of them lock everyone out. **A loopback bind is warned
/// about too**: the default bind is `127.0.0.1:8080` and this server has no TLS of its own, so the likeliest
/// deployment is a TLS proxy on the same host, which reaches it as a loopback peer. The line holds the bind address
/// (digits) and whether it is a loopback one, and the sentence of the vocabulary.
pub(crate) fn proxy_warning(bind: std::net::SocketAddr, declared: bool) -> Option<Line> {
    if declared {
        return None;
    }
    Some(
        Line::warn(event::START_PROXY_NOT_DECLARED)
            .address(field::BIND, bind)
            .word(
                field::LOOPBACK,
                if bind.ip().is_loopback() {
                    field::YES
                } else {
                    field::NO
                },
            )
            .says(sentence::PROXY_NOT_DECLARED),
    )
}

/// Print the banner and the warnings to `err`, each as the log's line: the first thing `run` does.
fn write_start_notes(
    err: &mut dyn Write,
    banner: &[Line],
    notes: &[Line],
    web: &WebConfig,
    trusted_proxies_declared: bool,
) {
    for line in banner.iter().chain(notes) {
        let _ = writeln!(err, "{}", line.render_for(None));
    }
    if let Some(w) = proxy_warning(web.bind, trusted_proxies_declared) {
        let _ = writeln!(err, "{}", w.render_for(None));
    }
}

/// Bind and serve until `shutdown`. `on_listening` hears the bound address.
pub(crate) fn run(
    prepared: Prepared,
    shutdown: Shutdown,
    err: &mut dyn Write,
    on_listening: impl FnOnce(std::net::SocketAddr),
) -> Result<(), String> {
    write_start_notes(
        err,
        &prepared.banner,
        &prepared.notes,
        &prepared.web,
        prepared.trusted_proxies_declared,
    );
    // The counters are written while the server serves, and the file is removed when it stops cleanly (RFC 012 D-8).
    let _status = crate::status::file::Writer::start(
        prepared.status.data_dir.clone(),
        ServerNumbers(prepared.status.warmer.clone()),
        inklkunn_store::record::now_secs,
        crate::status::file::INTERVAL,
    );
    run_blocking(&prepared.web, prepared.site, shutdown, on_listening).map_err(|e| e.to_string())
}

/// What the start-up asks of the read service for the writes index (a seam, so that a test says what a start asks).
pub(crate) trait StartUpReads {
    /// Ask the background build for the wiki, whatever it holds (it is the background step that decides whether the wiki is its work).
    fn ask_for_every_wiki(&self, wiki: &WikiRecord);
    /// Ask the background build for the wiki when a content hide is in force in it; `true` when it was asked for.
    fn resume_hide(&self, wiki: &WikiRecord) -> Result<bool, ReadError>;
}

impl StartUpReads for ReadService {
    fn ask_for_every_wiki(&self, wiki: &WikiRecord) {
        self.resume_writes_for_imports(wiki);
    }

    fn resume_hide(&self, wiki: &WikiRecord) -> Result<bool, ReadError> {
        self.resume_writes_background(wiki)
    }
}

/// **What a start asks of the background build of the writes indexes, and the lines it says** (S-1, T-1). A restart goes on where the
/// last run stopped: **every wiki is asked for** (the ask is [`AskedFor::Import`](inklkunn_core::read::AskedFor::Import), and **nothing
/// is read here**, before the server listens), and the background step decides, one wiki at a time and niced: a wiki whose log records
/// no import and in which nothing is hidden is idle after one read of its default view's window, with no index built. A wiki in which a
/// content hide is in force is asked for as a hide as well (the same task), and that is the one the line says (*resumed*); the ask for
/// every wiki prints nothing. A store that cannot be looked at is said in a line, and the start goes on.
pub(crate) fn start_up_notes<E>(
    wikis: Result<Vec<WikiRecord>, E>,
    read: &dyn StartUpReads,
) -> Vec<Line> {
    index_warm::resume_notes(wikis, |wiki| {
        read.ask_for_every_wiki(wiki);
        read.resume_hide(wiki)
    })
}

#[cfg(test)]
mod tests;
