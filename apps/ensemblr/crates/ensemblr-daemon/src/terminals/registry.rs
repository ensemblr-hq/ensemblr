//! Every terminal the daemon runs, each with its Workspace and kind, and
//! each Workspace's dock as the hub shows it.

use std::sync::Arc;

use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
use ensemblr_core::{Lifecycle, WorkspaceId, WorktreeId};
use ensemblr_protocol::{Dock, Failure, TerminalFailure, TerminalInfo};
use ensemblr_terminal::{OnStatus, StopHow, Terminal};

use super::{Permit, persist};
use crate::shared::Shared;
use crate::state::lock;

/// One terminal.
#[derive(Debug)]
pub(super) struct Entry {
    pub(super) workspace: WorkspaceId,
    /// The Child worktree it runs in; `None` for the root worktree.
    pub(super) worktree: Option<WorktreeId>,
    pub(super) kind: TerminalKind,
    pub(super) terminal: Terminal,
    /// It came back after a daemon restart, its old scrollback above.
    pub(super) restored: bool,
    /// Its place in the compute queue, until its process ends.
    pub(super) permit: Option<Permit>,
}

impl Entry {
    pub(super) fn info(&self) -> TerminalInfo {
        let status = self.terminal.status();
        TerminalInfo {
            id: self.terminal.id(),
            kind: self.kind.clone(),
            state: status.state,
            title: status.title,
            prompt: status.prompt,
            port: status.port,
            restored: self.restored,
            command: status.command,
            worktree: self.worktree,
        }
    }
}

/// `terminal`'s Workspace and handle.
pub(super) fn get(
    shared: &Shared,
    terminal: TerminalId,
) -> Result<(WorkspaceId, Terminal), Failure> {
    lock(&shared.terminals.registry)
        .get(&terminal)
        .map(|entry| (entry.workspace, entry.terminal.clone()))
        .ok_or(Failure::Terminal(TerminalFailure::UnknownTerminal {
            terminal,
        }))
}

/// The Child worktree `terminal` runs in; `None` for the root's, or a terminal
/// the registry doesn't hold.
pub(super) fn worktree_of(shared: &Shared, terminal: TerminalId) -> Option<WorktreeId> {
    lock(&shared.terminals.registry).get(&terminal)?.worktree
}

/// Every terminal's handle.
pub(super) fn all(shared: &Shared) -> Vec<Terminal> {
    lock(&shared.terminals.registry)
        .values()
        .map(|entry| entry.terminal.clone())
        .collect()
}

/// `workspace`'s terminals in the dock's order: setup, the run script, the
/// Shells by number.
pub(super) fn infos(shared: &Shared, workspace: WorkspaceId) -> Vec<TerminalInfo> {
    let mut infos: Vec<TerminalInfo> = lock(&shared.terminals.registry)
        .values()
        .filter(|entry| entry.workspace == workspace)
        .map(Entry::info)
        .collect();
    infos.sort_by_key(|info| (rank(&info.kind), info.id));
    infos
}

const fn rank(kind: &TerminalKind) -> (u8, u16) {
    match kind {
        TerminalKind::Setup => (0, 0),
        TerminalKind::Run { .. } => (1, 0),
        TerminalKind::Shell { ordinal } => (2, *ordinal),
    }
}

/// Puts `workspace`'s dock to the hub.
pub(super) fn publish(shared: &Shared, workspace: WorkspaceId) {
    let dock = Dock {
        terminals: infos(shared, workspace),
        font: lock(&shared.terminals.settings).font.clone(),
    };
    shared.live.hub.put_dock(workspace, dock);
}

/// Puts every live Workspace's dock to the hub: as the daemon starts, and
/// when the font changes.
pub(super) fn publish_all(shared: &Shared) {
    let live: Vec<WorkspaceId> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .map(|entry| entry.workspace.id)
        .collect();
    for workspace in live {
        publish(shared, workspace);
    }
}

/// What a terminal of `workspace` tells the daemon of its status: the
/// dock changes, and an ended one gives back its place in the queue. A
/// Shell whose program exited closes, its tab and saved scrollback with
/// it, as a terminal app's tab does; one that couldn't start stays to say
/// why. The daemon stopping drains the registry before it hangs up, so
/// the Shells it saves are kept.
pub(super) fn on_status(shared: &Arc<Shared>, workspace: WorkspaceId) -> OnStatus {
    let daemon = Arc::downgrade(shared);
    Arc::new(move |terminal, status| {
        let Some(shared) = daemon.upgrade() else {
            return;
        };
        let closed = if status.state == TerminalState::Running {
            None
        } else {
            let mut registry = lock(&shared.terminals.registry);
            match registry.get_mut(&terminal) {
                Some(entry)
                    if entry.kind.is_kept()
                        && matches!(status.state, TerminalState::Exited { .. }) =>
                {
                    registry.remove(&terminal)
                }
                Some(entry) => {
                    entry.permit = None;
                    None
                }
                None => None,
            }
        };
        if let Some(entry) = closed {
            // What it left running in the background goes with it, as
            // when its tab's × closes it.
            entry.terminal.stop(StopHow::Hangup);
            persist::forget(&shared, workspace, terminal);
        }
        publish(&shared, workspace);
    })
}

/// `StopTerminal`: `SIGTERM` for Stop; closing a Shell hangs it up, and forgets it with its row and saved scrollback.
pub(super) fn stop(shared: &Shared, terminal: TerminalId, close: bool) -> Result<(), Failure> {
    let mut registry = lock(&shared.terminals.registry);
    let entry =
        registry
            .get(&terminal)
            .ok_or(Failure::Terminal(TerminalFailure::UnknownTerminal {
                terminal,
            }))?;
    let kept = entry.kind.is_kept();
    entry.terminal.stop(if close && kept {
        StopHow::Hangup
    } else {
        StopHow::Term
    });
    let workspace = entry.workspace;
    let closed = close.then(|| registry.remove(&terminal)).flatten();
    drop(registry);
    if closed.is_some() && kept {
        persist::forget(shared, workspace, terminal);
    }
    publish(shared, workspace);
    Ok(())
}

/// Takes every terminal out of the registry, or only `workspace`'s.
pub(super) fn drain(shared: &Shared, workspace: Option<WorkspaceId>) -> Vec<Entry> {
    let mut registry = lock(&shared.terminals.registry);
    let ids: Vec<TerminalId> = registry
        .iter()
        .filter(|(_, entry)| workspace.is_none_or(|workspace| entry.workspace == workspace))
        .map(|(id, _)| *id)
        .collect();
    ids.iter().filter_map(|id| registry.remove(id)).collect()
}

/// Takes out of the registry every terminal that runs in `worktree`, a
/// Child worktree of `workspace`, and stops them: a hangup, as closing
/// their tabs does. Their handles come back to wait on.
pub(super) fn take_worktree(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Vec<Terminal> {
    let mut registry = lock(&shared.terminals.registry);
    let ids: Vec<TerminalId> = registry
        .iter()
        .filter(|(_, entry)| entry.workspace == workspace && entry.worktree == Some(worktree))
        .map(|(id, _)| *id)
        .collect();
    let taken: Vec<Terminal> = ids
        .iter()
        .filter_map(|id| registry.remove(id))
        .map(|entry| {
            entry.terminal.stop(StopHow::Hangup);
            entry.terminal
        })
        .collect();
    drop(registry);
    if !taken.is_empty() {
        publish(shared, workspace);
    }
    taken
}

/// `workspace`'s run script while anything of it runs: its process, or
/// what it left holding its PTY.
pub(super) fn running_run(shared: &Shared, workspace: WorkspaceId) -> Option<Terminal> {
    lock(&shared.terminals.registry)
        .values()
        .find(|entry| {
            entry.workspace == workspace
                && matches!(entry.kind, TerminalKind::Run { .. })
                && !entry.terminal.settled()
        })
        .map(|entry| entry.terminal.clone())
}
