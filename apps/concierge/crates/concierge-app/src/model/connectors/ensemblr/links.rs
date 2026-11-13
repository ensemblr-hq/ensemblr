//! The Ensemblr Projects a Concierge Project or Task links, as plain data:
//! the picker's rows, the list a check or an uncheck sends, and what the
//! picker says while Ensemblr can't offer new ones. A Task reaches its
//! Project's links and its own through the Ensemblr Bridge, and no other.

use concierge_client::{EnsemblrProjectInfo, EnsemblrState};

use super::state_status;

/// The Project screen's section.
pub(crate) const SECTION_TITLE: &str = "Ensemblr Projects";

/// What the Project screen's section says under its title.
pub(crate) const PROJECT_LINE: &str = "Every Task in this Project can reach these Ensemblr \
     Projects through the Ensemblr Bridge, besides any the Task links itself.";

/// What a link this Machine's Ensemblr doesn't have says under its name.
pub(crate) const NOT_HERE: &str = "Not on this computer";

/// The tip on a Task's row its Project links.
pub(crate) const FROM_PROJECT: &str = "Linked by this Task's Project. Change it there.";

/// What a Task's row its Project links says after its name.
pub(crate) const FROM_PROJECT_NOTE: &str = "From the Project";

/// What the Ensemblr Connector's row says on a Task that links none.
pub(crate) const NO_LINKS: &str = "Link an Ensemblr Project to use it.";

/// What the picker says while Ensemblr has no Projects and nothing is
/// linked.
pub(crate) const NO_PROJECTS: &str = "Ensemblr has no Projects yet.";

/// What the picker says while Ensemblr's Projects are on their way.
pub(crate) const LOADING: &str = "Reading Ensemblr's Projects…";

/// What the picker says when Ensemblr's Projects couldn't be read.
pub(crate) const COULDNT_READ: &str = "Couldn't read Ensemblr's Projects";

/// The button that reads Ensemblr's Projects again.
pub(crate) const TRY_AGAIN: &str = "Try again";

/// What a refused change starts with.
pub(crate) const REFUSED: &str = "Couldn't change the linked Ensemblr Projects";

/// One row of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkRow {
    /// The Ensemblr Project, under the name Ensemblr has for it now when
    /// this Machine lists it, or the one the link keeps.
    pub(crate) project: EnsemblrProjectInfo,
    /// It is linked.
    pub(crate) checked: bool,
    /// The Task's Project links it: it shows checked and changes there.
    pub(crate) inherited: bool,
    /// This Machine's Ensemblr listed its Projects and this isn't one.
    pub(crate) missing: bool,
}

/// The picker's rows: the links `inherited` from a Task's Project, then
/// the owner's `own`, then the rest of `listed`, this Machine's Ensemblr
/// Projects, while Ensemblr runs and they were read. Each id once.
pub(crate) fn link_rows(
    inherited: &[EnsemblrProjectInfo],
    own: &[EnsemblrProjectInfo],
    listed: Option<&[EnsemblrProjectInfo]>,
) -> Vec<LinkRow> {
    let named = |project: &EnsemblrProjectInfo| {
        listed
            .and_then(|listed| listed.iter().find(|known| known.id == project.id))
            .unwrap_or(project)
            .clone()
    };
    let linked = |project: &EnsemblrProjectInfo, inherited: bool| LinkRow {
        project: named(project),
        checked: true,
        inherited,
        missing: listed.is_some_and(|listed| listed.iter().all(|known| known.id != project.id)),
    };
    let mut rows: Vec<LinkRow> = inherited.iter().map(|p| linked(p, true)).collect();
    for project in own {
        if rows.iter().all(|row| row.project.id != project.id) {
            rows.push(linked(project, false));
        }
    }
    let unlinked: Vec<LinkRow> = listed
        .unwrap_or_default()
        .iter()
        .filter(|known| rows.iter().all(|row| row.project.id != known.id))
        .map(|known| LinkRow {
            project: known.clone(),
            checked: false,
            inherited: false,
            missing: false,
        })
        .collect();
    rows.into_iter().chain(unlinked).collect()
}

/// `own` with `project` checked or not: added last, under its current
/// name, or taken out. What a change sends, whole.
pub(crate) fn toggled(
    own: &[EnsemblrProjectInfo],
    project: &EnsemblrProjectInfo,
    checked: bool,
) -> Vec<EnsemblrProjectInfo> {
    let others = own.iter().filter(|linked| linked.id != project.id).cloned();
    if !checked {
        return others.collect();
    }
    if own.iter().any(|linked| linked.id == project.id) {
        return own
            .iter()
            .map(|linked| {
                if linked.id == project.id {
                    project.clone()
                } else {
                    linked.clone()
                }
            })
            .collect();
    }
    others.chain(std::iter::once(project.clone())).collect()
}

/// Why no new link can be picked while Ensemblr is in `state`, in the
/// words Settings uses for it, or `None` while it runs.
pub(crate) fn unavailable_line(state: &EnsemblrState) -> Option<String> {
    let then = match state {
        EnsemblrState::Running => return None,
        EnsemblrState::VersionMismatch { .. } => "Then you can link another of its Projects.",
        EnsemblrState::Untrusted { .. } => "Settings says why.",
        EnsemblrState::NotRunning
        | EnsemblrState::NotInstalled
        | EnsemblrState::NotAnswering { .. } => "Open it to link another of its Projects.",
    };
    let word = state_status(state).word;
    let word = word.trim_end_matches('.');
    Some(format!("{word}. {then}"))
}

#[cfg(test)]
mod tests;
