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
//! back: no answer carries one. There are two exceptions, both ADR 0191's
//! and both for an app giving one Environment another's sign-in:
//! [`IntegrationsRequest::ExportSignIn`]'s [`SignInExport`], and the code
//! [`IntegrationsResponse::LinearCallbackCaught`] hands over, which is
//! worthless without the verifier that never leaves the Environment that
//! started the sign-in.

mod codes;
mod forge_issues;
mod info;
mod links;
mod script;

use std::path::PathBuf;

use ensemblr_core::attachment::Attachment;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    ContainerId, InfisicalAccountId, IssueContainer, KaneoAccountId, LinearAccountId,
    LinearIssueId, LinkChange, LinkTracker, SecretScope, SignInId, TrackerAccountRef, TrackerIssue,
    TrackerKey,
};
use ensemblr_core::{CallbackId, ProjectId, WorkspaceId};
use serde::{Deserialize, Serialize};

pub use codes::{ForgeIssueRefusal, IntegrationsFailure, IntegrationsNotice, SecretValue};
pub use forge_issues::{
    AssigneeTick, Edit, ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome,
    ForgeIssuePatch, ForgeIssueRights, ForgeIssueRow, ForgeListing, ForgeRepository,
};
pub use info::{
    AccountFailure, AccountMatch, Assignee, ContainerChoice, FleetSharing, InfisicalAccountInfo,
    InfisicalEnvironment, InfisicalLinkStatus, InfisicalNarrowed, InfisicalProblem,
    InfisicalProject, IntegrationsInfo, IssueComment, IssueDetail, IssueMetadata, IssuePatch,
    IssueScope, KaneoAccountInfo, KaneoAccountState, KaneoOrganization, KeyringProblem,
    KeyringState, LinearAccountInfo, LinkOrigin, NamedChoice, SecretRow, SecretRowReach,
    SourceFreshness, SourceProblem, StateChoice, TrackerAccountState, TrackerFilter,
    TrackerProblem, TrackerSource,
};
pub use links::{
    IssueLinksInfo, LinkAccount, LinkChoice, LinkReach, LinkRow, LinkSource, LinkState, Listed,
    TrackerLinksInfo,
};
pub use script::{LinearScriptKind, LinearScriptState};

/// A phase 14 request. The comment on each names its answer and its
/// Builder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "integrations", rename_all = "snake_case")]
pub enum IntegrationsRequest {
    /// Resolves an organization-scoped Kaneo link to its opaque id → `KaneoIssueResolved`.
    ResolveKaneoLink {
        /// The local account to use.
        account: KaneoAccountId,
        /// The full issue link, retaining its organization and project identity.
        link: String,
    },
    /// Connects an API key to a Kaneo instance.
    KaneoConnect {
        /// Web address.
        #[serde(default)]
        address: String,
        /// Optional separate API address.
        #[serde(default)]
        api_address: Option<String>,
        /// API key, sent only once.
        #[serde(default)]
        key: SecretValue,
        /// API key by default; session when copying a browser sign-in.
        #[serde(default)]
        kind: KaneoCredentialKind,
        /// Copied browser session expiry, milliseconds since the epoch.
        #[serde(default)]
        expires_at: Option<i64>,
    },
    /// Starts a Kaneo browser sign-in, optionally relayed.
    KaneoSignIn {
        /// Web address.
        #[serde(default)]
        address: String,
        /// Optional API address.
        #[serde(default)]
        api_address: Option<String>,
        /// Callback held by another Environment.
        #[serde(default)]
        relay: Option<KaneoRelay>,
    },
    /// Waits for the browser sign-in.
    AwaitKaneoSignIn {
        /// Sign-in attempt.
        #[serde(default)]
        attempt: SignInId,
    },
    /// Cancels the browser sign-in.
    CancelKaneoSignIn {
        /// Sign-in attempt.
        #[serde(default)]
        attempt: SignInId,
    },
    /// Binds an ephemeral loopback callback.
    BindKaneoCallback,
    /// Waits for the callback code.
    AwaitKaneoCallback {
        /// Callback handle.
        #[serde(default)]
        callback: CallbackId,
    },
    /// Cancels a bound callback.
    CancelKaneoCallback {
        /// Callback handle.
        #[serde(default)]
        callback: CallbackId,
    },
    /// Finishes a relayed browser sign-in.
    FinishKaneoSignIn {
        /// Sign-in attempt.
        #[serde(default)]
        attempt: SignInId,
        /// Authorization code.
        #[serde(default)]
        code: SecretValue,
        /// Callback state.
        #[serde(default)]
        state: String,
    },
    /// Forgets a Kaneo account and its local credential.
    KaneoSignOut {
        /// Account to forget.
        #[serde(default)]
        account: KaneoAccountId,
    },
    /// The keyring, the Linear accounts and the Machine Identities →
    /// `Integrations(Info)` (B).
    Overview,
    /// The same, then [`IntegrationsUpdate::Changed`] and
    /// [`IntegrationsUpdate::Notice`]: a subscription (B).
    Subscribe,
    /// Use the weaker file store from now on, as the user accepted →
    /// `Integrations(Info)` (A).
    AcceptWeakSecretStore,
    /// Open a Workspace from a Linear issue → `Integrations(LinearIssueOpened)`.
    OpenLinearIssue {
        /// The issue identifier.
        identifier: String,
        /// A checkout or worktree that identifies the preferred Project.
        work_dir: Option<PathBuf>,
        /// The account selected in the Issues view, when the request came from there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<LinearAccountId>,
    },
    /// Find the Linear issue an identifier names across the connected
    /// accounts, or in `account` → `Integrations(LinearIssueResolved)`;
    /// refused when no account has it or more than one does (ADR 0251).
    ResolveLinearIssue {
        /// The issue identifier.
        identifier: String,
        /// The account to look in; every connected one when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<LinearAccountId>,
    },
    /// Read the custom script's state → `Integrations(LinearScript)`.
    LinearScript,
    /// Write the Ensemblr command → `Integrations(LinearScript)`.
    SetUpLinearScript {
        /// Allow replacing another program's custom script.
        replace: bool,
    },
    /// Start signing in to Linear → `Integrations(SignInStarted)`; the app
    /// opens its `url`, the CLI prints it. `linear_client_id_missing` with
    /// no client id (B). With a `relay`, this Environment binds no callback
    /// of its own: the app catches Linear's redirect on its Machine and
    /// finishes the sign-in with [`Self::FinishLinearSignIn`] (ADR 0193).
    LinearSignIn {
        /// Where the app's own Environment caught the redirect, and the
        /// `state` it chose; `None` is the sign-in as before.
        #[serde(default)]
        relay: Option<LinearRelay>,
    },
    /// The code the app's callback caught, for an attempt started with a
    /// `relay` → `Integrations(LinearSignedIn)`. The `state` is checked in
    /// constant time.
    FinishLinearSignIn {
        /// The sign-in.
        attempt: SignInId,
        /// The authorization code.
        code: SecretValue,
        /// The `state` the redirect carried.
        state: String,
    },
    /// On the app's own Environment: bind Linear's loopback callback for a
    /// sign-in another Environment runs → `Integrations(LinearCallbackBound)`.
    BindLinearCallback,
    /// Wait for that callback's code, at most five minutes →
    /// `Integrations(LinearCallbackCaught)`.
    AwaitLinearCallback {
        /// The callback.
        callback: CallbackId,
    },
    /// Stop waiting and free its port → `Done`.
    CancelLinearCallback {
        /// The callback.
        callback: CallbackId,
    },
    /// A sign-in of this Environment, for the app to give another →
    /// `Integrations(SignInExported)`. The one request whose answer carries
    /// a secret (ADR 0191). There is no Linear arm: Linear rotates its
    /// refresh token, so a copy runs a fresh, relayed authorization on the
    /// target.
    ExportSignIn {
        /// Which.
        what: SignInRef,
    },
    /// Give this Environment's `gh` a token, as `gh auth login --hostname
    /// github.com --with-token` does → `Done` (ADR 0191).
    ImportGhToken {
        /// The token.
        token: SecretValue,
    },
    /// Give this Environment's `glab` a token for `host`, as `glab auth
    /// login --hostname <host> --stdin` does → `Done` (ADR 0191, 0242).
    ImportGlabToken {
        /// The GitLab host.
        host: String,
        /// The token.
        token: SecretValue,
    },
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
    /// The Issues view's list, from the cache → `Integrations(Issues)`
    /// (B).
    #[serde(rename = "linear_issues")]
    Issues {
        /// The account selector; absent selects every account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
        /// Which.
        filter: TrackerFilter,
        /// Syncs from Linear though the cache is fresh, as the view's
        /// Refresh does.
        #[serde(default)]
        force: bool,
        /// Reports narrowing in the reply without posting a notice.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        quiet: bool,
    },
    /// Read the cached list without refreshing or posting notices → `Integrations(Issues)` (B).
    #[serde(rename = "linear_issues_cached")]
    IssuesCached {
        /// The account selector; absent selects every account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
        /// Which cached rows to return.
        filter: TrackerFilter,
    },
    /// Search Linear, coalesced in the daemon; its hits join the cache →
    /// `Integrations(Issues)` (B).
    #[serde(rename = "linear_search")]
    SearchIssues {
        /// What to look for.
        term: String,
        /// One account's, or every account's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
        /// One team's.
        team: Option<ContainerId>,
        /// Started issues too, as the picker's search does.
        started: bool,
    },
    /// One issue with its description and comments →
    /// `Integrations(LinearIssue)`; ambiguous across accounts is refused
    /// (B).
    #[serde(rename = "linear_issue")]
    Issue {
        /// The account, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
        /// Its id, or its identifier `ENG-1`.
        issue: String,
    },
    /// An account's teams with their states, users, projects and labels →
    /// `Integrations(IssueMetadata)` (B).
    #[serde(rename = "linear_metadata")]
    IssueMetadata {
        /// The account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
        /// Read from Linear even if the cached tables are fresh.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        force: bool,
    },
    /// The user's edit of an issue; any state, completed or canceled
    /// included → `Integrations(LinearIssue)` (B).
    #[serde(rename = "linear_update_issue")]
    UpdateIssue {
        /// The account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
        /// The issue.
        issue: LinearIssueId,
        /// What changes.
        patch: IssuePatch,
    },
    /// An image of an issue's, fetched by the daemon with the account's
    /// token → `Integrations(AssetFile)`; a host other than Linear's
    /// uploads is refused (B).
    #[serde(rename = "linear_asset")]
    IssueAsset {
        /// The account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<TrackerAccountRef>,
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
        /// Keep it on this Machine (`Some(true)`) or share it with the Fleet
        /// (`Some(false)`); `None` leaves a row as it is and shares a new one.
        only_here: Option<bool>,
    },
    /// Mark a Secret row "Only on this Machine", or share it, without its
    /// value → `Integrations(SecretRows)` of its scope. Marking a shared row
    /// keeps a copy here and leaves the Fleet's alone; sharing a marked one
    /// makes its value the Fleet's.
    ShareSecretRow {
        /// The scope.
        scope: SecretScope,
        /// The variable's name.
        name: String,
        /// Whether it stays on this Machine.
        only_here: bool,
    },
    /// Remove a Secret row → `Integrations(SecretRows)` of its scope (A).
    DeleteSecretRow {
        /// The scope.
        scope: SecretScope,
        /// The variable's name.
        name: String,
    },
    /// Which teams and projects the Project takes issues from, and what else
    /// its accounts offer (ADR 0278) → `Integrations(IssueLinks)`.
    IssueLinks {
        /// The Project.
        project: ProjectId,
    },
    /// Change which teams and projects of a tracker the Project takes issues
    /// from, over what its `settings.toml` names, for every clone and every
    /// Machine of the Fleet (ADR 0278) → `Done`. The daemon applies it to the
    /// links in effect by then.
    ChangeIssueLinks {
        /// The Project.
        project: ProjectId,
        /// The tracker.
        tracker: LinkTracker,
        /// What the user did.
        change: LinkChange,
    },
    /// Which of this Environment's Projects take an issue, on its Backlog or
    /// not → `Integrations(IssueTakers)`.
    IssueTakers {
        /// The issue.
        issue: TrackerKey,
        /// What numbers it.
        container: IssueContainer,
    },
    /// The open issues of every repository of this Environment's Projects,
    /// assigned or not, for the Issues view (ADR 0314) →
    /// `Integrations(ForgeListing)`. A repository is read again once its rows
    /// are five minutes old.
    ForgeIssues {
        /// Read every repository now.
        #[serde(default)]
        force: bool,
        /// The revision of the answer this request follows: it is answered
        /// once the lists differ from that revision, and
        /// [`ForgeListing::Unchanged`] when they stay so for long. A forced
        /// request ignores it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seen: Option<u64>,
    },
    /// Search the issues of those repositories, closed ones included →
    /// `Integrations(ForgeIssues)`.
    SearchForgeIssues {
        /// What to look for, or an issue's number.
        term: String,
        /// One forge's repositories only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        forge: Option<Forge>,
        /// One repository only, by [`ForgeRepository`]'s container id.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repository: Option<ContainerId>,
    },
    /// One GitHub or GitLab issue with its description and comments →
    /// `Integrations(ForgeIssue)`. Refused with
    /// [`IntegrationsFailure::ForgeIssue`] unless its page is on a repository
    /// of this Environment's Projects.
    ForgeIssue {
        /// Its page.
        url: String,
    },
    /// The user's edit of a GitHub or GitLab issue →
    /// `Integrations(ForgeIssueUpdated)`. Refused as
    /// [`IntegrationsRequest::ForgeIssue`] is.
    UpdateForgeIssue {
        /// Its page.
        url: String,
        /// The forge's own id the row or the detail held (ADR 0271). An
        /// issue read with another one is not written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Who was signed in when the user opened it: the row's `viewer`. An
        /// issue read by another user is not written, and neither a conflict
        /// nor a change that is already made is answered.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        viewer: Option<String>,
        /// What changes.
        patch: ForgeIssuePatch,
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

/// Where a relayed Linear sign-in's redirect goes: the app's own
/// Environment holds a loopback callback, and the Environment signing in
/// checks the address is one of its own callback ports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinearRelay {
    /// `http://127.0.0.1:<port>/callback`.
    pub redirect_uri: String,
    /// The `state` the app's callback expects.
    pub state: String,
}

/// A sign-in one Environment can give another (ADR 0191).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sign_in", rename_all = "snake_case")]
pub enum SignInRef {
    /// A Kaneo credential that does not rotate.
    Kaneo {
        /// The local account.
        #[serde(default)]
        account: KaneoAccountId,
    },
    /// A Machine Identity.
    Infisical {
        /// The account.
        account: InfisicalAccountId,
    },
    /// `gh`'s token for github.com.
    Gh,
    /// `glab`'s token for `host`.
    Glab {
        /// The GitLab host.
        host: String,
    },
}

/// What [`IntegrationsRequest::ExportSignIn`] answers: a secret, once, for
/// the app to pass on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum SignInExport {
    /// A Kaneo credential copied to another Environment.
    Kaneo {
        /// Web address.
        #[serde(default)]
        address: String,
        /// API address.
        #[serde(default)]
        api_address: String,
        /// Credential, sent only once.
        #[serde(default)]
        credential: SecretValue,
        /// API key or browser session.
        #[serde(default)]
        kind: KaneoCredentialKind,
        /// Browser session expiry, milliseconds since the epoch.
        #[serde(default)]
        expires_at: Option<i64>,
    },
    /// What `InfisicalAddAccount` takes on the other Environment.
    Infisical {
        /// What the user calls it.
        label: String,
        /// The instance.
        site_url: String,
        /// The Machine Identity's client id.
        client_id: String,
        /// Its client secret.
        client_secret: SecretValue,
    },
    /// What `ImportGhToken` takes.
    Gh {
        /// The token.
        token: SecretValue,
    },
    /// What `ImportGlabToken` takes.
    Glab {
        /// The GitLab host.
        host: String,
        /// The token.
        token: SecretValue,
    },
}

/// An Integrations answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "integrations", rename_all = "snake_case")]
pub enum IntegrationsResponse {
    /// An opaque issue id resolved within the requested account and organization.
    KaneoIssueResolved {
        /// The resolved issue.
        issue: ensemblr_core::integrations::KaneoIssueId,
    },
    /// A new or reconnected Kaneo account.
    KaneoSignedIn {
        /// The account.
        #[serde(default)]
        account: KaneoAccountInfo,
    },
    /// Bound callback held on this Environment.
    KaneoCallbackBound {
        /// Callback handle.
        #[serde(default)]
        callback: CallbackId,
        /// Loopback address.
        #[serde(default)]
        redirect_uri: String,
        /// Expected callback state.
        #[serde(default)]
        state: String,
    },
    /// Code caught for the relayed sign-in.
    KaneoCallbackCaught {
        /// Authorization code.
        #[serde(default)]
        code: SecretValue,
    },
    /// The keyring and the accounts.
    Info {
        /// All of it.
        info: IntegrationsInfo,
    },
    /// The Workspace opened for a Linear issue.
    LinearIssueOpened {
        /// The Workspace to show.
        workspace: WorkspaceId,
        /// Whether a Workspace was created for the issue.
        created: bool,
        /// Whether a connected app received the script's control update.
        shown: bool,
    },
    /// The Linear issue an identifier names, and the account that has it.
    LinearIssueResolved {
        /// The account it was found through.
        account: LinearAccountId,
        /// Its id, as `SourceRequest::LinearIssue` takes it.
        issue: LinearIssueId,
    },
    /// The state of Linear's custom script configuration.
    LinearScript {
        /// The configuration file's path and entry.
        state: LinearScriptState,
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
    #[serde(rename = "linear_issues")]
    Issues {
        /// The issues.
        issues: Vec<TrackerIssue>,
        /// The accounts left out, and why.
        narrowed: Vec<AccountFailure>,
    },
    /// One Linear issue.
    #[serde(rename = "linear_issue")]
    Issue {
        /// It, in full.
        detail: Box<IssueDetail>,
    },
    /// An account's tables.
    #[serde(rename = "linear_metadata")]
    IssueMetadata {
        /// The tables.
        metadata: IssueMetadata,
    },
    /// The own Environment's callback is bound: the app puts `redirect_uri`
    /// and `state` in the relayed sign-in's request.
    LinearCallbackBound {
        /// The callback.
        callback: CallbackId,
        /// Linear's redirect address, `http://127.0.0.1:<port>/callback`.
        redirect_uri: String,
        /// The `state` the redirect will carry.
        state: String,
    },
    /// The callback caught Linear's redirect.
    LinearCallbackCaught {
        /// The authorization code.
        code: SecretValue,
    },
    /// A sign-in, for the app to give another Environment (ADR 0191).
    SignInExported(SignInExport),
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
    /// A Project's Issue links.
    IssueLinks {
        /// All of it.
        info: Box<IssueLinksInfo>,
    },
    /// The Projects that take an issue.
    IssueTakers {
        /// Them.
        projects: Vec<ProjectId>,
    },
    /// GitHub and GitLab issues the search box's words found.
    ForgeIssues {
        /// Them, with where each source stands.
        list: ForgeIssueList,
    },
    /// GitHub and GitLab issues listed.
    ForgeListing {
        /// The list, or that it is as the request last saw it.
        listing: ForgeListing,
    },
    /// One GitHub or GitLab issue.
    ForgeIssue {
        /// It, in full.
        detail: Box<ForgeIssueDetail>,
    },
    /// What became of a GitHub or GitLab edit.
    ForgeIssueUpdated {
        /// Whether all, some or none of it was saved.
        outcome: ForgeIssueOutcome,
        /// The issue as the forge has it now.
        detail: Box<ForgeIssueDetail>,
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
    /// Linear’s issue cache changed.
    LinearChanged {
        /// Issues changed by writes through Ensemblr.
        written: Vec<LinearIssueId>,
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
        /// Every source, when the set or any standing changed: the whole
        /// list replaces the follower's, so a source that went is gone.
        freshness: Option<Vec<SourceFreshness>>,
    },
}

/// A relay callback for Kaneo's dynamic OAuth registration.
pub type KaneoRelay = LinearRelay;

/// The kind of a copied Kaneo credential.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KaneoCredentialKind {
    /// A user-created API key.
    #[default]
    ApiKey,
    /// A non-refreshable browser session.
    Session,
}
