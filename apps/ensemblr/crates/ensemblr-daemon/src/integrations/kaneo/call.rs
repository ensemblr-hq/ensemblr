//! One paced call lane per account, shared by sync, reads and writes.
use super::{Arc, Failure, KaneoAccountId, Shared, accounts, changed, problem, tokens};
use ensemblr_kaneo::{
    Credential, Endpoints, KaneoError, client,
    pacing::{Decision, Pacer, Spender},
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
/// Reads or writes `path` using `method` and `body` as `id` in `shared`, for
/// the user or an agent.
/// # Errors
/// Returns service failures; 401 marks Reconnect required. Short 429s are retried once.
pub(super) async fn request<T: DeserializeOwned + Send + 'static>(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<T, Failure> {
    let call = Call {
        method,
        path,
        body,
        binary: false,
    };
    decode(&send(shared, id, Spender::User, &call).await?)
}
/// Reads `path` as `id` in `shared` for a sync, which leaves part of the
/// instance's limit to the user.
/// # Errors
/// As `request`.
pub(super) async fn for_sync<T: DeserializeOwned + Send + 'static>(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    path: &str,
) -> Result<T, Failure> {
    let call = Call {
        method: "GET",
        path,
        body: None,
        binary: false,
    };
    decode(&send(shared, id, Spender::Sync, &call).await?)
}
/// Fetches binary `path` through `id`'s lane in `shared`.
/// # Errors
/// Returns pacing, authentication or service failures.
pub(super) async fn bytes(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    path: &str,
) -> Result<Vec<u8>, Failure> {
    let call = Call {
        method: "GET",
        path,
        body: None,
        binary: true,
    };
    send(shared, id, Spender::User, &call).await
}
/// Decodes `answer` as JSON.
/// # Errors
/// Returns a malformed-answer failure.
fn decode<T: DeserializeOwned>(answer: &[u8]) -> Result<T, Failure> {
    serde_json::from_slice(answer).map_err(|_| problem::failure(&KaneoError::Malformed))
}
/// One REST operation; `binary` selects a raw asset.
struct Call<'a> {
    method: &'a str,
    path: &'a str,
    body: Option<Value>,
    binary: bool,
}
impl Call<'_> {
    /// Sends the operation to `endpoints` as `credential`, returning its bytes
    /// and pacing headers.
    /// # Errors
    /// Returns transport, HTTP or decoding failures.
    async fn answer(
        &self,
        endpoints: &Endpoints,
        credential: &Credential,
    ) -> Result<client::Answer<Vec<u8>>, KaneoError> {
        if self.binary {
            return client::get_bytes(endpoints, credential, self.path).await;
        }
        let answer = client::request::<Value>(
            endpoints,
            Some(credential),
            self.method,
            self.path,
            self.body.clone(),
        )
        .await?;
        Ok(client::Answer {
            data: serde_json::to_vec(&answer.data).map_err(|_| KaneoError::Malformed)?,
            quota: answer.quota,
            retry_after: answer.retry_after,
        })
    }
}
/// Runs `call` for `id` in `shared` on `spender`'s share of the budget,
/// returning bounded bytes.
/// # Errors
/// Returns local, pacing, authentication or REST failures.
async fn send(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    spender: Spender,
    call: &Call<'_>,
) -> Result<Vec<u8>, Failure> {
    let lane = lane(shared, id);
    let mut budget = lane.lock().await;
    let row = accounts::get(shared, id)?;
    if matches!(row.state, KaneoAccountState::SpecRefused { .. })
        && !(call.method == "GET" && call.path == "/openapi")
    {
        return Err(problem::shared_failure(
            ensemblr_protocol::TrackerProblem::SpecRefused,
        ));
    }
    let credential = tokens::get(shared, id).await?;
    budget.counted(matches!(credential, Credential::ApiKey(_)));
    let endpoints = Endpoints {
        web: row.address,
        api: row.api_address,
    };
    for attempt in 0..2 {
        reserve(&mut budget, spender).await?;
        match call.answer(&endpoints, &credential).await {
            Ok(answer) => {
                budget.observe(
                    tokio::time::Instant::now(),
                    answer.quota,
                    answer.retry_after,
                );
                return Ok(answer.data);
            }
            Err(KaneoError::RateLimited { retry_after }) => {
                budget.refused(tokio::time::Instant::now(), retry_after);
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
/// Takes one of `spender`'s requests from `budget`, sleeping through a wait of
/// up to two seconds.
///
/// # Errors
/// Returns a paused sync when the budget can't be had that soon.
async fn reserve(budget: &mut Pacer, spender: Spender) -> Result<(), Failure> {
    let paused = || problem::shared_failure(ensemblr_protocol::TrackerProblem::SyncPaused);
    match budget.reserve(tokio::time::Instant::now(), spender) {
        Decision::Ready => Ok(()),
        Decision::Wait(wait) if wait <= Duration::from_secs(2) => {
            tokio::time::sleep(wait).await;
            if budget.reserve(tokio::time::Instant::now(), spender) == Decision::Ready {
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
