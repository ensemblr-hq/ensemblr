//! `GET /v1/account` and `DELETE /v1/machines/{machine}`: the Account a
//! token belongs to, and signing its Machines out.

use axum::Json;
use axum::extract::{Path, State};
use concierge_core::MachineId;
use concierge_sync::wire::{AccountState, ErrorKind, MachineSignedOut, Push};

use super::extract::Authenticated;
use super::{ApiError, AppState};
use crate::store::SignedOut;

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
/// out, the one asking included. The Machine being the Account's last, the
/// server deletes the Account and everything it started, and the Machines of
/// the Accounts that shared its Tasks pull their removal.
pub(super) async fn sign_out_machine(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(machine): Path<String>,
) -> Result<Json<MachineSignedOut>, ApiError> {
    let not_found = || {
        ApiError::new(
            ErrorKind::NotFound,
            "no Machine with that id is signed in to this Account",
        )
    };
    let machine: MachineId = machine.parse().map_err(|_| not_found())?;
    let account = signed_in.owner.account.id;
    let now = state.now();
    let files = state.0.blobs.clone();
    let (signed_out, notified) = state
        .store(move |store| {
            let signed_out = store.remove_machine_of(account, machine, now)?;
            let mut notified = Vec::new();
            if let SignedOut::LastMachine(deleted) = &signed_out {
                if let Err(error) = store.remove_deleted_files(&files, deleted) {
                    tracing::warn!(%error, "couldn't remove a deleted Account's blobs");
                }
                for other in &deleted.notify {
                    notified.extend(store.machines_of(*other)?.into_iter().map(|m| m.id));
                }
            }
            Ok((signed_out, notified))
        })
        .await?;
    if matches!(signed_out, SignedOut::NotSignedIn) {
        return Err(not_found());
    }
    let account_deleted = matches!(signed_out, SignedOut::LastMachine(_));
    state.0.hub.sign_out(machine);
    super::turns::end_turns_of(&state, machine).await;
    tracing::info!(
        %machine,
        by = %signed_in.owner.machine,
        email = %signed_in.owner.account.email,
        "a Machine was signed out"
    );
    if account_deleted {
        tracing::info!(%account, "the last Machine signed out, so the Account was deleted");
        state.0.hub.push(&notified, &Push::Events);
    }
    Ok(Json(MachineSignedOut { account_deleted }))
}
