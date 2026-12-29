//! [`Client`]'s phase 14 requests, each part's in its own file: the
//! keyring, Infisical and Secret rows (`secrets`, Builder A), Linear and
//! the Integrations feed (`linear`, Builder B), the Backlog's Tracker
//! issues and its feed (`trackers`, Builder C). The app and the CLI read
//! the wire's types from here, never from the protocol (ADR 0105).

mod forge_issues;
mod issues;
mod kaneo;
mod linear;
mod relay;
mod secrets;
mod trackers;

pub use ensemblr_protocol::{
    AccountFailure, AccountMatch, Assignee, AssigneeTick, ContainerChoice, Edit, FleetSharing,
    ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssuePatch,
    ForgeIssueRefusal, ForgeIssueRights, ForgeIssueRow, ForgeListing, ForgeRepository,
    InfisicalAccountInfo, InfisicalEnvironment, InfisicalLinkStatus, InfisicalNarrowed,
    InfisicalProblem, InfisicalProject, IntegrationsFailure, IntegrationsInfo, IntegrationsNotice,
    IssueComment, IssueDetail, IssueLinksInfo, IssueMetadata, IssuePatch, IssueScope,
    KaneoAccountInfo, KaneoAccountState, KaneoCredentialKind, KaneoOrganization, KaneoRelay,
    KeyringProblem, KeyringState, LinearAccountInfo, LinearRelay, LinearScriptKind,
    LinearScriptState, LinkAccount, LinkChoice, LinkOrigin, LinkReach, LinkRow, LinkSource,
    LinkState, Listed, NamedChoice, SecretRow, SecretRowReach, SecretValue, SignInExport,
    SignInRef, SourceFreshness, SourceProblem, StateChoice, TrackerAccountState, TrackerFilter,
    TrackerLinksInfo, TrackerProblem, TrackerSource,
};
use ensemblr_protocol::{IntegrationsRequest, IntegrationsResponse, Request, Response};
pub use forge_issues::ForgeIssueSaved;
pub use issues::LinearList;
pub use linear::{IntegrationsEvent, IntegrationsFeed, LinearIssueOpened, SignIn};
pub use trackers::{IssueSeed, TrackersEvent, TrackersFeed};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// Sends a phase 14 request that answers with something.
    async fn integrations(
        &self,
        request: IntegrationsRequest,
    ) -> Result<IntegrationsResponse, ClientError> {
        match self.request(Request::Integrations(request)).await? {
            Response::Integrations(response) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends a phase 14 request that answers `Done`.
    async fn integrations_done(&self, request: IntegrationsRequest) -> Result<(), ClientError> {
        match self.request(Request::Integrations(request)).await? {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }
}
