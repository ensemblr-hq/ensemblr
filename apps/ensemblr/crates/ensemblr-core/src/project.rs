//! A Project: a codebase Ensemblr tracks, with one clone per Machine.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::ProjectId;
use crate::name::NameProblem;

/// What the app calls a Project: its clone's folder name when it was
/// opened, the repository's name when it was cloned.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProjectName(String);

impl ProjectName {
    /// `name`, unless it is blank or holds a control character.
    ///
    /// # Errors
    ///
    /// [`NameProblem::Empty`] or [`NameProblem::Disallowed`].
    pub fn new(name: impl Into<String>) -> Result<Self, NameProblem> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(NameProblem::Empty);
        }
        if name.chars().any(char::is_control) {
            return Err(NameProblem::Disallowed);
        }
        Ok(Self(name))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ProjectName {
    type Error = NameProblem;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<ProjectName> for String {
    fn from(name: ProjectName) -> Self {
        name.0
    }
}

impl fmt::Display for ProjectName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A Project as every Machine knows it. Where its clone is on this Machine
/// is local, never in the log (ADR 0113).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Its id.
    pub id: ProjectId,
    /// Its name.
    pub name: ProjectName,
    /// The GitHub repository it was cloned from, or its `origin` points at,
    /// as `owner/repo`. Another Machine finds or clones its own copy by it.
    pub remote: Option<String>,
}
