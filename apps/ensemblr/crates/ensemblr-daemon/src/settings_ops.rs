//! Phase 15's requests (`SettingsRequest`), each routed to the module that
//! owns it, and their services' state in [`Services`] (phase 15 step 0, the
//! lead's; the phase 15 contracts say which Builder owns each module):
//!
//! - `user_config`: `config.json`'s one writer and its subscriptions (A);
//!   `root`: the root directory (A); `repo_settings`: a Project's layers
//!   and the three-way merge (A);
//! - `setup`: the setup checks and their subscriptions (B);
//!   `diagnostics`: the bundle and compacting the store (B); `palette`:
//!   the palette's matches (B); `open_in`: Open in (B); `quick_start`: the
//!   wizard's GitHub owners, repositories and new Projects (B).
//!
//! A request no module answers yet gets `unsupported`.

use std::sync::Arc;

use ensemblr_protocol::settings::{SettingsRequest, SettingsResponse};
use ensemblr_protocol::{Failure, RequestId, Response};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::{
    avatars, diagnostics, open_in, palette, quick_start, repo_settings, root, setup, user_config,
};

/// Phase 15's services' state, one per owner.
#[derive(Debug)]
pub(crate) struct Services {
    /// `config.json`'s (A).
    pub(crate) config: user_config::Service,
    /// The setup checks' (B).
    pub(crate) setup: setup::Service,
    /// The palette's matcher (B).
    pub(crate) palette: palette::Service,
    /// Open in's targets (B).
    pub(crate) open_in: open_in::Service,
    /// GitHub owners' avatars.
    pub(crate) avatars: avatars::Service,
}

impl Services {
    /// The services for a daemon run with `config`.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            config: user_config::Service::new(config),
            setup: setup::Service::new(config),
            palette: palette::Service::new(config),
            open_in: open_in::Service::new(config),
            avatars: avatars::Service::new(),
        }
    }
}

/// Whether `request` opens a subscription, so it goes through the
/// connection's subscription lane.
pub(crate) const fn subscribes(request: &SettingsRequest) -> bool {
    matches!(
        request,
        SettingsRequest::SubscribeConfig | SettingsRequest::SubscribeSetup
    )
}

/// Opens the subscription `request` asks for.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    request: &SettingsRequest,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    match request {
        SettingsRequest::SubscribeConfig => user_config::subscribe(shared, subscriber),
        SettingsRequest::SubscribeSetup => setup::subscribe(shared, subscriber),
        _ => Err(Failure::Unsupported),
    }
}

/// Ends `subscription` on `connection` if it is one of phase 15's.
/// Whether it was.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    user_config::unsubscribe(shared, connection, subscription)
        || setup::unsubscribe(shared, connection, subscription)
}

/// Ends every phase 15 subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    user_config::disconnected(shared, connection);
    setup::disconnected(shared, connection);
}

/// Runs once the daemon's state is open: the setup checks start.
pub(crate) fn started(shared: &Arc<Shared>) {
    setup::start(shared);
}

/// The answer to `request`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: SettingsRequest,
) -> Result<Response, Failure> {
    match request {
        SettingsRequest::SubscribeConfig | SettingsRequest::SubscribeSetup => {
            Err(Failure::Unsupported)
        }
        request @ (SettingsRequest::PatchConfig { .. }
        | SettingsRequest::FinishOnboarding
        | SettingsRequest::CheckRoot { .. }
        | SettingsRequest::SetRoot { .. }
        | SettingsRequest::ReadRepoSettings { .. }
        | SettingsRequest::PreviewSettingsMerge { .. }
        | SettingsRequest::PublishSettingsMerge { .. }
        | SettingsRequest::RestoreRootSettings { .. }) => config_requests(shared, request).await,
        request => tool_requests(shared, request).await,
    }
}

/// Builder A's: the config, the root, a Project's settings.
async fn config_requests(
    shared: &Arc<Shared>,
    request: SettingsRequest,
) -> Result<Response, Failure> {
    match request {
        SettingsRequest::PatchConfig { changes } => user_config::patch(shared, changes)
            .await
            .map(|revision| Response::Settings(SettingsResponse::ConfigPatched { revision })),
        SettingsRequest::FinishOnboarding => user_config::finish_onboarding(shared)
            .await
            .map(|()| Response::Done),
        SettingsRequest::CheckRoot { path } => root::check(shared, &path),
        SettingsRequest::SetRoot { path } => {
            let _writing = shared.settings.config.writing.lock().await;
            root::set(shared, path).await
        }
        SettingsRequest::ReadRepoSettings { project, workspace } => {
            repo_settings::read(shared, project, workspace).await
        }
        SettingsRequest::PreviewSettingsMerge { project, workspace } => {
            repo_settings::preview(shared, project, workspace).await
        }
        SettingsRequest::PublishSettingsMerge { token } => {
            repo_settings::publish(shared, token).await
        }
        SettingsRequest::RestoreRootSettings { project } => {
            repo_settings::restore(shared, project).await
        }
        _ => Err(Failure::Unsupported),
    }
}

/// Builder B's: the setup checks, diagnostics, the palette, Open in, new
/// Projects.
async fn tool_requests(
    shared: &Arc<Shared>,
    request: SettingsRequest,
) -> Result<Response, Failure> {
    match request {
        SettingsRequest::RecheckSetup { only } => setup::recheck(shared, only),
        SettingsRequest::StartFix { program, kind, way } => {
            setup::start_fix(shared, program, kind, way)
        }
        SettingsRequest::StopFix { program } => setup::stop_fix(shared, program),
        SettingsRequest::DiagnosticsBundle { app } => diagnostics::bundle(shared, app).await,
        SettingsRequest::CompactStore => diagnostics::compact(shared).await,
        SettingsRequest::PaletteSearch {
            seq,
            query,
            workspace,
            limit,
        } => palette::search(shared, seq, &query, workspace, limit).await,
        SettingsRequest::ListOpenTargets { rescan } => open_in::list(shared, rescan).await,
        SettingsRequest::OpenIn {
            workspace,
            path,
            target,
            launch,
        } => open_in::open(shared, workspace, path.as_ref(), &target, launch).await,
        SettingsRequest::OpenRemote {
            target,
            remote,
            launch,
        } => open_in::open_remote(shared, target, remote, launch).await,
        _ => project_requests(shared, request).await,
    }
}

/// The new-Project requests: the owners and repositories each forge lists, their avatars and creating a Project.
async fn project_requests(
    shared: &Arc<Shared>,
    request: SettingsRequest,
) -> Result<Response, Failure> {
    match request {
        // shortcut: ListGhOwners, ListGhRepositories and GhAvatar stay until the app opens projects through ListForge*, then delete them with their responses and client methods
        SettingsRequest::ListGhOwners => quick_start::owners(shared).await,
        SettingsRequest::ListGhRepositories { owner } => {
            quick_start::repositories(shared, owner).await
        }
        SettingsRequest::CreateProject {
            name,
            parent,
            owner,
            forge,
        } => quick_start::create(shared, name, parent, owner, forge).await,
        SettingsRequest::ListForgeOwners {
            forge: ensemblr_core::forge::Forge::Gitlab,
            host,
        } => quick_start::forge_owners(shared, host).await,
        SettingsRequest::ListForgeOwners {
            forge: ensemblr_core::forge::Forge::Github,
            ..
        } => quick_start::github_forge_owners(shared).await,
        SettingsRequest::ListForgeRepositories {
            forge: ensemblr_core::forge::Forge::Gitlab,
            host,
            owner,
        } => quick_start::forge_repositories(shared, host, owner).await,
        SettingsRequest::ListForgeRepositories {
            forge: ensemblr_core::forge::Forge::Github,
            owner,
            ..
        } => quick_start::github_forge_repositories(shared, owner).await,
        SettingsRequest::ForgeAvatar { forge, host, owner } => {
            avatars::forge_avatar(shared, forge, host, owner).await
        }
        SettingsRequest::ForgeProjectAvatar { forge, host, path } => {
            avatars::forge_project_avatar(shared, forge, host, path).await
        }
        SettingsRequest::GhAvatar { owner } => avatars::avatar(shared, owner).await,
        _ => Err(Failure::Unsupported),
    }
}
