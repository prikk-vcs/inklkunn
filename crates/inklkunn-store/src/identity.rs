//! Accounts and the credentials that reach them (RFC 002 D-1): **what the service keeps** about who may sign
//! in and how. The *work* of authenticating (hashing, throttling, OpenID Connect, sessions' cookies) is
//! `inklkunn-auth`'s; this module is the records and the traits behind which they are stored, so the
//! in-memory and SQLite stores can be held to one set of invariants.
//!
//! What is stored is never a secret in the form a person or a client holds it: a password is an Argon2id
//! PHC string, and a session id or an API token is the SHA-256 of what the client holds. The store sees
//! them as opaque text.

use std::fmt;

use crate::Result;
use crate::access::Scope;
use crate::record::{AccountId, DisplayName, TokenId};

/// A local sign-in name: 3 to 64 characters of `a-z`, `0-9`, `.`, `_` and `-`, starting with a letter or a
/// digit. Sign-in names are case-insensitive, so [`LoginName::parse`] folds ASCII capitals to lower case and
/// the stored form is always the folded one. It is **not** the account's name anywhere a reader sees (that is
/// the display name) and **not** its identity in signed messages (that is the account id).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LoginName(String);

/// Why a sign-in name was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginNameError {
    /// Shorter than 3 or longer than 64 characters.
    Length,
    /// A character other than `a-z`, `0-9`, `.`, `_`, `-` (after folding), or a start that is not a letter
    /// or a digit.
    Characters,
    /// Written like an account id: **a sign-in name is never another account's id** (RFC 013; `account delete <login | id>` takes
    /// either, and must never take one for the other).
    IdShape,
}

impl fmt::Display for LoginNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoginNameError::Length => f.write_str("a sign-in name has 3 to 64 characters"),
            LoginNameError::Characters => f.write_str(
                "a sign-in name uses letters a to z, digits, `.`, `_` and `-`, and starts with a letter or a digit",
            ),
            LoginNameError::IdShape => {
                f.write_str("a sign-in name cannot be written like an account id")
            }
        }
    }
}

impl std::error::Error for LoginNameError {}

impl LoginName {
    /// The shortest and longest sign-in name, in characters.
    pub const LENGTH: std::ops::RangeInclusive<usize> = 3..=64;

    /// Validate (and fold) a sign-in name.
    pub fn parse(s: &str) -> std::result::Result<Self, LoginNameError> {
        let name = Self::read_back(s)?;
        if AccountId::parse(name.as_str()).is_some() {
            return Err(LoginNameError::IdShape);
        }
        Ok(name)
    }

    /// A sign-in name as it may already be stored: [`parse`](Self::parse) **without the refusal of an id's shape**, which holds
    /// for the names made from now on and not for one made before it (a name that is read back is never refused for that).
    pub fn read_back(s: &str) -> std::result::Result<Self, LoginNameError> {
        if !Self::LENGTH.contains(&s.chars().count()) {
            return Err(LoginNameError::Length);
        }
        let folded = s.to_ascii_lowercase();
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
        let starts_well = folded
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        if !starts_well || !folded.chars().all(allowed) {
            return Err(LoginNameError::Characters);
        }
        Ok(LoginName(folded))
    }

    /// The folded text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LoginName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An identity at an OpenID Connect provider: the issuer and the provider's stable subject (the `iss` and
/// `sub` claims). Linking is by this pair and by nothing else; an e-mail address a provider reports is never
/// an identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExternalIdentity {
    issuer: String,
    subject: String,
}

/// Why an external identity was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalIdentityError {
    /// The issuer is empty, longer than 512 bytes, or holds a control character or whitespace.
    Issuer,
    /// The subject is empty, longer than 255 bytes (OpenID Connect Core 2), or holds a control character.
    Subject,
}

impl fmt::Display for ExternalIdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExternalIdentityError::Issuer => f.write_str("the issuer is not acceptable"),
            ExternalIdentityError::Subject => f.write_str("the subject is not acceptable"),
        }
    }
}

impl std::error::Error for ExternalIdentityError {}

impl ExternalIdentity {
    /// Validate an issuer and a subject.
    pub fn new(issuer: &str, subject: &str) -> std::result::Result<Self, ExternalIdentityError> {
        if issuer.is_empty()
            || issuer.len() > 512
            || issuer.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(ExternalIdentityError::Issuer);
        }
        if subject.is_empty() || subject.len() > 255 || subject.chars().any(char::is_control) {
            return Err(ExternalIdentityError::Subject);
        }
        Ok(ExternalIdentity {
            issuer: issuer.to_owned(),
            subject: subject.to_owned(),
        })
    }

    /// The provider's issuer URL.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The provider's subject identifier.
    pub fn subject(&self) -> &str {
        &self.subject
    }
}

/// Is this text shaped like an Argon2id PHC string: `$argon2id$v=19$m=…,t=…,p=…$<salt>$<hash>`? A shape check
/// only (the store holds no cryptography): it stops a placeholder, a hash of another kind or garbage from being
/// stored as if it were a password a sign-in could verify, which would let timing tell that account from one
/// that does not exist.
pub fn looks_like_an_argon2id_hash(s: &str) -> bool {
    if s.len() > 512 || !s.bytes().all(|b| b.is_ascii_graphic()) {
        return false;
    }
    let mut parts = s.split('$');
    let shape = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    );
    let (Some(""), Some("argon2id"), Some(version), Some(params), Some(salt), Some(hash), None) =
        shape
    else {
        return false;
    };
    let version_ok = version
        .strip_prefix("v=")
        .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
    let params_ok = {
        let mut keys = params.split(',').map(|kv| kv.split_once('='));
        ["m", "t", "p"].iter().all(|want| {
            matches!(keys.next(), Some(Some((k, v))) if k == *want && !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        }) && keys.next().is_none()
    };
    let b64 = |t: &str| {
        !t.is_empty()
            && t.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
    };
    version_ok && params_ok && b64(salt) && b64(hash)
}

/// A local password: the sign-in name and the Argon2id PHC string that verifies it. A password without a
/// name, or a name without a password, cannot be stored, so neither can exist half-made.
#[derive(Clone, PartialEq, Eq)]
pub struct LocalCredential {
    /// The sign-in name.
    pub login: LoginName,
    /// The PHC string (`$argon2id$…`). Never a password.
    pub password_hash: String,
}

impl fmt::Debug for LocalCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalCredential")
            .field("login", &self.login)
            .field("password_hash", &"…")
            .finish()
    }
}

/// **What an account is called** (RFC 013 D-9): the name its person chose, or the status of a deleted account. The status is a *kind of
/// value*, never words kept in the store or in history: the store holds no name for a deleted account (the column is `NULL`, and the
/// deletion mark has the tag), and **every surface says it in its own language** through one catalog key (`people.former_member`),
/// from the tag. A name chosen can never take the form of the status ([`crate::is_former_member_form`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountName {
    /// The name the person chose.
    Named(DisplayName),
    /// The account was deleted: shown as a status, never as a name or a link. `tag` is what tells two former members apart: the last
    /// 8 characters of the account's id, lengthened where another deleted account's id ends alike.
    FormerMember {
        /// The tag.
        tag: String,
    },
}

impl AccountName {
    /// The name the person chose, when the account is not deleted.
    #[must_use]
    pub fn named(&self) -> Option<&DisplayName> {
        match self {
            AccountName::Named(name) => Some(name),
            AccountName::FormerMember { .. } => None,
        }
    }

    /// The tag of a deleted account.
    #[must_use]
    pub fn former_member_tag(&self) -> Option<&str> {
        match self {
            AccountName::Named(_) => None,
            AccountName::FormerMember { tag } => Some(tag),
        }
    }

    /// The name as a person who chose it wrote it, or `render` of the tag where the account is deleted: **the one place that decides how a
    /// former member is said** where there is no language of the reader's (a command's own English, a log line).
    pub fn text_or(&self, former_member: impl FnOnce(&str) -> String) -> String {
        match self {
            AccountName::Named(name) => name.as_str().to_owned(),
            AccountName::FormerMember { tag } => former_member(tag),
        }
    }
}

impl AccountName {
    /// The words of a name a person chose; `None` for a former member.
    #[must_use]
    pub fn named_str(&self) -> Option<&str> {
        self.named().map(DisplayName::as_str)
    }

    /// How an account that is not there is called: by its id, as a name (the id is what is known of it).
    #[must_use]
    pub fn by_id(id: &AccountId) -> Self {
        DisplayName::from_record(id.as_str()).map_or_else(
            |_| AccountName::FormerMember {
                tag: crate::former_member_tag(id).to_owned(),
            },
            AccountName::Named,
        )
    }
}

impl From<DisplayName> for AccountName {
    fn from(name: DisplayName) -> Self {
        AccountName::Named(name)
    }
}

/// An account (RFC 002 D-1): who signs in, never what they may do (that is a role grant) and never what
/// they are called in a signed message (that is the id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The opaque id.
    pub id: AccountId,
    /// What readers see it called: the name chosen, or the status of a deleted account.
    pub display_name: AccountName,
    /// The local password, if the account has one. An account may have this, a linked external identity, or
    /// both.
    pub local: Option<LocalCredential>,
    /// Unix seconds.
    pub created_at: i64,
    /// A disabled account cannot sign in or use a token; its history stays attributed to it.
    pub disabled: bool,
}

/// The account records. Every implementation passes the same invariant tests (`tests/invariants.rs`).
pub trait AccountStore: Send + Sync {
    /// Store a new account. [`crate::StoreError::IdTaken`] when the id exists,
    /// [`crate::StoreError::LoginTaken`] when another account has the sign-in name,
    /// [`crate::StoreError::InvalidCredential`] when its password hash is not shaped like an Argon2id string;
    /// nothing is stored then.
    fn add_account(&self, account: &Account) -> Result<()>;
    /// The account with this id.
    fn account(&self, id: &AccountId) -> Result<Option<Account>>;
    /// The account that signs in with this name.
    fn account_by_login(&self, login: &LoginName) -> Result<Option<Account>>;
    /// The account linked to this external identity.
    fn account_by_identity(&self, identity: &ExternalIdentity) -> Result<Option<Account>>;
    /// Link an external identity to an account. Idempotent for the same account;
    /// [`crate::StoreError::IdentityTaken`] when another account holds it,
    /// [`crate::StoreError::AccountNotFound`] when the account is not there.
    fn link_identity(&self, id: &AccountId, identity: &ExternalIdentity, at: i64) -> Result<()>;
    /// Store a new account **and** link an external identity to it, in one step: a person who joins through a
    /// provider has an account exactly when the identity is theirs. [`crate::StoreError::IdentityTaken`] when
    /// another account holds the identity, and the refusals of [`AccountStore::add_account`]; nothing is stored
    /// then.
    fn add_account_with_identity(
        &self,
        account: &Account,
        identity: &ExternalIdentity,
        at: i64,
    ) -> Result<()>;
    /// Replace (or, with `None`, remove) the account's local password.
    /// [`crate::StoreError::AccountNotFound`] when the account is not there (checked first),
    /// [`crate::StoreError::InvalidCredential`] for a hash that is not shaped like an Argon2id string,
    /// [`crate::StoreError::LoginTaken`] when another account has the name.
    fn set_local_credential(
        &self,
        id: &AccountId,
        credential: Option<&LocalCredential>,
    ) -> Result<()>;
    /// Disable or re-enable an account.
    fn set_disabled(&self, id: &AccountId, disabled: bool) -> Result<()>;
    /// Change the name readers see. [`crate::StoreError::AccountNotFound`] when the account is not there.
    fn set_display_name(&self, id: &AccountId, display_name: &DisplayName) -> Result<()>;
}

/// A browser session as stored: the **hash** of the id the cookie holds, the account, the CSRF token that
/// belongs to this session, and when it was made and when it ends.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionRecord {
    /// `sha256$<hex>` of the session id. The id itself is never stored.
    pub id_hash: String,
    /// The account.
    pub account: AccountId,
    /// The synchronizer token that every write made with this session must present.
    pub csrf: String,
    /// Unix seconds.
    pub created_at: i64,
    /// Unix seconds; the session is over at this instant.
    pub expires_at: i64,
}

impl fmt::Debug for SessionRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionRecord")
            .field("account", &self.account)
            .field("created_at", &self.created_at)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// The session records. Every implementation passes the same invariant tests.
pub trait SessionStore: Send + Sync {
    /// Store a session. The hash must be new ([`crate::StoreError::IdTaken`]).
    fn add_session(&self, session: &SessionRecord) -> Result<()>;
    /// The session with this hash, unless it is unknown or over at `now`.
    fn session(&self, id_hash: &str, now: i64) -> Result<Option<SessionRecord>>;
    /// End one session; `true` when it existed.
    fn end_session(&self, id_hash: &str) -> Result<bool>;
    /// End every session of an account (a password change, a disabling); how many there were.
    fn end_sessions_of(&self, id: &AccountId) -> Result<u64>;
    /// The account's sessions that are live at `now`, newest first (added last first).
    fn sessions_of(&self, id: &AccountId, now: i64) -> Result<Vec<SessionRecord>>;
    /// Remove sessions that are over at `now`; how many.
    fn purge_expired_sessions(&self, now: i64) -> Result<u64>;
    /// Keep the `keep` newest sessions of the account that are live at `now` and end every other session of
    /// that account (the older live ones, and any that are over); how many ended. **Newest means added last
    /// to this store**, not the larger `created_at`: a clock that moved backwards must not make a session
    /// that was just made the oldest. One step, so concurrent callers cannot leave more than `keep`.
    fn keep_newest_sessions(&self, id: &AccountId, keep: usize, now: i64) -> Result<u64>;
}

/// An API token as stored (RFC 002 D-1): hashed, scoped, expiring and revocable. The token itself is shown
/// once, when it is issued, and never again.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenRecord {
    /// The token's id, for listing and revoking; not a secret.
    pub id: TokenId,
    /// `sha256$<hex>` of the token.
    pub hash: String,
    /// The account the token acts for.
    pub account: AccountId,
    /// The most the token may do, before it is intersected with the account's role.
    pub scope: Scope,
    /// What the owner called it (one line, at most 80 characters).
    pub label: String,
    /// Unix seconds.
    pub created_at: i64,
    /// Unix seconds; `None` for a token that does not expire.
    pub expires_at: Option<i64>,
    /// Unix seconds; set once, when the token was revoked.
    pub revoked_at: Option<i64>,
}

impl fmt::Debug for TokenRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenRecord")
            .field("id", &self.id)
            .field("account", &self.account)
            .field("scope", &self.scope)
            .field("label", &self.label)
            .field("expires_at", &self.expires_at)
            .field("revoked_at", &self.revoked_at)
            .finish_non_exhaustive()
    }
}

/// A token label as stored: one line of at most 80 characters, control characters made `?`.
pub fn clean_label(s: &str) -> String {
    s.chars()
        .map(|c| {
            if crate::record::is_line_or_control(c) {
                '?'
            } else {
                c
            }
        })
        .take(80)
        .collect()
}

/// The token records. Every implementation passes the same invariant tests.
pub trait TokenStore: Send + Sync {
    /// Store a token. The id and the hash must be new ([`crate::StoreError::IdTaken`]).
    fn add_token(&self, token: &TokenRecord) -> Result<()>;
    /// The token with this hash, whatever its state (the caller decides about expiry and revocation).
    fn token_by_hash(&self, hash: &str) -> Result<Option<TokenRecord>>;
    /// An account's tokens, oldest first.
    fn tokens_of(&self, account: &AccountId) -> Result<Vec<TokenRecord>>;
    /// Revoke the account's token `id` at `at`; `true` when it existed, was the account's and was not
    /// already revoked. A token of another account is never touched (so a revocation can be offered a
    /// guessed id harmlessly).
    fn revoke_token(&self, account: &AccountId, id: &TokenId, at: i64) -> Result<bool>;
    /// Revoke every live token of the account at `at` (a credential recovery, a disabling); how many.
    fn revoke_tokens_of(&self, account: &AccountId, at: i64) -> Result<u64>;
}

/// What a password change does to an account's records, **in one step**: the credential, the sessions and
/// the tokens change together or not at all (corrections H5). Three separate calls could leave the password
/// changed with the old sessions alive, or the sessions ended with the password unchanged.
pub trait CredentialStore: Send + Sync {
    /// Replace the local credential of `id`, end **every** session of the account, revoke every live token of
    /// it at `at`, and add `session` (the one the person who changed the password continues with), all in one
    /// step. Refusals, in this order, as [`AccountStore::set_local_credential`] and
    /// [`SessionStore::add_session`] give them: [`crate::StoreError::AccountNotFound`] (also when `session` is
    /// not the account's), [`crate::StoreError::InvalidCredential`], [`crate::StoreError::LoginTaken`], and
    /// [`crate::StoreError::IdTaken`] when another account holds the session's hash. **Any refusal or failure
    /// leaves the old credential, the old sessions and the old tokens exactly as they were.**
    fn change_credential(
        &self,
        id: &AccountId,
        credential: &LocalCredential,
        session: &SessionRecord,
        at: i64,
    ) -> Result<()>;
}

#[cfg(test)]
mod tests;
