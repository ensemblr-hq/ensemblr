//! `DELETE /v1/tasks/{task}` and `POST /v1/removals`: removing a Task, or
//! any other thing, from the server for good (ADR 0079, 0095, 0097).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use ensemblr_base::AccountId;
use ensemblr_sync::wire::{ErrorKind, MAX_REMOVED_SCOPES, Push, ScopeRemovals};

use super::extract::{Authenticated, JsonBody};
use super::{ApiError, AppState, task_id};
use crate::rate::Rule;
use crate::store::{Removal, ScopesRemoval};

/// `DELETE /v1/tasks/{task}`: removes the Task from the server for
/// `signed_in`'s Account and tells its Machines, answering 204, or the
/// refusal.
///
/// A move asks again from its first Task after a refusal, so a Task this
/// Account removed already costs nothing: asking again changes nothing. Even
/// a Task the server holds nothing of leaves rows behind, so the rest are
/// rate limited. The Machines pull at once and hear of it in the answer.
pub(super) async fn remove_task(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(task): Path<String>,
) -> Result<StatusCode, ApiError> {
    let task = task_id(&task)?;
    let account = signed_in.owner.account.id;
    let now = state.now();
    if state
        .store(move |store| store.removed_task(account, task))
        .await?
    {
        return Ok(StatusCode::NO_CONTENT);
    }
    let key = account.to_string();
    state
        .0
        .limits
        .admit(&[(Rule::TaskRemovalsPerAccount, key.as_str())], now)
        .map_err(ApiError::rate_limited)?;
    let files = state.0.blobs.clone();
    let limit = state.0.config.limits.account.as_u64();
    let removal = state
        .store(move |store| {
            let removal = store.remove_task(account, task, limit, now)?;
            if let Removal::Removed { freed, .. } = &removal {
                store.remove_freed_files(&files, freed);
            }
            Ok(removal)
        })
        .await?;
    let accounts = match removal {
        Removal::Removed { accounts, .. } => accounts,
        Removal::Full => return Err(full(limit)),
        Removal::NotAllowed => {
            return Err(ApiError::new(
                ErrorKind::NotAllowed,
                "Only the Account that started this Task can remove it from the server.",
            ));
        }
    };
    tracing::info!(%account, %task, "a Task was removed from the server");
    push_events_to(&state, accounts).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /v1/removals`: removes the scopes the asking Account names, which
/// moved to another Account. Its Machines hear of it in their next pull.
pub(super) async fn remove_scopes(
    State(state): State<AppState>,
    signed_in: Authenticated,
    JsonBody(removals): JsonBody<ScopeRemovals>,
) -> Result<StatusCode, ApiError> {
    if removals.scopes.len() > MAX_REMOVED_SCOPES {
        return Err(ApiError::invalid(format!(
            "a request removes at most {MAX_REMOVED_SCOPES} things"
        )));
    }
    let account = signed_in.owner.account.id;
    let now = state.now();
    // Each request holds the database for as long as its scopes take, so a
    // Machine gets a few an hour: a move is rare, and the daemon asks again.
    let key = account.to_string();
    state
        .0
        .limits
        .admit(&[(Rule::RemovalsPerAccount, key.as_str())], now)
        .map_err(ApiError::rate_limited)?;
    let files = state.0.blobs.clone();
    let limit = state.0.config.limits.account.as_u64();
    let removal = state
        .store(move |store| {
            let removal = store.remove_scopes(account, &removals.scopes, limit, now)?;
            if let ScopesRemoval::Removed { freed, .. } = &removal {
                store.remove_freed_files(&files, freed);
            }
            Ok(removal)
        })
        .await?;
    let accounts = match removal {
        ScopesRemoval::Removed { accounts, .. } => accounts,
        ScopesRemoval::Full => return Err(full(limit)),
        ScopesRemoval::NotAllowed => {
            return Err(ApiError::new(
                ErrorKind::NotAllowed,
                "Only the Account that started a Task can remove it from the server.",
            ));
        }
    };
    tracing::info!(%account, "things were removed from the server");
    push_events_to(&state, accounts).await;
    Ok(StatusCode::NO_CONTENT)
}

/// The refusal of a removal that would take an Account over its limit.
fn full(limit: u64) -> ApiError {
    ApiError::new(
        ErrorKind::AccountFull,
        format!("recording this removal would take this Account over its limit of {limit} bytes"),
    )
}

/// Tells the Machines of `accounts` to pull, where they hear of a removal.
async fn push_events_to(state: &AppState, accounts: Vec<AccountId>) {
    let machines = state
        .store(move |store| {
            let mut machines = Vec::new();
            for account in accounts {
                machines.extend(store.machines_of(account)?.into_iter().map(|m| m.id));
            }
            Ok(machines)
        })
        .await;
    match machines {
        Ok(machines) => state.0.hub.push(&machines, &Push::Events),
        Err(error) => tracing::warn!(?error, "couldn't tell the Machines of a removal"),
    }
}
