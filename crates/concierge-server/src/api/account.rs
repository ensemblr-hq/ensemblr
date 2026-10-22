//! `GET /v1/account` and `DELETE /v1/machines/{machine}`: the Account a
//! token belongs to, and signing its Machines out.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use concierge_core::MachineId;
use concierge_sync::wire::{
    AccountKeyReplacement, AccountState, ErrorKind, MachineSignedOut, Push,
};

use super::extract::{Authenticated, JsonBody};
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

/// `PUT /v1/account/key`: replaces the Account's wrapped key, and gives an
/// Account that has no public key the one sent (ADR 0098). A public key
/// the server already hands out never changes.
pub(super) async fn replace_key(
    State(state): State<AppState>,
    signed_in: Authenticated,
    JsonBody(replacement): JsonBody<AccountKeyReplacement>,
) -> Result<StatusCode, ApiError> {
    if !is_key_text(&replacement.wrapped_key) {
        return Err(ApiError::invalid("the wrapped key isn't base64"));
    }
    if replacement
        .public_key
        .as_deref()
        .is_some_and(|public| !is_key_text(public))
    {
        return Err(ApiError::invalid("the public key isn't base64"));
    }
    let account = signed_in.owner.account.id;
    state
        .store(move |store| {
            store.replace_wrapped_key(
                account,
                &replacement.wrapped_key,
                replacement.public_key.as_deref(),
            )
        })
        .await?;
    tracing::info!(%account, machine = %signed_in.owner.machine, "an Account's wrapped key was replaced");
    Ok(StatusCode::NO_CONTENT)
}

/// Whether `text` is a base64 value the server can keep and hand out as it
/// is: standard, padded and not empty.
pub(super) fn is_key_text(text: &str) -> bool {
    use base64::Engine as _;
    !text.is_empty()
        && base64::engine::general_purpose::STANDARD
            .decode(text)
            .is_ok()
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
