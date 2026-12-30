//! What the one decision reads (phase 12's §3.5–3.6, ADR 0270): the
//! [`Audience`] (static: role and depth, chat tab, delegation, review) cuts
//! the tool list, and at dispatch [`Seen`] adds what the daemon saw of the
//! call. [`crate::policy`] folds them.

use ensemblr_core::control::{Delegation, Lineage};
use ensemblr_core::{PermissionMode, ProjectId, SessionId, WorkspaceId};

/// Where the caller sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudienceKind {
    /// A Session at depth 0: one the user opened, a peer, a review.
    Root,
    /// A sub-agent at depth 1 with a proven root.
    Manager,
    /// A sub-agent at depth 2, or one whose lineage isn't proven.
    Leaf,
    /// A Workspace terminal's origin: an interactive shell.
    Terminal,
    /// A Concierge Task (phase 13): no Workspace of its own, the five
    /// Concierge-only ops, none of the 11 withheld from it, and only the
    /// Projects its token links.
    Concierge,
    /// The Concierge daemon's Bridge token (ADR 0124): no tools listed, no
    /// playbook, and only the Bridge's operations answer it.
    Bridge,
    /// One run of a Project automation (ADR 0251): no Workspace of its own,
    /// five ops and nothing else, and only its own Project.
    Automation,
}

/// What a caller may do with the shared memory, settled once at its launch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MemoryUse {
    /// It has no part in it: its Harness keeps its own, or it gets no memory
    /// tools.
    #[default]
    Off,
    /// It reads what is remembered.
    Recall,
    /// It also saves for its repository.
    Repository,
    /// It also saves for all repositories.
    Everywhere,
}

/// The static half of who is calling: what cuts the tool list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Audience {
    /// Role and depth, or the kind of origin.
    pub kind: AudienceKind,
    /// It has a chat tab: every Session does; a terminal, the Concierge,
    /// the Bridge and an automation run don't.
    pub has_chat_tab: bool,
    /// How a root delegates, pinned at open; every descendant's is
    /// [`Delegation::Ensemblr`].
    pub delegation: Delegation,
    /// It is a review (`SpawnKind::Review`), which may not open a review.
    pub review: bool,
    /// It is a Session of a tree a Concierge Task started, so even a
    /// sub-agent may write to that Task with `message_concierge`. Only
    /// the daemon knows it; [`crate::policy::audience`] leaves it `false`.
    pub concierge_tree: bool,
    /// What it may do with the shared memory.
    pub memory: MemoryUse,
}

/// The live half: what the caller's Session is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Plan Mode is on.
    pub plan: bool,
    /// AFK is on.
    pub afk: bool,
    /// The Workspace's Permission mode.
    pub mode: PermissionMode,
}

/// What the user is asked to confirm before a call runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfirmKind {
    /// A control write under Approval required.
    ControlWrite,
    /// A peer conversation: always.
    Peer,
    /// A named frontier model, unless approved for the Workspace already.
    Frontier,
    /// A change to the app's settings: always.
    AppSettings,
}

/// What the daemon saw of one call (ADR 0270). What isn't recorded is left
/// out; its handler answers `not-found`.
#[derive(Debug, Clone)]
pub struct Seen {
    /// The Workspace the call acts in: its Permission mode counts, and its
    /// window is asked.
    pub workspace: Option<WorkspaceId>,
    /// The caller's modes and that Workspace's Permission mode.
    pub moment: Moment,
    /// The caller sits in a tree a Concierge Task started.
    pub concierge_tree: bool,
    /// The call names a frontier model the user hasn't approved for
    /// `workspace`.
    pub frontier: bool,
    /// The Project of everything the call names, in the order named.
    pub projects: Vec<SeenProject>,
    /// The recorded Sessions the call names, in the order named.
    pub sessions: Vec<SeenSession>,
    /// The Sessions above the caller, its parent first.
    pub above: Vec<SessionId>,
}

/// A Project a call names, itself or through a Workspace or Session of its
/// own.
#[derive(Debug, Clone)]
pub struct SeenProject {
    /// The Project.
    pub id: ProjectId,
    /// Its name; `None` when Ensemblr has no such Project.
    pub name: Option<String>,
}

/// A Session a call names.
#[derive(Debug, Clone)]
pub struct SeenSession {
    /// The Session.
    pub id: SessionId,
    /// The Workspace that records it.
    pub workspace: WorkspaceId,
    /// Where it sits in its delegation tree.
    pub lineage: Lineage,
    /// It is planning now.
    pub planning: bool,
    /// The Sessions above it, its parent first.
    pub above: Vec<SessionId>,
}
