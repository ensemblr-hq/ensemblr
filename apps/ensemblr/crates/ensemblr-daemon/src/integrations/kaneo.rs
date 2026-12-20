//! Kaneo accounts and the second implementation of the frozen tracker seam.
pub(crate) mod accounts;
mod assets;
mod cache;
pub(super) mod call;
mod close_out;
mod comments;
mod connect;
mod directive;
mod implementation;
mod port;
mod problem;
mod reads;
mod relay;
mod sign_in;
pub(crate) mod sync;
pub(super) mod tokens;
use crate::shared::Shared;
use ensemblr_core::integrations::KaneoAccountId;
use ensemblr_protocol::{Failure, IntegrationsRequest, Response};
pub(crate) use implementation::Implementation;
use std::{collections::HashMap, sync::Arc};

/// Local-only identities, metadata and issue cache; appended after schema 22.
pub(crate) const MIGRATION: &str = "
CREATE TABLE kaneo_accounts (id TEXT PRIMARY KEY, address TEXT NOT NULL, user_id TEXT NOT NULL, info TEXT NOT NULL, kind TEXT NOT NULL, UNIQUE(address, user_id)) STRICT;
CREATE TABLE kaneo_metadata (account TEXT PRIMARY KEY REFERENCES kaneo_accounts(id) ON DELETE CASCADE, data TEXT NOT NULL) STRICT;
CREATE TABLE kaneo_issues (account TEXT NOT NULL REFERENCES kaneo_accounts(id) ON DELETE CASCADE, id TEXT NOT NULL, project TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY(account,id)) STRICT;
";
/// Runtime serialization and request budgets, never persisted credentials.
#[derive(Debug, Default)]
pub(crate) struct Kaneo {
    lanes: std::sync::Mutex<
        HashMap<KaneoAccountId, Arc<tokio::sync::Mutex<ensemblr_kaneo::pacing::Pacer>>>,
    >,
    #[cfg(test)]
    callback_ports: std::sync::Mutex<Option<Vec<u16>>>,
    sign_ins: std::sync::Mutex<HashMap<ensemblr_core::integrations::SignInId, sign_in::Attempt>>,
    callbacks: std::sync::Mutex<HashMap<ensemblr_core::CallbackId, relay::Bound>>,
    connecting: tokio::sync::Mutex<()>,
    narrowed: std::sync::Mutex<HashMap<KaneoAccountId, ensemblr_protocol::TrackerProblem>>,
    syncs: std::sync::Mutex<HashMap<KaneoAccountId, Arc<tokio::sync::Mutex<sync::Progress>>>>,
}
/// Dispatches Kaneo connection requests from `shared`.
/// # Errors
/// Returns typed connection, keyring or unsupported-operation failures.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::KaneoConnect {
            address,
            api_address,
            key,
            kind,
            expires_at,
        } => {
            connect::connect(
                shared,
                &address,
                api_address.as_deref(),
                key,
                kind,
                expires_at,
            )
            .await
        }
        IntegrationsRequest::KaneoSignOut { account } => {
            let _guard = shared.integrations.kaneo.connecting.lock().await;
            let lane = call::lane(shared, account);
            let _account_guard = lane.lock().await;
            shared
                .integrations
                .keyring
                .delete(&super::keyring::kaneo_key(account))
                .await?;
            accounts::delete(shared, account)?;
            changed(shared);
            Ok(super::feed::overview(shared))
        }
        IntegrationsRequest::KaneoSignIn {
            address,
            api_address,
            relay: None,
        } => sign_in::start(shared, &address, api_address.as_deref()).await,
        IntegrationsRequest::KaneoSignIn {
            address,
            api_address,
            relay: Some(relay),
        } => sign_in::start_relayed(shared, relay, &address, api_address.as_deref()).await,
        IntegrationsRequest::AwaitKaneoSignIn { attempt } => sign_in::wait(shared, attempt).await,
        IntegrationsRequest::CancelKaneoSignIn { attempt } => sign_in::cancel(shared, attempt),
        request => relay::handle(shared, request).await,
    }
}
/// Publishes account and cache changes from `shared` to subscribers.
fn changed(shared: &Arc<Shared>) {
    super::feed::changed(shared);
    super::feed::linear_changed(shared, None);
    super::trackers::changed(shared);
}

#[cfg(test)]
mod tests;

/// Applies the user's `patch` to `issue` as `account` through `shared`, returning refreshed detail.
/// # Errors
/// Returns REST, validation or account failures.
pub(crate) async fn update_user(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    issue: &str,
    patch: &ensemblr_protocol::IssuePatch,
) -> Result<Response, Failure> {
    let change = crate::control::ops::workspace::linear::Change {
        title: patch.title.clone(),
        description: patch.description.clone(),
        state_id: patch.state.clone(),
        priority: patch.priority,
        assignee_id: patch.assignee.as_ref().map(|a| match a {
            ensemblr_protocol::Assignee::Nobody => String::new(),
            ensemblr_protocol::Assignee::User { id } => id.clone(),
        }),
    };
    port::update(shared, account, issue, &change).await?;
    let detail = reads::detail(shared, account, issue, super::tracker::ReadDepth::Detail).await?;
    Ok(Response::Integrations(
        ensemblr_protocol::IntegrationsResponse::Issue {
            detail: Box::new(detail.wire.ok_or(Failure::Internal)?),
        },
    ))
}
