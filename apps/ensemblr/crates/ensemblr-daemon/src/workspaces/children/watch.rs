//! What a live child shows beside its name: how far its branch is ahead of
//! and behind the root's, how many files it has changed, and which of its
//! Sessions work. Read through gix when something happens to a Workspace's
//! worktrees ([`refresh`]), not on a timer per child, and kept in a small
//! table the summaries read.
//!
//! The rule: [`refresh`] runs when a child is cut, merged back or discarded,
//! when the daemon starts, and when the root's `HEAD` or a branch moves (the
//! root's watcher sees that). When a turn of a Session in a child ends, that
//! child alone is read again (a child's commits and edits come from its
//! Sessions, and each read walks its whole worktree). There is no watched
//! path and no timer per child, so an edit made in a child any other way
//! shows at the next of these.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex};

use ensemblr_core::{SessionId, Workspace, WorkspaceId, WorktreeId};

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
    refresh_of(shared, (workspace, None)).await;
}

/// [`refresh`] of `which` children: every live one of its Workspace, or the
/// one it names. A Changes view of a child is sent again at the same moments.
/// `shared` is the daemon's state.
async fn refresh_of(shared: &Arc<Shared>, which: Which) {
    let (workspace, _) = which;
    let turn = turn_of(workspace);
    let turn = turn.lock().await;
    let Some((children, moved)) = read_again(shared, which).await else {
        return;
    };
    drop(turn);
    if moved {
        workspaces::publish(shared, workspace);
    }
    for child in children {
        crate::review::changes::child::refresh(shared, workspace, child).await;
    }
}

/// `workspace`'s turn: held while its children's numbers are read, so that
/// the last ones kept are the last ones read, and a child that ended while it
/// was read is forgotten after it.
fn turn_of(workspace: WorkspaceId) -> Arc<tokio::sync::Mutex<()>> {
    Arc::clone(lock(&TURNS).entry(workspace).or_default())
}

/// Each Workspace's turn ([`turn_of`]).
static TURNS: LazyLock<Mutex<HashMap<WorkspaceId, Arc<tokio::sync::Mutex<()>>>>> =
    LazyLock::new(Mutex::default);

/// Works out the numbers of `which` children for [`refresh_of`], which holds
/// their Workspace's turn, and forgets those of children that ended. `shared`
/// is the daemon's state. Returns the children read and whether any number
/// moved, or `None` for a Workspace that is gone.
async fn read_again(shared: &Arc<Shared>, which: Which) -> Option<(Vec<WorktreeId>, bool)> {
    let (workspace, only) = which;
    let (root, children, ended) = {
        let records = shared.state.records();
        let entry = records.workspaces.get(&workspace)?;
        let live: Vec<_> = entry
            .workspace
            .live_children()
            .map(|child| child.id)
            .collect();
        let read: Vec<_> = live
            .iter()
            .copied()
            .filter(|id| only.is_none_or(|only| only == *id))
            .collect();
        let ended: Vec<_> = entry
            .workspace
            .children
            .keys()
            .filter(|id| !live.contains(id))
            .copied()
            .collect();
        (entry.place.path.clone(), read, ended)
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
    Some((children, moved))
}

/// Reads the Child worktree `session` runs in again, in the background, as a
/// turn of it ended. A turn in the root changes no child, but by moving the
/// root's branch, which its watcher tells of. `shared` is the daemon's state.
pub(crate) fn turn_ended(shared: &Arc<Shared>, session: SessionId) {
    let ran_in = shared
        .state
        .records()
        .session(session)
        .and_then(|(entry, record)| Some((entry.workspace.id, record.worktree?)));
    if let Some((workspace, child)) = ran_in {
        spawn(shared, (workspace, Some(child)));
    }
}

/// [`refresh`] in the background, for a hook that has an `Arc` and
/// mustn't wait: a move of the root's refs.
pub(crate) fn refresh_soon(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let live = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .is_some_and(|entry| entry.workspace.live_children().next().is_some());
    if live {
        spawn(shared, (workspace, None));
    }
}

/// Which children a refresh reads: a Workspace's, every live one or the one
/// named.
type Which = (WorkspaceId, Option<WorktreeId>);

/// Runs [`refresh_of`] `which` in the background, unless one runs: that one
/// goes round again. `shared` is the daemon's state.
fn spawn(shared: &Arc<Shared>, which: Which) {
    if !claim(&mut running(), which) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        loop {
            refresh_of(&shared, which).await;
            if !again(&mut running(), which) {
                break;
            }
        }
    });
}

/// The children being refreshed in the background, each with whether a call
/// came in meanwhile: a burst of turns or ref moves runs one refresh and, at
/// most, one more.
static RUNNING: LazyLock<Mutex<HashMap<Which, bool>>> = LazyLock::new(Mutex::default);

/// The locked [`RUNNING`] table.
fn running() -> std::sync::MutexGuard<'static, HashMap<Which, bool>> {
    lock(&RUNNING)
}

/// Whether the caller starts the refresh of `which`, noted in `map`; if one
/// runs, it is asked to go again.
fn claim(map: &mut HashMap<Which, bool>, which: Which) -> bool {
    if let Some(again) = map.get_mut(&which) {
        *again = true;
        return false;
    }
    map.insert(which, false);
    true
}

/// Whether the running refresh of `which` goes round once more, as `map`
/// says; if not, it is done.
fn again(map: &mut HashMap<Which, bool>, which: Which) -> bool {
    if map.get_mut(&which).is_some_and(std::mem::take) {
        return true;
    }
    map.remove(&which);
    false
}

/// The numbers of the Child worktree at `folder` against the root worktree
/// at `root`.
///
/// # Errors
///
/// gix's error when either can't be read.
fn compute(root: &std::path::Path, folder: &std::path::Path) -> gix::Result<Stats> {
    let root = read::open(root)?;
    let child = read::open_to_show(folder)?;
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
    use std::pin::pin;

    use ensemblr_core::WorkspaceId;
    use ensemblr_core::paths::Places;
    use tokio::time::timeout;

    use super::{again, claim, refresh, turn_of};
    use crate::PATIENCE;
    use crate::config::Config;
    use crate::shared::Shared;

    #[tokio::test]
    async fn a_refresh_waits_for_the_one_under_way() {
        let places = tempfile::tempdir().unwrap();
        let config = Config {
            harnesses: false,
            ..Config::new(Places::under(places.path())).without_file_watching()
        };
        let shared = Shared::open(config).unwrap();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let turn = turn_of(workspace);
        let under_way = turn.lock().await;
        let mut next = pin!(refresh(&shared, workspace));

        assert!(futures_util::poll!(next.as_mut()).is_pending());
        drop(under_way);

        timeout(PATIENCE, next).await.expect("its turn never came");
    }

    #[test]
    fn a_burst_of_calls_runs_one_refresh_and_one_more() {
        let which = (WorkspaceId::from_uuid(uuid::Uuid::now_v7()), None);
        let mut map = HashMap::new();

        assert!(claim(&mut map, which), "the first call starts it");
        let started: Vec<bool> = (0..5).map(|_| claim(&mut map, which)).collect();

        assert!(started.iter().all(|started| !started));
        assert!(again(&mut map, which), "the burst asks for one more");
        assert!(!again(&mut map, which), "and then it is done");
        assert!(claim(&mut map, which), "the next call starts afresh");
    }
}
