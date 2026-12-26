//! Each account's tokens (plan §2.5 Tokens): the access token from the
//! keyring while it has five minutes left, else one refresh behind the
//! account's lock, so ten callers refresh once. Linear rotates the refresh
//! token: the new pair is stored, in one keyring entry, before its access
//! token is used. A refused refresh marks the account Reconnect required;
//! its rows stay cached.

use std::sync::Arc;

use ensemblr_core::fleet::refresh::{RefreshStep, refresh_step};
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::oauth::Tokens;
use ensemblr_linear::{LinearError, Token, oauth};
use ensemblr_protocol::Failure;
use ensemblr_secrets::Secret;
use serde::{Deserialize, Serialize};

use super::problem::Problem;
use super::{accounts, now_ms};
use crate::integrations::keyring::Keyring;
use crate::integrations::local::keys;
use crate::shared::Shared;
use crate::state::lock;

/// How long before it expires an access token is refreshed.
const MARGIN_MS: i64 = 5 * 60 * 1000;

/// When `tokens` expire on this Machine's clock.
pub(super) fn expires_at(tokens: &Tokens) -> i64 {
    let lives = i64::try_from(tokens.expires_in.saturating_mul(1000)).unwrap_or(i64::MAX);
    now_ms().saturating_add(lives)
}

/// An account's two tokens, either of them absent when the keyring lacks it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Pair {
    pub(crate) access: Option<Token>,
    pub(crate) refresh: Option<Token>,
}

/// A [`Pair`] as its keyring entry spells it, in JSON.
#[derive(Serialize, Deserialize)]
struct Entry<T> {
    access: Option<T>,
    refresh: Option<T>,
}

/// Reads `account`'s tokens from `keyring`: one entry, or the two it had
/// before that. An entry nothing can decode holds no token, so the account
/// asks to be connected again.
///
/// # Errors
///
/// Returns a keyring failure, which never counts as an absent token.
pub(crate) async fn pair(keyring: &Keyring, account: LinearAccountId) -> Result<Pair, Failure> {
    let key = keys::linear_tokens(account);
    let mut entry = keyring.get(&key).await?;
    if entry.is_none() {
        let [access, refresh] = keys::linear_apart(account);
        let [again, access, refresh] = keyring.get_together([&key, &access, &refresh]).await?;
        if again.is_none() {
            let token = |secret: Option<Secret>| {
                secret
                    .as_ref()
                    .and_then(Secret::as_str)
                    .map(|token| Token::new(token.to_owned()))
            };
            return Ok(Pair {
                access: token(access),
                refresh: token(refresh),
            });
        }
        entry = again;
    }
    let entry = entry
        .as_ref()
        .and_then(Secret::as_str)
        .and_then(|text| serde_json::from_str::<Entry<String>>(text).ok());
    Ok(entry.map_or_else(Pair::default, |entry| Pair {
        access: entry.access.map(Token::new),
        refresh: entry.refresh.map(Token::new),
    }))
}

/// Stores `pair` as `account`'s one entry in `keyring`, then runs `commit`,
/// whose failure puts the entry back as it was. The two entries an account
/// had before go last: until then the new one wins over them, and one that
/// can't be deleted goes with the next pair.
///
/// # Errors
///
/// Returns a keyring failure or `commit`'s.
pub(crate) async fn keep_pair(
    keyring: &Keyring,
    account: LinearAccountId,
    pair: &Pair,
    commit: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    let entry = serde_json::to_string(&Entry {
        access: pair.access.as_ref().map(Token::expose),
        refresh: pair.refresh.as_ref().map(Token::expose),
    })
    .map_err(|_| Failure::Internal)?;
    let label = format!("Ensemblr: Linear tokens ({account})");
    keyring
        .set_and_commit(
            &keys::linear_tokens(account),
            &label,
            &Secret::from(entry),
            commit,
        )
        .await?;
    for apart in keys::linear_apart(account) {
        if let Err(error) = keyring.delete(&apart).await {
            tracing::warn!(%error, "couldn't remove a Linear token's old entry");
        }
    }
    Ok(())
}

/// Returns `account`'s access token from `shared`, refreshing when due.
/// # Errors
/// Returns the account's waiting, authentication, keyring or service problem.
pub(crate) async fn access(
    shared: &Arc<Shared>,
    account: LinearAccountId,
) -> Result<Token, Problem> {
    let row = accounts::get(shared, account).ok_or(Problem::NotConnected)?;
    if row.reconnect {
        return Err(Problem::ReconnectRequired);
    }
    if row.waiting {
        return refresh(shared, account, None).await;
    }
    if row.access_expires_at.saturating_sub(now_ms()) > MARGIN_MS
        && let Some(token) = stored(shared, account).await?.access
    {
        return Ok(token);
    }
    refresh(shared, account, None).await
}

/// A fresh access token for `account`, after `stale` was refused (or
/// because the stored one is about to expire): unless another caller
/// refreshed while this one waited for the lock, one refresh on `shared`.
/// Returns the newest usable token.
/// # Errors
/// Returns waiting, authentication, keyring or service failures.
pub(crate) async fn refresh(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    stale: Option<&Token>,
) -> Result<Token, Problem> {
    let gate = Arc::clone(
        lock(&shared.integrations.linear.refreshing)
            .entry(account)
            .or_default(),
    );
    let _held = gate.lock().await;
    let row = accounts::get(shared, account).ok_or(Problem::NotConnected)?;
    if row.reconnect {
        return Err(Problem::ReconnectRequired);
    }
    let current = stored(shared, account).await?.access;
    let fresh = row.access_expires_at.saturating_sub(now_ms()) > MARGIN_MS;
    if let Some(current) = &current
        && fresh
        && !row.waiting
        && stale.is_none_or(|stale| stale != current)
    {
        return Ok(current.clone());
    }
    let was_waiting = row.waiting;
    let fleet = crate::fleet::items::me(shared);
    let asked = crate::fleet::ask_members(shared).await.about(&row.item());
    after_asking(shared, account, current.as_ref(), was_waiting, fleet, asked).await
}

/// Returns `account`'s newer pair from `shared`, or refreshes its snapshot.
/// `current` and `was_waiting` describe it before asking `fleet`; `asked`
/// counts the members reached.
/// # Errors
/// Returns waiting, authentication, keyring or service problems.
async fn after_asking(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    current: Option<&Token>,
    was_waiting: bool,
    fleet: Option<ensemblr_core::fleet::MachineKey>,
    asked: ensemblr_core::fleet::refresh::Asked,
) -> Result<Token, Problem> {
    let guard = lock_items(shared, fleet).await;
    if crate::fleet::items::me(shared) != fleet {
        return Err(Problem::NotConnected);
    }
    let row = accounts::get(shared, account).ok_or(Problem::NotConnected)?;
    if row.reconnect {
        return Err(Problem::ReconnectRequired);
    }
    let held = stored(shared, account).await?;
    if (!row.waiting && was_waiting)
        || held
            .access
            .as_ref()
            .is_some_and(|token| current != Some(token))
    {
        return held.access.ok_or(Problem::NotConnected);
    }
    if row.waiting {
        return Err(refused(shared, account, asked));
    }
    match refresh_step(asked, false) {
        RefreshStep::Refresh => {}
        RefreshStep::Wait => return Err(Problem::WaitingForFleet),
        RefreshStep::ReconnectRequired => return Err(refused(shared, account, asked)),
    }
    let Some(refresh) = held.refresh else {
        return Err(refused(shared, account, asked));
    };
    let client_id = row
        .client_id
        .clone()
        .or_else(|| super::client_id(shared))
        .ok_or(Problem::NotConnected)?;
    let key = row.item();
    let renewal = Renewal {
        account,
        fleet,
        key,
        client_id,
        refresh,
    };
    drop(guard);
    renewal.run(shared, asked).await
}

/// `shared`'s Fleet item lock when this Machine is in a Fleet, as `fleet`'s
/// key says, for the caller to hold over its reads and writes of a shared
/// account; nothing to hold outside one.
async fn lock_items(
    shared: &Shared,
    fleet: Option<ensemblr_core::fleet::MachineKey>,
) -> Option<tokio::sync::MutexGuard<'_, ()>> {
    if fleet.is_some() {
        Some(shared.fleet.items.lock().await)
    } else {
        None
    }
}

/// What one refresh started from; token Debug is redacted.
struct Renewal {
    account: LinearAccountId,
    fleet: Option<ensemblr_core::fleet::MachineKey>,
    key: ensemblr_core::fleet::sync::ItemKey,
    client_id: String,
    refresh: Token,
}

impl Renewal {
    /// Refreshes this snapshot against `shared`'s Linear after `asked` members.
    /// Returns the new access token, or one received while the request ran.
    /// # Errors
    /// Returns waiting, authentication, keyring or service problems.
    async fn run(
        self,
        shared: &Arc<Shared>,
        asked: ensemblr_core::fleet::refresh::Asked,
    ) -> Result<Token, Problem> {
        let endpoints = shared
            .config
            .integrations
            .linear
            .clone()
            .ok_or(Problem::NotConnected)?;
        match oauth::refresh(&endpoints, &self.client_id, &self.refresh).await {
            Ok(tokens) => self.store(shared, tokens).await,
            Err(LinearError::InvalidGrant | LinearError::Denied) => {
                let _guard = lock_items(shared, self.fleet).await;
                if let Some(newer) = self.newer(shared).await? {
                    return Ok(newer);
                }
                Err(refused(shared, self.account, asked))
            }
            Err(error) => Err(Problem::of(error)),
        }
    }

    /// Returns the access token `shared` holds if another pair replaced the one
    /// this refresh sent, which its refresh token tells.
    /// Inside a Fleet the caller holds the item lock through the following write.
    /// # Errors
    /// Returns `NotConnected` after removal, or `Unreachable` for a failed read.
    async fn newer(&self, shared: &Shared) -> Result<Option<Token>, Problem> {
        if crate::fleet::items::me(shared) != self.fleet
            || accounts::get(shared, self.account).is_none()
        {
            return Err(Problem::NotConnected);
        }
        let held = stored(shared, self.account).await?;
        if held.refresh.as_ref() == Some(&self.refresh) {
            return Ok(None);
        }
        held.access.map(Some).ok_or(Problem::NotConnected)
    }

    /// Stores `tokens` in `shared` only while this snapshot is current, then
    /// passes the pair on without waiting for the members' answers, so a
    /// sleeping one can't hold up the caller. Returns the newest access token.
    /// # Errors
    /// Returns removal, keyring or storage problems.
    async fn store(self, shared: &Arc<Shared>, tokens: Tokens) -> Result<Token, Problem> {
        let guard = lock_items(shared, self.fleet).await;
        if let Some(newer) = self.newer(shared).await? {
            return Ok(newer);
        }
        let pair = Pair {
            access: Some(tokens.access.clone()),
            refresh: tokens
                .refresh
                .clone()
                .or_else(|| Some(self.refresh.clone())),
        };
        keep_pair(&shared.integrations.keyring, self.account, &pair, || Ok(()))
            .await
            .map_err(|_| Problem::Unreachable)?;
        shared.state.store().local(|sql| {
            sql.execute("UPDATE linear_accounts SET access_expires_at = ?2, state = 'connected', client_id = ?3 WHERE id = ?1", rusqlite::params![self.account.to_string(), expires_at(&tokens), self.client_id])?;
            if let Some(me) = self.fleet { crate::fleet::items::renew(sql, &self.key, self.account, me, expires_at(&tokens))?; }
            Ok(())
        }).map_err(|_| Problem::Unreachable)?;
        drop(guard);
        if self.fleet.is_some() {
            let shared = Arc::clone(shared);
            shared
                .tasks
                .clone()
                .spawn(async move { crate::fleet::ask_members(&shared).await });
        }
        Ok(tokens.access)
    }
}

/// Marks a refused `account` of `shared` after `asked`, returning its problem.
fn refused(
    shared: &Shared,
    account: LinearAccountId,
    asked: ensemblr_core::fleet::refresh::Asked,
) -> Problem {
    match refresh_step(asked, true) {
        RefreshStep::Wait => {
            if let Err(error) = accounts::wait_for_fleet(shared, account) {
                tracing::warn!(%error, "couldn't mark a waiting Linear account");
            }
            crate::integrations::feed::changed(shared);
            Problem::WaitingForFleet
        }
        RefreshStep::Refresh | RefreshStep::ReconnectRequired => {
            reconnect(shared, account);
            Problem::ReconnectRequired
        }
    }
}

/// Returns `account`'s tokens from `shared`'s keyring.
/// # Errors
/// Returns Unreachable when the keyring refuses the read.
async fn stored(shared: &Shared, account: LinearAccountId) -> Result<Pair, Problem> {
    pair(&shared.integrations.keyring, account)
        .await
        .map_err(|_| Problem::Unreachable)
}

/// Marks `account` Reconnect required and tells the Integrations feed.
pub(super) fn reconnect(shared: &Shared, account: LinearAccountId) {
    if accounts::require_reconnect(shared, account) {
        tracing::warn!(%account, "a Linear account must be connected again");
        crate::integrations::feed::changed(shared);
    }
}

/// Ends the wait of each account of `shared` that every member was `heard`
/// about, none of them with a newer pair. The item lock prevents a newly
/// received pair from being marked for reconnect.
pub(crate) async fn settle_waiting(shared: &Shared, heard: &crate::fleet::Heard) {
    let _guard = shared.fleet.items.lock().await;
    for row in accounts::all(shared).into_iter().filter(|row| row.waiting) {
        let asked = heard.about(&row.item());
        if refresh_step(asked, true) == RefreshStep::ReconnectRequired {
            reconnect(shared, row.id);
        }
    }
}
