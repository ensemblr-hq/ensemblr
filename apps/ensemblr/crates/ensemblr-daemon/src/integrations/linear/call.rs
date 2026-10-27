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

/// Runs `operation` as `account`.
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
    let endpoints = endpoints(shared)?;
    as_account(shared, account, |token| {
        let endpoints = endpoints.clone();
        let url = url.to_owned();
        async move { assets::fetch(&endpoints, &token, &url).await }
    })
    .await
}

async fn as_account<T, F>(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    call: impl Fn(Token) -> F,
) -> Result<T, Problem>
where
    F: Future<Output = Result<T, LinearError>>,
{
    let lane = Arc::clone(
        lock(&shared.integrations.linear.lanes)
            .entry(account)
            .or_insert_with(|| Arc::new(Semaphore::new(LANE))),
    );
    let _permit = lane.acquire().await.map_err(|_| Problem::Unreachable)?;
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
