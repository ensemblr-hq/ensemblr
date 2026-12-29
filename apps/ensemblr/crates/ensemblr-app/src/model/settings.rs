//! Settings as plain data (phase 15): where it is ([`Route`]), and, in
//! its parts' modules, the rows each pane shows. No GPUI, no I/O.
//!
//! - `panes`: which rows each You pane has and in which group, and
//!   `HIDDEN`'s rows (C);
//! - `rows`: a pane's rows from the config snapshot, each with its value,
//!   badge, lock, diagnostic and the row it depends on (C);
//! - `root`: the root directory's row and its confirmation (C);
//! - `issue_links`: the search in Repository › Issues' dialog;
//! - `repo`: the Repository panes' rows from a Project's layers (A);
//! - `roles`: Delegation's roles, and the array with one given or taken.

pub(crate) mod forge_row;
pub(crate) mod issue_links;
pub(crate) mod panes;
pub(crate) mod repo;
pub(crate) mod roles;
pub(crate) mod root;
pub(crate) mod rows;

pub(crate) use ensemblr_core::setup::SettingsPane as Pane;
use ensemblr_core::{EnvironmentId, ProjectId};

/// Where Settings is: a pane, and for a Repository pane, its Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Route {
    /// The pane shown.
    pub(crate) pane: Pane,
    /// The Project the Repository panes are about; `None` before one is
    /// picked.
    pub(crate) project: Option<ProjectId>,
    /// The Environment the pane edits when it was opened for one, such as to
    /// connect a tracker on another Machine; the one Settings already edits
    /// otherwise.
    pub(crate) env: Option<EnvironmentId>,
}

impl Route {
    /// `pane`, about no Project yet.
    pub(crate) const fn to(pane: Pane) -> Self {
        Self {
            pane,
            project: None,
            env: None,
        }
    }

    /// `pane`, opened from `view`: in Settings, about the Project picked
    /// there, so moving between panes keeps it; elsewhere, about none yet.
    /// Between Repository panes it keeps the Environment the route named too,
    /// so a Project whose Environment is away stays the one shown.
    ///
    /// # Arguments
    ///
    /// * `view` - Where the app is.
    /// * `pane` - The pane to open.
    ///
    /// # Returns
    ///
    /// The route to show.
    pub(crate) fn opened_from(view: super::View, pane: Pane) -> Self {
        match view {
            super::View::Settings(route) => Self {
                pane,
                project: route.project,
                env: if pane.is_repo() && route.pane.is_repo() {
                    route.env
                } else {
                    None
                },
            },
            _ => Self::to(pane),
        }
    }
}

impl Default for Route {
    /// General, where Settings opens the first time.
    fn default() -> Self {
        Self::to(Pane::General)
    }
}

#[cfg(test)]
mod tests {
    use super::{Pane, Route};
    use crate::model::View;
    use crate::model::workspaces::testing::project_id;

    #[test]
    fn moving_between_panes_keeps_the_picked_project() {
        let picked = Route {
            pane: Pane::RepoEnvironment,
            project: Some(project_id(2)),
            env: None,
        };
        for pane in [Pane::RepoAutomations, Pane::Automations, Pane::RepoScripts] {
            assert_eq!(
                Route::opened_from(View::Settings(picked), pane),
                Route {
                    pane,
                    project: Some(project_id(2)),
                    env: None,
                }
            );
        }
    }

    #[test]
    fn a_pane_opened_from_outside_settings_is_about_no_project_yet() {
        assert_eq!(
            Route::opened_from(View::Workspace, Pane::RepoGit),
            Route::to(Pane::RepoGit)
        );
    }
}
