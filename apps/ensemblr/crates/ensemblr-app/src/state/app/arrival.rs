//! A Workspace this client didn't have shows itself: made by the app's
//! own buttons, the palette, the CLI or an agent, the daemon tells every
//! client the same way, so this one place covers them all. Its Project
//! unfolds in the sidebar ([`Ask::Reveal`]) and, from the Workspace view,
//! the Board or History, the Workspace is selected, unless the user is
//! writing in the one shown, or another Machine of the Fleet asked for it
//! (`asked_from_another_machine`): the host's own app lists it and stays
//! where the user is, and only the app that asked selects it, on the
//! daemon's answer. Settings, the wizard, the cutover and Linear
//! keep the user where they are: the app's own buttons there select what
//! they made on its answer, or mean not to (Settings › Scripts). The first
//! list and a reconnect's list are what was there already: they move
//! nothing.

use ensemblr_client::WorkspacesEvent;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use gpui::Context;

use super::{AppState, Ask, Feed};
use crate::model::{Connection, View};

impl AppState {
    /// The Project and id of the live Workspace `feed` adds, when it is
    /// one the store doesn't hold and the first list has been taken, and
    /// whether another Machine of the Fleet asked for it.
    pub(super) fn arrival(&self, feed: &Feed) -> Option<((ProjectId, WorkspaceId), bool)> {
        let Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)) = feed else {
            return None;
        };
        (self.environments.own.connection == Connection::Ready
            && summary.lifecycle == Lifecycle::Live
            && self.environments.own.store.workspace(summary.id).is_none())
        .then_some((
            (summary.project, summary.id),
            summary.asked_from_another_machine,
        ))
    }

    /// Shows the Workspace that just arrived: its Project unfolds, and it
    /// is selected unless that would take the user from a message they
    /// are writing or from a view that isn't the Workspaces', or another
    /// Machine (`afar`) asked for it.
    pub(super) fn arrived(
        &mut self,
        (project, workspace): (ProjectId, WorkspaceId),
        afar: bool,
        cx: &mut Context<'_, Self>,
    ) {
        cx.emit(Ask::Reveal(project));
        let browsing = matches!(self.view, View::Workspace | View::Board | View::History);
        if browsing && !afar && !self.writing() {
            self.select(workspace, cx);
        }
    }

    /// Whether the shown Workspace's open tab holds an unsent message.
    fn writing(&self) -> bool {
        if self.view != View::Workspace {
            return false;
        }
        self.selected()
            .and_then(|shown| self.chat.workspaces.get(&shown))
            .and_then(|tabs| tabs.active)
            .and_then(|tab| self.chat.drafts.get(&tab))
            .is_some_and(|draft| !draft.message.text.trim().is_empty())
    }
}
