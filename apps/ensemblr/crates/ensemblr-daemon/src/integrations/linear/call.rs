//! GraphQL as one account: at most two calls at once per account, its
//! access token (refreshed when due), and on a refused token one refresh
//! and one retry. Nothing retries a rate limit.

use std::sync::Arc;

use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::queries::Operation;
use ensemblr_linear::{Endpoints, LinearError, Token, assets, client};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::Semaphore;

use super::problem::Problem;
use super::tokens;
use crate::shared::Shared;
use crate::state::lock;

/// How many calls one account makes at once.
const LANE: usize = 2;

/// Where Linear is, for this daemon.
pub(super) fn endpoints(shared: &Shared) -> Result<Endpoints, Problem> {
    shared
        .config
        .integrations
        .linear
        .clone()
        .ok_or(Problem::NotConnected)
}

/// Runs `operation` as `account` with `variables` and returns the decoded
/// response. The caller holds the account credential gate through any cache writes.
pub(super) async fn run<T: DeserializeOwned>(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    operation: Operation,
    variables: Value,
) -> Result<T, Problem> {
    let endpoints = endpoints(shared)?;
    as_account(shared, account, |token| {
        let endpoints = endpoints.clone();
        let variables = variables.clone();
        async move { client::run(&endpoints, &token, operation, variables).await }
    })
    .await
}

/// The image at `url`, as `account`.
pub(super) async fn image(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    url: &str,
) -> Result<Vec<u8>, Problem> {
    let _credentials = super::accounts::credentials(shared, account)
        .read_owned()
        .await;
    let endpoints = endpoints(shared)?;
    as_account(shared, account, |token| {
        let endpoints = endpoints.clone();
        let url = url.to_owned();
        async move { assets::fetch(&endpoints, &token, &url).await }
    })
    .await
}

/// Runs `call` with the account's token, retrying once after authentication
/// fails. Returns the response or the reason the account could not answer.
async fn as_account<T, F>(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    call: impl Fn(Token) -> F,
) -> Result<T, Problem>
where
    F: Future<Output = Result<T, LinearError>>,
{
    if let Some(limit) = limited(shared, account) {
        return Err(limit);
    }
    let lane = Arc::clone(
        lock(&shared.integrations.linear.lanes)
            .entry(account)
            .or_insert_with(|| Arc::new(Semaphore::new(LANE))),
    );
    let _permit = lane.acquire().await.map_err(|_| Problem::Unreachable)?;
    if let Some(limit) = limited(shared, account) {
        return Err(limit);
    }
    let result = authenticated(shared, account, call).await;
    if let Err(Problem::RateLimited {
        reset_at_ms: Some(reset),
    }) = result
    {
        let mut limits = lock(&shared.integrations.linear.limited);
        let reset = limits
            .get(&account)
            .copied()
            .map_or(reset, |held| held.max(reset));
        limits.insert(account, reset);
    }
    result
}

/// Returns a local rate-limit problem while the account's reset is in the future.
pub(super) fn limited(shared: &Shared, account: LinearAccountId) -> Option<Problem> {
    lock(&shared.integrations.linear.limited)
        .get(&account)
        .copied()
        .filter(|reset| *reset > super::now_ms())
        .map(|reset| Problem::RateLimited {
            reset_at_ms: Some(reset),
        })
}

/// Executes the account's authorized request with at most one token refresh.
/// Returns its payload or Linear's failure.
async fn authenticated<T, F>(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    call: impl Fn(Token) -> F,
) -> Result<T, Problem>
where
    F: Future<Output = Result<T, LinearError>>,
{
    let token = tokens::access(shared, account).await?;
    match call(token.clone()).await {
        Err(LinearError::Authentication) => {
            let token = tokens::refresh(shared, account, Some(&token)).await?;
            call(token).await.map_err(|error| {
                if error == LinearError::Authentication {
                    tokens::reconnect(shared, account);
                }
                Problem::of(error)
            })
        }
        answered => answered.map_err(Problem::of),
    }
}
