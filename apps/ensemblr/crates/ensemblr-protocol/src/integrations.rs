//! Phase 14's part of the wire: the keyring, Linear accounts and issues,
//! Infisical Machine Identities and Secrets links, Secret rows, and the
//! Tracker issues on the Board's Backlog. Each shared enum takes one
//! variant that holds this phase's own, tagged by `integrations`:
//! [`crate::Request::Integrations`]
//! (`{"type":"integrations","integrations":"linear_sign_in"}`),
//! [`crate::Response::Integrations`], [`crate::Update::Integrations`] and
//! [`crate::Failure::Integrations`] (`{"code":"integrations","problem":…}`).
//!
//! Two subscriptions: [`IntegrationsRequest::Subscribe`] answers the whole
//! [`IntegrationsInfo`], then [`IntegrationsUpdate::Changed`] with the whole
//! of it again and [`IntegrationsUpdate::Notice`]s;
//! [`IntegrationsRequest::SubscribeTrackers`] answers every Tracker issue
//! once, then [`IntegrationsUpdate::Trackers`] deltas, the latest per frame
//! (ADR 0108).
//!
//! A secret's value goes down once, as a [`SecretValue`], and never comes
//! back: no answer carries one.

mod codes;
mod info;

use std::path::PathBuf;

use ensemblr_core::attachment::Attachment;
use ensemblr_core::integrations::{
    InfisicalAccountId, LinearAccountId, LinearIssueId, LinearTeamId, SecretScope, SignInId,
    TrackerIssue, TrackerKey,
};
use ensemblr_core::{ProjectId, WorkspaceId};
use serde::{Deserialize, Serialize};

pub use codes::{IntegrationsFailure, IntegrationsNotice, SecretValue};
pub use info::{
    AccountFailure, AccountMatch, Assignee, InfisicalAccountInfo, InfisicalEnvironment,
    InfisicalLinkStatus, InfisicalNarrowed, InfisicalProblem, InfisicalProject, IntegrationsInfo,
    IssuePatch, KeyringProblem, KeyringState, LinearAccountInfo, LinearAccountState, LinearComment,
    LinearFilter, LinearIssueDetail, LinearMetadata, LinearNamed, LinearProblem, LinearScope,
    LinearState, LinearTeam, LinkOrigin, SecretRow, SourceFreshness, SourceProblem, TrackerSource,
};

/// A phase 14 request. The comment on each names its answer and its
/// Builder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "integrations", rename_all = "snake_case")]
pub enum IntegrationsRequest {
    /// The keyring, the Linear accounts and the Machine Identities →
    /// `Integrations(Info)` (B).
    Overview,
    /// The same, then [`IntegrationsUpdate::Changed`] and
    /// [`IntegrationsUpdate::Notice`]: a subscription (B).
    Subscribe,
    /// Use the weaker file store from now on, as the user accepted →
    /// `Integrations(Info)` (A).
    AcceptWeakSecretStore,
    /// Start signing in to Linear → `Integrations(SignInStarted)`; the app
    /// opens its `url`, the CLI prints it. `linear_client_id_missing` with
    /// no client id (B).
    LinearSignIn,
    /// Wait for the sign-in's callback, at most five minutes →
    /// `Integrations(LinearSignedIn)` (B).
    AwaitLinearSignIn {
        /// The sign-in.
        attempt: SignInId,
    },
    /// Stop waiting for the sign-in → `Done`; its wait fails with
    /// `linear_sign_in_canceled` (B).
    CancelLinearSignIn {
        /// The sign-in.
        attempt: SignInId,
    },
    /// Revoke the account's token with Linear and forget the account, its
    /// tokens and its cached issues → `Integrations(Info)` (B).
    LinearSignOut {
        /// The account.
        account: LinearAccountId,
    },
    /// The Linear view's list, from the cache → `Integrations(LinearIssues)`
    /// (B).
    LinearIssues {
        /// Which.
        filter: LinearFilter,
    },
    /// Search Linear, coalesced in the daemon; its hits join the cache →
    /// `Integrations(LinearIssues)` (B).
    LinearSearch {
        /// What to look for.
        term: String,
        /// One account's, or every account's.
        account: Option<LinearAccountId>,
        /// One team's.
        team: Option<LinearTeamId>,
        /// Started issues too, as the picker's search does.
        started: bool,
    },
    /// One issue with its description and comments →
    /// `Integrations(LinearIssue)`; ambiguous across accounts is refused
    /// (B).
    LinearIssue {
        /// The account, when known.
        account: Option<LinearAccountId>,
        /// Its id, or its identifier `ENG-1`.
        issue: String,
    },
    /// An account's teams with their states, users, projects and labels →
    /// `Integrations(LinearMetadata)` (B).
    LinearMetadata {
        /// The account.
        account: LinearAccountId,
    },
    /// The user's edit of an issue; any state, completed or canceled
    /// included → `Integrations(LinearIssue)` (B).
    LinearUpdateIssue {
        /// The account.
        account: LinearAccountId,
        /// The issue.
        issue: LinearIssueId,
        /// What changes.
        patch: IssuePatch,
    },
    /// An image of an issue's, fetched by the daemon with the account's
    /// token → `Integrations(AssetFile)`; a host other than Linear's
    /// uploads is refused (B).
    LinearAsset {
        /// The account.
        account: LinearAccountId,
        /// The image's address as the description has it.
        url: String,
    },
    /// Add a Machine Identity; it logs in first, and its client secret is
    /// kept only once that worked → `Integrations(Info)` (A).
    InfisicalAddAccount {
        /// What the user calls it; the instance's host when `None`.
        label: Option<String>,
        /// The instance, `https://app.infisical.com` say; `http://` only on
        /// loopback.
        site_url: String,
        /// The Machine Identity's client id.
        client_id: String,
        /// Its client secret.
        client_secret: SecretValue,
    },
    /// Log the Machine Identity in again → `Integrations(Info)` (A).
    InfisicalCheckAccount {
        /// The account.
        account: InfisicalAccountId,
    },
    /// Forget the Machine Identity, its client secret and its fallbacks →
    /// `Integrations(Info)` (A).
    InfisicalRemoveAccount {
        /// The account.
        account: InfisicalAccountId,
    },
    /// Every project every Machine Identity reaches, each tagged with it →
    /// `Integrations(InfisicalProjects)` (A).
    InfisicalProjects,
    /// The Workspace's Secrets link, where it comes from, which account
    /// resolves it, and the names it resolved last →
    /// `Integrations(InfisicalLink)` (A).
    InfisicalLinkStatus {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Resolve the Project's link with this Machine Identity, on this
    /// Machine → `Done` (A).
    ChooseInfisicalAccount {
        /// The Project.
        project: ProjectId,
        /// The account.
        account: InfisicalAccountId,
    },
    /// Stop using the Project's detected `.infisical.json`, on this Machine
    /// → `Done` (A).
    DismissDetectedInfisical {
        /// The Project.
        project: ProjectId,
    },
    /// The Secret rows of a scope, without values →
    /// `Integrations(SecretRows)` (A).
    ListSecretRows {
        /// The scope.
        scope: SecretScope,
    },
    /// Set a Secret row → `Integrations(SecretRows)` of its scope;
    /// `keyring_unavailable` while no store will take it (A).
    SetSecretRow {
        /// The scope.
        scope: SecretScope,
        /// The variable's name.
        name: String,
        /// Its value.
        value: SecretValue,
    },
    /// Remove a Secret row → `Integrations(SecretRows)` of its scope (A).
    DeleteSecretRow {
        /// The scope.
        scope: SecretScope,
        /// The variable's name.
        name: String,
    },
    /// Every Tracker issue on the Backlog and where each source stands →
    /// `Integrations(Trackers)`, then [`IntegrationsUpdate::Trackers`]: a
    /// subscription (C).
    SubscribeTrackers,
    /// Refresh the trackers' sources; `force` always goes to the network
    /// → `Integrations(Freshness)` once every source has finished (C).
    RefreshTrackers {
        /// Ask even a fresh source.
        force: bool,
    },
    /// Leave the issue off this Machine's Backlog; nothing is written to
    /// the tracker → `Done` (C).
    DismissTrackerIssue {
        /// The issue.
        key: TrackerKey,
    },
    /// Put a dismissed issue back → `Done` (C).
    RestoreTrackerIssue {
        /// The issue.
        key: TrackerKey,
    },
    /// What the first message of a Workspace created from an issue starts
    /// with: the issue as an Attachment, and the prompt →
    /// `Integrations(Seed)`; the app puts it in the draft (C).
    IssueSeed {
        /// The Workspace.
        workspace: WorkspaceId,
    },
}

impl IntegrationsRequest {
    /// Whether it opens a subscription.
    #[must_use]
    pub const fn subscribes(&self) -> bool {
        matches!(self, Self::Subscribe | Self::SubscribeTrackers)
    }
}

/// A phase 14 answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "integrations", rename_all = "snake_case")]
pub enum IntegrationsResponse {
    /// The keyring and the accounts.
    Info {
        /// All of it.
        info: IntegrationsInfo,
    },
    /// A sign-in started: open `url`.
    SignInStarted {
        /// The sign-in.
        attempt: SignInId,
        /// Linear's authorize page.
        url: String,
    },
    /// The sign-in finished.
    LinearSignedIn {
        /// The account, new or with new tokens.
        account: LinearAccountInfo,
    },
    /// Linear issues, merged across accounts.
    LinearIssues {
        /// The issues.
        issues: Vec<TrackerIssue>,
        /// The accounts left out, and why.
        narrowed: Vec<AccountFailure>,
    },
    /// One Linear issue.
    LinearIssue {
        /// It, in full.
        detail: Box<LinearIssueDetail>,
    },
    /// An account's tables.
    LinearMetadata {
        /// The tables.
        metadata: LinearMetadata,
    },
    /// A fetched image, `0600` under the daemon's data folder.
    AssetFile {
        /// Where.
        path: PathBuf,
    },
    /// Infisical projects across Machine Identities.
    InfisicalProjects {
        /// The projects.
        projects: Vec<InfisicalProject>,
        /// The Machine Identities that couldn't list theirs.
        narrowed: Vec<InfisicalNarrowed>,
    },
    /// A Workspace's Secrets link.
    InfisicalLink {
        /// Where it stands.
        status: Box<InfisicalLinkStatus>,
    },
    /// A scope's Secret rows.
    SecretRows {
        /// The rows, by name.
        rows: Vec<SecretRow>,
    },
    /// The Backlog's Tracker issues, as a subscription opens.
    Trackers {
        /// Every one.
        issues: Vec<TrackerIssue>,
        /// Every source.
        freshness: Vec<SourceFreshness>,
    },
    /// Where the sources stand after a refresh.
    Freshness {
        /// Every source.
        freshness: Vec<SourceFreshness>,
    },
    /// A Workspace's first message from its issue.
    Seed {
        /// The prompt.
        prompt: String,
        /// The issue, written out as an Attachment.
        attachments: Vec<Attachment>,
    },
}

/// A phase 14 subscription's change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "integrations", rename_all = "snake_case")]
pub enum IntegrationsUpdate {
    /// The keyring or an account changed: all of it again.
    Changed {
        /// All of it.
        info: IntegrationsInfo,
    },
    /// Something went differently: a fallback was used, an account
    /// narrowed a list, a team key is ambiguous.
    Notice {
        /// The Workspace it is about, if one.
        workspace: Option<WorkspaceId>,
        /// What.
        notice: IntegrationsNotice,
    },
    /// The Backlog's Tracker issues changed.
    Trackers {
        /// Issues new or changed.
        upserts: Vec<TrackerIssue>,
        /// Issues gone.
        removed: Vec<TrackerKey>,
        /// The sources whose standing changed.
        freshness: Vec<SourceFreshness>,
    },
}
