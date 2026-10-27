//! Phase 16's part of the wire: this Machine's Account and its sync, each
//! Workspace's lease, Move here, Projects on this Machine, and
//! Collaborators. Each shared enum takes one variant that holds this
//! phase's own, tagged by `sync`: [`crate::Request::Sync`]
//! (`{"type":"sync","sync":"move_here",…}`), [`crate::Response::Sync`],
//! [`crate::Update::Sync`], and [`crate::Failure::Sync`]
//! (`{"code":"sync","problem":…}`).
//!
//! [`SyncRequest::Subscribe`] opens a subscription: its answer is the
//! whole [`SyncOverview`], then each [`SyncUpdate`] holds the whole of
//! what changed, the latest per frame (ADR 0108). The app joins
//! [`WorkspaceSyncView`] to the Workspaces it already shows by id; no
//! shared summary type grows for this phase.

use std::path::PathBuf;

use ensemblr_core::{
    AccountId, BoardColumn, BranchName, EmailAddress, MachineId, ProjectId, ProjectName, SessionId,
    WorkspaceId, WorkspaceName,
};
use serde::{Deserialize, Serialize};

/// A phase 16 request. The comment on each names its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum SyncRequest {
    /// Where sync stands, the Account and every Workspace's lease →
    /// `Sync(Overview)`.
    Overview,
    /// The same, then a [`SyncUpdate`] whenever it changes: a
    /// subscription.
    Subscribe,
    /// Ask `server` to mail a sign-in code to `email` → `Sync(CodeSent)`;
    /// `server_too_old` when the server doesn't keep the apps apart.
    RequestSignInCode {
        /// The server's address, `https://…`.
        server: String,
        /// The Account's address.
        email: EmailAddress,
    },
    /// Sign this Machine in with the mailed code → `Sync(SignedIn)`. An
    /// existing Account also takes its Recovery key (ADR 0098);
    /// `recovery_key_needed` asks for it.
    SignIn {
        /// The server's address.
        server: String,
        /// The Account's address.
        email: EmailAddress,
        /// The six digits as typed.
        code: String,
        /// The Account's Recovery key, for an Account that exists.
        recovery_key: Option<String>,
    },
    /// Sign this Machine out → `Sync(SignedOut)`. Refused with
    /// `unsent_changes` while changes haven't gone up, unless
    /// `this_machine_only`, which leaves them here.
    SignOut {
        /// Sign out even though changes haven't gone up.
        this_machine_only: bool,
    },
    /// Run a sync round now → `Sync(Overview)`.
    SyncNow,
    /// Ask for the Workspace's lease (a Hand-over) → `Sync(Workspace)`.
    MoveHere {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Whether the holder stops its turns and run scripts first.
        stop_work: bool,
    },
    /// Stop asking, and drop the messages that waited for the lease →
    /// `Sync(Workspace)`.
    KeepItThere {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Use an existing clone on this Machine for a Project another
    /// Machine opened → `Sync(ProjectHere)`.
    MapProject {
        /// The Project.
        project: ProjectId,
        /// The clone.
        path: PathBuf,
    },
    /// Clone a Project another Machine opened into the root, from its
    /// remote → `Sync(ProjectHere)`.
    CloneProjectHere {
        /// The Project.
        project: ProjectId,
    },
    /// Invite the Account at `email`, which must exist on the same server,
    /// to the Workspace → `Sync(Workspace)`.
    InviteCollaborator {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Account's address.
        email: EmailAddress,
    },
    /// Remove a Collaborator → `Sync(Workspace)`.
    RemoveCollaborator {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Collaborator's Account.
        account: AccountId,
    },
}

impl SyncRequest {
    /// Whether it opens a subscription, so it goes through the
    /// connection's subscription lane.
    #[must_use]
    pub const fn subscribes(&self) -> bool {
        matches!(self, Self::Subscribe)
    }
}

/// A phase 16 answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum SyncResponse {
    /// Where sync stands.
    Overview {
        /// It.
        overview: SyncOverview,
    },
    /// The code is on its way.
    CodeSent,
    /// This Machine is signed in.
    SignedIn {
        /// The Account.
        account: AccountView,
        /// A new Account's Recovery key, shown once and never again.
        recovery_key: Option<String>,
    },
    /// This Machine is signed out.
    SignedOut {
        /// Whether that deleted the Account: it was its last Machine, of
        /// either app.
        account_deleted: bool,
    },
    /// One Workspace's sync, after the request.
    Workspace {
        /// It.
        workspace: WorkspaceSyncView,
    },
    /// The Project has a clone on this Machine now.
    ProjectHere {
        /// The Project.
        project: ProjectId,
    },
}

/// A phase 16 subscription's update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum SyncUpdate {
    /// Sync's state or the Account changed.
    StatusChanged {
        /// Where sync stands.
        status: SyncStatus,
        /// The Account, if this Machine is signed in.
        account: Option<AccountView>,
    },
    /// Workspaces' leases, Orphaned refs or Collaborators changed: every
    /// Workspace again.
    WorkspacesChanged {
        /// They.
        workspaces: Vec<WorkspaceSyncView>,
    },
}

/// Where sync stands, with the Account and every Workspace's lease.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncOverview {
    /// The state.
    pub status: SyncStatus,
    /// The Account, if this Machine is signed in.
    pub account: Option<AccountView>,
    /// Every Workspace this Machine knows.
    pub workspaces: Vec<WorkspaceSyncView>,
}

/// Where sync stands; the sidebar footer's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SyncStatus {
    /// This Machine isn't signed in: everything stays here.
    SignedOut,
    /// A round is running.
    Syncing,
    /// The last round finished.
    Synced {
        /// When, in milliseconds since the Unix epoch.
        at: i64,
    },
    /// The server doesn't answer; work goes on here.
    Offline {
        /// Since when, in milliseconds since the Unix epoch.
        since: i64,
    },
    /// This Machine's clock is ahead of the server's, so it sends nothing
    /// (Concierge ADR 0073); it still receives.
    ClockAhead,
    /// The server doesn't keep Concierge's and Ensemblr's events apart, so
    /// this Machine won't sync with it until it is updated.
    ServerTooOld,
    /// This Machine's events are behind what the server holds of them: it
    /// was restored from a backup, and sends nothing.
    RestoredFromBackup,
    /// Another Machine signed this one out.
    SignedOutElsewhere,
}

/// This Machine's Account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountView {
    /// The server's address.
    pub server: String,
    /// The Account's address.
    pub email: EmailAddress,
    /// Its public key's fingerprint (ADR 0098).
    pub fingerprint: String,
    /// This Machine.
    pub this_machine: MachineId,
    /// Every Machine signed in to it, of both apps.
    pub machines: Vec<MachineView>,
}

/// Which app a Machine runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineApp {
    /// Concierge.
    Concierge,
    /// Ensemblr.
    Ensemblr,
}

/// A Machine, as the lease and the Machines list show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineView {
    /// Its id.
    pub id: MachineId,
    /// Its name.
    pub name: String,
    /// The app it runs.
    pub app: MachineApp,
    /// Its Account's address, for a Collaborator's Machine; `None` for one
    /// of this Account's.
    pub email: Option<EmailAddress>,
}

/// Why a holder is busy, so a Hand-over waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "busy", rename_all = "snake_case")]
pub enum Busy {
    /// A Session's turn runs.
    Turn {
        /// The Session.
        session: SessionId,
    },
    /// A run script runs.
    RunScript {
        /// Its name.
        name: String,
    },
    /// The setup script runs.
    Setup,
    /// Messages wait in a queue.
    Queued {
        /// How many.
        count: u32,
    },
}

/// A Workspace's lease, as this Machine sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "lease", rename_all = "snake_case")]
pub enum LeaseView {
    /// This Machine isn't signed in, or the server is out of reach: work
    /// runs here.
    Unsynced,
    /// This Machine holds it.
    Here,
    /// No Machine holds it.
    Free,
    /// Another Machine holds it.
    Elsewhere {
        /// The Machine.
        machine: MachineView,
    },
    /// This Machine asked the holder for it, and waits.
    Asking {
        /// The holder.
        holder: MachineView,
        /// What keeps it busy.
        busy: Vec<Busy>,
        /// How many messages wait here for the lease.
        parked: u32,
    },
    /// This Machine has the lease and is restoring the Workspace.
    Moving {
        /// The Machine it came from, if one released it.
        from: Option<MachineView>,
    },
    /// This Machine is giving the lease up.
    Releasing {
        /// The Machine that asked, if one did.
        to: Option<MachineView>,
    },
}

/// An Orphaned ref: what a Machine changed after the lease left it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanedRef {
    /// The ref, `refs/ensemblr/orphaned/<workspace>/<machine>/<time>`.
    pub name: String,
    /// The Machine whose changes it keeps.
    pub machine: MachineView,
    /// When it was kept, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// A Collaborator on a Workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollaboratorView {
    /// Their Account.
    pub account: AccountId,
    /// Its address.
    pub email: EmailAddress,
    /// Its public key's fingerprint.
    pub fingerprint: String,
    /// Whether they were removed.
    pub removed: bool,
    /// Whether their key differs from the one this Machine pinned.
    pub key_changed: bool,
}

/// A Workspace this Machine has no worktree for, as its record says, so
/// the sidebar and the Board can list it with Move here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteWorkspace {
    /// Its Project.
    pub project: ProjectId,
    /// The Project's name.
    pub project_name: ProjectName,
    /// Its name.
    pub name: WorkspaceName,
    /// Its Owned branch.
    pub branch: BranchName,
    /// Its Board column.
    pub column: BoardColumn,
}

/// One Workspace's sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSyncView {
    /// The Workspace.
    pub workspace: WorkspaceId,
    /// Its lease.
    pub lease: LeaseView,
    /// Its Orphaned refs.
    pub orphaned: Vec<OrphanedRef>,
    /// Its Collaborators.
    pub collaborators: Vec<CollaboratorView>,
    /// Its record, when it has no worktree here: the workspaces
    /// subscription lists only those that do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<RemoteWorkspace>,
}

/// Why a phase 16 request failed: a code (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum SyncFailure {
    /// This Machine isn't signed in.
    #[error("this Machine isn't signed in to a Sync server")]
    NotSignedIn,
    /// This Machine is signed in already.
    #[error("this Machine is signed in already")]
    AlreadySignedIn,
    /// The address isn't a server's.
    #[error("{server} isn't a Sync server's address")]
    InvalidServer {
        /// What was given.
        server: String,
    },
    /// The server doesn't answer.
    #[error("the Sync server doesn't answer")]
    ServerUnreachable,
    /// The server doesn't keep the apps apart: update it to
    /// `server-v0.2.0` or later.
    #[error("the Sync server is too old for Ensemblr")]
    ServerTooOld,
    /// The code isn't six digits.
    #[error("a code is six digits")]
    InvalidCode,
    /// The server refused the code: wrong, used or expired.
    #[error("the server refused the code")]
    CodeRefused,
    /// The Account exists, so signing in takes its Recovery key.
    #[error("the Account's Recovery key is needed")]
    RecoveryKeyNeeded,
    /// The Recovery key doesn't open the Account.
    #[error("that Recovery key doesn't open the Account")]
    RecoveryKeyWrong,
    /// This Machine's events went to another Account before; one database
    /// syncs with one Account.
    #[error("this Machine's events belong to another Account")]
    OtherAccountsStream,
    /// Changes haven't gone up yet.
    #[error("{count} changes haven't reached the server")]
    UnsentChanges {
        /// How many events.
        count: u64,
    },
    /// Another Machine holds the Workspace: Move here first.
    #[error("{} holds the Workspace", machine.name)]
    WorkspaceElsewhere {
        /// The Machine.
        machine: MachineView,
    },
    /// The Project has no clone on this Machine.
    #[error("Project {project} isn't on this Machine")]
    ProjectNotHere {
        /// The Project.
        project: ProjectId,
        /// Its remote, if it has one; a Project without one can't move.
        remote: Option<String>,
    },
    /// The Project's remote can't be reached with this Machine's GitHub
    /// credentials.
    #[error("{remote} can't be reached from this Machine")]
    ProjectNotReachable {
        /// The remote.
        remote: String,
    },
    /// The Workspace is too large to move.
    #[error("the Workspace's bundle is {size} bytes; at most {limit} can move")]
    BundleTooLarge {
        /// Its size in bytes.
        size: u64,
        /// The most that can move.
        limit: u64,
    },
    /// The Account has no room left on the server.
    #[error("the Account is full on the Sync server")]
    AccountFull,
    /// A commit the bundle needs is neither here nor on origin.
    #[error("commit {oid} isn't on this Machine or on origin")]
    BundleBaseMissing {
        /// The commit.
        oid: String,
    },
    /// The Workspace's branch is checked out in another worktree here.
    #[error("the branch is checked out at {}", path.display())]
    BranchCheckedOutElsewhere {
        /// That worktree.
        path: PathBuf,
    },
    /// Only the Workspace's owner invites and removes Collaborators.
    #[error("only the Workspace's owner can do that")]
    NotTheOwner,
    /// No Account on the server has that address.
    #[error("no Account on the server is {email}")]
    AccountNotFound {
        /// The address.
        email: EmailAddress,
    },
    /// No Workspace or Project with that id is known here.
    #[error("nothing here is {id}")]
    Unknown {
        /// The id.
        id: String,
    },
}
