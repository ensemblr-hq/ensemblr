//! What a live child shows beside its name: how far its branch is ahead of
//! and behind the root's, how many files it has changed, and which of its
//! Sessions work. Read through gix when something happens to a Workspace's
//! worktrees ([`refresh`]), not on a timer per child, and kept in a small
//! table the summaries read.
//!
//! The rule: [`refresh`] runs when a child is cut, merged back or discarded,
//! when the daemon starts, when a turn of a Session ends (a child's commits
//! and edits come from its Sessions) and when the root's `HEAD` or a branch
//! moves (the root's watcher sees that). There is no watched path and no
//! timer per child, so an edit a user makes by hand in a child shows at the
//! next of these.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex};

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

/// Counts the open Sessions of `workspace` assigned to `child` whose live feeds
/// in `shared` report a turn under way. Returns the count.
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
                .is_some_and(|feed| feed.summary().state.in_turn())
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Works out the numbers of every live child of `workspace` again, forgets
/// those of children that ended, and tells the hub if anything moved.
pub(crate) async fn refresh(shared: &Arc<Shared>, workspace: WorkspaceId) {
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
    for &child in &children {
        let Some(folder) = super::path(shared, workspace, child) else {
            continue;
        };
        let root = root.clone();
        let read = tokio::task::spawn_blocking(move || compute(&root, &folder)).await;
        match read {
            Ok(Ok(stats)) => moved |= lock(&KNOWN).insert(child, stats) != Some(stats),
            Ok(Err(error)) => {
                tracing::warn!(%error, %child, "couldn't read a Child worktree's state");
            }
            Err(error) => {
                tracing::error!(%error, %child, "reading a Child worktree's state panicked");
            }
        }
    }
    if moved {
        workspaces::publish(shared, workspace);
    }
    // A Changes view of a child follows the same moments.
    for child in children {
        crate::review::changes::child::refresh(shared, workspace, child).await;
    }
}

/// [`refresh`] in the background, for a hook that has an `Arc` and
/// mustn't wait: the end of a turn, a move of the root's refs.
pub(crate) fn refresh_soon(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let live = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .is_some_and(|entry| entry.workspace.live_children().next().is_some());
    if !live {
        return;
    }
    if !claim(&mut running(), workspace) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        loop {
            refresh(&shared, workspace).await;
            if !again(&mut running(), workspace) {
                break;
            }
        }
    });
}

/// The Workspaces being refreshed in the background, each with whether a
/// call came in meanwhile: a burst of turns and ref moves runs one refresh
/// and, at most, one more.
static RUNNING: LazyLock<Mutex<HashMap<WorkspaceId, bool>>> = LazyLock::new(Mutex::default);

fn running() -> std::sync::MutexGuard<'static, HashMap<WorkspaceId, bool>> {
    lock(&RUNNING)
}

/// Whether the caller starts the refresh; if one runs, it is asked to go again.
fn claim(map: &mut HashMap<WorkspaceId, bool>, workspace: WorkspaceId) -> bool {
    if let Some(again) = map.get_mut(&workspace) {
        *again = true;
        return false;
    }
    map.insert(workspace, false);
    true
}

/// Whether the running refresh goes round once more; if not, it is done.
fn again(map: &mut HashMap<WorkspaceId, bool>, workspace: WorkspaceId) -> bool {
    if map.get_mut(&workspace).is_some_and(std::mem::take) {
        return true;
    }
    map.remove(&workspace);
    false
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ensemblr_core::WorkspaceId;

    use super::{again, claim};

    #[test]
    fn a_burst_of_calls_runs_one_refresh_and_one_more() {
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let mut map = HashMap::new();

        assert!(claim(&mut map, workspace), "the first call starts it");
        let started: Vec<bool> = (0..5).map(|_| claim(&mut map, workspace)).collect();

        assert!(started.iter().all(|started| !started));
        assert!(again(&mut map, workspace), "the burst asks for one more");
        assert!(!again(&mut map, workspace), "and then it is done");
        assert!(claim(&mut map, workspace), "the next call starts afresh");
    }
}
