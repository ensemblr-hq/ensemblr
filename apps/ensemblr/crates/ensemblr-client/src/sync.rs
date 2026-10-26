//! [`Client`]'s phase 16 requests: this Machine's Account and its sync,
//! Move here, Projects on this Machine and Collaborators, and the
//! overview, which [`Client::subscribe_sync`] follows as a [`SyncFeed`].

use std::fmt;
use std::path::PathBuf;

use ensemblr_core::{AccountId, EmailAddress, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    AccountView, Request, Response, SyncOverview, SyncRequest, SyncResponse, SyncUpdate, Update,
    WorkspaceSyncView,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::review::FeedEvent;
use crate::subscription::{Live, reopen};

/// This Machine, signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    /// The Account.
    pub account: AccountView,
    /// A new Account's Recovery key, which the daemon shows only now.
    pub recovery_key: Option<String>,
}

impl Client {
    /// Where sync stands, the Account and every Workspace's lease; after a
    /// round when `round_first`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn sync_overview(&self, round_first: bool) -> Result<SyncOverview, ClientError> {
        let request = if round_first {
            SyncRequest::SyncNow
        } else {
            SyncRequest::Overview
        };
        match self.sync(request).await? {
            SyncResponse::Overview { overview } => Ok(overview),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks `server` to mail a sign-in code to `email`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn request_sign_in_code(
        &self,
        server: String,
        email: EmailAddress,
    ) -> Result<(), ClientError> {
        match self
            .sync(SyncRequest::RequestSignInCode { server, email })
            .await?
        {
            SyncResponse::CodeSent => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Signs this Machine in with the mailed `code`, and an existing
    /// Account's Recovery key.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn sign_in(
        &self,
        server: String,
        email: EmailAddress,
        code: String,
        recovery_key: Option<String>,
    ) -> Result<SignedIn, ClientError> {
        match self
            .sync(SyncRequest::SignIn {
                server,
                email,
                code,
                recovery_key,
            })
            .await?
        {
            SyncResponse::SignedIn {
                account,
                recovery_key,
            } => Ok(SignedIn {
                account,
                recovery_key,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Signs this Machine out: whether that deleted the Account.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn sign_out(&self, this_machine_only: bool) -> Result<bool, ClientError> {
        match self
            .sync(SyncRequest::SignOut { this_machine_only })
            .await?
        {
            SyncResponse::SignedOut { account_deleted } => Ok(account_deleted),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks for `workspace`'s lease; the holder stops its work first when
    /// `stop_work`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn move_here(
        &self,
        workspace: WorkspaceId,
        stop_work: bool,
    ) -> Result<WorkspaceSyncView, ClientError> {
        self.sync_workspace(SyncRequest::MoveHere {
            workspace,
            stop_work,
        })
        .await
    }

    /// Stops asking for `workspace`'s lease, dropping the messages that
    /// waited for it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn keep_it_there(
        &self,
        workspace: WorkspaceId,
    ) -> Result<WorkspaceSyncView, ClientError> {
        self.sync_workspace(SyncRequest::KeepItThere { workspace })
            .await
    }

    /// Uses the clone at `path` for `project` on this Machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn map_project(
        &self,
        project: ProjectId,
        path: PathBuf,
    ) -> Result<ProjectId, ClientError> {
        self.sync_project(SyncRequest::MapProject { project, path })
            .await
    }

    /// Clones `project` from its remote into the root.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn clone_project_here(&self, project: ProjectId) -> Result<ProjectId, ClientError> {
        self.sync_project(SyncRequest::CloneProjectHere { project })
            .await
    }

    /// Invites the Account at `email` to `workspace`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn invite_collaborator(
        &self,
        workspace: WorkspaceId,
        email: EmailAddress,
    ) -> Result<WorkspaceSyncView, ClientError> {
        self.sync_workspace(SyncRequest::InviteCollaborator { workspace, email })
            .await
    }

    /// Removes the Collaborator `account` from `workspace`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn remove_collaborator(
        &self,
        workspace: WorkspaceId,
        account: AccountId,
    ) -> Result<WorkspaceSyncView, ClientError> {
        self.sync_workspace(SyncRequest::RemoveCollaborator { workspace, account })
            .await
    }

    /// Follows the sync overview.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_sync(&self) -> Result<SyncFeed, ClientError> {
        let (live, overview) = open_sync(self).await?;
        Ok(SyncFeed {
            client: self.clone(),
            live: Some(live),
            overview,
        })
    }

    async fn sync_workspace(&self, request: SyncRequest) -> Result<WorkspaceSyncView, ClientError> {
        match self.sync(request).await? {
            SyncResponse::Workspace { workspace } => Ok(workspace),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn sync_project(&self, request: SyncRequest) -> Result<ProjectId, ClientError> {
        match self.sync(request).await? {
            SyncResponse::ProjectHere { project } => Ok(project),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn sync(&self, request: SyncRequest) -> Result<SyncResponse, ClientError> {
        match self.request(Request::Sync(request)).await? {
            Response::Sync(response) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
    }
}

/// Follows the sync overview, folding each update into the whole of it.
/// Dropping it ends the subscription.
pub struct SyncFeed {
    client: Client,
    live: Option<Live>,
    overview: SyncOverview,
}

impl fmt::Debug for SyncFeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncFeed")
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl SyncFeed {
    /// The overview as it stands.
    #[must_use]
    pub const fn overview(&self) -> &SyncOverview {
        &self.overview
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]: the whole overview each
    /// time. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix, such as another protocol
    /// version.
    pub async fn next(&mut self) -> Result<FeedEvent<SyncOverview>, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.recv().await {
                match update {
                    Update::Sync(SyncUpdate::StatusChanged { status, account }) => {
                        self.overview.status = status;
                        self.overview.account = account;
                    }
                    Update::Sync(SyncUpdate::WorkspacesChanged { workspaces }) => {
                        self.overview.workspaces = workspaces;
                    }
                    _ => continue,
                }
                return Ok(FeedEvent::Changed(self.overview.clone()));
            }
            self.live = None;
            return Ok(FeedEvent::Disconnected);
        }
        let (live, overview) = reopen(|| open_sync(&self.client)).await?;
        self.live = Some(live);
        self.overview.clone_from(&overview);
        Ok(FeedEvent::Resubscribed(overview))
    }
}

/// Opens the sync subscription on the current connection.
async fn open_sync(client: &Client) -> Result<(Live, SyncOverview), ClientError> {
    client
        .open_subscription(
            Request::Sync(SyncRequest::Subscribe),
            |response| match response {
                Response::Sync(SyncResponse::Overview { overview }) => Some(overview),
                _ => None,
            },
        )
        .await
}
