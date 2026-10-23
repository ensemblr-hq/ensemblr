//! `/v1/runs`: Runs a Machine asks an Automation's Run machines to start
//! (ADR 0078).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use concierge_sync::wire::{ErrorKind, Push, RunRequest, RunRequestId, RunRequested, RunRequests};
use uuid::Builder;

use super::extract::{Authenticated, JsonBody};
use super::{ApiError, AppState};
use crate::secret::random_id_bytes;

/// `POST /v1/runs`: keeps a request for the Run machine it names.
pub(super) async fn request_run(
    State(state): State<AppState>,
    signed_in: Authenticated,
    JsonBody(request): JsonBody<RunRequest>,
) -> Result<Json<RunRequested>, ApiError> {
    let account = signed_in.owner.account.id;
    let asker = signed_in.owner.machine;
    let (home, automation) = (request.home, request.automation);
    let bytes = random_id_bytes().map_err(|error| ApiError::internal(&error))?;
    let id = RunRequestId::from_uuid(Builder::from_random_bytes(bytes).into_uuid());
    let now = state.now();
    let info = state
        .store(move |store| store.add_run_request(id, account, automation, (home, asker), now))
        .await?
        .ok_or_else(|| {
            ApiError::new(
                ErrorKind::NotFound,
                "no Machine with that id is signed in to this Account",
            )
        })?;
    tracing::debug!(%id, %automation, %home, by = %asker, "a Run was requested");
    state
        .0
        .hub
        .push(&[home], &Push::RunRequested { request: info });
    Ok(Json(RunRequested { id }))
}

/// `GET /v1/runs`: the requests waiting for the asking Machine.
pub(super) async fn run_requests(
    State(state): State<AppState>,
    signed_in: Authenticated,
) -> Result<Json<RunRequests>, ApiError> {
    let home = signed_in.owner.machine;
    let requests = state
        .store(move |store| store.run_requests_for(home))
        .await?;
    Ok(Json(RunRequests { requests }))
}

/// `DELETE /v1/runs/{id}`: the Run machine saw the request.
pub(super) async fn acknowledge(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let not_found = || {
        ApiError::new(
            ErrorKind::NotFound,
            "this Machine has no run request with that id",
        )
    };
    let id: RunRequestId = id.parse().map_err(|_| not_found())?;
    let home = signed_in.owner.machine;
    if state
        .store(move |store| store.ack_run_request(home, id))
        .await?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}
