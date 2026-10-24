//! The app's one connection to the daemon, the summaries it follows, and
//! what the user has selected (phase 7, Builder B).
//!
//! [`AppState::connect`] follows every summary through the client on the
//! I/O runtime, reconnecting as the client does, and applies each change
//! through one entry point, so views, tests and snapshots see the same
//! thing; [`AppState::offline`] is the same state with no daemon, for
//! snapshots and view tests, which feed it fixtures (Concierge's pattern).

use ensemblr_client::Client;
use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;
use gpui::Context;

use crate::model::workspaces::Store;
use crate::model::{Connection, View};
use crate::runtime::Io;

/// The app's state.
#[derive(Debug, Default)]
pub(crate) struct AppState {
    client: Option<Client>,
    connection: Connection,
    store: Store,
    view: View,
    selected: Option<WorkspaceId>,
}

impl AppState {
    /// Connects to the daemon at `places`, starting it if no socket
    /// answers, and follows every summary.
    #[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
    pub(crate) fn connect(io: &Io, places: Places, cx: &mut Context<'_, Self>) -> Self {
        let _ = (io, places, cx);
        unimplemented!("phase 7, Builder B")
    }

    /// The state with no daemon: connecting, nothing known.
    pub(crate) fn offline() -> Self {
        Self::default()
    }

    /// The client, once connected.
    pub(crate) const fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// Where the connection stands.
    pub(crate) const fn connection(&self) -> Connection {
        self.connection
    }

    /// Every summary.
    pub(crate) const fn store(&self) -> &Store {
        &self.store
    }

    /// What the centre shows.
    pub(crate) const fn view(&self) -> View {
        self.view
    }

    /// The selected Workspace.
    pub(crate) const fn selected(&self) -> Option<WorkspaceId> {
        self.selected
    }

    /// Shows `view` in the centre.
    pub(crate) fn show(&mut self, view: View, cx: &mut Context<'_, Self>) {
        if self.view != view {
            self.view = view;
            cx.notify();
        }
    }

    /// Selects `workspace` and shows it: its summary at once, its detail
    /// once its subscription answers (phase 7 §2.7).
    #[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
    pub(crate) fn select(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let _ = (workspace, cx);
        unimplemented!("phase 7, Builder B")
    }
}
