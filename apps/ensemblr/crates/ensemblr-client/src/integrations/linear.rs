//! Builder B's [`crate::Client`] methods: signing in to Linear and out,
//! the Issues view's reads and edits, images, and the Integrations feed
//! (`subscribe_integrations`, folding `IntegrationsUpdate::Changed` into
//! the info and passing its notices on).

use std::fmt;
use std::path::PathBuf;

use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::{LinearAccountId, LinearIssueId, SignInId};
use ensemblr_protocol::{
    IntegrationsInfo, IntegrationsNotice, IntegrationsRequest, IntegrationsResponse,
    IntegrationsUpdate, LinearAccountInfo, LinearScriptState, Request, Response, Update,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::Live;
use ensemblr_socket::Step;

/// The Workspace opened for a Linear issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinearIssueOpened {
    /// The Workspace to show.
    pub workspace: WorkspaceId,
    /// Whether a Workspace was created for the issue.
    pub created: bool,
    /// Whether a connected app received the script's control update.
    pub shown: bool,
}

/// A started sign-in: open `url` in the browser, then wait on `attempt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIn {
    /// The sign-in.
    pub attempt: SignInId,
    /// Linear's authorize page.
    pub url: String,
}

/// The integrations snapshot `response` carries. Returns it, or
/// [`ClientError::Unexpected`] for any other answer.
pub(super) fn info(response: IntegrationsResponse) -> Result<IntegrationsInfo, ClientError> {
    match response {
        IntegrationsResponse::Info { info } => Ok(info),
        _ => Err(ClientError::Unexpected),
    }
}

impl Client {
    /// Opens Linear’s issue `identifier`, using `work_dir` as a Project hint.
    /// Returns the Workspace and whether it was created and shown.
    ///
    /// # Errors
    ///
    /// Returns a `ClientError` if the daemon refuses or the request fails.
    pub async fn open_linear_issue(
        &self,
        identifier: String,
        work_dir: Option<PathBuf>,
    ) -> Result<LinearIssueOpened, ClientError> {
        self.open_linear_issue_in_account(identifier, work_dir, None)
            .await
    }

    /// Opens Linear's issue `identifier` in `account` when supplied, with
    /// `work_dir` as a Project hint. Returns the Workspace handoff result.
    ///
    /// # Errors
    ///
    /// Returns a `ClientError` on refusal or a failed request.
    pub async fn open_linear_issue_in_account(
        &self,
        identifier: String,
        work_dir: Option<PathBuf>,
        account: Option<LinearAccountId>,
    ) -> Result<LinearIssueOpened, ClientError> {
        match self
            .integrations(IntegrationsRequest::OpenLinearIssue {
                identifier,
                work_dir,
                account,
            })
            .await?
        {
            IntegrationsResponse::LinearIssueOpened {
                workspace,
                created,
                shown,
            } => Ok(LinearIssueOpened {
                workspace,
                created,
                shown,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Finds the Linear issue `identifier` names across the connected
    /// accounts, or in `account`: the account that has it and its id, as
    /// `SourceRequest::LinearIssue` takes them (ADR 0251).
    ///
    /// # Errors
    ///
    /// Returns a `ClientError` when no account has the issue, more than one
    /// does, or the request fails.
    pub async fn resolve_linear_issue(
        &self,
        identifier: String,
        account: Option<LinearAccountId>,
    ) -> Result<(LinearAccountId, LinearIssueId), ClientError> {
        match self
            .integrations(IntegrationsRequest::ResolveLinearIssue {
                identifier,
                account,
            })
            .await?
        {
            IntegrationsResponse::LinearIssueResolved { account, issue } => Ok((account, issue)),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Returns the path and current state of Linear’s custom script configuration.
    ///
    /// # Errors
    ///
    /// Returns a `ClientError` if the daemon refuses or the request fails.
    pub async fn linear_script(&self) -> Result<LinearScriptState, ClientError> {
        self.linear_script_state(IntegrationsRequest::LinearScript)
            .await
    }

    /// Configures Linear’s custom script to run this install’s Ensemblr command
    /// and returns the resulting state. Set `replace` to allow overwriting
    /// another program's command.
    ///
    /// # Errors
    ///
    /// Returns a `ClientError` if the daemon refuses or the request fails.
    pub async fn set_up_linear_script(
        &self,
        replace: bool,
    ) -> Result<LinearScriptState, ClientError> {
        self.linear_script_state(IntegrationsRequest::SetUpLinearScript { replace })
            .await
    }

    /// Sends a script read or write `request` and extracts the configuration state.
    ///
    /// # Errors
    ///
    /// Returns a `ClientError` if the daemon refuses or the answer is unexpected.
    async fn linear_script_state(
        &self,
        request: IntegrationsRequest,
    ) -> Result<LinearScriptState, ClientError> {
        match self.integrations(request).await? {
            IntegrationsResponse::LinearScript { state } => Ok(state),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The keyring, the Linear accounts and the Machine Identities.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn integrations_overview(&self) -> Result<IntegrationsInfo, ClientError> {
        info(self.integrations(IntegrationsRequest::Overview).await?)
    }

    /// Starts signing in to Linear: open its `url`, then
    /// [`Client::await_linear_sign_in`].
    ///
    /// # Errors
    ///
    /// `linear_client_id_missing`, `linear_sign_in_ports_busy`.
    pub async fn linear_sign_in(&self) -> Result<SignIn, ClientError> {
        match self
            .integrations(IntegrationsRequest::LinearSignIn { relay: None })
            .await?
        {
            IntegrationsResponse::SignInStarted { attempt, url } => Ok(SignIn { attempt, url }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Waits for the sign-in's browser to come back, at most five minutes.
    ///
    /// # Errors
    ///
    /// `linear_sign_in_timed_out`, `_denied`, `_canceled`, and the rest.
    pub async fn await_linear_sign_in(
        &self,
        attempt: SignInId,
    ) -> Result<LinearAccountInfo, ClientError> {
        match self
            .integrations(IntegrationsRequest::AwaitLinearSignIn { attempt })
            .await?
        {
            IntegrationsResponse::LinearSignedIn { account } => Ok(account),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Stops waiting for the sign-in.
    ///
    /// # Errors
    ///
    /// `unknown_sign_in` once it has finished.
    pub async fn cancel_linear_sign_in(&self, attempt: SignInId) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::CancelLinearSignIn { attempt })
            .await
    }

    /// Disconnects `account`: its token revoked, it and its cache forgotten.
    ///
    /// # Errors
    ///
    /// `unknown_linear_account`.
    pub async fn linear_sign_out(
        &self,
        account: LinearAccountId,
    ) -> Result<IntegrationsInfo, ClientError> {
        info(
            self.integrations(IntegrationsRequest::LinearSignOut { account })
                .await?,
        )
    }

    /// Follows the keyring, the Linear accounts and the Machine
    /// Identities, and the integrations' notices.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_integrations(&self) -> Result<IntegrationsFeed, ClientError> {
        let (live, info) = open(self).await?;
        Ok(IntegrationsFeed {
            client: self.clone(),
            live,
            info,
        })
    }
}

/// What the Integrations feed says next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrationsEvent {
    /// The keyring or an account changed: all of it.
    Changed(IntegrationsInfo),
    /// Linear’s issue cache changed, with the ids written through Ensemblr.
    LinearChanged(Vec<LinearIssueId>),
    /// Something went differently.
    Notice {
        /// The Workspace it is about, if one.
        workspace: Option<WorkspaceId>,
        /// What.
        notice: IntegrationsNotice,
    },
    /// The connection dropped; the next call subscribes again.
    Disconnected,
    /// The subscription is back after a dropped connection.
    Resubscribed(IntegrationsInfo),
}

/// Follows the Integrations subscription. Dropping it ends it.
pub struct IntegrationsFeed {
    client: Client,
    live: Live,
    info: IntegrationsInfo,
}

impl fmt::Debug for IntegrationsFeed {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntegrationsFeed")
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl IntegrationsFeed {
    /// The info as last heard.
    #[must_use]
    pub const fn info(&self) -> &IntegrationsInfo {
        &self.info
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix.
    pub async fn next(&mut self) -> Result<IntegrationsEvent, ClientError> {
        let client = &self.client;
        loop {
            let update = match self
                .live
                .follow(&mut self.info, || open(client), ClientError::is_transient)
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(IntegrationsEvent::Disconnected),
                Step::Resubscribed(state) => {
                    return Ok(IntegrationsEvent::Resubscribed(state));
                }
            };
            match update {
                Update::Integrations(IntegrationsUpdate::Changed { info }) => {
                    self.info.clone_from(&info);
                    return Ok(IntegrationsEvent::Changed(info));
                }
                Update::Integrations(IntegrationsUpdate::LinearChanged { written }) => {
                    return Ok(IntegrationsEvent::LinearChanged(written));
                }
                Update::Integrations(IntegrationsUpdate::Notice { workspace, notice }) => {
                    return Ok(IntegrationsEvent::Notice { workspace, notice });
                }
                _ => {}
            }
        }
    }
}

/// Opens through `client`, returning its route and initial state or a client error.
async fn open(client: &Client) -> Result<(Live, IntegrationsInfo), ClientError> {
    client
        .open_subscription(
            Request::Integrations(IntegrationsRequest::Subscribe),
            |response| match response {
                Response::Integrations(IntegrationsResponse::Info { info }) => Some(info),
                _ => None,
            },
        )
        .await
}
