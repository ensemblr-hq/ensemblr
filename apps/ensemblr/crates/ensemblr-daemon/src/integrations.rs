//! Phase 14's front door (the lead's): `Request::Integrations` and its two
//! subscriptions, routed to the part that owns each, and the state those
//! parts keep in [`Shared`]. Policy lives here, mechanisms in the shared
//! crates (ADR 0104): `ensemblr-secrets` stores, `ensemblr-linear` and
//! `ensemblr-infisical` talk to their services.
//!
//! - Builder A: `keyring` (the one store, the weaker file store on
//!   consent), `secrets` (Secret rows, the environment's layers, the
//!   redaction set) and `infisical` (Machine Identities, Secrets links,
//!   live resolution and its fallback).
//! - Builder B: `linear` (accounts, sign-in, tokens, the cache and its
//!   sync, merging, the control port's backend, the close-out) and `feed`
//!   (the Integrations subscription).
//! - Builder C: `trackers` (GitHub's issues, the Backlog, dismissals, the
//!   Trackers subscription, Workspaces from issues).
//! - `forge_issues`: GitHub and GitLab issues in the Issues view (ADR 0314).
//! - `links`: which teams and projects a repository takes issues from
//!   (ADR 0278).
//!
//! [`local::LOCAL`] holds the local tables every part writes, the store's
//! `LOCAL_V11`. Nothing here
//! polls (ADR 0108): data refreshes when something asks for it.

pub(crate) mod closing;
pub(crate) mod export;
pub(crate) mod feed;
pub(crate) mod forge_issues;
pub(crate) mod infisical;
pub(crate) mod kaneo;
pub(crate) mod keyring;
pub(crate) mod linear;
pub(crate) mod links;
pub(crate) mod local;
pub(crate) mod secrets;
pub(crate) mod tracker;
pub(crate) mod trackers;

/// Output redaction for consumers that never resolve a process environment.
pub(crate) use self::secrets::{redact_with, redactor as workspace_redactor};

use std::sync::Arc;

use ensemblr_protocol::{Failure, IntegrationsRequest, RequestId, Response};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// Where phase 14's services are, for this daemon. The default reaches
/// nothing: no Linear, secrets in memory. Only `main.rs` builds
/// [`IntegrationsConfig::production`]; tests point Linear at the fake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationsConfig {
    /// Default Kaneo instance when no address is supplied.
    pub kaneo: ensemblr_kaneo::Endpoints,
    /// Where Linear is; `None` refuses signing in with
    /// `linear_client_id_missing`.
    pub linear: Option<ensemblr_linear::Endpoints>,
    /// Which store secrets go to.
    pub secret_store: StoreChoice,
}

/// Which store a daemon opens for secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreChoice {
    /// The OS keyring, or, once the user accepts it, the weaker file store
    /// under the data folder.
    Os,
    /// Memory: tests and the bench.
    Memory,
}

impl Default for IntegrationsConfig {
    /// Returns test-safe stores and Kaneo's cloud address without starting a connection.
    fn default() -> Self {
        Self {
            kaneo: ensemblr_kaneo::Endpoints::cloud(),
            linear: None,
            secret_store: StoreChoice::Memory,
        }
    }
}

impl IntegrationsConfig {
    /// The real services: Linear itself and the OS keyring.
    #[must_use]
    pub fn production() -> Self {
        Self {
            kaneo: ensemblr_kaneo::Endpoints::cloud(),
            linear: Some(ensemblr_linear::Endpoints::production()),
            secret_store: StoreChoice::Os,
        }
    }
}

/// What phase 14's parts keep while the daemon runs, each its owner's.
#[derive(Debug)]
pub(crate) struct Integrations {
    /// The one secret store (A).
    pub(crate) keyring: keyring::Keyring,
    /// The Integrations subscription's subscribers (B).
    pub(crate) feed: feed::Feed,
    /// Linear's accounts, sign-ins, tokens and sync (B).
    pub(crate) linear: linear::Linear,
    pub(crate) kaneo: kaneo::Kaneo,
    /// The Machine Identities' tokens and the resolutions in flight (A).
    pub(crate) infisical: infisical::Infisical,
    /// The redaction set (A).
    pub(crate) secrets: secrets::Secrets,
    /// The Backlog, its refreshes and its subscribers (C).
    pub(crate) trackers: trackers::Trackers,
    /// What it keeps of GitHub's and GitLab's issues (ADR 0313).
    pub(crate) forge_issues: forge_issues::State,
    /// The `origin` each Project's Issue links were last read under.
    pub(crate) links: links::Origins,
}

impl Integrations {
    /// Each part's state as the daemon starts.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            keyring: keyring::Keyring::new(config),
            feed: feed::Feed::default(),
            linear: linear::Linear::default(),
            kaneo: kaneo::Kaneo::default(),
            infisical: infisical::Infisical::default(),
            secrets: secrets::Secrets::default(),
            trackers: trackers::Trackers::default(),
            forge_issues: forge_issues::State::default(),
            links: links::Origins::default(),
        }
    }
}

/// Dispatches `request` on `shared` and returns the integration's answer or
/// failure. The connection dispatches subscriptions to [`subscribe`].
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    match request {
        request @ (R::ResolveKaneoLink { .. }
        | R::KaneoConnect { .. }
        | R::KaneoSignIn { .. }
        | R::AwaitKaneoSignIn { .. }
        | R::CancelKaneoSignIn { .. }
        | R::BindKaneoCallback
        | R::AwaitKaneoCallback { .. }
        | R::CancelKaneoCallback { .. }
        | R::FinishKaneoSignIn { .. }
        | R::KaneoSignOut { .. }) => kaneo::handle(shared, request).await,
        R::Subscribe | R::SubscribeTrackers => Err(Failure::Unsupported),
        R::Overview => Ok(feed::overview(shared)),
        request @ (R::AcceptWeakSecretStore
        | R::ListSecretRows { .. }
        | R::SetSecretRow { .. }
        | R::ShareSecretRow { .. }
        | R::DeleteSecretRow { .. }) => secrets::handle(shared, request).await,
        request @ (R::InfisicalAddAccount { .. }
        | R::InfisicalCheckAccount { .. }
        | R::InfisicalRemoveAccount { .. }
        | R::InfisicalProjects
        | R::InfisicalLinkStatus { .. }
        | R::ChooseInfisicalAccount { .. }
        | R::DismissDetectedInfisical { .. }) => infisical::handle(shared, request).await,
        request
        @ (R::ExportSignIn { .. } | R::ImportGhToken { .. } | R::ImportGlabToken { .. }) => {
            export::handle(shared, request).await
        }
        request @ (R::LinearScript
        | R::SetUpLinearScript { .. }
        | R::OpenLinearIssue { .. }
        | R::ResolveLinearIssue { .. }
        | R::LinearSignIn { .. }
        | R::FinishLinearSignIn { .. }
        | R::BindLinearCallback
        | R::AwaitLinearCallback { .. }
        | R::CancelLinearCallback { .. }
        | R::AwaitLinearSignIn { .. }
        | R::CancelLinearSignIn { .. }
        | R::LinearSignOut { .. }
        | R::Issues { .. }
        | R::IssuesCached { .. }
        | R::SearchIssues { .. }
        | R::Issue { .. }
        | R::IssueMetadata { .. }
        | R::UpdateIssue { .. }
        | R::IssueAsset { .. }) => linear::handle(shared, request).await,
        request @ (R::RefreshTrackers { .. }
        | R::DismissTrackerIssue { .. }
        | R::RestoreTrackerIssue { .. }
        | R::IssueTakers { .. }
        | R::IssueSeed { .. }) => trackers::handle(shared, request).await,
        forge @ (R::ForgeIssues { .. }
        | R::SearchForgeIssues { .. }
        | R::ForgeIssue { .. }
        | R::UpdateForgeIssue { .. } ) => {
            forge_issues::handle(shared, forge).await
        }
        R::IssueLinks { project } => links::view::answer(shared, project).await,
        R::ChangeIssueLinks {
            project,
            tracker,
            change,
        } => links::change(shared, project, tracker, &change).await,
    }
}

/// Opens `request`'s subscription.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    request: &IntegrationsRequest,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::Subscribe => Ok(feed::subscribe(shared, subscriber)),
        IntegrationsRequest::SubscribeTrackers => Ok(trackers::subscribe(shared, subscriber)),
        _ => Err(Failure::Unsupported),
    }
}

/// Ends the subscription `subscription` on `connection`, if it is one of
/// phase 14's. Whether it was.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    feed::unsubscribe(shared, connection, subscription)
        || trackers::unsubscribe(shared, connection, subscription)
}

/// Ends `connection`'s subscriptions.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    feed::disconnected(shared, connection);
    trackers::disconnected(shared, connection);
}
