//! What a client asks a new Task to start with.

use std::path::PathBuf;

use concierge_core::{AccessLevel, AccountChoice, ApprovalMode, Grant, Harness, ProjectId};
use serde::{Deserialize, Serialize};

use crate::wire;

/// What [`Request::CreateTask`](crate::Request::CreateTask) asks for. Each
/// field left out takes the default for new Tasks, so
/// `NewTask::default()` is a plain Chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewTask {
    /// The Task's Access level. When absent, the level the user last
    /// switched a Task to on this Machine, or Full access if they never
    /// have (ADR 0032).
    #[serde(default, with = "wire::optional_access_level")]
    pub access: Option<AccessLevel>,
    /// The Task's Approval mode. When absent, the mode the user last
    /// switched a Task to on this Machine, or Ask if they never have
    /// (ADR 0032).
    #[serde(default, with = "wire::optional_approval_mode")]
    pub approval_mode: Option<ApprovalMode>,
    /// The Project the Task belongs to, if any. It runs in the Project's
    /// directory and gets its Folders, Instructions and Memory.
    #[serde(default, with = "wire::optional_id")]
    pub project: Option<ProjectId>,
    /// Folders to attach to the Task itself, as absolute paths.
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// The Folders the Task starts with read only, from `folders` or its
    /// Project's (ADR 0093). Every other Folder is read and write, unless
    /// its Project made it read only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_only: Vec<PathBuf>,
    /// Grants to switch on from the start. Each needs the Access level to
    /// permit it, or the request fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](crate::FailureKind::GrantNeedsHigherAccess).
    /// When absent, the default Grants (ADR 0040) that the Task's Access
    /// level permits; an empty list starts it with none.
    #[serde(default, with = "wire::optional_grants")]
    pub grants: Option<Vec<Grant>>,
    /// The Harness the Task runs on (ADR 0087). When absent, the one the
    /// user last picked for a new Task on this Machine, or Claude Code if
    /// they never have. It can change until the first message (ADR 0088).
    #[serde(default, with = "wire::optional_harness")]
    pub harness: Option<Harness>,
    /// The Account the Task goes to with its first message, as
    /// `this-machine` or an Account's id (ADR 0097). When absent, the
    /// Default Account. A Task in a Project lives where its Project does,
    /// so another Account is refused for one.
    #[serde(
        default,
        with = "wire::optional_account_choice",
        skip_serializing_if = "Option::is_none"
    )]
    pub account: Option<AccountChoice>,
}
