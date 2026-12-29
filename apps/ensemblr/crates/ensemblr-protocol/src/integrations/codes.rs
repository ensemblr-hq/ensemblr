//! Phase 14's codes (ADR 0115): every failure and notice the app words,
//! each `Display` the English fallback for logs and the CLI. No code
//! carries a token, a secret or the text of a service's error body.

use std::fmt;
use std::path::PathBuf;

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{
    EnvNameProblem, InfisicalAccountId, KaneoOrganizationId, LinearAccountId, LinearOrganizationId,
    SignInId,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize as _;

use super::info::{AccountFailure, KeyringProblem, SourceProblem};

/// Why an Integrations request failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum IntegrationsFailure {
    /// A tracker refusal through the shared account seam.
    #[error("tracker: {tracker:?}")]
    Tracker {
        /// The shared failure code.
        #[serde(default = "super::info::unreachable_problem")]
        tracker: super::info::TrackerProblem,
    },
    /// No store will take a secret until the user accepts the weaker file
    /// store.
    #[error("no keyring answers ({keyring:?}), so the secret wasn't stored")]
    KeyringUnavailable {
        /// Why.
        keyring: KeyringProblem,
    },
    /// No Linear OAuth client id is set: the build carries none and
    /// `app.linear.clientId` is unset.
    #[error("no Linear OAuth client id is set")]
    LinearClientIdMissing,
    /// No Linear account is connected.
    #[error("Linear isn't connected")]
    LinearNotConnected,
    /// Linear is waiting for a Fleet member that may hold newer tokens.
    #[error("the Linear account {account} is waiting for the Fleet")]
    LinearWaitingForFleet {
        /// The waiting account.
        account: LinearAccountId,
    },
    /// The account must be connected again.
    #[error("the Linear account {account} must be connected again")]
    LinearReconnectRequired {
        /// It.
        account: LinearAccountId,
    },
    /// No Linear account on this Machine has that id.
    #[error("no Linear account {account} is connected")]
    UnknownLinearAccount {
        /// The id named.
        account: LinearAccountId,
    },
    /// The issue matches in more than one account: name one.
    #[error("that issue is in more than one Linear account")]
    LinearAmbiguousAccount {
        /// The accounts it is in.
        accounts: Vec<LinearAccountId>,
    },
    /// No connected account has the issue.
    #[error("no connected Linear account has {issue}")]
    LinearNotFound {
        /// The id or identifier named.
        issue: String,
    },
    /// No connected account has the supplied issue identifier.
    #[error("no connected Linear account has {identifier}")]
    LinearIssueNotFound {
        /// The issue identifier.
        identifier: String,
    },
    /// The issue identifier matches in more than one connected account.
    #[error("{identifier} is in more than one connected Linear account")]
    LinearIssueAmbiguous {
        /// The issue identifier.
        identifier: String,
    },
    /// No Project can be chosen for the issue.
    #[error("no Project matches {identifier}")]
    NoProjectForIssue {
        /// The issue identifier.
        identifier: String,
    },
    /// More than one Project matches the issue.
    #[error("several Projects match {identifier}: {projects:?}")]
    SeveralProjectsForIssue {
        /// The issue identifier.
        identifier: String,
        /// The matching Projects.
        projects: Vec<ProjectId>,
    },
    /// Linear's custom script configuration cannot be read as expected.
    #[error("cannot read Linear's custom script configuration at {path}")]
    LinearScriptUnreadable {
        /// The configuration file's path.
        path: PathBuf,
    },
    /// Linear's custom script points to another program.
    #[error("Linear's custom script runs {path}; use --replace to replace it")]
    LinearScriptOtherCommand {
        /// The other program's executable path.
        path: PathBuf,
    },
    /// Linear limits the requests.
    #[error("Linear is limiting requests")]
    LinearRateLimited {
        /// When the limit resets, ms since the epoch, if Linear said.
        reset_at_ms: Option<i64>,
    },
    /// Linear refused the account the request.
    #[error("Linear refused the request")]
    LinearPermissionDenied,
    /// Linear refused a value of the request.
    #[error("Linear refused the request's {field}")]
    LinearInvalid {
        /// Which field.
        field: String,
    },
    /// Linear couldn't be reached, or didn't answer in time.
    #[error("Linear couldn't be reached")]
    LinearUnreachable,
    /// No sign-in has that id: it finished, or was never started.
    #[error("no Linear sign-in {attempt} is waiting")]
    UnknownSignIn {
        /// The id named.
        attempt: SignInId,
    },
    /// The browser didn't come back within five minutes.
    #[error("the Linear sign-in timed out")]
    LinearSignInTimedOut,
    /// Linear, or the user, refused the sign-in.
    #[error("the Linear sign-in was refused")]
    LinearSignInDenied,
    /// The sign-in was stopped.
    #[error("the Linear sign-in was canceled")]
    LinearSignInCanceled,
    /// Every callback port is taken.
    #[error("every port Linear's sign-in can come back to is in use")]
    LinearSignInPortsBusy,
    /// An image's address isn't on Linear's uploads host: the token goes
    /// nowhere else.
    #[error("that image isn't on Linear's uploads host")]
    LinearAssetHostRefused,
    /// A GitHub or GitLab issue couldn't be read or written (ADR 0314).
    #[error("{refusal}")]
    ForgeIssue {
        /// Why.
        refusal: ForgeIssueRefusal,
    },
    /// An instance's address isn't one: not a URL, or not `https://` off
    /// loopback.
    #[error("Infisical instances are reached over https:// only, except on this computer")]
    InfisicalInsecureUrl,
    /// Infisical refused the Machine Identity's client id and secret.
    #[error("Infisical refused the Machine Identity")]
    InfisicalAuthFailed,
    /// The instance couldn't be reached, or didn't answer in time.
    #[error("Infisical couldn't be reached")]
    InfisicalUnreachable,
    /// No Machine Identity on this Machine has that id.
    #[error("no Machine Identity {account} is added")]
    UnknownInfisicalAccount {
        /// The id named.
        account: InfisicalAccountId,
    },
    /// The name can't be an environment variable's.
    #[error("that can't be an environment variable's name ({name:?})")]
    InvalidEnvName {
        /// Why.
        name: EnvNameProblem,
    },
    /// The Workspace wasn't created from an issue.
    #[error("the Workspace wasn't created from an issue")]
    NoLinkedIssue,
    /// The Project's repository doesn't take that issue (`[linear] teams`).
    #[error("Project {project} doesn't take that issue")]
    IssueNotTaken {
        /// The Project.
        project: ProjectId,
    },
    /// What was picked for the repository can't be read, so no issue is taken
    /// by it, and nothing but following the settings file replaces it.
    #[error("the picked Issue links can't be read")]
    IssueLinksUnreadable,
    /// The repository's settings file has a problem at `path` that keeps its own
    /// list of links from being read, so no pick is made from it.
    #[error(".ensemblr/settings.toml can't be read at {path}, so the Issue links stay as they are")]
    IssueLinksFileUnread {
        /// Where, as the file's diagnostics say it: `$.linear.projects`, or `$`
        /// for a file that doesn't parse.
        path: String,
    },
}

/// Why a GitHub or GitLab issue request was refused. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum ForgeIssueRefusal {
    /// The address is on no repository of this Environment's Projects.
    #[error("that issue isn't in a repository of a project here")]
    UnknownRepository,
    /// The forge has no such issue there now: deleted, moved, or another one
    /// under the same number.
    #[error("the issue isn't there any more")]
    NotFound,
    /// It is a pull request, or a GitLab task or incident.
    #[error("that isn't an issue")]
    NotAnIssue,
    /// The forge doesn't let the signed-in user do it.
    #[error("you aren't allowed to change that issue")]
    Denied,
    /// Another user is signed in to the forge than the one who opened the
    /// issue.
    #[error("you're signed in as someone else since you opened that issue")]
    SignInChanged,
    /// `gh` or `glab` couldn't ask.
    #[error("the forge couldn't be asked")]
    Unread {
        /// What stopped it.
        problem: SourceProblem,
    },
}

/// Something in phase 14 that went differently, on the Integrations
/// subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "notice", rename_all = "snake_case")]
pub enum IntegrationsNotice {
    /// Required REST operations are absent.
    #[error("Kaneo lacks {missing:?}; supported since {floor}")]
    KaneoSpecRefused {
        /// Missing method/path pairs.
        #[serde(default)]
        missing: Vec<String>,
        /// First supported release.
        #[serde(default)]
        floor: String,
    },
    /// The browser sign-in timed out.
    #[error("Kaneo: SignInTimedOut")]
    KaneoSignInTimedOut,
    /// The browser sign-in was refused.
    #[error("Kaneo: SignInDenied")]
    KaneoSignInDenied,
    /// The browser sign-in was canceled.
    #[error("Kaneo: SignInCanceled")]
    KaneoSignInCanceled,
    /// No loopback callback port could be bound.
    #[error("Kaneo: PortsBusy")]
    KaneoPortsBusy,
    /// Some accounts were left out of the result.
    #[error("Kaneo: Narrowed")]
    KaneoNarrowed {
        /// Accounts left out of the result.
        #[serde(default)]
        failures: Vec<AccountFailure>,
    },
    /// A linked issue could not be moved.
    #[error("Kaneo: CloseOutSkipped")]
    KaneoCloseOutSkipped {
        /// Organization whose linked issue could not be moved.
        #[serde(default)]
        organization: KaneoOrganizationId,
    },
    /// A repository key matches more than one Kaneo project.
    #[error("Kaneo: ProjectKeyAmbiguous")]
    KaneoProjectKeyAmbiguous {
        /// Repository whose claim is ambiguous.
        #[serde(default)]
        project: ProjectId,
        /// The ambiguous key.
        #[serde(default)]
        key: String,
    },
    /// A merged Linear read left accounts out.
    #[error("some Linear accounts couldn't be read")]
    LinearNarrowed {
        /// They, and why.
        failures: Vec<AccountFailure>,
    },
    /// Linear didn't take the token back on sign-out; it was forgotten
    /// here anyway.
    #[error("Linear didn't confirm the sign-out; the account was removed here")]
    LinearRevokeFailed,
    /// A merge couldn't move the linked issue: no account here for its
    /// organization.
    #[error("the linked Linear issue wasn't moved: its organization isn't connected here")]
    LinearCloseOutSkipped {
        /// Its organization.
        organization: LinearOrganizationId,
    },
    /// A team key in `[linear] teams` names teams in two organizations:
    /// name it by id.
    #[error("the team key {key} is in more than one Linear organization")]
    LinearTeamKeyAmbiguous {
        /// The Project whose settings name it.
        project: ProjectId,
        /// The key.
        key: String,
        /// The organizations' names.
        organizations: Vec<String>,
    },
    /// Infisical couldn't be read, so the last values it gave were used.
    #[error("Infisical couldn't be read; its last values were used")]
    InfisicalFallbackUsed {
        /// When those were fetched, ms since the epoch.
        since: i64,
    },
    /// Infisical couldn't be read and nothing was kept, so the process
    /// started without its variables.
    #[error("Infisical couldn't be read; the process started without its variables")]
    InfisicalUnavailable,
    /// The Workspace is linked, but no Machine Identity resolves the link.
    #[error("no Machine Identity resolves the Workspace's Infisical link")]
    InfisicalNoAccountForLink,
    /// Secrets go to the weaker file store.
    #[error("secrets are kept in the weaker file store")]
    WeakSecretStoreInUse,
}

/// A secret's value on its one way down, from the app to the daemon:
/// written once, never answered back. Its `Debug` hides it; it is wiped
/// when dropped.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SecretValue(String);

impl SecretValue {
    /// `value`, to send.
    #[must_use]
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The value, for the daemon to store.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(..)")
    }
}

impl Drop for SecretValue {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}
