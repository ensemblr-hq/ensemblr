//! What the wizard's GitHub dialogs list (phase 15 §1.6).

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
