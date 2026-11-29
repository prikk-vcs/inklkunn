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
}

/// The program's own sentences that tell the operator what to do (`Line::says`): fixed text, built from nothing that happened.
pub mod sentence {
    /// What the operator does about a wiki whose key records are missing (RFC 012 D-6), as `inklkunn status` says it after the
    /// wiki's name.
    pub const KEYS_MISSING_ACTION: &str =
        "restore the key directory from a backup (KEYS.md); re-keying is not available yet";
    /// The same, as a log line says it: the wiki is the line's `wiki`.
    pub const KEYS_MISSING: &str = "the key records of this wiki are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet";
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
}

/// A field's name, and the values of the program's own that a field may hold.
pub mod field {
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
