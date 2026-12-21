//! Builder A: Secret rows, the environment's layers and the redaction set
//! (plan §2.8).
//!
//! - A Secret row is a name, a place and a length in `secret_rows`; its
//!   value is in the keyring, written once and never answered back. With
//!   no keyring a write is refused until the user accepts the weaker file
//!   store; nothing is stored weakly in silence (`rows`). In a Fleet a row
//!   is shared with the other members unless the user keeps it here
//!   (ADR 0259).
//! - The layers a process gets, later winning: env files (phase 15's, none
//!   yet) < Infisical < plain rows < Secret rows (app < repository <
//!   Workspace), then the reserved `ENSEMBLR_*` and the control variables
//!   (`layers`, which `terminals::env` applies). A native chat's launch
//!   never calls them.
//! - The redaction set holds every value resolved for a process this run,
//!   at least four bytes, longest first, and phase 12's live tokens; it
//!   scrubs terminal output before the parser, the compute queue's logs,
//!   `redactText` and the diagnostics bundle (`redaction`).

mod layers;
mod redaction;
pub(crate) mod rows;

use std::sync::Arc;

use ensemblr_core::integrations::SecretScope;
use ensemblr_protocol::{
    Failure, IntegrationsNotice, IntegrationsRequest, IntegrationsResponse, Response,
};
use ensemblr_secrets::Secret;

use super::feed;
use crate::shared::Shared;

pub(crate) use layers::{Layers, for_process, for_project_process, remember_rows};
pub(crate) use redaction::{
    LiveTokens, pairs, project_redactor, redact_text, redact_with, redactor,
};

/// The redaction set.
#[derive(Debug, Default)]
pub(crate) struct Secrets {
    pub(crate) redaction: redaction::Set,
}

/// The answer to a Secret row's request, or to accepting the weaker file
/// store.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    match request {
        R::AcceptWeakSecretStore => {
            shared.integrations.keyring.accept_weak(shared).await?;
            feed::changed(shared);
            feed::notice(shared, None, IntegrationsNotice::WeakSecretStoreInUse);
            Ok(feed::overview(shared))
        }
        R::ListSecretRows { scope } => answer(shared, scope).await,
        R::SetSecretRow {
            scope,
            name,
            value,
            only_here,
        } => {
            let value = Secret::from(value.expose().to_owned());
            rows::set(shared, scope, &name, value, only_here).await?;
            answer(shared, scope).await
        }
        R::ShareSecretRow {
            scope,
            name,
            only_here,
        } => {
            rows::share(shared, scope, &name, only_here).await?;
            answer(shared, scope).await
        }
        R::DeleteSecretRow { scope, name } => {
            rows::delete(shared, scope, &name).await?;
            answer(shared, scope).await
        }
        _ => Err(Failure::Unsupported),
    }
}

/// `scope`'s rows, as an answer.
async fn answer(shared: &Shared, scope: SecretScope) -> Result<Response, Failure> {
    let rows = rows::list(shared, scope).await?;
    Ok(Response::Integrations(IntegrationsResponse::SecretRows {
        rows,
    }))
}

#[cfg(test)]
mod tests;
