//! What `AppState` keeps for the dock (phase 9, Builder C): the dock of
//! the Workspace on screen as plain data, which `state::dock` folds from
//! its detail and the terminal commands' availability reads, as it has no
//! GPUI context to read an entity with.

use gpui::{Context, Entity};

use super::AppState;
use crate::model::dock::DockFacts;
use crate::state::workspace::WorkspaceModel;

impl AppState {
    /// The dock of the Workspace on screen, as its detail last said.
    pub(crate) const fn dock(&self) -> Option<&DockFacts> {
        self.dock.as_ref()
    }

    /// Keeps `facts` as the dock on screen, redrawing only when they
    /// changed.
    pub(crate) fn set_dock(&mut self, facts: Option<DockFacts>, cx: &mut Context<'_, Self>) {
        if self.dock != facts {
            self.dock = facts;
            cx.notify();
        }
    }

    /// Terminal agents are on in `config.json`.
    pub(crate) const fn terminal_agents(&self) -> bool {
        self.terminal_agents
    }

    /// The selected Workspace's model, whose detail holds its dock.
    pub(crate) fn selected_model(&self) -> Option<&Entity<WorkspaceModel>> {
        self.selected
            .and_then(|workspace| self.models.get(&workspace))
    }
}
