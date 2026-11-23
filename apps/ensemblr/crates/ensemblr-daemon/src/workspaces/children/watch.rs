//! What a live child shows beside its name: how far its branch is ahead of
//! and behind the root's, how many files it has changed, and which of its
//! Sessions work. Read through gix when something happens to a Workspace's
//! worktrees ([`refresh`]), not on a timer per child, and kept in a small
//! table the summaries read.
//!
//! shortcut: the file watcher (`live`) watches one worktree per Workspace,
//! so a commit or an edit inside a child shows at the next [`refresh`] (a
//! cut, a merge back, a discard, a start of the daemon), not at once; give
//! the watcher a list of paths per Workspace to make it live.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use ensemblr_core::{Workspace, WorkspaceId, WorktreeId};

use crate::git::read;
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// One child's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stats {
    pub(super) ahead: u32,
    pub(super) behind: u32,
    pub(super) dirty: u32,
}

/// The last numbers of each live child, by id: ids are unique, so Workspaces
/// and daemons share the table.
static KNOWN: LazyLock<Mutex<BTreeMap<WorktreeId, Stats>>> = LazyLock::new(Mutex::default);

/// `child`'s last numbers, if it has some.
pub(super) fn stats_of(child: WorktreeId) -> Option<Stats> {
    lock(&KNOWN).get(&child).copied()
}

/// How many of `child`'s Sessions run a turn now.
pub(super) fn working(shared: &Shared, workspace: &Workspace, child: WorktreeId) -> u32 {
    let count = workspace
        .sessions
        .iter()
        .filter(|(_, session)| !session.closed && session.worktree == Some(child))
        .filter(|(id, _)| {
            shared
                .live
                .hub
                .session(**id)
                .is_some_and(|feed| crate::moves::turn_runs(&feed.summary().state))
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Works out the numbers of every live child of `workspace` again, forgets
/// those of children that ended, and tells the hub if anything moved.
pub(crate) async fn refresh(shared: &Shared, workspace: WorkspaceId) {
    let (root, children, ended) = {
        let records = shared.state.records();
        let Some(entry) = records.workspaces.get(&workspace) else {
            return;
        };
        let live: Vec<_> = entry
            .workspace
            .live_children()
            .map(|child| child.id)
            .collect();
        let ended: Vec<_> = entry
            .workspace
            .children
            .keys()
            .filter(|id| !live.contains(id))
            .copied()
            .collect();
        (entry.place.path.clone(), live, ended)
    };
    let mut moved = false;
    for id in ended {
        moved |= lock(&KNOWN).remove(&id).is_some();
    }
    for child in children {
        let Some(folder) = super::path(shared, workspace, child) else {
            continue;
        };
        let root = root.clone();
        let read = tokio::task::spawn_blocking(move || compute(&root, &folder)).await;
        match read {
            Ok(Ok(stats)) => moved |= lock(&KNOWN).insert(child, stats) != Some(stats),
            Ok(Err(error)) => tracing::warn!(%error, %child, "couldn't read a Child worktree's state"),
            Err(error) => tracing::error!(%error, %child, "reading a Child worktree's state panicked"),
        }
    }
    if moved {
        workspaces::publish(shared, workspace);
    }
}

fn compute(root: &std::path::Path, folder: &std::path::Path) -> gix::Result<Stats> {
    let root = read::open(root)?;
    let child = read::open(folder)?;
    let root_head = read::head(&root)?.0;
    let child_head = read::head(&child)?.0;
    let (ahead, behind) = read::ahead_behind(&child, child_head, root_head)?;
    let dirty = read::status_paths(&child)?.len();
    Ok(Stats {
        ahead,
        behind,
        dirty: u32::try_from(dirty).unwrap_or(u32::MAX),
    })
}
