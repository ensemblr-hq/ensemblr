//! One paced call lane per account, shared by sync, reads and writes.
use super::{Arc, Failure, KaneoAccountId, Shared, accounts, changed, problem, tokens};
use ensemblr_kaneo::{
    Endpoints, KaneoError, client,
    pacing::{Decision, Pacer},
};
use ensemblr_protocol::KaneoAccountState;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;

/// Returns the serialized request budget for `id` in `shared`.
pub(crate) fn lane(shared: &Shared, id: KaneoAccountId) -> Arc<tokio::sync::Mutex<Pacer>> {
    Arc::clone(
        crate::state::lock(&shared.integrations.kaneo.lanes)
            .entry(id)
            .or_default(),
    )
}
/// Reads or writes `path` using `method` and `body` as `id` in `shared`.
/// # Errors
/// Returns service failures; 401 marks Reconnect required. Short 429s are retried once.
pub(super) async fn request<T: DeserializeOwned + Send + 'static>(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<T, Failure> {
    let answer = bytes_or_json(shared, id, method, path, body, false).await?;
    serde_json::from_slice(&answer).map_err(|_| problem::failure(&KaneoError::Malformed))
}
/// Fetches binary `path` through `id`'s lane in `shared`.
/// # Errors
/// Returns pacing, authentication or service failures.
pub(super) async fn bytes(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    path: &str,
) -> Result<Vec<u8>, Failure> {
    bytes_or_json(shared, id, "GET", path, None, true).await
}
/// Executes `method` and `body` at `path` for `id` in `shared`, returning bounded bytes; `binary` selects raw assets.
/// # Errors
/// Returns local, pacing, authentication or REST failures.
async fn bytes_or_json(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    method: &str,
    path: &str,
    body: Option<Value>,
    binary: bool,
) -> Result<Vec<u8>, Failure> {
    let lane = lane(shared, id);
    let mut budget = lane.lock().await;
    let row = accounts::get(shared, id)?;
    if matches!(row.state, KaneoAccountState::SpecRefused { .. })
        && !(method == "GET" && path == "/openapi")
    {
        return Err(problem::shared_failure(
            ensemblr_protocol::TrackerProblem::SpecRefused,
        ));
    }
    let credential = tokens::get(shared, id).await?;
    let endpoints = Endpoints {
        web: row.address,
        api: row.api_address,
    };
    for attempt in 0..2 {
        reserve(&mut budget).await?;
        let result = if binary {
            client::get_bytes(&endpoints, &credential, path).await
        } else {
            client::request::<Value>(&endpoints, Some(&credential), method, path, body.clone())
                .await
                .and_then(|a| {
                    Ok(client::Answer {
                        data: serde_json::to_vec(&a.data).map_err(|_| KaneoError::Malformed)?,
                        remaining: a.remaining,
                        retry_after: a.retry_after,
                    })
                })
        };
        match result {
            Ok(answer) => {
                budget.observe(
                    tokio::time::Instant::now(),
                    answer.remaining,
                    answer.retry_after,
                );
                return Ok(answer.data);
            }
            Err(KaneoError::RateLimited { retry_after }) => {
                budget.observe(tokio::time::Instant::now(), None, retry_after);
                if attempt == 0 && retry_after.is_some_and(|d| d <= Duration::from_secs(2)) {
                    tokio::time::sleep(retry_after.unwrap_or_default()).await;
                    continue;
                }
                return Err(problem::failure(&KaneoError::RateLimited { retry_after }));
            }
            Err(KaneoError::Unauthorized) => {
                accounts::state(shared, id, KaneoAccountState::ReconnectRequired)?;
                changed(shared);
                return Err(problem::failure(&KaneoError::Unauthorized));
            }
            Err(error) => return Err(problem::failure(&error)),
        }
    }
    Err(Failure::Internal)
}
/// Takes one request from `budget`, sleeping through a wait of up to two seconds.
///
/// # Errors
/// Returns a paused sync when the budget can't be had that soon.
async fn reserve(budget: &mut Pacer) -> Result<(), Failure> {
    let paused = || problem::shared_failure(ensemblr_protocol::TrackerProblem::SyncPaused);
    match budget.reserve(tokio::time::Instant::now()) {
        Decision::Ready => Ok(()),
        Decision::Wait(wait) if wait <= Duration::from_secs(2) => {
            tokio::time::sleep(wait).await;
            if budget.reserve(tokio::time::Instant::now()) == Decision::Ready {
                Ok(())
            } else {
                Err(paused())
            }
        }
        Decision::Wait(_) | Decision::StopForNow => Err(paused()),
    }
}
/// Encodes `text` as a single safe path or query value.
pub(super) fn segment(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

#[cfg(test)]
mod tests {
    /// Verifies spaces and reserved characters stay within one path segment.
    #[test]
    fn path_segments_use_percent_encoding() {
        assert_eq!(super::segment("KAN 12/a+b?"), "KAN%2012%2Fa%2Bb%3F");
    }
}
