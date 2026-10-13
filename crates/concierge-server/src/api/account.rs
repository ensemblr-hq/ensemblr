//! `GET /v1/account` and `DELETE /v1/machines/{machine}`: the Account a
//! token belongs to, and signing its Machines out.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use concierge_core::MachineId;
use concierge_sync::wire::{AccountState, ErrorKind};

use super::extract::Authenticated;
use super::{ApiError, AppState};

/// `GET /v1/account`: the Account and every Machine signed in to it.
pub(super) async fn account(
    State(state): State<AppState>,
    signed_in: Authenticated,
) -> Result<Json<AccountState>, ApiError> {
    let account = signed_in.owner.account;
    let id = account.id;
    let machines = state.store(move |store| store.machines_of(id)).await?;
    Ok(Json(AccountState { account, machines }))
}

/// `DELETE /v1/machines/{machine}`: signs one of the Account's Machines
/// out, the one asking included.
pub(super) async fn sign_out_machine(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(machine): Path<String>,
) -> Result<StatusCode, ApiError> {
    let not_found = || {
        ApiError::new(
            ErrorKind::NotFound,
            "no Machine with that id is signed in to this Account",
        )
    };
    let machine: MachineId = machine.parse().map_err(|_| not_found())?;
    let account = signed_in.owner.account.id;
    let removed = state
        .store(move |store| store.remove_machine_of(account, machine))
        .await?;
    if !removed {
        return Err(not_found());
    }
    state.0.hub.sign_out(machine);
    super::turns::end_turns_of(&state, machine).await;
    tracing::info!(
        %machine,
        by = %signed_in.owner.machine,
        email = %signed_in.owner.account.email,
        "a Machine was signed out"
    );
    Ok(StatusCode::NO_CONTENT)
}
