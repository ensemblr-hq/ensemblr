//! `DELETE /v1/tasks/{task}`: removing a Task from the server for good
//! (ADR 0079, 0095).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use concierge_core::TaskId;
use concierge_sync::wire::{ErrorKind, Push};

use super::extract::Authenticated;
use super::{ApiError, AppState};
use crate::store::Removal;

pub(super) async fn remove_task(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(task): Path<String>,
) -> Result<StatusCode, ApiError> {
    let task: TaskId = task
        .parse()
        .map_err(|_| ApiError::invalid("that isn't a Task id"))?;
    let account = signed_in.owner.account.id;
    let now = state.now();
    let files = state.0.blobs.clone();
    let removal = state
        .store(move |store| {
            let removal = store.remove_task(account, task, now)?;
            if let Removal::Removed { freed, .. } = &removal {
                store.remove_freed_files(&files, freed);
            }
            Ok(removal)
        })
        .await?;
    let Removal::Removed { accounts, .. } = removal else {
        return Err(ApiError::new(
            ErrorKind::NotAllowed,
            "Only the Account that started this Task can remove it from the server.",
        ));
    };
    tracing::info!(%account, %task, "a Task was removed from the server");
    // The Machines pull at once and hear of it in the answer.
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
    Ok(StatusCode::NO_CONTENT)
}
