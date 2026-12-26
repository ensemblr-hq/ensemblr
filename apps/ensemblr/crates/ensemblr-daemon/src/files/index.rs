//! Each open Workspace's file index, behind the composer's `@` (phase 8,
//! Builder A; phase 10's All files and ⌘P and phase 15's palette search
//! it too).
//!
//! The index is the worktree's files and folders git doesn't ignore,
//! walked with `ignore` off the async runtime as the Workspace opens
//! ([`warm`]) or the first time a search asks for it, kept current from
//! the watcher's batches while the Workspace is open
//! ([`Indexes::changed`]; a rescan walks again), and dropped when it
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
//! A batch that comes while the walk or another batch runs waits for it, so
//! neither can put back a path the later batch saw go, or drop one it saw
//! appear. Each path a batch names is looked at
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

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{Failure, FileMatch, IndexState};

use crate::shared::Shared;
use crate::state::lock;
use crate::watch::Batch;
use tree::Tree;

/// The most paths one Workspace's index holds.
pub(crate) const CAP: usize = 200_000;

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
        let index = Arc::new(Index::new(root.to_owned(), CAP));
        open.insert(workspace, Arc::clone(&index));
        drop(open);
        index.start_walk();
        index
    }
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
    /// A batch is being looked at.
    applying: bool,
    /// What batches named while either ran.
    waiting: BTreeSet<PathBuf>,
}

impl Index {
    /// An empty index of the worktree at `root`, holding at most `cap` paths.
    fn new(root: PathBuf, cap: usize) -> Self {
        Self {
            root,
            inner: Mutex::new(Inner {
                tree: Tree::new(cap),
                walk: 0,
                walking: false,
                applying: false,
                waiting: BTreeSet::new(),
            }),
        }
    }

    /// Walks the worktree again, from nothing, off the runtime.
    fn start_walk(self: &Arc<Self>) {
        let walk = self.begin_walk();
        let index = Arc::clone(self);
        drop(tokio::task::spawn_blocking(move || index.fill(walk)));
    }

    /// Empties the tree for a new walk and returns its number, which stops an
    /// older walk.
    fn begin_walk(&self) -> u64 {
        let mut inner = lock(&self.inner);
        inner.walk += 1;
        inner.walking = true;
        inner.tree = Tree::new(CAP);
        inner.waiting.clear();
        inner.walk
    }

    /// Walk `walk`: puts what it finds in a chunk at a time, then takes the
    /// batches that waited for it. A `.gitignore` among those starts another
    /// walk here, in a loop, so edits during a long walk don't deepen the
    /// stack.
    fn fill(&self, mut walk: u64) {
        loop {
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
            if !changes_rules(&waiting) {
                if !waiting.is_empty() {
                    self.apply(waiting);
                }
                return;
            }
            walk = self.begin_walk();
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
    /// there goes in, a folder with what is under it now; what is gone goes
    /// out. While a walk or another batch runs they wait for it. A
    /// `.gitignore` among them changes which other paths belong, so the whole
    /// worktree is walked again on this thread.
    fn apply(&self, paths: BTreeSet<PathBuf>) {
        self.apply_with(paths, &mut || {});
    }

    /// [`Self::apply`] of `paths`, calling `walked` after each folder's walk,
    /// before what it found goes in.
    fn apply_with(&self, mut paths: BTreeSet<PathBuf>, walked: &mut dyn FnMut()) {
        {
            let mut inner = lock(&self.inner);
            if inner.walking || inner.applying {
                inner.waiting.extend(paths);
                return;
            }
            inner.applying = true;
        }
        while !changes_rules(&paths) {
            self.look(paths, walked);
            let mut inner = lock(&self.inner);
            if inner.walking || inner.waiting.is_empty() {
                inner.applying = false;
                return;
            }
            paths = std::mem::take(&mut inner.waiting);
        }
        lock(&self.inner).applying = false;
        self.fill(self.begin_walk());
    }

    /// One batch of [`Self::apply_with`]: looks at each of `paths` on disk,
    /// handing `walked` on to [`Self::replace_folder`].
    fn look(&self, paths: BTreeSet<PathBuf>, walked: &mut dyn FnMut()) {
        let mut replaced: Option<PathBuf> = None;
        for path in paths {
            if replaced
                .as_ref()
                .is_some_and(|folder| path.starts_with(folder))
            {
                continue;
            }
            let Some(text) = walk::relative(&self.root, &self.root.join(&path)) else {
                continue;
            };
            match std::fs::symlink_metadata(self.root.join(&path)) {
                Ok(metadata) if metadata.is_dir() => {
                    self.replace_folder(&path, &text, walked);
                    replaced = Some(path);
                }
                Ok(_) => {
                    let mut inner = lock(&self.inner);
                    inner.tree.remove(&text);
                    inner.tree.insert(text, false);
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                    ) =>
                {
                    lock(&self.inner).tree.remove(&text);
                }
                Err(error) => {
                    tracing::debug!(%error, path = %path.display(), "couldn't look at a changed path");
                }
            }
        }
    }

    /// The folder at `path`, `text` in the tree, appeared or changed: what the
    /// tree held under it goes, and what is there now that git doesn't ignore
    /// goes in. It may be another folder under an old name. `walked` is called
    /// between the walk and that swap. A walk of the whole worktree started
    /// meanwhile has the newer picture, so nothing goes in.
    fn replace_folder(&self, path: &Path, text: &str, walked: &mut dyn FnMut()) {
        let walk = lock(&self.inner).walk;
        let mut found = Vec::new();
        walk::walk(&self.root, &self.root.join(path), |path, dir| {
            found.push((path, dir));
            ControlFlow::Continue(())
        });
        walked();
        let mut inner = lock(&self.inner);
        if inner.walk != walk {
            return;
        }
        inner.tree.remove(text);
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

/// Whether `paths` name a `.gitignore`, which changes which other paths
/// belong.
fn changes_rules(paths: &BTreeSet<PathBuf>) -> bool {
    paths
        .iter()
        .any(|path| path.file_name().is_some_and(|name| name == ".gitignore"))
}

/// `workspace` opened: its index starts walking now, in the background,
/// so the first search, Go to File's or the composer's `@`, finds it
/// built. One it already has stays as the watcher keeps it.
pub(crate) fn warm(shared: &Arc<Shared>, workspace: WorkspaceId) {
    if let Ok(root) = crate::workspaces::live_worktree(shared, workspace) {
        drop(shared.files.open(workspace, &root));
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
    let root = crate::workspaces::live_worktree(shared, workspace)?;
    let query = query.to_owned();
    let limit = usize::from(limit);
    let kept = shared.live.hub.followed(workspace);
    let index = kept.then(|| shared.files.open(workspace, &root));
    tokio::task::spawn_blocking(move || {
        let index = index.unwrap_or_else(|| {
            let walked = Index::new(root, CAP);
            walked.fill(0);
            Arc::new(walked)
        });
        index.search(&query, limit)
    })
    .await
    .map_err(|error| crate::workspaces::internal(&error))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::PathBuf;

    use ensemblr_protocol::IndexState;

    use super::Index;

    /// The paths `index` holds, as an empty search lists them.
    fn names(index: &Index) -> Vec<PathBuf> {
        index
            .search("", 100)
            .0
            .into_iter()
            .map(|found| found.path)
            .collect()
    }

    #[test]
    fn a_walk_with_a_changed_gitignore_waiting_walks_once_more() {
        use super::CAP;
        use crate::state::lock;

        let root = tempfile::tempdir().unwrap();
        let index = Index::new(root.path().to_owned(), CAP);
        let walk = index.begin_walk();
        lock(&index.inner)
            .waiting
            .insert(PathBuf::from(".gitignore"));

        index.fill(walk);

        let inner = lock(&index.inner);
        assert_eq!(inner.walk, walk + 1);
        assert!(!inner.walking);
    }

    #[test]
    fn a_file_named_while_its_folder_is_walked_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        fs::create_dir_all(root.join("src")).unwrap();
        let index = Index::new(root.clone(), 100);
        index.fill(0);

        index.apply_with(BTreeSet::from([PathBuf::from("src")]), &mut || {
            fs::write(root.join("src/a.rs"), "").unwrap();
            index.apply(BTreeSet::from([PathBuf::from("src/a.rs")]));
        });

        assert_eq!(
            names(&index),
            [PathBuf::from("src"), PathBuf::from("src/a.rs")]
        );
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
    fn a_folder_replaced_by_another_shows_the_new_ones_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/old.rs"), "").unwrap();
        fs::create_dir_all(temp.path().join("new")).unwrap();
        fs::write(temp.path().join("new/new.rs"), "").unwrap();
        let index = Index::new(root.clone(), 100);
        index.fill(0);

        fs::rename(root.join("src"), temp.path().join("old")).unwrap();
        fs::rename(temp.path().join("new"), root.join("src")).unwrap();
        index.apply(BTreeSet::from([PathBuf::from("src")]));

        assert_eq!(
            names(&index),
            [PathBuf::from("src"), PathBuf::from("src/new.rs")]
        );
    }

    #[test]
    fn a_folder_replaced_by_a_file_takes_its_old_children_out() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/lib.rs"), "").unwrap();
        let index = Index::new(root.clone(), 100);
        index.fill(0);

        fs::remove_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src"), "").unwrap();
        index.apply(BTreeSet::from([PathBuf::from("src")]));

        assert_eq!(names(&index), [PathBuf::from("src")]);
    }

    #[test]
    fn an_edited_gitignore_changes_what_is_indexed() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join("a.skipped-by-test"), "").unwrap();
        let index = Index::new(root.clone(), 100);
        index.fill(0);

        fs::write(root.join(".gitignore"), "*.skipped-by-test\n").unwrap();
        index.apply(BTreeSet::from([PathBuf::from(".gitignore")]));
        assert_eq!(names(&index), [PathBuf::from(".gitignore")]);

        fs::write(root.join(".gitignore"), "").unwrap();
        index.apply(BTreeSet::from([PathBuf::from(".gitignore")]));
        assert_eq!(
            names(&index),
            [
                PathBuf::from(".gitignore"),
                PathBuf::from("a.skipped-by-test")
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
