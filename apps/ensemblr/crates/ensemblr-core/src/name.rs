//! Why a name was refused, shared by every name type.

use serde::{Deserialize, Serialize};

/// Why a Project or Workspace name was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum NameProblem {
    /// Nothing but white space, or nothing at all.
    #[error("the name is empty")]
    Empty,
    /// Longer than the type allows.
    #[error("the name is too long")]
    TooLong,
    /// A Workspace name can't start with a dot.
    #[error("the name starts with a dot")]
    LeadingDot,
    /// A character the type doesn't allow.
    #[error("the name has a character that isn't allowed")]
    Disallowed,
}
