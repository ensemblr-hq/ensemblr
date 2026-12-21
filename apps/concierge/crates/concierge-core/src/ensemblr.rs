//! The Ensemblr Projects a Concierge Project or Task is linked to: those
//! its Tasks reach through the Ensemblr Connector. A Task reaches its
//! Project's links and its own (see [`Task::ensemblr_projects`]).
//!
//! [`Task::ensemblr_projects`]: crate::Task::ensemblr_projects

use std::error::Error;
use std::fmt;

/// The most Ensemblr Projects one list may link, the most Ensemblr mints
/// one Concierge Task token for.
pub const MAX_LINKED_ENSEMBLR_PROJECTS: usize = 64;

/// The longest Ensemblr Project id, in bytes.
pub const MAX_ENSEMBLR_PROJECT_ID: usize = 128;

/// The longest Ensemblr Project name kept, in characters.
pub const MAX_ENSEMBLR_PROJECT_NAME: usize = 200;

/// The longest normalised origin kept, in characters.
const MAX_ENSEMBLR_PROJECT_ORIGIN: usize = 512;

/// An Ensemblr Project, linked to a Concierge Project or Task. Its id is
/// local to its Machine; its name is kept beside it, so a Machine
/// without that Project can still show it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnsemblrProject {
    origin: Option<String>,
    id: String,
    name: String,
}

impl EnsemblrProject {
    /// The Ensemblr Project `id`, named `name`. Both are trimmed.
    ///
    /// # Errors
    ///
    /// [`InvalidEnsemblrProject`] when either is blank, too long or holds a
    /// control character.
    pub fn new(id: impl AsRef<str>, name: impl AsRef<str>) -> Result<Self, InvalidEnsemblrProject> {
        let id = id.as_ref().trim();
        let name = name.as_ref().trim();
        if id.is_empty() || id.len() > MAX_ENSEMBLR_PROJECT_ID || id.chars().any(char::is_control) {
            return Err(InvalidEnsemblrProject::Id);
        }
        if name.is_empty()
            || name.chars().count() > MAX_ENSEMBLR_PROJECT_NAME
            || name.chars().any(char::is_control)
        {
            return Err(InvalidEnsemblrProject::Name);
        }
        Ok(Self {
            origin: None,
            id: id.to_owned(),
            name: name.to_owned(),
        })
    }

    /// Returns this link with the trimmed optional repository `origin`.
    ///
    /// # Errors
    /// Returns `Origin` for blank, control-containing or overlong origins.
    pub fn with_origin(self, origin: Option<String>) -> Result<Self, InvalidEnsemblrProject> {
        let origin = origin.map(|value| value.trim().to_owned());
        if origin.as_ref().is_some_and(|value| {
            value.is_empty()
                || value.chars().count() > MAX_ENSEMBLR_PROJECT_ORIGIN
                || value.chars().any(char::is_control)
        }) {
            return Err(InvalidEnsemblrProject::Origin);
        }
        Ok(Self { origin, ..self })
    }

    /// Returns this link's normalised repository origin, when known.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// Its id on the Machine that linked it.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its name, as it was when it was linked.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Why an [`EnsemblrProject`] can't be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidEnsemblrProject {
    /// The origin is blank, too long or contains controls.
    Origin,
    /// The id is blank, too long or holds a control character.
    Id,
    /// The name is blank, too long or holds a control character.
    Name,
}

impl fmt::Display for InvalidEnsemblrProject {
    /// Formats this validation failure into `f`, returning the formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Origin => write!(
                f,
                "an Ensemblr Project origin must be 1 to 512 characters, without control characters"
            ),
            Self::Id => write!(
                f,
                "an Ensemblr Project's id must be 1 to {MAX_ENSEMBLR_PROJECT_ID} bytes, without control characters"
            ),
            Self::Name => write!(
                f,
                "an Ensemblr Project's name must be 1 to {MAX_ENSEMBLR_PROJECT_NAME} characters, without control characters"
            ),
        }
    }
}

impl Error for InvalidEnsemblrProject {}

/// `projects` with each id once, where it first appears.
pub(crate) fn each_once(projects: Vec<EnsemblrProject>) -> Vec<EnsemblrProject> {
    projects.into_iter().fold(Vec::new(), |mut kept, project| {
        if !kept
            .iter()
            .any(|seen: &EnsemblrProject| seen.id == project.id)
        {
            kept.push(project);
        }
        kept
    })
}

/// `shared`, then those of `own` whose id isn't among them.
pub(crate) fn union<'a>(
    shared: &'a [EnsemblrProject],
    own: &'a [EnsemblrProject],
) -> Vec<&'a EnsemblrProject> {
    let own = own
        .iter()
        .filter(|project| !shared.iter().any(|seen| seen.id == project.id));
    shared.iter().chain(own).collect()
}

#[cfg(test)]
mod tests {
    use super::{EnsemblrProject, InvalidEnsemblrProject, MAX_ENSEMBLR_PROJECT_ID};

    #[test]
    fn an_ensemblr_project_keeps_its_id_and_name_trimmed() {
        let project = EnsemblrProject::new(" web ", " Website\t").unwrap();
        assert_eq!((project.id(), project.name()), ("web", "Website"));
    }

    #[test]
    fn a_blank_long_or_control_id_or_name_is_refused() {
        let long = "a".repeat(MAX_ENSEMBLR_PROJECT_ID + 1);
        for (id, name, why) in [
            ("", "Website", InvalidEnsemblrProject::Id),
            (long.as_str(), "Website", InvalidEnsemblrProject::Id),
            ("we\nb", "Website", InvalidEnsemblrProject::Id),
            ("web", "  ", InvalidEnsemblrProject::Name),
            ("web", "Web\u{7}site", InvalidEnsemblrProject::Name),
        ] {
            assert_eq!(EnsemblrProject::new(id, name), Err(why), "{id:?} {name:?}");
        }
    }
}

#[cfg(test)]
mod origin_tests {
    use super::*;
    /// Origins are trimmed and invalid values are refused.
    #[test]
    fn ensemblr_origin_is_trimmed_and_validated() {
        let link = EnsemblrProject::new("a", "Website").unwrap();
        assert_eq!(
            link.clone()
                .with_origin(Some(" github.com/o/r ".into()))
                .unwrap()
                .origin(),
            Some("github.com/o/r")
        );
        for origin in [" ".to_owned(), "a".repeat(513), "a\nb".to_owned()] {
            assert_eq!(
                link.clone().with_origin(Some(origin)),
                Err(InvalidEnsemblrProject::Origin)
            );
        }
    }
}
