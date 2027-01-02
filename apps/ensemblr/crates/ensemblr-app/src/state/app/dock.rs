//! What `AppState` keeps for the dock (phase 9, Builder C): the dock of
//! the Workspace on screen as plain data, which `state::dock` folds from
//! its detail and the terminal commands' availability reads, as it has no
//! GPUI context to read an entity with.

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::TerminalId;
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
        let asked = self.dock.as_ref().and_then(|facts| facts.setup_asking);
        let facts = facts.map(|facts| facts.asking_after(asked));
        if self.dock != facts {
            self.dock = facts;
            cx.notify();
        }
    }

    /// How many times a Workspace was selected. Selecting the one on screen
    /// again counts too, as Jump to Needs You does.
    pub(crate) const fn visits(&self) -> u64 {
        self.visits
    }

    /// Keeps `terminal` as the one `workspace`'s dock opens on: at once when
    /// its dock is on screen and has it, else once the user is there.
    pub(crate) fn ask_for_terminal(
        &mut self,
        workspace: WorkspaceId,
        terminal: TerminalId,
        cx: &mut Context<'_, Self>,
    ) {
        self.terminal_asks.insert(workspace, terminal);
        cx.notify();
    }

    /// The terminal `workspace`'s dock was asked for and hasn't shown yet.
    pub(crate) fn asked_terminal(&self, workspace: WorkspaceId) -> Option<TerminalId> {
        self.terminal_asks.get(&workspace).copied()
    }

    /// Drops what `workspace`'s dock was asked for: it shows now.
    pub(crate) fn terminal_shown(&mut self, workspace: WorkspaceId) {
        self.terminal_asks.remove(&workspace);
    }

    /// The selected Workspace's model, whose detail holds its dock.
    pub(crate) fn selected_model(&self) -> Option<&Entity<WorkspaceModel>> {
        self.selected.and_then(|key| self.models.get(&key))
    }
}
