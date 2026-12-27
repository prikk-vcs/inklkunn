//! The SQLite accounts, sessions and tokens (schema version 4).

use rusqlite::{OptionalExtension, Row, TransactionBehavior, params};

use super::{SqliteStore, backend};
use crate::access::Scope;
use crate::identity::{
    Account, AccountName, AccountStore, CredentialStore, ExternalIdentity, LocalCredential,
    LoginName, SessionRecord, SessionStore, TokenRecord, TokenStore, clean_label,
    looks_like_an_argon2id_hash,
};
use crate::record::{AccountId, DisplayName, TokenId};
use crate::{Result, StoreError};

fn invalid(what: &str) -> rusqlite::Error {
    rusqlite::Error::InvalidColumnType(0, what.to_owned(), rusqlite::types::Type::Text)
}

/// Which uniqueness rule refused an insert or an update, read from SQLite's own message.
fn refusal(e: &rusqlite::Error) -> Option<&str> {
    let rusqlite::Error::SqliteFailure(code, Some(msg)) = e else {
        return None;
    };
    (code.code == rusqlite::ErrorCode::ConstraintViolation).then_some(msg.as_str())
}

fn map_account_write(
    e: rusqlite::Error,
    account: &AccountId,
    login: Option<&LoginName>,
) -> StoreError {
    match refusal(&e) {
        Some(m) if m.contains("accounts.login") => {
            StoreError::LoginTaken(login.map(ToString::to_string).unwrap_or_default())
        }
        Some(m) if m.contains("accounts.id") => StoreError::IdTaken(account.to_string()),
        _ => backend(e),
    }
}

/// Does a row exist? (One probe inside the caller's transaction.)
fn exists(tx: &rusqlite::Transaction<'_>, sql: &str, value: &str) -> Result<bool> {
    tx.query_row(sql, params![value], |_| Ok(()))
        .optional()
        .map(|found| found.is_some())
        .map_err(backend)
}

/// Add an account inside the caller's transaction (the account store's `add_account` and an invitation's
/// redemption share it). The password hash has been checked by the caller.
pub(super) fn insert_account(tx: &rusqlite::Transaction<'_>, account: &Account) -> Result<()> {
    let login = account.local.as_ref().map(|l| &l.login);
    // The id is checked before the name, so the refusal does not depend on which index SQLite
    // happens to trip first (the in-memory store answers in this order too).
    if exists(
        tx,
        "SELECT 1 FROM accounts WHERE id = ?1",
        account.id.as_str(),
    )? {
        return Err(StoreError::IdTaken(account.id.to_string()));
    }
    if let Some(login) = login
        && exists(
            tx,
            "SELECT 1 FROM accounts WHERE login = ?1",
            login.as_str(),
        )?
    {
        return Err(StoreError::LoginTaken(login.to_string()));
    }
    tx.execute(
        "INSERT INTO accounts (id, display_name, login, password_hash, created_at, disabled) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            account.id.as_str(),
            // A deleted account is never written: the status is what a deletion leaves, not a name that is given.
            account
                .display_name
                .named()
                .ok_or(StoreError::AccountDeleted)?
                .as_str(),
            login.map(LoginName::as_str),
            account.local.as_ref().map(|l| l.password_hash.as_str()),
            account.created_at,
            i64::from(account.disabled),
        ],
    )
    .map_err(|e| map_account_write(e, &account.id, login))?;
    Ok(())
}

/// The account an external identity is linked to, inside the caller's transaction.
fn identity_owner(
    tx: &rusqlite::Transaction<'_>,
    identity: &ExternalIdentity,
) -> Result<Option<String>> {
    tx.query_row(
        "SELECT account_id FROM account_identities WHERE issuer = ?1 AND subject = ?2",
        params![identity.issuer(), identity.subject()],
        |r| r.get(0),
    )
    .optional()
    .map_err(backend)
}

/// Link an external identity to an account that exists, inside the caller's transaction: idempotent for the
/// same account, [`StoreError::IdentityTaken`] for another's. (The account store's `link_identity` and the steps
/// that make an account with its identity share it.)
pub(super) fn insert_link(
    tx: &rusqlite::Transaction<'_>,
    id: &AccountId,
    identity: &ExternalIdentity,
    at: i64,
) -> Result<()> {
    match identity_owner(tx, identity)? {
        Some(o) if o == id.as_str() => return Ok(()),
        Some(_) => return Err(StoreError::IdentityTaken),
        None => {}
    }
    tx.execute(
        "INSERT INTO account_identities (issuer, subject, account_id, linked_at) VALUES (?1, ?2, ?3, ?4)",
        params![identity.issuer(), identity.subject(), id.as_str(), at],
    )
    .map_err(backend)?;
    Ok(())
}

/// The columns of an account row, with **the tag of a deleted account's mark** where the store has the marks (version 20, made when the first
/// removal or deletion ran): an account whose name is `NULL` is a former member, and the mark says which.
fn account_columns(conn: &rusqlite::Connection) -> Result<&'static str> {
    let marked: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'account_deletions')",
            [],
            |r| r.get(0),
        )
        .map_err(backend)?;
    Ok(if marked {
        "id, display_name, login, password_hash, created_at, disabled, \
         (SELECT tag FROM account_deletions WHERE account_id = accounts.id)"
    } else {
        "id, display_name, login, password_hash, created_at, disabled, NULL"
    })
}

fn row_to_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    let id: String = row.get(0)?;
    let display_name: Option<String> = row.get(1)?;
    let tag: Option<String> = row.get(6)?;
    let login: Option<String> = row.get(2)?;
    let hash: Option<String> = row.get(3)?;
    let disabled: i64 = row.get(5)?;
    let local = match (login, hash) {
        (Some(login), Some(password_hash)) => Some(LocalCredential {
            login: LoginName::read_back(&login).map_err(|_| invalid("login"))?,
            password_hash,
        }),
        (None, None) => None,
        _ => return Err(invalid("login/password_hash")),
    };
    Ok(Account {
        id: AccountId::parse(&id).ok_or_else(|| invalid("id"))?,
        // A name is `NULL` only where the account was deleted, and the mark has the tag: anything else is a row that is not ours.
        display_name: match (display_name, tag) {
            (Some(name), None) => AccountName::Named(
                DisplayName::from_record(&name).map_err(|_| invalid("display_name"))?,
            ),
            (None, Some(tag)) => AccountName::FormerMember { tag },
            _ => return Err(invalid("display_name")),
        },
        local,
        created_at: row.get(4)?,
        disabled: disabled != 0,
    })
}

impl SqliteStore {
    /// Can the account sign in now: it is not disabled, and it has a sign-in name with a password or a linked identity? (An
    /// account deletion refuses to take the last such administrator of a wiki, RFC 013 D-9.)
    pub fn can_sign_in(&self, id: &AccountId) -> Result<bool> {
        self.with(|conn| {
            conn.query_row(
                "SELECT disabled = 0 AND (login IS NOT NULL \
                 OR EXISTS (SELECT 1 FROM account_identities i WHERE i.account_id = accounts.id)) \
                 FROM accounts WHERE id = ?1",
                params![id.as_str()],
                |r| r.get::<_, bool>(0),
            )
            .optional()
            .map(|found| found.unwrap_or(false))
            .map_err(backend)
        })
    }

    fn account_where(&self, clause: &str, value: &str) -> Result<Option<Account>> {
        self.with(|conn| {
            conn.query_row(
                &format!(
                    "SELECT {} FROM accounts WHERE {clause}",
                    account_columns(conn)?
                ),
                params![value],
                row_to_account,
            )
            .optional()
            .map_err(backend)
        })
    }
}

impl AccountStore for SqliteStore {
    fn add_account(&self, account: &Account) -> Result<()> {
        if let Some(local) = &account.local
            && !looks_like_an_argon2id_hash(&local.password_hash)
        {
            return Err(StoreError::InvalidCredential);
        }
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            insert_account(&tx, account)?;
            tx.commit().map_err(backend)
        })
    }

    fn account(&self, id: &AccountId) -> Result<Option<Account>> {
        self.account_where("id = ?1", id.as_str())
    }

    fn account_by_login(&self, login: &LoginName) -> Result<Option<Account>> {
        self.account_where("login = ?1", login.as_str())
    }

    fn account_by_identity(&self, identity: &ExternalIdentity) -> Result<Option<Account>> {
        self.with(|conn| {
            conn.query_row(
                &format!(
                    "SELECT {} FROM accounts WHERE id = \
                     (SELECT account_id FROM account_identities WHERE issuer = ?1 AND subject = ?2)",
                    account_columns(conn)?
                ),
                params![identity.issuer(), identity.subject()],
                row_to_account,
            )
            .optional()
            .map_err(backend)
        })
    }

    fn link_identity(&self, id: &AccountId, identity: &ExternalIdentity, at: i64) -> Result<()> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            if !exists(&tx, "SELECT 1 FROM accounts WHERE id = ?1", id.as_str())? {
                return Err(StoreError::AccountNotFound);
            }
            insert_link(&tx, id, identity, at)?;
            tx.commit().map_err(backend)
        })
    }

    fn add_account_with_identity(
        &self,
        account: &Account,
        identity: &ExternalIdentity,
        at: i64,
    ) -> Result<()> {
        if let Some(local) = &account.local
            && !looks_like_an_argon2id_hash(&local.password_hash)
        {
            return Err(StoreError::InvalidCredential);
        }
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            // The identity is looked at first: a taken one must leave no account behind.
            if identity_owner(&tx, identity)?.is_some() {
                return Err(StoreError::IdentityTaken);
            }
            insert_account(&tx, account)?;
            insert_link(&tx, &account.id, identity, at)?;
            tx.commit().map_err(backend)
        })
    }

    fn set_local_credential(
        &self,
        id: &AccountId,
        credential: Option<&LocalCredential>,
    ) -> Result<()> {
        let login = credential.map(|c| &c.login);
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            // The same order as the in-memory store: the account, then the hash, then the name.
            if !exists(&tx, "SELECT 1 FROM accounts WHERE id = ?1", id.as_str())? {
                return Err(StoreError::AccountNotFound);
            }
            if let Some(c) = credential {
                if !looks_like_an_argon2id_hash(&c.password_hash) {
                    return Err(StoreError::InvalidCredential);
                }
                let owner: Option<String> = tx
                    .query_row(
                        "SELECT id FROM accounts WHERE login = ?1",
                        params![c.login.as_str()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(backend)?;
                if owner.as_deref().is_some_and(|o| o != id.as_str()) {
                    return Err(StoreError::LoginTaken(c.login.to_string()));
                }
            }
            tx.execute(
                "UPDATE accounts SET login = ?1, password_hash = ?2 WHERE id = ?3",
                params![
                    login.map(LoginName::as_str),
                    credential.map(|c| c.password_hash.as_str()),
                    id.as_str()
                ],
            )
            .map_err(|e| map_account_write(e, id, login))?;
            tx.commit().map_err(backend)
        })
    }

    fn set_disabled(&self, id: &AccountId, disabled: bool) -> Result<()> {
        self.with(|conn| {
            let n = conn
                .execute(
                    "UPDATE accounts SET disabled = ?1 WHERE id = ?2",
                    params![i64::from(disabled), id.as_str()],
                )
                .map_err(backend)?;
            if n == 0 {
                return Err(StoreError::AccountNotFound);
            }
            Ok(())
        })
    }

    fn set_display_name(&self, id: &AccountId, display_name: &DisplayName) -> Result<()> {
        self.with(|conn| {
            let n = conn
                .execute(
                    "UPDATE accounts SET display_name = ?1 WHERE id = ?2",
                    params![display_name.as_str(), id.as_str()],
                )
                .map_err(backend)?;
            if n == 0 {
                return Err(StoreError::AccountNotFound);
            }
            Ok(())
        })
    }
}

fn row_to_session(row: &Row<'_>) -> rusqlite::Result<SessionRecord> {
    let account: String = row.get(1)?;
    Ok(SessionRecord {
        id_hash: row.get(0)?,
        account: AccountId::parse(&account).ok_or_else(|| invalid("account_id"))?,
        csrf: row.get(2)?,
        created_at: row.get(3)?,
        expires_at: row.get(4)?,
    })
}

impl SessionStore for SqliteStore {
    fn add_session(&self, session: &SessionRecord) -> Result<()> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            if !exists(
                &tx,
                "SELECT 1 FROM accounts WHERE id = ?1",
                session.account.as_str(),
            )? {
                return Err(StoreError::AccountNotFound);
            }
            if exists(
                &tx,
                "SELECT 1 FROM sessions WHERE id_hash = ?1",
                &session.id_hash,
            )? {
                return Err(StoreError::IdTaken("session".to_owned()));
            }
            tx.execute(
                "INSERT INTO sessions (id_hash, account_id, csrf, created_at, expires_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    session.id_hash,
                    session.account.as_str(),
                    session.csrf,
                    session.created_at,
                    session.expires_at
                ],
            )
            .map_err(backend)?;
            tx.commit().map_err(backend)
        })
    }

    fn session(&self, id_hash: &str, now: i64) -> Result<Option<SessionRecord>> {
        self.with(|conn| {
            conn.query_row(
                "SELECT id_hash, account_id, csrf, created_at, expires_at FROM sessions \
                 WHERE id_hash = ?1 AND expires_at > ?2",
                params![id_hash, now],
                row_to_session,
            )
            .optional()
            .map_err(backend)
        })
    }

    fn end_session(&self, id_hash: &str) -> Result<bool> {
        self.with(|conn| {
            conn.execute("DELETE FROM sessions WHERE id_hash = ?1", params![id_hash])
                .map(|n| n > 0)
                .map_err(backend)
        })
    }

    fn end_sessions_of(&self, id: &AccountId) -> Result<u64> {
        self.with(|conn| {
            conn.execute(
                "DELETE FROM sessions WHERE account_id = ?1",
                params![id.as_str()],
            )
            .map(|n| n as u64)
            .map_err(backend)
        })
    }

    fn sessions_of(&self, id: &AccountId, now: i64) -> Result<Vec<SessionRecord>> {
        self.with(|conn| {
            // The row id grows with every insert, which is "added last".
            let mut stmt = conn
                .prepare(
                    "SELECT id_hash, account_id, csrf, created_at, expires_at FROM sessions \
                     WHERE account_id = ?1 AND expires_at > ?2 ORDER BY rowid DESC",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(params![id.as_str(), now], row_to_session)
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(backend)
        })
    }

    fn purge_expired_sessions(&self, now: i64) -> Result<u64> {
        self.with(|conn| {
            conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", params![now])
                .map(|n| n as u64)
                .map_err(backend)
        })
    }

    fn keep_newest_sessions(&self, id: &AccountId, keep: usize, now: i64) -> Result<u64> {
        let keep = i64::try_from(keep).unwrap_or(i64::MAX);
        self.with(|conn| {
            // One statement, so it is atomic. The row id grows with every insert, which is "added last".
            conn.execute(
                "DELETE FROM sessions WHERE account_id = ?1 AND rowid NOT IN \
                 (SELECT rowid FROM sessions WHERE account_id = ?1 AND expires_at > ?2 \
                  ORDER BY rowid DESC LIMIT ?3)",
                params![id.as_str(), now, keep],
            )
            .map(|n| n as u64)
            .map_err(backend)
        })
    }
}

const TOKEN_COLUMNS: &str =
    "id, hash, account_id, scope, label, created_at, expires_at, revoked_at";

fn row_to_token(row: &Row<'_>) -> rusqlite::Result<TokenRecord> {
    let id: String = row.get(0)?;
    let account: String = row.get(2)?;
    let scope: String = row.get(3)?;
    Ok(TokenRecord {
        id: TokenId::parse(&id).ok_or_else(|| invalid("id"))?,
        hash: row.get(1)?,
        account: AccountId::parse(&account).ok_or_else(|| invalid("account_id"))?,
        scope: Scope::parse(&scope).ok_or_else(|| invalid("scope"))?,
        label: row.get(4)?,
        created_at: row.get(5)?,
        expires_at: row.get(6)?,
        revoked_at: row.get(7)?,
    })
}

impl TokenStore for SqliteStore {
    fn add_token(&self, token: &TokenRecord) -> Result<()> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            if !exists(&tx, "SELECT 1 FROM accounts WHERE id = ?1", token.account.as_str())? {
                return Err(StoreError::AccountNotFound);
            }
            if exists(&tx, "SELECT 1 FROM api_tokens WHERE id = ?1", token.id.as_str())? {
                return Err(StoreError::IdTaken(token.id.to_string()));
            }
            if exists(&tx, "SELECT 1 FROM api_tokens WHERE hash = ?1", &token.hash)? {
                return Err(StoreError::IdTaken("token".to_owned()));
            }
            tx.execute(
                "INSERT INTO api_tokens (id, hash, account_id, scope, label, created_at, expires_at, revoked_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    token.id.as_str(),
                    token.hash,
                    token.account.as_str(),
                    token.scope.as_str(),
                    clean_label(&token.label),
                    token.created_at,
                    token.expires_at,
                    token.revoked_at
                ],
            )
            .map_err(backend)?;
            tx.commit().map_err(backend)
        })
    }

    fn token_by_hash(&self, hash: &str) -> Result<Option<TokenRecord>> {
        self.with(|conn| {
            conn.query_row(
                &format!("SELECT {TOKEN_COLUMNS} FROM api_tokens WHERE hash = ?1"),
                params![hash],
                row_to_token,
            )
            .optional()
            .map_err(backend)
        })
    }

    fn tokens_of(&self, account: &AccountId) -> Result<Vec<TokenRecord>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {TOKEN_COLUMNS} FROM api_tokens WHERE account_id = ?1 ORDER BY created_at, rowid"
                ))
                .map_err(backend)?;
            let rows = stmt
                .query_map(params![account.as_str()], row_to_token)
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(backend)
        })
    }

    fn revoke_token(&self, account: &AccountId, id: &TokenId, at: i64) -> Result<bool> {
        self.with(|conn| {
            conn.execute(
                "UPDATE api_tokens SET revoked_at = ?1 \
                 WHERE id = ?2 AND account_id = ?3 AND revoked_at IS NULL",
                params![at, id.as_str(), account.as_str()],
            )
            .map(|n| n > 0)
            .map_err(backend)
        })
    }

    fn revoke_tokens_of(&self, account: &AccountId, at: i64) -> Result<u64> {
        self.with(|conn| {
            conn.execute(
                "UPDATE api_tokens SET revoked_at = ?1 WHERE account_id = ?2 AND revoked_at IS NULL",
                params![at, account.as_str()],
            )
            .map(|n| n as u64)
            .map_err(backend)
        })
    }
}

impl CredentialStore for SqliteStore {
    fn change_credential(
        &self,
        id: &AccountId,
        credential: &LocalCredential,
        session: &SessionRecord,
        at: i64,
    ) -> Result<()> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            if !exists(&tx, "SELECT 1 FROM accounts WHERE id = ?1", id.as_str())?
                || session.account != *id
            {
                return Err(StoreError::AccountNotFound);
            }
            if !looks_like_an_argon2id_hash(&credential.password_hash) {
                return Err(StoreError::InvalidCredential);
            }
            let owner: Option<String> = tx
                .query_row(
                    "SELECT id FROM accounts WHERE login = ?1",
                    params![credential.login.as_str()],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)?;
            if owner.as_deref().is_some_and(|o| o != id.as_str()) {
                return Err(StoreError::LoginTaken(credential.login.to_string()));
            }
            // From here on, a refusal drops the transaction and undoes every statement before it.
            tx.execute(
                "UPDATE accounts SET login = ?1, password_hash = ?2 WHERE id = ?3",
                params![
                    credential.login.as_str(),
                    credential.password_hash.as_str(),
                    id.as_str()
                ],
            )
            .map_err(|e| map_account_write(e, id, Some(&credential.login)))?;
            tx.execute(
                "DELETE FROM sessions WHERE account_id = ?1",
                params![id.as_str()],
            )
            .map_err(backend)?;
            tx.execute(
                "UPDATE api_tokens SET revoked_at = ?1 WHERE account_id = ?2 AND revoked_at IS NULL",
                params![at, id.as_str()],
            )
            .map_err(backend)?;
            if exists(
                &tx,
                "SELECT 1 FROM sessions WHERE id_hash = ?1",
                &session.id_hash,
            )? {
                return Err(StoreError::IdTaken("session".to_owned()));
            }
            tx.execute(
                "INSERT INTO sessions (id_hash, account_id, csrf, created_at, expires_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    session.id_hash,
                    session.account.as_str(),
                    session.csrf,
                    session.created_at,
                    session.expires_at
                ],
            )
            .map_err(backend)?;
            tx.commit().map_err(backend)
        })
    }
}

#[cfg(test)]
mod tests;
