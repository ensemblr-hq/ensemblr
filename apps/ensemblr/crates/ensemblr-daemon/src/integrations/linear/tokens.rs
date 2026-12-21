//! Each account's tokens (plan §2.5 Tokens): the access token from the
//! keyring while it has five minutes left, else one refresh behind the
//! account's lock, so ten callers refresh once. Linear rotates the refresh
//! token: the new one is stored before the new access token is used (a
//! crash between is covered by Linear's 30-minute replay). A refused
//! refresh marks the account Reconnect required; its rows stay cached.

use std::sync::Arc;

use ensemblr_core::fleet::refresh::{RefreshStep, refresh_step};
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::oauth::Tokens;
use ensemblr_linear::{LinearError, Token, oauth};
use ensemblr_secrets::Secret;

use super::problem::Problem;
use super::{accounts, now_ms};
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

/// What the keyring calls an account's tokens.
fn label(account: LinearAccountId, what: &str) -> String {
    format!("Ensemblr: Linear {what} ({account})")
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
        && let Some(token) = stored(shared, keys::linear_access(account)).await?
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
    let current = stored(shared, keys::linear_access(account)).await?;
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
    let asked = if fleet.is_some() {
        crate::fleet::ask_members(shared).await
    } else {
        ensemblr_core::fleet::refresh::Asked {
            members: 0,
            completed: 0,
        }
    };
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
    let guard = if fleet.is_some() {
        Some(shared.fleet.items.lock().await)
    } else {
        None
    };
    if crate::fleet::items::me(shared) != fleet {
        return Err(Problem::NotConnected);
    }
    let row = accounts::get(shared, account).ok_or(Problem::NotConnected)?;
    if row.reconnect {
        return Err(Problem::ReconnectRequired);
    }
    let newer = stored(shared, keys::linear_access(account)).await?;
    if (!row.waiting && was_waiting) || newer.as_ref().is_some_and(|token| current != Some(token)) {
        return newer.ok_or(Problem::NotConnected);
    }
    if row.waiting {
        return Err(refused(shared, account, asked));
    }
    match refresh_step(asked, false) {
        RefreshStep::Refresh => {}
        RefreshStep::Wait => return Err(Problem::WaitingForFleet),
        RefreshStep::ReconnectRequired => return Err(refused(shared, account, asked)),
    }
    let Some(refresh) = stored(shared, keys::linear_refresh(account)).await? else {
        return Err(refused(shared, account, asked));
    };
    let client_id = row
        .client_id
        .clone()
        .or_else(|| super::client_id(shared))
        .ok_or(Problem::NotConnected)?;
    let key = ensemblr_core::fleet::sync::ItemKey::Linear {
        organization: row.organization.as_str().to_owned(),
    };
    let version = crate::fleet::items::version(shared, &key).map_err(|_| Problem::Unreachable)?;
    let renewal = Renewal {
        account,
        fleet,
        key,
        version,
        client_id,
        refresh,
    };
    drop(guard);
    renewal.run(shared, asked).await
}

/// The exact pair and stamp used for one refresh; token Debug is redacted.
struct Renewal {
    account: LinearAccountId,
    fleet: Option<ensemblr_core::fleet::MachineKey>,
    key: ensemblr_core::fleet::sync::ItemKey,
    version: Option<ensemblr_core::fleet::sync::Stamp>,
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
                let _guard = if self.fleet.is_some() {
                    Some(shared.fleet.items.lock().await)
                } else {
                    None
                };
                if let Some(newer) = self.newer(shared).await? {
                    return Ok(newer);
                }
                Err(refused(shared, self.account, asked))
            }
            Err(error) => Err(Problem::of(error)),
        }
    }

    /// Returns a newer token from `shared` if this snapshot was superseded.
    /// Inside a Fleet the caller holds the item lock through the following write.
    /// # Errors
    /// Returns `NotConnected` after removal, or `Unreachable` for a failed read.
    async fn newer(&self, shared: &Shared) -> Result<Option<Token>, Problem> {
        if crate::fleet::items::me(shared) != self.fleet
            || accounts::get(shared, self.account).is_none()
        {
            return Err(Problem::NotConnected);
        }
        let current =
            crate::fleet::items::version(shared, &self.key).map_err(|_| Problem::Unreachable)?;
        let pair =
            |stamp: ensemblr_core::fleet::sync::Stamp| (stamp.renewal, stamp.fresh, stamp.by);
        if current.map(pair) != self.version.map(pair) {
            return stored(shared, keys::linear_access(self.account))
                .await?
                .map(Some)
                .ok_or(Problem::NotConnected);
        }
        Ok(None)
    }

    /// Stores `tokens` in `shared` only while this snapshot is current, then
    /// passes the pair on without waiting for the members' answers, so a
    /// sleeping one can't hold up the caller. Returns the newest access token.
    /// # Errors
    /// Returns removal, keyring or storage problems.
    async fn store(self, shared: &Arc<Shared>, tokens: Tokens) -> Result<Token, Problem> {
        let guard = if self.fleet.is_some() {
            Some(shared.fleet.items.lock().await)
        } else {
            None
        };
        if let Some(newer) = self.newer(shared).await? {
            return Ok(newer);
        }
        keep_pair(shared, self.account, &tokens).await?;
        shared.state.store().local(|sql| {
            sql.execute("UPDATE linear_accounts SET access_expires_at = ?2, state = 'connected', client_id = ?3 WHERE id = ?1", rusqlite::params![self.account.to_string(), expires_at(&tokens), self.client_id])?;
            if let Some(me) = self.fleet { crate::fleet::items::renew(sql, &self.key, self.account, me, expires_at(&tokens))?; }
            Ok(())
        }).map_err(|_| Problem::Unreachable)?;
        drop(guard);
        if self.fleet.is_some() {
            let shared = Arc::clone(shared);
            tokio::spawn(async move { crate::fleet::ask_members(&shared).await });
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

/// Stores `tokens` for `account` in `shared`'s keyring, refresh first.
/// # Errors
/// Returns Unreachable when the keyring refuses a write.
pub(super) async fn keep_pair(
    shared: &Shared,
    account: LinearAccountId,
    tokens: &Tokens,
) -> Result<(), Problem> {
    let keyring = &shared.integrations.keyring;
    let unavailable = |_| Problem::Unreachable;
    if let Some(refresh) = &tokens.refresh {
        keyring
            .set(
                &keys::linear_refresh(account),
                &label(account, "refresh token"),
                &Secret::from(refresh.expose().to_owned()),
            )
            .await
            .map_err(unavailable)?;
    }
    keyring
        .set(
            &keys::linear_access(account),
            &label(account, "access token"),
            &Secret::from(tokens.access.expose().to_owned()),
        )
        .await
        .map_err(unavailable)?;
    Ok(())
}

/// Returns the token under `key` in `shared`, or None if absent.
/// # Errors
/// Returns Unreachable when the keyring refuses the read.
async fn stored(shared: &Shared, key: ensemblr_secrets::Key) -> Result<Option<Token>, Problem> {
    let found = shared
        .integrations
        .keyring
        .get(&key)
        .await
        .map_err(|_| Problem::Unreachable)?;
    Ok(found
        .as_ref()
        .and_then(Secret::as_str)
        .map(|token| Token::new(token.to_owned())))
}

/// Marks `account` Reconnect required and tells the Integrations feed.
pub(super) fn reconnect(shared: &Shared, account: LinearAccountId) {
    if accounts::require_reconnect(shared, account) {
        tracing::warn!(%account, "a Linear account must be connected again");
        crate::integrations::feed::changed(shared);
    }
}

/// Ends waits on `shared` when `asked` reached every member and no pair arrived.
/// The item lock prevents a newly received pair from being marked for reconnect.
pub(crate) async fn settle_waiting(shared: &Shared, asked: ensemblr_core::fleet::refresh::Asked) {
    if asked.completed < asked.members {
        return;
    }
    let _guard = shared.fleet.items.lock().await;
    for row in accounts::all(shared).into_iter().filter(|row| row.waiting) {
        reconnect(shared, row.id);
    }
}
