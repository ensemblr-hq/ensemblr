//! One Workspace's paths as the index holds them, and the search over them:
//! plain data, so the ranking and the cap are tested without a worktree.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ensemblr_protocol::{FileMatch, IndexState};

use super::score::{Score, score};

/// The paths of one worktree, relative to it with `/` between names, and
/// whether each is a folder.
#[derive(Debug, Default)]
pub(super) struct Tree {
    paths: BTreeMap<String, bool>,
    /// The most it holds.
    cap: usize,
    /// It left out paths past its cap.
    capped: bool,
}

impl Tree {
    /// An empty tree holding at most `cap` paths.
    pub(super) fn new(cap: usize) -> Self {
        Self {
            paths: BTreeMap::new(),
            cap,
            capped: false,
        }
    }

    /// How many paths it holds.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.paths.len()
    }

    /// Whether it is full: a walk stops here.
    pub(super) fn is_full(&self) -> bool {
        self.paths.len() >= self.cap
    }

    /// Puts `path` in, unless it is full; then it says it was capped.
    pub(super) fn insert(&mut self, path: String, dir: bool) {
        if self.paths.len() < self.cap || self.paths.contains_key(&path) {
            self.paths.insert(path, dir);
        } else {
            self.capped = true;
        }
    }

    /// Takes `path` out, and everything under it.
    pub(super) fn remove(&mut self, path: &str) {
        self.paths.remove(path);
        let under = format!("{path}/");
        let after: Vec<String> = self
            .paths
            .range(under.clone()..)
            .take_while(|(each, _)| each.starts_with(&under))
            .map(|(each, _)| each.clone())
            .collect();
        for each in after {
            self.paths.remove(&each);
        }
    }

    /// Marks it capped: a walk stopped at the cap.
    pub(super) const fn set_capped(&mut self) {
        self.capped = true;
    }

    /// How far it is, given whether a walk still fills it.
    pub(super) fn state(&self, walking: bool) -> IndexState {
        if walking {
            IndexState::Building
        } else if self.capped {
            IndexState::Capped {
                cap: u32::try_from(self.cap).unwrap_or(u32::MAX),
            }
        } else {
            IndexState::Ready
        }
    }

    /// The paths matching `query`, best first, at most `limit`, folders among
    /// them when `folders` says so. An empty query lists the top of the tree:
    /// shallow paths first, then by name.
    pub(super) fn search(&self, query: &str, limit: usize, folders: bool) -> Vec<FileMatch> {
        let query: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
        if query.is_empty() {
            return self.top(limit, folders);
        }
        let mut found: Vec<(Score, &str, bool, Vec<u32>)> = self
            .paths
            .iter()
            .filter(|(_, dir)| folders || !**dir)
            .filter_map(|(path, dir)| {
                let (points, positions) = score(&query, path)?;
                Some((points, path.as_str(), *dir, positions))
            })
            .collect();
        found.sort_unstable_by(|(a, first, ..), (b, second, ..)| {
            b.cmp(a)
                .then(first.len().cmp(&second.len()))
                .then(first.cmp(second))
        });
        found
            .into_iter()
            .take(limit)
            .map(|(_, path, dir, positions)| FileMatch {
                path: PathBuf::from(path),
                dir,
                positions,
            })
            .collect()
    }

    /// The `limit` shallowest paths, by name within a depth, folders among
    /// them when `folders` says so.
    fn top(&self, limit: usize, folders: bool) -> Vec<FileMatch> {
        let mut all: Vec<(usize, &str, bool)> = self
            .paths
            .iter()
            .filter(|(_, dir)| folders || !**dir)
            .map(|(path, dir)| (path.matches('/').count(), path.as_str(), *dir))
            .collect();
        if all.len() > limit && limit > 0 {
            all.select_nth_unstable(limit - 1);
            all.truncate(limit);
        }
        all.sort_unstable();
        all.into_iter()
            .take(limit)
            .map(|(_, path, dir)| FileMatch {
                path: PathBuf::from(path),
                dir,
                positions: Vec::new(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_protocol::IndexState;

    use super::Tree;

    fn tree(paths: &[(&str, bool)]) -> Tree {
        let mut tree = Tree::new(100);
        for (path, dir) in paths {
            tree.insert((*path).to_owned(), *dir);
        }
        tree
    }

    fn paths(tree: &Tree, query: &str, limit: usize) -> Vec<PathBuf> {
        tree.search(query, limit, true)
            .into_iter()
            .map(|found| found.path)
            .collect()
    }

    #[test]
    fn search_files_ranks_and_reports_the_cap() {
        let mut tree = Tree::new(4);
        for (path, dir) in [
            ("src", true),
            ("src/lib.rs", false),
            ("lists/item/b.rs", false),
            ("docs", true),
            ("zzz/lib.rs", false),
        ] {
            tree.insert(path.to_owned(), dir);
        }
        assert_eq!(tree.len(), 4);
        assert_eq!(tree.state(false), IndexState::Capped { cap: 4 });
        assert_eq!(tree.state(true), IndexState::Building);
        let found = tree.search("lib", 10, true);
        assert_eq!(
            found.iter().map(|one| one.path.clone()).collect::<Vec<_>>(),
            [
                PathBuf::from("src/lib.rs"),
                PathBuf::from("lists/item/b.rs")
            ],
            "the name's match first; zzz/lib.rs is past the cap"
        );
        assert_eq!(found[0].positions, [4, 5, 6]);
        assert!(!found[0].dir);
        assert!(tree.search("doc", 10, true)[0].dir, "folders match too");
    }

    #[test]
    fn an_empty_query_lists_the_top_of_the_tree() {
        let tree = tree(&[
            ("b/deep/x.rs", false),
            ("b", true),
            ("a.rs", false),
            ("b/deep", true),
            ("c.rs", false),
        ]);
        assert_eq!(
            paths(&tree, "  ", 3),
            [
                PathBuf::from("a.rs"),
                PathBuf::from("b"),
                PathBuf::from("c.rs")
            ]
        );
        assert_eq!(paths(&tree, "", 10).len(), 5);
    }

    #[test]
    fn removing_a_folder_removes_what_is_under_it() {
        let mut tree = tree(&[
            ("src", true),
            ("src/a.rs", false),
            ("src/b/c.rs", false),
            ("src-two.rs", false),
        ]);
        tree.remove("src");
        assert_eq!(paths(&tree, "", 10), [PathBuf::from("src-two.rs")]);
    }

    #[test]
    fn ties_go_to_the_shorter_path_then_by_name() {
        let tree = tree(&[("b/x.rs", false), ("a/x.rs", false), ("long/x.rs", false)]);
        assert_eq!(
            paths(&tree, "x", 10),
            [
                PathBuf::from("a/x.rs"),
                PathBuf::from("b/x.rs"),
                PathBuf::from("long/x.rs")
            ]
        );
    }
}
