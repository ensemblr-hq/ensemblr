//! What phase 14's answers carry. No type here holds a secret's value.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{
    ContainerId, InfisicalAccountId, IssueAccountId, IssueState as DomainIssueState,
    KaneoAccountId, LinearAccountId, LinearOrganizationId, Person, TrackerAccountRef, TrackerIssue,
};
use ensemblr_core::settings::Infisical;
use serde::{Deserialize, Serialize};
use url::{Position, Url};

/// The keyring, the Linear accounts and the Machine Identities on this
/// Machine: what the Integrations pane shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationsInfo {
    /// Which store secrets go to.
    pub keyring: KeyringState,
    /// Whether a Linear OAuth client id is set, built in or by
    /// `app.linear.clientId`; without one Connect is off.
    pub linear_client_id: bool,
    /// The Linear accounts, one per organization.
    pub linear: Vec<LinearAccountInfo>,
    /// Connected Kaneo accounts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kaneo: Vec<KaneoAccountInfo>,
    /// The Machine Identities.
    pub infisical: Vec<InfisicalAccountInfo>,
    /// What is shared with the Fleet; `None` outside one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fleet: Option<FleetSharing>,
}

/// Which store secrets go to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "keyring", rename_all = "snake_case")]
pub enum KeyringState {
    /// The Secret Service.
    SecretService,
    /// The macOS login Keychain.
    Keychain,
    /// The weaker file store, as the user accepted.
    WeakFile,
    /// Memory only: tests and the bench.
    Memory,
    /// None: storing a secret is refused until the user accepts the weaker
    /// file store.
    Unavailable {
        /// Why.
        problem: KeyringProblem,
    },
}

/// Why the keyring doesn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyringProblem {
    /// No keyring: no session bus or no Secret Service, or macOS before
    /// phase 18.
    NoKeyring,
    /// It is locked.
    Locked,
    /// It refused.
    Denied,
}

/// A Linear account on this Machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinearAccountInfo {
    /// Operations this account supports.
    #[serde(
        default = "linear_capabilities",
        skip_serializing_if = "all_capabilities"
    )]
    pub capabilities: ensemblr_core::integrations::IssueCapabilities,
    /// This Machine's id of it.
    pub id: LinearAccountId,
    /// Its organization.
    pub organization: LinearOrganizationId,
    /// The organization's name.
    pub organization_name: String,
    /// The organization's `urlKey`.
    pub url_key: String,
    /// Who it is signed in as: Linear's user id, for "assigned to me".
    #[serde(default)]
    pub viewer_id: String,
    /// Who it is signed in as.
    pub viewer_name: String,
    /// Whether it works.
    pub state: TrackerAccountState,
}

/// Whether a Tracker account works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackerAccountState {
    /// A refused Linear pair is waiting for the Fleet.
    WaitingForFleet,
    /// It does.
    Connected,
    /// Its refresh token was refused: Reconnect. Its cached issues stay,
    /// left out of every list.
    ReconnectRequired,
}

/// A Linear account a merged read left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountFailure {
    /// The account.
    pub account: TrackerAccountRef,
    /// Its organization's name.
    pub organization_name: String,
    /// Why.
    pub problem: TrackerProblem,
}

/// Why a Tracker account couldn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum TrackerProblem {
    /// A refused Linear pair is waiting for the Fleet.
    WaitingForFleet,
    /// A tracker instance address is invalid.
    AddressInvalid,
    /// An asset address is outside the account instance.
    AssetHostRefused,
    /// A paced sync resumes at the next refresh.
    SyncPaused,
    /// The requested issue was not found.
    NotFound,
    /// The service refused an input value.
    InvalidRequest,
    /// The instance does not serve the required REST operations.
    SpecRefused,
    /// It must be connected again.
    ReconnectRequired,
    /// Linear limits its requests until then, if it said (ms since the
    /// epoch).
    RateLimited {
        /// When the limit resets.
        reset_at_ms: Option<i64>,
    },
    /// Linear refused it.
    PermissionDenied,
    /// Linear couldn't be reached, or didn't answer in time.
    Unreachable,
}

/// Which Tracker issues the Issues view lists, from the cache.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerFilter {
    /// One account's, or every account's.
    pub account: Option<TrackerAccountRef>,
    /// One team's.
    pub team: Option<ContainerId>,
    /// Which synced set.
    pub scope: IssueScope,
}

/// A cached set of Tracker issues.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueScope {
    /// Backlog and unstarted: the Board's Backlog and the picker.
    Unstarted,
    /// Started.
    Started,
    /// The most recently updated, in every state: the Issues view.
    #[default]
    Window,
}

/// One Linear issue in full, as the Issues view's detail shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LinearIssueDetail")]
pub struct IssueDetail {
    /// The issue's due date, when its tracker supplies one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    /// Labels currently attached to this issue; omitted by legacy accounts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<NamedChoice>,
    /// Its row.
    pub issue: TrackerIssue,
    /// Its state's id, for the editor.
    pub state_id: String,
    /// Its state's name.
    pub state_name: String,
    /// Its description, Markdown, every image address without its
    /// signature.
    pub description: Option<String>,
    /// Its comments, oldest first.
    pub comments: Vec<IssueComment>,
    /// Linear said more comments follow the ones read: a later page failed
    /// or the limit of pages was reached.
    #[serde(default)]
    pub comments_incomplete: bool,
    /// Its cycle's name.
    pub cycle: Option<String>,
    /// The branch name Linear suggests.
    pub branch_name: Option<String>,
}

/// A comment on a Linear issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LinearComment")]
pub struct IssueComment {
    /// Its id.
    pub id: String,
    /// Who wrote it.
    pub author: Option<String>,
    /// Markdown, image addresses without their signature.
    pub body: String,
    /// RFC 3339.
    pub created_at: String,
}

/// One account's tables, for the editor: the containers that number its
/// issues with their states, its people, projects and labels.
///
/// The wire keeps Linear's names (`LinearMetadata`, `teams`), so a daemon and
/// an app of different versions still understand each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LinearMetadata")]
pub struct IssueMetadata {
    /// The account.
    pub account: IssueAccountId,
    /// Who it is signed in as.
    pub viewer: Person,
    /// Its containers, each with its states.
    #[serde(rename = "teams")]
    pub containers: Vec<ContainerChoice>,
    /// Its users.
    pub users: Vec<Person>,
    /// Its projects, at most 250.
    pub projects: Vec<NamedChoice>,
    /// Its labels, at most 250.
    pub labels: Vec<NamedChoice>,
}

/// A container and its workflow states, in the container's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ContainerChoice")]
pub struct ContainerChoice {
    /// Its id.
    pub id: ContainerId,
    /// Its numbering prefix.
    pub key: String,
    /// Its name.
    pub name: String,
    /// The name of the Kaneo organization it is in, when its account knows
    /// it; `None` for a Linear team.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Its states, by position.
    pub states: Vec<StateChoice>,
}

/// A workflow state the editor offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LinearState")]
pub struct StateChoice {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it means; `None` for a type Ensemblr doesn't know.
    pub state: Option<DomainIssueState>,
    /// Whether an issue in it is done with, so no pickup starts on it: a
    /// Linear type that closes, or a final Kaneo column. `false` from a daemon
    /// older than this field.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
}

/// A project or a label the editor offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "NamedChoice")]
pub struct NamedChoice {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// The user's edit of a Linear issue: each field set changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuePatch {
    /// The title.
    pub title: Option<String>,
    /// The description, Markdown.
    pub description: Option<String>,
    /// The state's id.
    pub state: Option<String>,
    /// Who has it.
    pub assignee: Option<Assignee>,
    /// 0 (none) to 4 (low).
    pub priority: Option<u8>,
}

/// Who an edit gives an issue to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "assignee", rename_all = "snake_case")]
pub enum Assignee {
    /// Nobody.
    Nobody,
    /// A user.
    User {
        /// Linear's id of them.
        id: String,
    },
}

/// A Machine Identity on this Machine. Its client secret never crosses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfisicalAccountInfo {
    /// This Machine's id of it.
    pub id: InfisicalAccountId,
    /// What the user calls it.
    pub label: String,
    /// The instance, normalized.
    pub site_url: String,
    /// The Machine Identity's client id.
    pub client_id: String,
    /// When it last logged in or tried to, ms since the epoch.
    pub checked_at: Option<i64>,
    /// Why the last try failed, if it did.
    pub problem: Option<InfisicalProblem>,
}

/// Why a Machine Identity couldn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InfisicalProblem {
    /// Infisical refused its client id and secret.
    AuthFailed,
    /// The instance couldn't be reached, or didn't answer in time.
    Unreachable,
    /// The keyring didn't answer, so its client secret couldn't be read:
    /// Infisical wasn't asked.
    KeyringUnavailable,
    /// The keyring answered without its client secret: it was removed
    /// there, or is in another store. Adding it again puts it back.
    SecretMissing,
}

/// An Infisical project a Machine Identity reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfisicalProject {
    /// The Machine Identity.
    pub account: InfisicalAccountId,
    /// Infisical's id of it.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its environments.
    pub environments: Vec<InfisicalEnvironment>,
}

/// An Infisical environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfisicalEnvironment {
    /// Its slug: `dev`.
    pub slug: String,
    /// Its name.
    pub name: String,
}

/// A Machine Identity that couldn't list its projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfisicalNarrowed {
    /// It.
    pub account: InfisicalAccountId,
    /// Its label.
    pub label: String,
    /// Why.
    pub problem: InfisicalProblem,
}

/// A Workspace's Secrets link and what resolves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfisicalLinkStatus {
    /// The link, `[infisical]`'s shape; `None` when there is none.
    pub link: Option<Infisical>,
    /// Where it comes from.
    pub origin: Option<LinkOrigin>,
    /// Which Machine Identity resolves it.
    pub account: AccountMatch,
    /// The variables' names the last resolution gave, masked in the panes;
    /// never a value.
    pub names: Vec<String>,
}

/// Where a Secrets link comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkOrigin {
    /// The committed `[infisical]` in `.ensemblr/settings.toml`.
    Committed,
    /// The worktree's `.infisical.json`, never written; saving it writes
    /// the committed block.
    Detected,
}

/// Which Machine Identity resolves a link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "match", rename_all = "snake_case")]
pub enum AccountMatch {
    /// None matches its instance.
    None,
    /// The one whose instance matches.
    Matched {
        /// It.
        account: InfisicalAccountId,
    },
    /// The one the user chose on this Machine.
    Chosen {
        /// It.
        account: InfisicalAccountId,
    },
    /// Several match: the user chooses, as guessing would spend one
    /// organization's credentials on another's project.
    Ambiguous {
        /// They.
        accounts: Vec<InfisicalAccountId>,
    },
}

/// A Secret row: its value is in the keyring and never crosses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRow {
    /// The variable's name.
    pub name: String,
    /// How many bytes its value has.
    pub length: u32,
    /// When it was set, RFC 3339.
    pub updated_at: String,
    /// Whether the Fleet has it too.
    pub reach: SecretRowReach,
}

/// How far a Secret row goes (ADR 0259).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reach", rename_all = "snake_case")]
pub enum SecretRowReach {
    /// Every member of the Fleet has it.
    Shared,
    /// It is marked "Only on this Machine".
    OnlyHere {
        /// The Fleet has a row of this name too, which sharing this one
        /// replaces.
        covers_shared: bool,
    },
    /// There is nothing to share it with: no Fleet, a Workspace's row, or a
    /// Project with no usable `origin`.
    Alone,
}

/// What this Environment shares with its Fleet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetSharing {
    /// How many Secret rows are shared.
    pub shared_rows: u32,
    /// Whether this daemon has finished an exchange with a member since it
    /// started, so what it had before is the Fleet's now.
    #[serde(default)]
    pub synced: bool,
}

/// A source of Tracker issues.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum TrackerSource {
    /// A Kaneo account.
    Kaneo {
        /// The local account.
        #[serde(default)]
        account: KaneoAccountId,
    },
    /// A Linear account's unstarted issues.
    Linear {
        /// The account.
        account: LinearAccountId,
    },
    /// A Project's repository's unassigned open issues.
    Github {
        /// The Project.
        project: ProjectId,
        /// The repository asked, `owner/name`, once known.
        repo: Option<String>,
    },
    /// A Project's GitLab project's open issues without an assignee.
    Gitlab {
        /// The Project.
        project: ProjectId,
        /// The project asked, `host/path`, once known.
        repo: Option<String>,
    },
}

/// Where a source stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFreshness {
    /// The source.
    pub source: TrackerSource,
    /// When it last answered, ms since the epoch.
    pub fetched_at: Option<i64>,
    /// Whether a refresh runs now.
    pub refreshing: bool,
    /// Why its last refresh failed, if it did: its rows are the cache's.
    pub failure: Option<SourceProblem>,
    /// Since when it fails, ms since the epoch.
    pub failure_since: Option<i64>,
}

/// Why a source couldn't be read. Sources that fail alike fold into one
/// banner.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum SourceProblem {
    /// `gh` isn't installed.
    GhMissing,
    /// `gh` isn't signed in.
    GhNotAuthenticated,
    /// GitHub limits the requests.
    GhRateLimited,
    /// `gh` failed otherwise.
    GhFailed,
    /// `glab` isn't installed.
    GlabMissing,
    /// `glab` isn't signed in to the repository's host.
    GlabNotAuthenticated {
        /// The GitLab host that needs a sign-in.
        #[serde(default)]
        host: String,
    },
    /// The GitLab host limits the requests.
    GlabRateLimited,
    /// `glab` failed otherwise.
    GlabFailed,
    /// A Kaneo account's problem.
    Kaneo {
        /// Why the instance could not answer.
        #[serde(default = "unreachable_problem")]
        kaneo: TrackerProblem,
    },
    /// A Linear account's problem.
    Linear {
        /// It.
        linear: TrackerProblem,
    },
}

impl SourceProblem {
    /// Returns whether this means nobody is signed in who could be shown a
    /// forge's rows: no user, or no program to ask as one.
    #[must_use]
    pub fn signs_out(&self) -> bool {
        matches!(
            self,
            Self::GhMissing
                | Self::GhNotAuthenticated
                | Self::GlabMissing
                | Self::GlabNotAuthenticated { .. }
        )
    }
}

/// Returns the capabilities supported by legacy Linear accounts.
fn linear_capabilities() -> ensemblr_core::integrations::IssueCapabilities {
    ensemblr_core::integrations::IssueCapabilities {
        label_filter: true,
        assignee_filter: true,
        search: true,
        create: true,
        update_state: true,
        container_filter: true,
        update_assignee: true,
        update_priority: true,
        comments: true,
        assets: true,
    }
}

/// Returns whether `capabilities` matches the legacy Linear account contract.
fn all_capabilities(capabilities: &ensemblr_core::integrations::IssueCapabilities) -> bool {
    *capabilities == linear_capabilities()
}

/// A Kaneo organization reachable through an account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KaneoOrganization {
    /// Its opaque id.
    #[serde(default)]
    pub id: String,
    /// Its displayed name.
    #[serde(default)]
    pub name: String,
    /// Its URL slug.
    #[serde(default)]
    pub slug: String,
}

/// One user of one Kaneo instance on this Machine.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KaneoAccountInfo {
    /// Local identity.
    #[serde(default)]
    pub id: KaneoAccountId,
    /// Web address.
    #[serde(default)]
    pub address: String,
    /// REST API address.
    #[serde(default)]
    pub api_address: String,
    /// Signed-in person.
    #[serde(default)]
    pub user: Person,
    /// Reachable organizations.
    #[serde(default)]
    pub organizations: Vec<KaneoOrganization>,
    /// Connection health.
    #[serde(default)]
    pub state: KaneoAccountState,
    /// Session expiry in milliseconds since the epoch; absent for API keys.
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// Supported operations.
    #[serde(default)]
    pub capabilities: ensemblr_core::integrations::IssueCapabilities,
    /// The name the instance calls itself; absent when it says none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_name: Option<String>,
}

/// The name Kaneo gives an instance nobody has named.
const DEFAULT_INSTANCE_NAME: &str = "Kaneo";

impl KaneoAccountInfo {
    /// What to call this account.
    ///
    /// Returns its instance's trimmed name, or, when that is absent, empty,
    /// Kaneo's default or an address (it holds `://`), [`Self::authority`].
    #[must_use]
    pub fn label(&self) -> String {
        match self.instance_name.as_deref().map(str::trim) {
            Some(name) if is_name(name) => name.to_owned(),
            _ => self.authority(),
        }
    }

    /// Returns the host of the account's web address as a URL parser writes it,
    /// with its port if that isn't the scheme's default, and nothing else of
    /// the address.
    ///
    /// A stored or synced address isn't checked, so it may hold a password.
    /// One with no host to parse is cut before its path, query and fragment,
    /// and is empty when it holds an `@`.
    #[must_use]
    pub fn authority(&self) -> String {
        match Url::parse(&self.address) {
            Ok(url) if url.has_host() => url[Position::BeforeHost..Position::AfterPort].to_owned(),
            _ if self.address.contains('@') => String::new(),
            _ => {
                let address = self.address.as_str();
                let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
                let host = rest.split(['/', '\\', '?', '#']).next();
                host.unwrap_or_default().to_owned()
            }
        }
    }
}

/// Returns whether the trimmed instance name `name` names anything: it is not
/// empty, not Kaneo's default and holds no address.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name != DEFAULT_INSTANCE_NAME && !name.contains("://")
}

/// The health of a Kaneo account.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum KaneoAccountState {
    /// The credential works.
    Connected,
    /// The credential was refused or expired.
    ReconnectRequired,
    /// The instance cannot be reached.
    #[default]
    Unreachable,
    /// The instance lacks required operations.
    SpecRefused {
        /// Missing method/path pairs.
        #[serde(default)]
        missing: Vec<String>,
        /// First supported release.
        #[serde(default)]
        floor: String,
    },
}

/// Returns the fail-closed health for an omitted Kaneo source problem.
pub(super) fn unreachable_problem() -> TrackerProblem {
    TrackerProblem::Unreachable
}

#[cfg(test)]
mod label_tests {
    use super::KaneoAccountInfo;

    /// Returns an account at `address` whose instance calls itself `name`.
    fn account(address: &str, name: Option<&str>) -> KaneoAccountInfo {
        KaneoAccountInfo {
            address: address.into(),
            instance_name: name.map(str::to_owned),
            ..KaneoAccountInfo::default()
        }
    }

    #[test]
    fn an_account_is_called_by_its_instance_name() {
        let named = account("https://kaneo.example.test", Some("  Northstar "));
        assert_eq!(named.label(), "Northstar");
    }

    #[test]
    fn an_unnamed_or_default_instance_is_called_by_its_host() {
        for name in [None, Some(""), Some("   "), Some("Kaneo"), Some(" Kaneo ")] {
            let unnamed = account("https://kaneo.example.test/", name);
            assert_eq!(unnamed.label(), "kaneo.example.test", "{name:?}");
        }
        assert_eq!(
            account("http://localhost:5173", None).label(),
            "localhost:5173"
        );
        assert_eq!(account("https://a.test/kaneo/", None).label(), "a.test");
        assert_eq!(
            account("http://localhost:5173/kaneo", None).label(),
            "localhost:5173"
        );
    }

    #[test]
    fn a_host_leaves_out_userinfo_query_fragment_and_the_default_port() {
        for address in [
            "https://user:secret@a.test/kaneo",
            "https://a.test:443",
            "http://a.test:80/",
            "https://a.test?key=secret",
            "https://a.test#secret",
        ] {
            assert_eq!(account(address, None).authority(), "a.test", "{address}");
        }
        assert_eq!(account("https://a.test:80", None).authority(), "a.test:80");
    }

    #[test]
    fn a_host_is_written_as_a_url_parser_writes_it() {
        for (address, host) in [
            ("https://A.TEST:0443/team", "a.test"),
            ("https://127.1/", "127.0.0.1"),
            ("http://[::1]:5173", "[::1]:5173"),
            ("a.test:8080", "a.test:8080"),
            ("https://user:pa/ss@a.test", ""),
        ] {
            assert_eq!(account(address, None).authority(), host, "{address}");
        }
    }

    #[test]
    fn an_instance_name_that_is_an_address_counts_as_no_name() {
        for name in ["https://tasks.example/x", " Tasks at http://a.test "] {
            let named = account("https://kaneo.example.test/kaneo", Some(name));
            assert_eq!(named.label(), "kaneo.example.test", "{name:?}");
        }
    }

    #[test]
    fn an_account_without_a_name_is_written_as_it_was() {
        let written = serde_json::to_value(account("https://a.test", None)).unwrap();
        assert!(written.get("instance_name").is_none());
    }
}
