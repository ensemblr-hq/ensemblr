//! Settings as plain data (phase 15): where it is ([`Route`]), and, in
//! its parts' modules, the rows each pane shows. No GPUI, no I/O.
//!
//! - `panes`: which rows each You pane has and in which group, and
//!   `HIDDEN`'s and `INERT`'s rows (C);
//! - `rows`: a pane's rows from the config snapshot, each with its value,
//!   badge, lock, inert mark, diagnostic and the row it depends on (C);
//! - `root`: the root directory's row and its confirmation (C);
//! - `repo`: the Repository panes' rows from a Project's layers (A);
//! - `roles`: Delegation's roles, and the array with one given or taken.

pub(crate) mod panes;
pub(crate) mod repo;
pub(crate) mod roles;
pub(crate) mod root;
pub(crate) mod rows;

use ensemblr_core::ProjectId;
pub(crate) use ensemblr_core::setup::SettingsPane as Pane;

/// Where Settings is: a pane, and for a Repository pane, its Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Route {
    /// The pane shown.
    pub(crate) pane: Pane,
    /// The Project the Repository panes are about; `None` before one is
    /// picked.
    pub(crate) project: Option<ProjectId>,
}

impl Route {
    /// `pane`, about no Project yet.
    pub(crate) const fn to(pane: Pane) -> Self {
        Self {
            pane,
            project: None,
        }
    }
}

impl Default for Route {
    /// General, where Settings opens the first time.
    fn default() -> Self {
        Self::to(Pane::General)
    }
}
