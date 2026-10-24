//! A Workspace's chat tabs (phase 8, Builder C): unlimited (Ensemblr 0.2
//! ADR 0039), its Sessions' in the daemon's order (`SessionSummary::rank`,
//! then id; closed ones gone), then its draft tabs; at least one, so a
//! Workspace always shows a composer. What fits the strip keeps the open
//! tab and puts the rest in "N more"; ⌘1–⌘8 go to that tab and ⌘9 to the
//! last; next and previous wrap.

use ensemblr_core::WorkspaceId;

use super::{ChatTabs, TabKey};
use crate::model::workspaces::Store;

/// One Workspace's tabs, as the app keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WorkspaceTabs {
    /// The open tab, once one was opened.
    pub(crate) active: Option<TabKey>,
    /// Its draft tabs, in the order they were opened (`TabKey::Draft`).
    pub(crate) drafts: Vec<u32>,
}

/// `workspace`'s tabs in the strip's order: its Sessions that aren't
/// closed by `(rank, id)`, then its draft tabs.
#[expect(
    clippy::unimplemented,
    reason = "phase 8 step 0: Builder C orders the tabs"
)]
pub(crate) fn order(store: &Store, tabs: &ChatTabs, workspace: WorkspaceId) -> Vec<TabKey> {
    let _ = (store, tabs, workspace);
    unimplemented!("phase 8, Builder C")
}
