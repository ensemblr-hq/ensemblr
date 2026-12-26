//! Discover an Account to invite and relay ephemeral typing to a shared Task.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use ensemblr_base::AccountId;
use ensemblr_sync::wire::{AccountInfo, ErrorKind, FindAccount, Push, Typing};

use super::extract::{Authenticated, ClientIp, JsonBody};
use super::{ApiError, AppState, task_id};
use crate::rate::{Rule, ip_key};

pub(super) async fn find_account(
    State(state): State<AppState>,
    signed_in: Authenticated,
    ClientIp(ip): ClientIp,
    JsonBody(request): JsonBody<FindAccount>,
) -> Result<Json<AccountInfo>, ApiError> {
    let email = request.email;
    // A code request tells whether an address has an Account too (ADR 0070),
    // so finding one shares its window per IP. Not its window per address:
    // looking someone up mustn't use up the codes they sign in with.
    let ip = ip_key(ip);
    state
        .0
        .limits
        .admit(&[(Rule::CodesPerIp, ip.as_str())], state.now())
        .map_err(ApiError::rate_limited)?;
    if email == signed_in.owner.account.email {
        return Err(ApiError::invalid("That is this Account's own address."));
    }
    let found = state.store(move |store| store.find_account(&email)).await?;
    found.map(Json).ok_or_else(|| {
        ApiError::new(
            ErrorKind::NotFound,
            "No Account on this server has that address.",
        )
    })
}

/// `GET /v1/accounts/{id}/key`: the Account with that id and its public
/// key, which a Machine checks a sealed Task key's sender against
/// (ADR 0098). It has its window per IP, so looking keys up can't use up
/// the codes a network signs in with.
pub(super) async fn account_key(
    State(state): State<AppState>,
    _signed_in: Authenticated,
    ClientIp(ip): ClientIp,
    Path(id): Path<String>,
) -> Result<Json<AccountInfo>, ApiError> {
    let not_found = || {
        ApiError::new(
            ErrorKind::NotFound,
            "No Account on this server has that id.",
        )
    };
    let id: AccountId = id.parse().map_err(|_| not_found())?;
    let ip = ip_key(ip);
    state
        .0
        .limits
        .admit(&[(Rule::KeyLookupsPerIp, ip.as_str())], state.now())
        .map_err(ApiError::rate_limited)?;
    let found = state.store(move |store| store.account_by_id(id)).await?;
    found.map(Json).ok_or_else(not_found)
}

/// `POST /v1/typing/{task}`: tells the Task's other Machines that the asking
/// one's user is, or stopped, typing, as `body` says, answering 204, or the
/// refusal of a Task that isn't shared with `signed_in`'s Account.
pub(super) async fn typing(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(task): Path<String>,
    JsonBody(body): JsonBody<Typing>,
) -> Result<StatusCode, ApiError> {
    let task = task_id(&task)?;
    let account = signed_in.owner.account.id;
    let app = signed_in.owner.app;
    let others = state
        .store(move |store| store.other_task_machines(task, account, app))
        .await?
        .ok_or_else(|| {
            ApiError::new(
                ErrorKind::NotFound,
                "this Task isn't shared with this Account",
            )
        })?;
    state.0.hub.push(
        &others,
        &Push::Typing {
            task,
            email: signed_in.owner.account.email,
            machine: signed_in.owner.machine,
            typing: body.typing,
        },
    );
    Ok(StatusCode::NO_CONTENT)
}
