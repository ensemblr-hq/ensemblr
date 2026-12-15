//! [`Client`]'s phase 15 requests: `config.json` and the root, the setup
//! checks and the wizard, the diagnostics bundle, the palette, Open in,
//! new Projects, and a Project's settings with the three-way merge; and
//! the config and setup subscriptions, which reconnect as the others do.
//!
//! The wire's phase 15 types are re-exported here, so callers name them
//! `ensemblr_client::settings::ConfigSnapshot` and so on.

use std::fmt;
use std::path::PathBuf;

use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::forge::Forge;
use ensemblr_core::paths::Places;
use ensemblr_core::root::{RootInfo, RootVerdict};
use ensemblr_core::setup::{CheckId, FixKind, Program, SetupReport, Way};
use ensemblr_core::{ProjectId, RepoPath, WorkspaceId};
pub use ensemblr_protocol::settings::*;
use ensemblr_protocol::{Notice, ProjectInfo, Request, Response, Update};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::{Live, reopen};

/// The root after a change, with what went differently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootChanged {
    /// The root now.
    pub root: RootInfo,
    /// Every place, with it.
    pub places: Places,
    /// What went differently.
    pub notices: Vec<Notice>,
}

/// The Open in targets and the primary one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenTargets {
    /// The targets.
    pub targets: Vec<OpenTarget>,
    /// The primary's id.
    pub primary: Option<String>,
}

/// The owners a repository can be created under, and the last one used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhOwners {
    /// The user, then their organizations.
    pub owners: Vec<GhOwner>,
    /// The owner used last.
    pub last: Option<String>,
}

/// The owners a project can be created under on a forge, and the last one
/// used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeOwners {
    /// The user, then their groups.
    pub owners: Vec<ForgeOwner>,
    /// The owner used last.
    pub last: Option<String>,
}

/// A saved diagnostics bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    /// Its text, redacted.
    pub text: String,
    /// Where it was saved.
    pub saved: PathBuf,
}

/// A new Project, with what went differently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    /// The Project.
    pub project: ProjectInfo,
    /// What went differently: publishing skipped, say.
    pub notices: Vec<Notice>,
}

/// Matches `$response` against one [`SettingsResponse`] pattern and
/// evaluates `$then`, or fails as unexpected.
macro_rules! expect_settings {
    ($response:expr, $pattern:pat => $then:expr) => {
        match $response {
            Response::Settings($pattern) => Ok($then),
            _ => Err(ClientError::Unexpected),
        }
    };
}

impl Client {
    /// Changes settings through the daemon's one writer: all of them, or
    /// none. The new revision.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `setting_locked`, `invalid_setting`, `settings_unparseable`.
    pub async fn patch_config(&self, changes: Vec<ConfigChange>) -> Result<u64, ClientError> {
        let response = self
            .settings(SettingsRequest::PatchConfig { changes })
            .await?;
        expect_settings!(response, SettingsResponse::ConfigPatched { revision } => revision)
    }

    /// Marks the first-run wizard done.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn finish_onboarding(&self) -> Result<(), ClientError> {
        self.done(Request::Settings(SettingsRequest::FinishOnboarding))
            .await
    }

    /// Whether `path` can be the root.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn check_root(&self, path: PathBuf) -> Result<RootVerdict, ClientError> {
        let response = self.settings(SettingsRequest::CheckRoot { path }).await?;
        expect_settings!(response, SettingsResponse::RootVerdict { verdict } => verdict)
    }

    /// Makes `path` the root. Nothing moves and nothing is deleted.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `root_refused`, `root_from_environment`.
    pub async fn set_root(&self, path: PathBuf) -> Result<RootChanged, ClientError> {
        let response = self.settings(SettingsRequest::SetRoot { path }).await?;
        expect_settings!(response, SettingsResponse::RootChanged { root, places, notices } => {
            RootChanged { root, places, notices }
        })
    }

    /// Runs the setup checks again, all or `only` these; the results come
    /// on a [`SetupSubscription`].
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn recheck_setup(&self, only: Option<Vec<CheckId>>) -> Result<(), ClientError> {
        self.done(Request::Settings(SettingsRequest::RecheckSetup { only }))
            .await
    }

    /// Starts an Install or a Sign-in of `program` on the daemon's Machine;
    /// how it goes comes on a [`SetupSubscription`].
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as it
    /// does for a second run of one program.
    pub async fn start_fix(
        &self,
        program: Program,
        kind: FixKind,
        way: Way,
    ) -> Result<(), ClientError> {
        self.done(Request::Settings(SettingsRequest::StartFix {
            program,
            kind,
            way,
        }))
        .await
    }

    /// Stops `program`'s run, or clears the failure one left.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn stop_fix(&self, program: Program) -> Result<(), ClientError> {
        self.done(Request::Settings(SettingsRequest::StopFix { program }))
            .await
    }

    /// Builds, redacts and saves the diagnostics bundle.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn diagnostics_bundle(&self, app: AppFacts) -> Result<Bundle, ClientError> {
        let response = self
            .settings(SettingsRequest::DiagnosticsBundle { app })
            .await?;
        expect_settings!(response, SettingsResponse::Bundle { text, saved } => Bundle { text, saved })
    }

    /// Compacts the store: its size before and after, in bytes.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn compact_store(&self) -> Result<(u64, u64), ClientError> {
        let response = self.settings(SettingsRequest::CompactStore).await?;
        expect_settings!(response, SettingsResponse::Compacted { before, after } => (before, after))
    }

    /// The palette's matches for query number `seq`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn palette_search(
        &self,
        seq: u32,
        query: String,
        workspace: Option<WorkspaceId>,
        limit: u16,
    ) -> Result<PaletteResults, ClientError> {
        let request = SettingsRequest::PaletteSearch {
            seq,
            query,
            workspace,
            limit,
        };
        let response = self.settings(request).await?;
        expect_settings!(response, SettingsResponse::PaletteResults { results } => results)
    }

    /// The Open in targets, looked for again with `rescan`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_open_targets(&self, rescan: bool) -> Result<OpenTargets, ClientError> {
        let response = self
            .settings(SettingsRequest::ListOpenTargets { rescan })
            .await?;
        expect_settings!(response, SettingsResponse::OpenTargets { targets, primary } => {
            OpenTargets { targets, primary }
        })
    }

    /// Opens `workspace`'s folder, or `path` inside it, in `target`, which
    /// becomes the primary.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `unknown_open_target`, `launch_failed`.
    pub async fn open_in(
        &self,
        workspace: WorkspaceId,
        path: Option<RepoPath>,
        target: String,
        launch: LaunchEnv,
    ) -> Result<(), ClientError> {
        let request = SettingsRequest::OpenIn {
            workspace,
            path,
            target,
            launch,
        };
        self.done(Request::Settings(request)).await
    }

    /// Starts `target` on this Machine with `remote`, a folder on another
    /// Machine, through the editor's own SSH mode (ADR 0193). Sent to the
    /// app's own Environment, which finds and launches editors.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `unknown_open_target`, `launch_failed`.
    pub async fn open_remote(
        &self,
        target: String,
        remote: RemoteFolder,
        launch: LaunchEnv,
    ) -> Result<(), ClientError> {
        let request = SettingsRequest::OpenRemote {
            target,
            remote,
            launch,
        };
        self.done(Request::Settings(request)).await
    }

    /// The owners a new repository can go under.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_gh_owners(&self) -> Result<GhOwners, ClientError> {
        let response = self.settings(SettingsRequest::ListGhOwners).await?;
        expect_settings!(response, SettingsResponse::GhOwners { owners, last } => GhOwners { owners, last })
    }

    /// The namespaces a project can be created under on `host`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_forge_owners(
        &self,
        forge: Forge,
        host: String,
    ) -> Result<ForgeOwners, ClientError> {
        let response = self
            .settings(SettingsRequest::ListForgeOwners { forge, host })
            .await?;
        expect_settings!(response, SettingsResponse::ForgeOwners { owners, last } => ForgeOwners { owners, last })
    }

    /// Projects to open on `host`, the user's or `owner`'s.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_forge_repositories(
        &self,
        forge: Forge,
        host: String,
        owner: Option<String>,
    ) -> Result<Vec<ForgeRepoInfo>, ClientError> {
        let response = self
            .settings(SettingsRequest::ListForgeRepositories { forge, host, owner })
            .await?;
        expect_settings!(response, SettingsResponse::ForgeRepositories { repositories } => repositories)
    }

    /// `owner`'s avatar on a forge as a file on this computer; `None` when
    /// the daemon has none and could not fetch one.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn forge_avatar(
        &self,
        forge: Forge,
        host: String,
        owner: String,
    ) -> Result<Option<PathBuf>, ClientError> {
        let response = self
            .settings(SettingsRequest::ForgeAvatar { forge, host, owner })
            .await?;
        expect_settings!(response, SettingsResponse::GhAvatar { path } => path)
    }

    /// Repositories to open, the user's or `owner`'s.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_gh_repositories(
        &self,
        owner: Option<String>,
    ) -> Result<Vec<GhRepo>, ClientError> {
        let response = self
            .settings(SettingsRequest::ListGhRepositories { owner })
            .await?;
        expect_settings!(response, SettingsResponse::GhRepositories { repositories } => repositories)
    }

    /// Quick start: a new Project, published privately under `owner` on
    /// `forge` (GitHub when `None`) when its CLI can.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn create_project(
        &self,
        name: String,
        parent: Option<PathBuf>,
        owner: Option<String>,
        forge: Option<ForgeTarget>,
    ) -> Result<Created, ClientError> {
        let request = SettingsRequest::CreateProject {
            name,
            parent,
            owner,
            forge,
        };
        let response = self.settings(request).await?;
        expect_settings!(response, SettingsResponse::ProjectCreated { project, notices } => {
            Created { project, notices }
        })
    }

    /// Opens `repository` under `destination` or the root's `repos/` when
    /// `None`. Reuses a matching checkout or clones it, passing progress
    /// from `gh` and git to `log`. Returns the Project.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn clone_project_logged(
        &self,
        repository: String,
        destination: Option<PathBuf>,
        mut log: impl FnMut(CloneLine),
    ) -> Result<ProjectInfo, ClientError> {
        let request = Request::CloneProject {
            repository,
            destination,
        };
        let response = self
            .connection()
            .await?
            .request_with_updates(request, |update| {
                if let Update::Settings(SettingsUpdate::CloneProgress { line }) = update {
                    log(line);
                }
            })
            .await?;
        match response {
            Response::Project { project } => Ok(project),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Clones `repository` on `host` through its forge CLI into `destination`,
    /// or the root's repos folder, with plain git fallback when the CLI is unavailable
    /// or signed out. Sends progress to `log` and returns the Project.
    ///
    /// # Errors
    ///
    /// Returns a client error if the daemon cannot be reached or refuses.
    pub async fn clone_hosted_project_logged(
        &self,
        host: String,
        repository: String,
        destination: Option<PathBuf>,
        mut log: impl FnMut(CloneLine),
    ) -> Result<ProjectInfo, ClientError> {
        let response = self
            .connection()
            .await?
            .request_with_updates(
                Request::CloneHostedProject {
                    host,
                    repository,
                    destination,
                },
                |update| {
                    if let Update::Settings(SettingsUpdate::CloneProgress { line }) = update {
                        log(line);
                    }
                },
            )
            .await?;
        match response {
            Response::Project { project } => Ok(project),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `owner`'s GitHub avatar as a file on this computer. The daemon
    /// refreshes a stale file in the background. Returns `None` when it
    /// has no saved avatar and could not fetch one.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn gh_avatar(&self, owner: String) -> Result<Option<PathBuf>, ClientError> {
        let response = self.settings(SettingsRequest::GhAvatar { owner }).await?;
        expect_settings!(response, SettingsResponse::GhAvatar { path } => path)
    }

    /// `project`'s settings in every layer, from `workspace`'s file or the
    /// checkout's.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_repo_settings(
        &self,
        project: ProjectId,
        workspace: Option<WorkspaceId>,
    ) -> Result<Box<RepoSettingsView>, ClientError> {
        let response = self
            .settings(SettingsRequest::ReadRepoSettings { project, workspace })
            .await?;
        expect_settings!(response, SettingsResponse::RepoSettings { view } => view)
    }

    /// What publishing the root checkout's stranded settings edits onto
    /// `workspace` would change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn preview_settings_merge(
        &self,
        project: ProjectId,
        workspace: WorkspaceId,
    ) -> Result<MergePreview, ClientError> {
        let response = self
            .settings(SettingsRequest::PreviewSettingsMerge { project, workspace })
            .await?;
        expect_settings!(response, SettingsResponse::SettingsMergePreview { preview } => preview)
    }

    /// Publishes a previewed merge: the snapshot of the Workspace's file
    /// from before.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `preview_stale`, `merge_conflicted`.
    pub async fn publish_settings_merge(&self, token: MergeToken) -> Result<PathBuf, ClientError> {
        let response = self
            .settings(SettingsRequest::PublishSettingsMerge { token })
            .await?;
        expect_settings!(response, SettingsResponse::SettingsPublished { snapshot } => snapshot)
    }

    /// Restores the root checkout's `settings.toml` to its committed text:
    /// the snapshot of it from before.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `root_settings_staged_or_conflicted`.
    pub async fn restore_root_settings(&self, project: ProjectId) -> Result<PathBuf, ClientError> {
        let response = self
            .settings(SettingsRequest::RestoreRootSettings { project })
            .await?;
        expect_settings!(response, SettingsResponse::SettingsRestored { snapshot } => snapshot)
    }

    /// Follows `config.json` and the root.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_config(&self) -> Result<ConfigSubscription, ClientError> {
        self.follow(
            Request::Settings(SettingsRequest::SubscribeConfig),
            |response| match response {
                Response::Settings(SettingsResponse::ConfigSubscribed { snapshot }) => {
                    Some(snapshot)
                }
                _ => None,
            },
            |update| match update {
                Update::Settings(SettingsUpdate::ConfigChanged { snapshot }) => Some(snapshot),
                _ => None,
            },
        )
        .await
    }

    /// Follows the setup checks.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_setup(&self) -> Result<SetupSubscription, ClientError> {
        self.follow(
            Request::Settings(SettingsRequest::SubscribeSetup),
            |response| match response {
                Response::Settings(SettingsResponse::SetupSubscribed { report }) => Some(report),
                _ => None,
            },
            |update| match update {
                Update::Settings(SettingsUpdate::SetupChanged { report }) => Some(report),
                _ => None,
            },
        )
        .await
    }

    async fn follow<T>(
        &self,
        request: Request,
        opened: fn(Response) -> Option<T>,
        take: fn(Update) -> Option<T>,
    ) -> Result<Following<T>, ClientError> {
        let (live, current) = self.open_subscription(request.clone(), opened).await?;
        Ok(Following {
            client: self.clone(),
            request,
            opened,
            take,
            live: Some(live),
            current,
        })
    }

    async fn settings(&self, request: SettingsRequest) -> Result<Response, ClientError> {
        self.request(Request::Settings(request)).await
    }
}

impl Client {
    /// The avatar of the Project at `path` on a forge: its own, else its
    /// namespace's, as a file on this computer; `None` when the daemon has
    /// none and could not fetch one.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn forge_project_avatar(
        &self,
        forge: Forge,
        host: String,
        path: String,
    ) -> Result<Option<PathBuf>, ClientError> {
        let response = self
            .settings(SettingsRequest::ForgeProjectAvatar { forge, host, path })
            .await?;
        expect_settings!(response, SettingsResponse::GhAvatar { path } => path)
    }
}

/// What a [`Following`] subscription reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Followed<T> {
    /// What it follows, as it is now.
    Changed(T),
    /// The connection dropped; the next call subscribes again.
    Disconnected,
    /// The subscription is back after a dropped connection.
    Resubscribed(T),
}

/// A phase 15 subscription, which reconnects as the others do. Dropping
/// it ends the subscription.
pub struct Following<T> {
    client: Client,
    request: Request,
    opened: fn(Response) -> Option<T>,
    take: fn(Update) -> Option<T>,
    live: Option<Live>,
    current: T,
}

/// Follows `config.json` and the root.
pub type ConfigSubscription = Following<Box<ConfigSnapshot>>;
/// What a [`ConfigSubscription`] reports.
pub type ConfigEvent = Followed<Box<ConfigSnapshot>>;
/// Follows the setup checks.
pub type SetupSubscription = Following<SetupReport>;

impl<T> fmt::Debug for Following<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Following")
            .field("request", &self.request)
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl<T: Clone> Following<T> {
    /// What it follows, as the subscription last started.
    #[must_use]
    pub const fn current(&self) -> &T {
        &self.current
    }

    /// The next change, reconnecting as
    /// [`crate::WorkspacesSubscription::next`] does. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix: the daemon now speaks
    /// another protocol version.
    pub async fn next(&mut self) -> Result<Followed<T>, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.recv().await {
                if let Some(value) = (self.take)(update) {
                    return Ok(Followed::Changed(value));
                }
            }
            self.live = None;
            return Ok(Followed::Disconnected);
        }
        let (client, request, opened) = (&self.client, &self.request, self.opened);
        let (live, current) = reopen(|| client.open_subscription(request.clone(), opened)).await?;
        self.live = Some(live);
        self.current.clone_from(&current);
        Ok(Followed::Resubscribed(current))
    }
}
