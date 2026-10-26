//! What the control layer adds to every process that may call it (Builder
//! A; phase 12's §3.9): a Session's Harness gets its token and
//! `ENSEMBLR_CONTROL_*` after every other environment layer, the MCP
//! config that names the variable (never the value), the role playbook,
//! the staged `ensemblr` skill and, on Pi, the extension and its tools
//! file; an interactive shell or Terminal agent gets the Workspace's
//! terminal origin. No token ever goes on a command line.

use ensemblr_core::control::Lineage;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::SpawnSettings;

use crate::shared::Shared;

/// The Session a Harness process is started for (the lead's, frozen): set
/// on `sessions::launch::Launch` by every path that starts one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Caller {
    /// The Session.
    pub(crate) session: SessionId,
    /// Its Harness.
    pub(crate) harness: HarnessId,
    /// Where it sits in its delegation tree.
    pub(crate) lineage: Lineage,
}

/// `settings` for `caller`'s Harness in `workspace`, with what the control
/// layer adds; `None` is a launch the control layer doesn't serve. Step 0:
/// unchanged.
pub(crate) fn decorate(
    shared: &Shared,
    workspace: WorkspaceId,
    caller: Option<Caller>,
    settings: SpawnSettings,
) -> SpawnSettings {
    let _ = (shared, workspace, caller);
    settings
}

/// `session`'s Harness process ended: its token goes.
pub(crate) fn released(shared: &Shared, session: SessionId) {
    let _ = (shared, session);
}
