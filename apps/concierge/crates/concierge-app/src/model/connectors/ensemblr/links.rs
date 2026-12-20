//! The Ensemblr Projects a Concierge Project or Task links, as plain data:
//! the picker's rows, the list a check or an uncheck sends, and what the
//! picker says while Ensemblr can't offer new ones. A Task reaches its
//! Project's links and its own through the Ensemblr Bridge, and no other.

use concierge_client::{EnsemblrProjectInfo, EnsemblrState};

use super::state_status;
use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

/// The Project screen's section.
pub(crate) const SECTION_TITLE: Msg = msg("connectors-links-section-title");

/// What the Project screen's section says under its title.
pub(crate) const PROJECT_LINE: Msg = msg("connectors-links-project-line");

/// What a link this Machine's Ensemblr doesn't have says under its name.
pub(crate) const NOT_HERE: Msg = msg("connectors-links-not-here");

/// The tip on a Task's row its Project links.
pub(crate) const FROM_PROJECT: Msg = msg("connectors-links-from-project");

/// What a Task's row its Project links says after its name.
pub(crate) const FROM_PROJECT_NOTE: Msg = msg("connectors-links-from-project-note");

/// What the Ensemblr Connector's row says on a Task that links none.
pub(crate) const NO_LINKS: Msg = msg("connectors-links-no-links");

/// What the picker says while Ensemblr has no Projects and nothing is
/// linked.
pub(crate) const NO_PROJECTS: Msg = msg("connectors-links-no-projects");

/// What the picker says while Ensemblr's Projects are on their way.
pub(crate) const LOADING: Msg = msg("connectors-links-loading");

/// What the picker says when Ensemblr's Projects couldn't be read.
pub(crate) const COULDNT_READ: Msg = msg("connectors-links-couldnt-read");

/// The button that reads Ensemblr's Projects again.
pub(crate) const TRY_AGAIN: Msg = msg("connectors-links-try-again");

/// The tip of the button that reads Ensemblr's Projects again.
pub(crate) const REFRESH: Msg = msg("connectors-links-refresh");

/// What a refused change starts with.
pub(crate) const REFUSED: Msg = msg("connectors-links-refused");

/// The field's search, where an Ensemblr Project is found to link.
pub(crate) const SEARCH: Msg = msg("connectors-links-search");

/// What the field says when no unlinked Ensemblr Project matches.
pub(crate) const NO_MATCH: Msg = msg("connectors-links-no-match");

/// The most unlinked Ensemblr Projects the field offers before a search
/// narrows them, so a long list doesn't fill the screen.
pub(crate) const SUGGESTED: usize = 5;

/// The tip on a linked Project's remove button.
pub(crate) const UNLINK: Msg = msg("connectors-links-unlink");

/// The unlinked rows whose name holds `search`, ignoring case, and how
/// many more match than the field offers: with no search, it offers
/// [`SUGGESTED`] at most. A Project named just `search` comes first, so
/// Enter, which links the first, reaches it past longer names holding it.
pub(crate) fn suggestions(rows: &[LinkRow], search: &str) -> (Vec<LinkRow>, usize) {
    let search = search.trim().to_lowercase();
    let mut matching: Vec<LinkRow> = rows
        .iter()
        .filter(|row| !row.checked && row.project.name.to_lowercase().contains(&search))
        .cloned()
        .collect();
    matching.sort_by_cached_key(|row| row.project.name.to_lowercase() != search);
    if !search.is_empty() || matching.len() <= SUGGESTED {
        return (matching, 0);
    }
    let hidden = matching.len() - SUGGESTED;
    (matching.into_iter().take(SUGGESTED).collect(), hidden)
}

/// What the field says under the Projects it offers when it leaves
/// `hidden` out.
pub(crate) fn more_line(hidden: usize) -> String {
    tr_with("connectors-links-more", &[("count", hidden.into())])
}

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
    if *state == EnsemblrState::Running {
        return None;
    }
    let status = state_status(state);
    let args = [("word", status.word.trim_end_matches('.').into())];
    Some(match state {
        EnsemblrState::VersionMismatch { .. } => {
            tr_with("connectors-links-unavailable-mismatch", &args)
        }
        EnsemblrState::Untrusted { .. } => tr_with("connectors-links-unavailable-untrusted", &args),
        _ => tr_with("connectors-links-unavailable-open-it", &args),
    })
}

#[cfg(test)]
mod tests;
