//! Every terminal the daemon runs, each with its Workspace and kind, and
//! each Workspace's dock as the hub shows it.

use std::sync::Arc;

use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::{Dock, Failure, TerminalFailure, TerminalInfo};
use ensemblr_terminal::{OnStatus, StopHow, Terminal};

use super::{Permit, persist};
use crate::shared::Shared;
use crate::state::lock;

/// One terminal.
#[derive(Debug)]
pub(super) struct Entry {
    pub(super) workspace: WorkspaceId,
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

/// Every terminal's handle.
pub(super) fn all(shared: &Shared) -> Vec<Terminal> {
    lock(&shared.terminals.registry)
        .values()
        .map(|entry| entry.terminal.clone())
        .collect()
}

/// `workspace`'s terminals in the dock's order: setup, the run script, the
/// Shells by number, then the Terminal agents as they started.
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
        TerminalKind::Agent { .. } => (3, 0),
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
/// dock changes, and an ended one gives back its place in the queue.
pub(super) fn on_status(shared: &Arc<Shared>, workspace: WorkspaceId) -> OnStatus {
    let daemon = Arc::downgrade(shared);
    Arc::new(move |terminal, status| {
        let Some(shared) = daemon.upgrade() else {
            return;
        };
        if status.state != TerminalState::Running
            && let Some(entry) = lock(&shared.terminals.registry).get_mut(&terminal)
        {
            entry.permit = None;
        }
        publish(&shared, workspace);
    })
}

/// `StopTerminal`: `SIGTERM` for Stop; closing a Shell or a Terminal agent
/// hangs it up, and forgets it with its row and saved scrollback.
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
