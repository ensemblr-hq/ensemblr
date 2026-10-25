//! Each open Workspace's file index, behind the composer's `@` (phase 8,
//! Builder A; phase 10's All files and ⌘P and phase 15's palette search
//! it too).
//!
//! The index is the worktree's files and folders git doesn't ignore,
//! walked with `ignore` off the async runtime the first time a search asks
//! for it, kept current from the watcher's batches while the Workspace is
//! open ([`Indexes::changed`]; a rescan walks again), and dropped when it
//! closes ([`Indexes::forget`]). It holds at most [`CAP`] paths and says
//! so ([`IndexState::Capped`]). A search ranks paths by Concierge's
//! subsequence scorer (`concierge-daemon`'s `files/search.rs`, ported),
//! the file name's matches above the directories', and answers the
//! matched characters' positions; while the walk runs it answers what it
//! has with [`IndexState::Building`].
//!
//! Only a Workspace someone follows keeps its index: the watcher watches
//! only those, so another one's would go stale. A search of one nobody
//! follows walks, answers and forgets.
//!
//! A batch that comes while the walk runs waits for it, so the walk can't
//! put back a path the batch saw go. Each path a batch names is looked at
//! again on disk: there, it goes in (a new folder with what is under it);
//! gone, it goes out with what was under it.

mod score;
mod tree;
mod walk;

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::{Failure, FileMatch, IndexState, WorkState};

use crate::shared::Shared;
use crate::state::lock;
use crate::watch::Batch;
use tree::Tree;

/// The most paths one Workspace's index holds.
pub(crate) const CAP: u32 = 200_000;

/// How many paths a walk puts in at a time, so a search meanwhile sees
/// what it found so far.
const CHUNK: usize = 2048;

/// Every open Workspace's index.
#[derive(Debug, Default)]
pub(crate) struct Indexes {
    open: Mutex<HashMap<WorkspaceId, Arc<Index>>>,
}

impl Indexes {
    /// What the watcher saw change in `workspace`'s worktree: keeps its
    /// index current, if it has one. Called on the Workspace's worker,
    /// for every batch; it must not block.
    pub(crate) fn changed(&self, workspace: WorkspaceId, batch: &Batch) {
        let Some(index) = lock(&self.open).get(&workspace).cloned() else {
            return;
        };
        if batch.rescan {
            index.start_walk();
        } else if !batch.paths.is_empty() {
            let paths = batch.paths.clone();
            drop(tokio::task::spawn_blocking(move || index.apply(paths)));
        }
    }

    /// `workspace` closed, or went: its index goes.
    pub(crate) fn forget(&self, workspace: WorkspaceId) {
        lock(&self.open).remove(&workspace);
    }

    /// `workspace`'s index, walking it first if it has none.
    fn open(&self, workspace: WorkspaceId, root: &Path) -> Arc<Index> {
        let mut open = lock(&self.open);
        if let Some(index) = open.get(&workspace)
            && index.root == root
        {
            return Arc::clone(index);
        }
        let index = Arc::new(Index::new(root.to_owned(), cap()));
        open.insert(workspace, Arc::clone(&index));
        drop(open);
        index.start_walk();
        index
    }
}

/// [`CAP`] as a length.
fn cap() -> usize {
    usize::try_from(CAP).unwrap_or(usize::MAX)
}

/// One Workspace's index.
#[derive(Debug)]
struct Index {
    root: PathBuf,
    inner: Mutex<Inner>,
}

/// An index's paths and its walk.
#[derive(Debug)]
struct Inner {
    tree: Tree,
    /// The walk that fills it now; an older one stops.
    walk: u64,
    /// A walk runs.
    walking: bool,
    /// What batches named while it ran.
    waiting: BTreeSet<PathBuf>,
}

impl Index {
    fn new(root: PathBuf, cap: usize) -> Self {
        Self {
            root,
            inner: Mutex::new(Inner {
                tree: Tree::new(cap),
                walk: 0,
                walking: false,
                waiting: BTreeSet::new(),
            }),
        }
    }

    /// Walks the worktree again, from nothing, off the runtime.
    fn start_walk(self: &Arc<Self>) {
        let walk = {
            let mut inner = lock(&self.inner);
            inner.walk += 1;
            inner.walking = true;
            inner.tree = Tree::new(cap());
            inner.waiting.clear();
            inner.walk
        };
        let index = Arc::clone(self);
        drop(tokio::task::spawn_blocking(move || index.fill(walk)));
    }

    /// Walk `walk`: puts what it finds in a chunk at a time, then takes the
    /// batches that waited for it.
    fn fill(&self, walk: u64) {
        let mut chunk = Vec::with_capacity(CHUNK);
        let mut stale = false;
        walk::walk(&self.root, &self.root, |path, dir| {
            chunk.push((path, dir));
            if chunk.len() < CHUNK {
                return ControlFlow::Continue(());
            }
            match self.put(walk, &mut chunk) {
                Some(false) => ControlFlow::Continue(()),
                Some(true) => ControlFlow::Break(()),
                None => {
                    stale = true;
                    ControlFlow::Break(())
                }
            }
        });
        if stale || self.put(walk, &mut chunk).is_none() {
            return;
        }
        let waiting = {
            let mut inner = lock(&self.inner);
            if inner.walk != walk {
                return;
            }
            inner.walking = false;
            std::mem::take(&mut inner.waiting)
        };
        if !waiting.is_empty() {
            self.apply(waiting);
        }
    }

    /// Puts `chunk` in for walk `walk`: whether the tree is now full, or
    /// `None` when a newer walk replaced this one.
    fn put(&self, walk: u64, chunk: &mut Vec<(String, bool)>) -> Option<bool> {
        let mut inner = lock(&self.inner);
        if inner.walk != walk {
            return None;
        }
        for (path, dir) in chunk.drain(..) {
            inner.tree.insert(path, dir);
        }
        let full = inner.tree.is_full();
        if full {
            inner.tree.set_capped();
        }
        Some(full)
    }

    /// Looks at each of `paths`, relative to the worktree, again: what is
    /// there goes in, a new folder with what is under it; what is gone goes
    /// out. While a walk runs they wait for it.
    fn apply(&self, paths: BTreeSet<PathBuf>) {
        {
            let mut inner = lock(&self.inner);
            if inner.walking {
                inner.waiting.extend(paths);
                return;
            }
        }
        for path in paths {
            let Some(text) = walk::relative(&self.root, &self.root.join(&path)) else {
                continue;
            };
            match std::fs::symlink_metadata(self.root.join(&path)) {
                Ok(metadata) if metadata.is_dir() => self.add_folder(&path, &text),
                Ok(_) => lock(&self.inner).tree.insert(text, false),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    lock(&self.inner).tree.remove(&text);
                }
                Err(error) => {
                    tracing::debug!(%error, path = %path.display(), "couldn't look at a changed path");
                }
            }
        }
    }

    /// A folder appeared, or changed: it goes in, and if it is new, what is
    /// under it that git doesn't ignore.
    fn add_folder(&self, path: &Path, text: &str) {
        if lock(&self.inner).tree.contains(text) {
            return;
        }
        let mut found = Vec::new();
        walk::walk(&self.root, &self.root.join(path), |path, dir| {
            found.push((path, dir));
            ControlFlow::Continue(())
        });
        let mut inner = lock(&self.inner);
        for (path, dir) in found {
            inner.tree.insert(path, dir);
        }
    }

    /// The paths matching `query`, best first, at most `limit`, and how far
    /// the index is.
    fn search(&self, query: &str, limit: usize) -> (Vec<FileMatch>, IndexState) {
        let inner = lock(&self.inner);
        (
            inner.tree.search(query, limit),
            inner.tree.state(inner.walking),
        )
    }
}

/// `workspace`'s files and folders matching `query`, best first, at most
/// `limit`, and how far its index is. An empty query answers the top of
/// the tree.
///
/// # Errors
///
/// `unknown_workspace`; `no_live_workspace` for an archived one.
pub(crate) async fn search(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    query: &str,
    limit: u16,
) -> Result<(Vec<FileMatch>, IndexState), Failure> {
    let root = worktree(shared, workspace)?;
    let query = query.to_owned();
    let limit = usize::from(limit);
    let kept = shared.live.hub.followed(workspace);
    let index = kept.then(|| shared.files.open(workspace, &root));
    tokio::task::spawn_blocking(move || {
        let index = index.unwrap_or_else(|| {
            let walked = Index::new(root, cap());
            walked.fill(0);
            Arc::new(walked)
        });
        index.search(&query, limit)
    })
    .await
    .map_err(|error| crate::workspaces::internal(&error))
}

/// The live Workspace's worktree.
fn worktree(shared: &Shared, workspace: WorkspaceId) -> Result<PathBuf, Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if entry.workspace.lifecycle != Lifecycle::Live || entry.work != WorkState::Ready {
        return Err(Failure::NoLiveWorkspace);
    }
    Ok(entry.place.path.clone())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::PathBuf;

    use ensemblr_protocol::IndexState;

    use super::Index;

    fn names(index: &Index) -> Vec<PathBuf> {
        index
            .search("", 100)
            .0
            .into_iter()
            .map(|found| found.path)
            .collect()
    }

    #[test]
    fn a_walk_fills_the_index_and_a_change_is_looked_at_again() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/lib.rs"), "").unwrap();
        let index = Index::new(root.clone(), 100);
        index.fill(0);
        assert_eq!(index.search("", 10).1, IndexState::Ready);
        assert_eq!(
            names(&index),
            [PathBuf::from("src"), PathBuf::from("src/lib.rs")]
        );

        fs::remove_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("docs/guide")).unwrap();
        fs::write(root.join("docs/guide/a.md"), "").unwrap();
        index.apply(BTreeSet::from([
            PathBuf::from("src"),
            PathBuf::from("docs"),
        ]));
        assert_eq!(
            names(&index),
            [
                PathBuf::from("docs"),
                PathBuf::from("docs/guide"),
                PathBuf::from("docs/guide/a.md")
            ]
        );
    }

    #[test]
    fn a_walk_stops_at_the_cap_and_says_so() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c", "d"] {
            fs::write(temp.path().join(name), "").unwrap();
        }
        let index = Index::new(temp.path().to_owned(), 3);
        index.fill(0);
        let (found, state) = index.search("", 10);
        assert_eq!(found.len(), 3);
        assert_eq!(state, IndexState::Capped { cap: 3 });
    }

    #[test]
    fn a_batch_during_the_walk_waits_for_it() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("kept.rs"), "").unwrap();
        let index = Index::new(temp.path().to_owned(), 100);
        super::lock(&index.inner).walking = true;
        index.apply(BTreeSet::from([PathBuf::from("kept.rs")]));
        assert!(names(&index).is_empty(), "nothing goes in while it walks");
        index.fill(0);
        assert_eq!(names(&index), [PathBuf::from("kept.rs")]);
    }
}
