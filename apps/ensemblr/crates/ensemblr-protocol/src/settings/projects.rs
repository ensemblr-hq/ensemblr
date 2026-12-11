//! What the wizard's forge dialogs list (phase 15 §1.6; GitLab's, phase 27).

use ensemblr_core::forge::Forge;
use serde::{Deserialize, Serialize};

/// Whose an owner is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerKind {
    /// The signed-in user.
    User,
    /// An organization they belong to.
    Organization,
}

/// Why an organization can't take a new repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerBlock {
    /// GitHub refused to say: SAML or two-factor rules.
    NoAccess,
    /// Only its owners can create repositories.
    OwnersOnly,
}

/// Someone a repository can be created under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhOwner {
    /// The login.
    pub login: String,
    /// Whose.
    pub kind: OwnerKind,
    /// Why it can't take one, when it can't.
    pub blocked: Option<OwnerBlock>,
}

/// A repository to open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhRepo {
    /// `owner/name`.
    pub name_with_owner: String,
    /// Its description.
    pub description: Option<String>,
    /// It is private.
    pub private: bool,
    /// When it was last updated, as GitHub writes it.
    pub updated_at: Option<String>,
}

/// Where a new Project is published, or which forge a list is of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeTarget {
    /// Which forge.
    pub forge: Forge,
    /// Its host: `github.com`, `gitlab.com` or a self-managed host.
    pub host: String,
}

/// Whose a forge owner is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForgeOwnerKind {
    /// The signed-in user's own namespace.
    User,
    /// A group (GitLab) the user belongs to.
    Group,
}

/// A namespace a project can be created under on a forge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeOwner {
    /// Its full path: the username, or a group's `group/sub`.
    pub path: String,
    /// The name it shows.
    pub name: String,
    /// Whose.
    pub kind: ForgeOwnerKind,
    /// Why it can't take a project, when it can't.
    pub blocked: Option<OwnerBlock>,
}

/// How visible a project is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForgeVisibility {
    /// Members only.
    Private,
    /// Everyone signed in to the host (GitLab).
    Internal,
    /// Everyone.
    Public,
}

/// A project to open, on any forge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeRepoInfo {
    /// Its full path, `group/sub/project`.
    pub path: String,
    /// Its description.
    pub description: Option<String>,
    /// How visible it is.
    pub visibility: ForgeVisibility,
    /// When it was last updated, as the forge writes it.
    pub updated_at: Option<String>,
}

/// One line of a clone's log: what `gh` and git print, as they print it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloneLine {
    /// The line, without its ending.
    pub text: String,
    /// It ended in a carriage return: git's progress, which the next line
    /// replaces.
    pub open: bool,
    /// git or `gh` said something failed.
    pub problem: bool,
}
