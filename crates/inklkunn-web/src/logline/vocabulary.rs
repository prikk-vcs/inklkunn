//! **The words of the log** (RFC 012 D-7): every event, kind and field name a line may hold, in one place, so that the
//! vocabulary of the operator's log is read, reviewed and changed here, and nowhere a person's words could reach it. The
//! literal-text gate scans every other source for words and passes this file, which holds the program's own names and nothing a
//! reader sees.

/// What happened: `area.what_went_wrong`.
pub mod event {
    /// `acceptance.failed`.
    pub const ACCEPTANCE_FAILED: &str = "acceptance.failed";
    /// `acceptance.incomplete`.
    pub const ACCEPTANCE_INCOMPLETE: &str = "acceptance.incomplete";
    /// `acceptance.pending`.
    pub const ACCEPTANCE_PENDING: &str = "acceptance.pending";
    /// `acceptance.reconciliation_disagrees`.
    pub const ACCEPTANCE_RECONCILIATION_DISAGREES: &str = "acceptance.reconciliation_disagrees";
    /// `acceptance.reconciliation_not_run`.
    pub const ACCEPTANCE_RECONCILIATION_NOT_RUN: &str = "acceptance.reconciliation_not_run";
    /// `acceptance.records_unusable`.
    pub const ACCEPTANCE_RECORDS_UNUSABLE: &str = "acceptance.records_unusable";
    /// `acceptance.refused`.
    pub const ACCEPTANCE_REFUSED: &str = "acceptance.refused";
    /// `acceptance.seal_unconfirmed`.
    pub const ACCEPTANCE_SEAL_UNCONFIRMED: &str = "acceptance.seal_unconfirmed";
    /// `acceptance.seeds_left`.
    pub const ACCEPTANCE_SEEDS_LEFT: &str = "acceptance.seeds_left";
    /// `acceptance.unavailable`.
    pub const ACCEPTANCE_UNAVAILABLE: &str = "acceptance.unavailable";
    /// `account.holding_unreadable`.
    pub const ACCOUNT_HOLDING_UNREADABLE: &str = "account.holding_unreadable";
    /// `account.name_not_saved`.
    pub const ACCOUNT_NAME_NOT_SAVED: &str = "account.name_not_saved";
    /// `account.password_not_changed`.
    pub const ACCOUNT_PASSWORD_NOT_CHANGED: &str = "account.password_not_changed";
    /// `account.records_unreadable`.
    pub const ACCOUNT_RECORDS_UNREADABLE: &str = "account.records_unreadable";
    /// `account.token_not_confirmed`.
    pub const ACCOUNT_TOKEN_NOT_CONFIRMED: &str = "account.token_not_confirmed";
    /// `account.token_not_made`.
    pub const ACCOUNT_TOKEN_NOT_MADE: &str = "account.token_not_made";
    /// `account.token_not_revoked`.
    pub const ACCOUNT_TOKEN_NOT_REVOKED: &str = "account.token_not_revoked";
    /// `api.claims_unreadable`.
    pub const API_CLAIMS_UNREADABLE: &str = "api.claims_unreadable";
    /// `api.hidden_unreadable`.
    pub const API_HIDDEN_UNREADABLE: &str = "api.hidden_unreadable";
    /// `api.page_unreadable`.
    pub const API_PAGE_UNREADABLE: &str = "api.page_unreadable";
    /// `api.proposal_unreadable`.
    pub const API_PROPOSAL_UNREADABLE: &str = "api.proposal_unreadable";
    /// `api.unreadable`.
    pub const API_UNREADABLE: &str = "api.unreadable";
    /// `api.wiki_unreadable`.
    pub const API_WIKI_UNREADABLE: &str = "api.wiki_unreadable";
    /// `attachment.page_not_made`.
    pub const ATTACHMENT_PAGE_NOT_MADE: &str = "attachment.page_not_made";
    /// `attachment.pages_not_listed`.
    pub const ATTACHMENT_PAGES_NOT_LISTED: &str = "attachment.pages_not_listed";
    /// `appeal.unavailable`.
    pub const APPEAL_UNAVAILABLE: &str = "appeal.unavailable";
    /// `keys.missing`.
    pub const KEYS_MISSING: &str = "keys.missing";
    /// `backup.staging_removed`.
    pub const BACKUP_STAGING_REMOVED: &str = "backup.staging_removed";
    /// `removal.finished_at_start`.
    pub const REMOVAL_FINISHED_AT_START: &str = "removal.finished_at_start";
    /// `removal.wiki_held`.
    pub const REMOVAL_WIKI_HELD: &str = "removal.wiki_held";
    /// `removal.finished_marker_removed`.
    pub const REMOVAL_FINISHED_MARKER_REMOVED: &str = "removal.finished_marker_removed";
    /// `removal.begun_not_rewritten`.
    pub const REMOVAL_BEGUN_NOT_REWRITTEN: &str = "removal.begun_not_rewritten";
    /// `removal.state_unreadable`.
    pub const REMOVAL_STATE_UNREADABLE: &str = "removal.state_unreadable";
    /// `removal.abandoned_at_start`.
    pub const REMOVAL_ABANDONED_AT_START: &str = "removal.abandoned_at_start";
    /// `followup.title_index_not_warmed`.
    pub const FOLLOWUP_TITLE_INDEX_NOT_WARMED: &str = "followup.title_index_not_warmed";
    /// `followup.verification_not_completed`.
    pub const FOLLOWUP_VERIFICATION_NOT_COMPLETED: &str = "followup.verification_not_completed";
    /// `followup.worker_stopped`.
    pub const FOLLOWUP_WORKER_STOPPED: &str = "followup.worker_stopped";
    /// `index.build_failed`.
    pub const INDEX_BUILD_FAILED: &str = "index.build_failed";
    /// `index.worker_not_started`.
    pub const INDEX_WORKER_NOT_STARTED: &str = "index.worker_not_started";
    /// `health.degraded`.
    pub const HEALTH_DEGRADED: &str = "health.degraded";
    /// `health.ok`.
    pub const HEALTH_OK: &str = "health.ok";
    /// `history.read_failed`.
    pub const HISTORY_READ_FAILED: &str = "history.read_failed";
    /// `identity.credential_unchecked`.
    pub const IDENTITY_CREDENTIAL_UNCHECKED: &str = "identity.credential_unchecked";
    /// `identity.session_unchecked`.
    pub const IDENTITY_SESSION_UNCHECKED: &str = "identity.session_unchecked";
    /// `knowledge.claims_unreadable`.
    pub const KNOWLEDGE_CLAIMS_UNREADABLE: &str = "knowledge.claims_unreadable";
    /// `knowledge.files_unreadable`.
    pub const KNOWLEDGE_FILES_UNREADABLE: &str = "knowledge.files_unreadable";
    /// `moderation.log_unreadable`.
    pub const MODERATION_LOG_UNREADABLE: &str = "moderation.log_unreadable";
    /// `moderation.unavailable`.
    pub const MODERATION_UNAVAILABLE: &str = "moderation.unavailable";
    /// `page.read_failed`.
    pub const PAGE_READ_FAILED: &str = "page.read_failed";
    /// `people.change_unavailable`.
    pub const PEOPLE_CHANGE_UNAVAILABLE: &str = "people.change_unavailable";
    /// `people.page_not_drawn`.
    pub const PEOPLE_PAGE_NOT_DRAWN: &str = "people.page_not_drawn";
    /// `proposal.base_unreadable`.
    pub const PROPOSAL_BASE_UNREADABLE: &str = "proposal.base_unreadable";
    /// `proposal.facts_unreadable`: the facts a write is judged by could not be read (M0-17); its kind says whether the cause is
    /// known damage (`proposal.facts-damaged`) or not (`proposal.facts-unreadable`), which a person is not told (M0-21).
    pub const PROPOSAL_FACTS_UNREADABLE: &str = "proposal.facts_unreadable";
    /// `proposal.feed_unreadable`.
    pub const PROPOSAL_FEED_UNREADABLE: &str = "proposal.feed_unreadable";
    /// `proposal.governance_base_unreadable`.
    pub const PROPOSAL_GOVERNANCE_BASE_UNREADABLE: &str = "proposal.governance_base_unreadable";
    /// `proposal.file_pages_not_listed`.
    pub const PROPOSAL_FILE_PAGES_NOT_LISTED: &str = "proposal.file_pages_not_listed";
    /// `proposal.overlaps_unreadable`.
    pub const PROPOSAL_OVERLAPS_UNREADABLE: &str = "proposal.overlaps_unreadable";
    /// `proposal.page_unreadable`.
    pub const PROPOSAL_PAGE_UNREADABLE: &str = "proposal.page_unreadable";
    /// `proposal.records_unusable`.
    pub const PROPOSAL_RECORDS_UNUSABLE: &str = "proposal.records_unusable";
    /// `protection.not_recorded`.
    pub const PROTECTION_NOT_RECORDED: &str = "protection.not_recorded";
    /// `removed.history_unreadable`.
    pub const REMOVED_HISTORY_UNREADABLE: &str = "removed.history_unreadable";
    /// `restore.history_unreadable`.
    pub const RESTORE_HISTORY_UNREADABLE: &str = "restore.history_unreadable";
    /// `restore.page_unreadable`.
    pub const RESTORE_PAGE_UNREADABLE: &str = "restore.page_unreadable";
    /// `restore.proposal_not_made`.
    pub const RESTORE_PROPOSAL_NOT_MADE: &str = "restore.proposal_not_made";
    /// `rules.file_unaskable`.
    pub const RULES_FILE_UNASKABLE: &str = "rules.file_unaskable";
    /// `rules.history_unreadable`.
    pub const RULES_HISTORY_UNREADABLE: &str = "rules.history_unreadable";
    /// `rules.interwiki_unreadable`.
    pub const RULES_INTERWIKI_UNREADABLE: &str = "rules.interwiki_unreadable";
    /// `rules.titles_unreadable`.
    pub const RULES_TITLES_UNREADABLE: &str = "rules.titles_unreadable";
    /// `rules.unreadable`.
    pub const RULES_UNREADABLE: &str = "rules.unreadable";
    /// `signin.account_not_made`.
    pub const SIGNIN_ACCOUNT_NOT_MADE: &str = "signin.account_not_made";
    /// `signin.forwarded_unreadable`.
    pub const SIGNIN_FORWARDED_UNREADABLE: &str = "signin.forwarded_unreadable";
    /// `signin.invitation_unchecked`.
    pub const SIGNIN_INVITATION_UNCHECKED: &str = "signin.invitation_unchecked";
    /// `signin.not_completed`.
    pub const SIGNIN_NOT_COMPLETED: &str = "signin.not_completed";
    /// `signin.provider_not_completed`.
    pub const SIGNIN_PROVIDER_NOT_COMPLETED: &str = "signin.provider_not_completed";
    /// `signin.provider_not_started`.
    pub const SIGNIN_PROVIDER_NOT_STARTED: &str = "signin.provider_not_started";
    /// `signin.provider_unreachable`.
    pub const SIGNIN_PROVIDER_UNREACHABLE: &str = "signin.provider_unreachable";
    /// `signin.proxy_not_declared`.
    pub const SIGNIN_PROXY_NOT_DECLARED: &str = "signin.proxy_not_declared";
    /// `signin.session_not_ended`.
    pub const SIGNIN_SESSION_NOT_ENDED: &str = "signin.session_not_ended";
    /// `verification.not_completed`.
    pub const VERIFICATION_NOT_COMPLETED: &str = "verification.not_completed";
    /// `views.creation_failed`.
    pub const VIEWS_CREATION_FAILED: &str = "views.creation_failed";
    /// `views.creation_uncertain`.
    pub const VIEWS_CREATION_UNCERTAIN: &str = "views.creation_uncertain";
    /// `views.list_unreadable`.
    pub const VIEWS_LIST_UNREADABLE: &str = "views.list_unreadable";
    /// `views.not_created`.
    pub const VIEWS_NOT_CREATED: &str = "views.not_created";
    /// `views.page_difference_unreadable`.
    pub const VIEWS_PAGE_DIFFERENCE_UNREADABLE: &str = "views.page_difference_unreadable";
    /// `views.read_failed`.
    pub const VIEWS_READ_FAILED: &str = "views.read_failed";
    /// `views.records_unusable`.
    pub const VIEWS_RECORDS_UNUSABLE: &str = "views.records_unusable";
    /// `views.seeds_left`.
    pub const VIEWS_SEEDS_LEFT: &str = "views.seeds_left";
    /// `views.unavailable`.
    pub const VIEWS_UNAVAILABLE: &str = "views.unavailable";
    /// `watch.not_recorded`.
    pub const WATCH_NOT_RECORDED: &str = "watch.not_recorded";

    // What the server says when it starts (RFC 012 D-7, N-13): `start.*`.

    /// `start.server`: the server is up and what it found (the one line that replaces the banner).
    pub const START_SERVER: &str = "start.server";
    /// `start.proxy_not_declared`.
    pub const START_PROXY_NOT_DECLARED: &str = "start.proxy_not_declared";
    /// `start.join_open`.
    pub const START_JOIN_OPEN: &str = "start.join_open";
    /// `start.provider_on`.
    pub const START_PROVIDER_ON: &str = "start.provider_on";
    /// `start.provider_missing`.
    pub const START_PROVIDER_MISSING: &str = "start.provider_missing";
    /// `start.signer_off`.
    pub const START_SIGNER_OFF: &str = "start.signer_off";
    /// `start.secret_file_exposed`.
    pub const START_SECRET_FILE_EXPOSED: &str = "start.secret_file_exposed";
    /// `start.key_directories_removed`.
    pub const START_KEY_DIRECTORIES_REMOVED: &str = "start.key_directories_removed";
    /// `start.content_addresses_off`.
    pub const START_CONTENT_ADDRESSES_OFF: &str = "start.content_addresses_off";
    /// `start.creation_removed`.
    pub const START_CREATION_REMOVED: &str = "start.creation_removed";
    /// `start.creation_completed`.
    pub const START_CREATION_COMPLETED: &str = "start.creation_completed";
    /// `start.creation_live`.
    pub const START_CREATION_LIVE: &str = "start.creation_live";
    /// `start.creation_left_behind`.
    pub const START_CREATION_LEFT_BEHIND: &str = "start.creation_left_behind";
    /// `start.creation_audit_unwritten`.
    pub const START_CREATION_AUDIT_UNWRITTEN: &str = "start.creation_audit_unwritten";
    /// `start.creations_not_examined`.
    pub const START_CREATIONS_NOT_EXAMINED: &str = "start.creations_not_examined";
    /// `start.creations_not_removed`.
    pub const START_CREATIONS_NOT_REMOVED: &str = "start.creations_not_removed";
    /// `start.recovery_done`.
    pub const START_RECOVERY_DONE: &str = "start.recovery_done";
    /// `start.recovery_nothing`.
    pub const START_RECOVERY_NOTHING: &str = "start.recovery_nothing";
    /// `start.recovery_stopped`.
    pub const START_RECOVERY_STOPPED: &str = "start.recovery_stopped";
    /// `start.recovery_busy`.
    pub const START_RECOVERY_BUSY: &str = "start.recovery_busy";
    /// `start.recovery_failed`.
    pub const START_RECOVERY_FAILED: &str = "start.recovery_failed";
    /// `start.recovery_not_begun`.
    pub const START_RECOVERY_NOT_BEGUN: &str = "start.recovery_not_begun";
    /// `start.recovery_audit_unwritten`.
    pub const START_RECOVERY_AUDIT_UNWRITTEN: &str = "start.recovery_audit_unwritten";
    /// `start.recovery_unavailable`.
    pub const START_RECOVERY_UNAVAILABLE: &str = "start.recovery_unavailable";
    /// `start.checkpoint_refreshed`.
    pub const START_CHECKPOINT_REFRESHED: &str = "start.checkpoint_refreshed";
    /// `start.checkpoint_not_refreshed`.
    pub const START_CHECKPOINT_NOT_REFRESHED: &str = "start.checkpoint_not_refreshed";
    /// `start.checkpoints_not_refreshed`.
    pub const START_CHECKPOINTS_NOT_REFRESHED: &str = "start.checkpoints_not_refreshed";
    /// `start.wikis_not_listed`.
    pub const START_WIKIS_NOT_LISTED: &str = "start.wikis_not_listed";
    /// `start.writes_index_resumed`.
    pub const START_WRITES_INDEX_RESUMED: &str = "start.writes_index_resumed";
    /// `start.writes_index_not_resumed`.
    pub const START_WRITES_INDEX_NOT_RESUMED: &str = "start.writes_index_not_resumed";
}

/// What kind of failure, where the call site names the kind itself (the rest come from an error's own `log_kind()`).
pub mod kind {
    /// `governance-invalid`.
    pub const GOVERNANCE_INVALID: &str = "governance-invalid";
    /// `keys-missing`.
    pub const KEYS_MISSING: &str = "keys-missing";
    /// `knowledge-invalid`.
    pub const KNOWLEDGE_INVALID: &str = "knowledge-invalid";
    /// `needs-recovery`.
    pub const NEEDS_RECOVERY: &str = "needs-recovery";
    /// `retirement-unfinished`.
    pub const RETIREMENT_UNFINISHED: &str = "retirement-unfinished";
    /// `rules-unreadable`.
    pub const RULES_UNREADABLE: &str = "rules-unreadable";
    /// `secret-file-missing`: the operator's secret file is not there.
    pub const SECRET_FILE_MISSING: &str = "secret-file-missing";
    /// `seed-directory-not-private`: the seed directory could not be made private.
    pub const SEED_DIRECTORY_NOT_PRIVATE: &str = "seed-directory-not-private";
    /// `signer-not-opened`: the signer could not be opened.
    pub const SIGNER_NOT_OPENED: &str = "signer-not-opened";
    /// `needs-recovery` is above; `store-unreadable`: a question to the store was not answered.
    pub const STORE_UNREADABLE: &str = "store-unreadable";
    /// `store-not-opened`: the store could not be opened for the step.
    pub const STORE_NOT_OPENED: &str = "store-not-opened";
    /// `refresh-failed`: a checkpoint refresh did not complete.
    pub const REFRESH_FAILED: &str = "refresh-failed";
    /// `version-unusable`: prikk's version text is not usable in a record.
    pub const VERSION_UNUSABLE: &str = "version-unusable";
}

/// The program's own sentences that tell the operator what to do (`Line::says`): fixed text, built from nothing that happened.
pub mod sentence {
    /// What the operator does about a wiki whose key records are missing (RFC 012 D-6), as `inklkunn status` says it after the
    /// wiki's name.
    pub const KEYS_MISSING_ACTION: &str =
        "restore the key directory from a backup (KEYS.md); re-keying is not available yet";
    /// The same, as a log line says it: the wiki is the line's `wiki`.
    pub const KEYS_MISSING: &str = "the key records of this wiki are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet";
    /// A removal that stopped after the store's rewrite was completed by the start.
    pub const REMOVAL_FINISHED_AT_START: &str = "a permanent removal that stopped after the store was rewritten was completed by this start (the swap, the clean-up)";
    /// A removal that had been abandoned left its marker (it was killed between its end and the marker's removal), and the start removed it.
    pub const REMOVAL_ABANDONED_AT_START: &str = "a permanent removal that had been abandoned left its marker behind (it was stopped between its end and the marker's removal); this start removed the marker and the new repository, and the wiki is as it was";
    /// A removal that had finished left its marker (it was stopped between its end and the marker's removal, or a restore brought the marker back), and the start removed it.
    pub const REMOVAL_FINISHED_MARKER_REMOVED: &str = "the marker of a permanent removal that had finished was still beside the wiki; this start removed it";
    /// A removal was begun, the store was not rewritten, and nothing marks the wiki: its content writes stay refused.
    pub const REMOVAL_BEGUN_NOT_REWRITTEN: &str = "a permanent removal of a wiki was begun and stopped before the store was rewritten: the wiki's content writes stay refused until `inklkunn wiki remove <wiki> --abandon`";
    /// The store could not be read for a wiki's removals at the start (RM-K5).
    pub const REMOVAL_STATE_UNREADABLE: &str = "the store could not be read for this wiki's permanent removals at the start, so the wiki is held: it takes no reads until the server is started again with a readable store";
    /// A removal's marker stands and the start did not complete it.
    pub const REMOVAL_WIKI_HELD: &str = "a permanent removal of a wiki was not finished and cannot be completed by a start: the wiki takes no reads and no changes until `inklkunn wiki remove <wiki> --finish` or `--abandon`";
    /// A backup that was killed left a staging directory, and the start removed it.
    pub const STAGING_REMOVED: &str =
        "removed a staging directory a backup that was killed left behind";
    /// The follow-up worker is gone.
    pub const FOLLOWUP_WORKER_STOPPED: &str = "the follow-up worker has stopped, so after a change the title index is not warmed and the wiki is not verified again until the server is restarted (pages build what they need; the badge is the last check's)";
    /// The background build of the writes indexes could not be started.
    pub const INDEX_WORKER_NOT_STARTED: &str =
        "the writes index cannot be built in the background: requests build what they need";
    /// A background build of a wiki's writes index failed.
    pub const INDEX_BUILD_RETRY: &str =
        "it is tried again at the next hide, the next start, or when a reader needs it";
    /// A seal was made and the directory of decrypted seeds could not be removed.
    pub const SEEDS_LEFT: &str =
        "a temporary directory of decrypted seeds was left behind; remove it";
    /// A view was made and the directory of decrypted seeds could not be removed.
    pub const VIEW_SEEDS_LEFT: &str =
        "a view was created and a temporary directory of seeds could not be removed";

    // The start's own sentences (N-13). Each tells the operator what to do; none is built from a setting, a path or an error.

    /// No trusted proxy is declared (handoff 002 C10; corrections G1): what it costs, and the setting.
    pub const PROXY_NOT_DECLARED: &str = "no trusted proxy is declared (INKLKUNN_TRUSTED_PROXIES): if a reverse proxy passes requests on, every client counts as the same address and thirty failed sign-ins by anyone would lock everyone out";
    /// `INKLKUNN_JOIN=anyone`, said at every start.
    pub const JOIN_ANYONE: &str = "INKLKUNN_JOIN=anyone: anyone who can reach this server can make an account with a password (no role beyond what each wiki gives everyone; the new-account quotas apply)";
    /// `INKLKUNN_JOIN=provider`, said at every start.
    pub const JOIN_PROVIDER: &str = "INKLKUNN_JOIN=provider: a first sign-in through the configured provider makes an account; a public provider makes this open registration";
    /// Provider sign-in is on: where to find what to register.
    pub const PROVIDER_ON: &str = "provider sign-in is on: register INKLKUNN_APP_ORIGIN followed by /-/sign-in/oidc/callback as the redirect address at the provider (a test holds the path to the route's)";
    /// Joining through a provider with none configured.
    pub const PROVIDER_MISSING: &str = "INKLKUNN_JOIN=provider, but no provider is configured (INKLKUNN_OIDC_ISSUER), so nobody can join that way";
    /// The server has no means to sign because there is no secret file: the setting, what the server still does and what it refuses.
    pub const SIGNER_OFF_NO_SECRET_FILE: &str = "the operator's secret file (INKLKUNN_SECRET_FILE) does not exist; this server reads pages and stores proposals and comments, and refuses every change to the history until that is fixed and the server is restarted";
    /// The same, because the seed directory could not be made private.
    pub const SIGNER_OFF_SEED_DIRECTORY: &str = "the seed directory (INKLKUNN_SEED_DIR) could not be made private; this server reads pages and stores proposals and comments, and refuses every change to the history until that is fixed and the server is restarted";
    /// The same, because the signer could not be opened (a wrong secret, a key directory open to others, no keys made yet).
    pub const SIGNER_OFF_NOT_OPENED: &str = "the signer could not be opened over the key directory (INKLKUNN_KEY_DIR) with the operator's secret file; this server reads pages and stores proposals and comments, and refuses every change to the history until that is fixed and the server is restarted";
    /// The secret file can be read or changed by others.
    pub const SECRET_FILE_EXPOSED: &str = "the operator's secret file (INKLKUNN_SECRET_FILE) is open to others, so anyone who can read it and the key records holds every wiki's keys: make it owned by the server's user with mode 0400 or 0600";
    /// The secret file is owned by a user who is neither the server's nor root.
    pub const SECRET_FILE_FOREIGN_OWNER: &str = "the operator's secret file (INKLKUNN_SECRET_FILE) is owned by a user who is neither the server's user nor root, and so can change it: make it owned by the server's user";
    /// The signer's leftover call directories were removed.
    pub const KEY_DIRECTORIES_REMOVED: &str = "removed leftover key directories of a call that was killed; look at how the service stopped";
    /// The content origin's signed addresses have no key.
    pub const CONTENT_ADDRESSES_OFF: &str = "the content origin serves no wiki that anonymous may not read: the key of its signed addresses could not be made from the operator's secret file";
    /// An unfinished creation was removed.
    pub const CREATION_REMOVED: &str = "removed the unfinished creation of this wiki (the process that was creating it is gone); nothing of it is left";
    /// A creation had finished and lacked only its mark's removal.
    pub const CREATION_COMPLETED: &str =
        "this wiki had finished being created; its creation mark was removed";
    /// A creation is running in another process.
    pub const CREATION_LIVE: &str = "this wiki is being created by another process; left alone";
    /// A creation could not be removed whole.
    pub const CREATION_LEFT_BEHIND: &str = "the unfinished creation of this wiki could not be removed whole; a start never removes a history, so a person does: `inklkunn wiki discard-unfinished <this wiki's id> --confirm <this wiki's id>` removes exactly what this start would have removed, and nothing else";
    /// The outcome of the removal could not be written to the audit trail.
    pub const AUDIT_UNWRITTEN: &str =
        "the act was done and its outcome could not be written to the audit trail";
    /// The creations could not be looked at, or could not be removed for want of the signer.
    pub const CREATIONS_LEFT: &str =
        "unfinished wiki creations were not removed; the next start tries again";
    /// A wiki needs recovery and was left alone, or recovery could not be done.
    pub const RECOVERY_REFUSES_WRITES: &str = "this wiki refuses writes and serves reads until a person runs `inklkunn wiki recover <the wiki's name> --plan` and decides (`inklkunn status` lists the wikis)";
    /// Recovery is tried again later.
    pub const RECOVERY_LATER: &str =
        "recovery is tried again at the next start or by `inklkunn wiki recover <the wiki's name>`";
    /// Wikis need recovery and recovery could not begin.
    pub const RECOVERY_UNAVAILABLE: &str = "wikis need recovery and it could not begin; they refuse writes until a person runs `inklkunn wiki recover`";
    /// A checkpoint record was not refreshed because the wiki needs recovery.
    pub const CHECKPOINT_NEEDS_RECOVERY: &str = "the checkpoint record of this wiki was not refreshed: the wiki needs recovery; see `inklkunn wiki recover <the wiki's name> --plan`";
    /// A checkpoint record was not refreshed; tried again at the next start.
    pub const CHECKPOINT_LATER: &str =
        "the checkpoint record of this wiki was not refreshed; it is tried again at the next start";
    /// The checkpoints could not be refreshed for want of something shared.
    pub const CHECKPOINTS_LATER: &str =
        "the checkpoint records were not refreshed; they are tried again at the next start";
    /// The writes index of a wiki is built in the background again.
    pub const WRITES_INDEX_RESUMED: &str = "a content hide is in force in this wiki: its index of who wrote each page is built in the background";
    /// The wikis could not be listed to resume the background builds.
    pub const RESUME_NOT_LISTED: &str = "the wikis could not be listed to resume the background build of the writes index; it is built when a hide or a reader asks for it";
    /// The writes index could not be looked at.
    pub const WRITES_INDEX_LATER: &str =
        "its writes index is built when a hide or a reader asks for it";
    /// The wikis could not be listed.
    pub const WIKIS_NOT_LISTED: &str = "the wikis could not be listed; what this step does for each wiki was not done, and it is tried again at the next start";
}

/// A field's name, and the values of the program's own that a field may hold.
pub mod field {
    /// `at`: the step of a recovery that stopped.
    pub const AT: &str = "at";
    /// `bind`: the address the server listens on.
    pub const BIND: &str = "bind";
    /// `confined`: whether prikk is confined by bubblewrap.
    pub const CONFINED: &str = "confined";
    /// `directories`: how many.
    pub const DIRECTORIES: &str = "directories";
    /// `floor`: the oldest prikk this version runs with.
    pub const FLOOR: &str = "floor";
    /// `join`: the join policy that is open.
    pub const JOIN: &str = "join";
    /// `anyone`: the join policy `anyone`.
    pub const JOIN_ANYONE: &str = "anyone";
    /// `provider`: the join policy `provider`.
    pub const JOIN_PROVIDER: &str = "provider";
    /// `loopback`: whether the bind address is a loopback one.
    pub const LOOPBACK: &str = "loopback";
    /// `problem`: what is wrong with a file.
    pub const PROBLEM: &str = "problem";
    /// `group-or-others`: a file can be read or changed by group or others.
    pub const GROUP_OR_OTHERS: &str = "group-or-others";
    /// `foreign-owner`: a file is owned by a user who is neither the server's nor root.
    pub const FOREIGN_OWNER: &str = "foreign-owner";
    /// `signing`: whether the server can sign.
    pub const SIGNING: &str = "signing";
    /// `step`: which step of the start.
    pub const STEP: &str = "step";
    /// `recovery`: the step that recovers wikis.
    pub const STEP_RECOVERY: &str = "recovery";
    /// `checkpoint`: the step that refreshes the checkpoint records.
    pub const STEP_CHECKPOINT: &str = "checkpoint";
    /// `resume`: the step that resumes the background builds.
    pub const STEP_RESUME: &str = "resume";
    /// `steps`: how many steps recovery took.
    pub const STEPS: &str = "steps";
    /// `version`: this program's version.
    pub const VERSION: &str = "version";
    /// `wikis`: how many wikis the store lists.
    pub const WIKIS: &str = "wikis";
    /// `marks`: how many unfinished creations.
    pub const MARKS: &str = "marks";
    /// `files`.
    pub const FILES: &str = "files";
    /// `findings`.
    pub const FINDINGS: &str = "findings";
    /// `down`: a part of the server that does not answer.
    pub const DOWN: &str = "down";
    /// `flagged`.
    pub const FLAGGED: &str = "flagged";
    /// `keys`: the key store, in the health line.
    pub const KEYS: &str = "keys";
    /// `method`: the HTTP method of a request, in the request line.
    pub const METHOD: &str = "method";
    /// `missing`: the key records of a wiki are not there.
    pub const MISSING: &str = "missing";
    /// `no`.
    pub const NO: &str = "no";
    /// `ok`: a part of the server that answers.
    pub const OK: &str = "ok";
    /// `prikk`: prikk, in the health line.
    pub const PRIKK: &str = "prikk";
    /// `reason`.
    pub const REASON: &str = "reason";
    /// `store`: the service store, in the health line.
    pub const STORE: &str = "store";
    /// `unmatched`: the route of a request no route took.
    pub const UNMATCHED: &str = "unmatched";
    /// `what`.
    pub const WHAT: &str = "what";
    /// `word`.
    pub const WORD: &str = "word";
    /// `yes`.
    pub const YES: &str = "yes";
}

/// The HTTP method of a request as a word of the log: **one of a closed set of the program's own words**, never the method the
/// client sent. A method outside the set (a client may send any token it likes) is [`method::OTHER`], so that no text a client wrote
/// can reach a line.
pub mod method {
    use axum::http::Method;

    /// `GET`.
    pub const GET: &str = "GET";
    /// `HEAD`.
    pub const HEAD: &str = "HEAD";
    /// `POST`.
    pub const POST: &str = "POST";
    /// `PUT`.
    pub const PUT: &str = "PUT";
    /// `PATCH`.
    pub const PATCH: &str = "PATCH";
    /// `DELETE`.
    pub const DELETE: &str = "DELETE";
    /// `OPTIONS`.
    pub const OPTIONS: &str = "OPTIONS";
    /// `other`: any method this set does not name (`CONNECT`, `TRACE`, or a word of the client's own making).
    pub const OTHER: &str = "other";

    /// The word of the log for `method`.
    pub fn word(method: &Method) -> &'static str {
        match *method {
            Method::GET => GET,
            Method::HEAD => HEAD,
            Method::POST => POST,
            Method::PUT => PUT,
            Method::PATCH => PATCH,
            Method::DELETE => DELETE,
            Method::OPTIONS => OPTIONS,
            _ => OTHER,
        }
    }
}
