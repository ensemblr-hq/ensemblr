//! What clients see change: the hub of subscribers, the one file watcher
//! and the change stats of every open Workspace (ADR 0108). A Workspace
//! opens with its first detail subscriber and closes with its last
//! (phase 4, Builder D).
#![expect(
    dead_code,
    clippy::unnecessary_wraps,
    reason = "step 0 stubs; Builder D implements them"
)]

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{Failure, RequestId, Response};
use tokio::sync::watch;

use crate::config::Config;
use crate::git::WorkspaceGit;
use crate::hub::Hub;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::{Shared, StartError};

/// The live side of the daemon.
#[derive(Debug)]
pub(crate) struct Live {
    /// Every subscriber, and the latest of what they follow.
    pub(crate) hub: Hub,
    config_changes: watch::Sender<u64>,
}

impl Live {
    /// Starts the one file watcher, which also watches `config.json`'s
    /// directory. Call it inside a tokio runtime.
    pub(crate) fn start(config: &Config) -> Result<Self, StartError> {
        let _ = config;
        Ok(Self {
            hub: Hub::new(),
            config_changes: watch::channel(0).0,
        })
    }

    /// Stops the watcher.
    pub(crate) fn stop(&self) {
        let _ = self;
    }

    /// A daemon operation changed what git sees in `workspace`: create,
    /// rename, archive, restore, delete. `None` means its worktree is going
    /// or gone, and the watcher lets go of it; `Some` means it is there:
    /// watch it again if it is open, and work out its changes once.
    pub(crate) fn worktree_changed(&self, workspace: WorkspaceId, git: Option<&WorkspaceGit>) {
        let _ = (self, workspace, git);
    }

    /// Ticks whenever `config.json` may have changed, an editor's
    /// replace-by-rename included.
    pub(crate) fn config_changes(&self) -> watch::Receiver<u64> {
        self.config_changes.subscribe()
    }
}

/// Opens a summaries subscription → `WorkspacesSubscribed`.
pub(crate) fn subscribe_workspaces(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let _ = (shared, subscriber);
    Response::WorkspacesSubscribed {
        projects: Vec::new(),
        workspaces: Vec::new(),
    }
}

/// Opens a detail subscription → `WorkspaceSubscribed`. The first one for
/// `workspace` opens it: the watcher starts, its changes are worked out,
/// and the lifecycle hears of it (`workspaces::opened`).
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], or what `workspaces::git` refuses.
pub(crate) fn subscribe_workspace(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    let _ = (shared, subscriber);
    Err(Failure::UnknownWorkspace { workspace })
}

/// Ends `subscription` on `connection`. Whether there was one.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _ = (shared, connection, subscription);
    false
}

/// Ends every subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    let _ = (shared, connection);
}
