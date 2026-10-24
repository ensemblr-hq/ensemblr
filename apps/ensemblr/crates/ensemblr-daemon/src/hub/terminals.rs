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
    #[expect(
        dead_code,
        reason = "phase 9 step 0: Builder A calls it from the terminal service"
    )]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub(crate) fn put_dock(&self, workspace: WorkspaceId, dock: Dock) {
        let _ = (self, workspace, dock);
        unimplemented!("phase 9, Builder A")
    }
}
