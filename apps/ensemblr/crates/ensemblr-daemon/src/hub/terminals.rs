//! Each Workspace's dock in its detail (phase 9): the terminals' status
//! lines, kept like the files and the watch, and folded into its Activity,
//! where a script waiting at a password prompt is Needs you.

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::Dock;

use super::Hub;

impl Hub {
    /// `workspace`'s dock as it is now. Its detail followers get it the
    /// next frame; its Activity folds in each terminal with a prompt as
    /// `NeedsYou::Password`, so its summary changes only when that does.
    pub(crate) fn put_dock(&self, workspace: WorkspaceId, dock: Dock) {
        self.change(|state| {
            let facts = state.workspaces.entry(workspace).or_default();
            if facts.dock == dock {
                return;
            }
            facts.dock = dock;
            if facts.lifecycle.is_some() {
                state.workspace_changed(workspace, false);
            }
            state.refold(workspace);
        });
    }
}
