//! Each account's tokens (plan §2.5 Tokens): the access token from the
//! keyring while it has five minutes left, else one refresh behind the
//! account's lock, so ten callers refresh once. Linear rotates the refresh
//! token: the new one is stored before the new access token is used (a
//! crash between is covered by Linear's 30-minute replay). A refused
//! refresh marks the account Reconnect required; its rows stay cached.

use std::sync::Arc;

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
    format!("Ensemblr Next: Linear {what} ({account})")
}

/// The account's access token, refreshed first if it is about to expire.
pub(super) async fn access(
    shared: &Arc<Shared>,
    account: LinearAccountId,
) -> Result<Token, Problem> {
    let row = accounts::get(shared, account).ok_or(Problem::NotConnected)?;
    if row.reconnect {
        return Err(Problem::ReconnectRequired);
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
/// refreshed while this one waited for the lock, one refresh.
pub(super) async fn refresh(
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
    if let Some(current) = current
        && fresh
        && stale.is_none_or(|stale| *stale != current)
    {
        return Ok(current);
    }
    let Some(refresh) = stored(shared, keys::linear_refresh(account)).await? else {
        reconnect(shared, account);
        return Err(Problem::ReconnectRequired);
    };
    let endpoints = shared
        .config
        .integrations
        .linear
        .clone()
        .ok_or(Problem::NotConnected)?;
    let client_id = super::client_id(shared).ok_or(Problem::NotConnected)?;
    match oauth::refresh(&endpoints, &client_id, &refresh).await {
        Ok(tokens) => {
            tracing::info!(%account, "refreshed a Linear access token");
            keep(shared, account, &tokens).await?;
            Ok(tokens.access)
        }
        Err(LinearError::InvalidGrant | LinearError::Denied) => {
            reconnect(shared, account);
            Err(Problem::ReconnectRequired)
        }
        Err(error) => Err(Problem::of(error)),
    }
}

/// Stores `tokens` as `account`'s: the refresh token first, then the
/// access token and when it expires.
pub(super) async fn keep(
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
    accounts::set_expiry(shared, account, expires_at(tokens)).map_err(|_| Problem::Unreachable)
}

/// The token under `key`.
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
