//! Rules on paths, where the deepest rule that holds a path decides it, and
//! a walk of the real file system that finds where those decisions change.
//!
//! Both layers of the sandbox are built this way. The OS sandbox mounts
//! what the walk reports, and Claude Code's deny rules name the parts it
//! reports as out of reach.

use std::collections::BTreeMap;
use std::fs::{self, FileType};
use std::path::{Path, PathBuf};

/// Rules that give each path a value. The deepest rule above or at a path
/// decides it; a path under no rule gets the default.
#[derive(Debug, Clone)]
pub(crate) struct Rules<T> {
    by_path: BTreeMap<PathBuf, T>,
    default: T,
    /// What a rule gives the paths under it, as opposed to the path itself.
    inherit: fn(T) -> T,
}

/// One step of [`Rules::walk`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Node<T> {
    /// A directory whose contents aren't all decided alike; the walk goes
    /// on into its entries.
    Mixed {
        /// The directory.
        path: PathBuf,
    },
    /// A path whose whole subtree is decided alike.
    Uniform {
        /// The path.
        path: PathBuf,
        /// The value it and everything under it gets.
        value: T,
        /// What it is, or `None` if it couldn't be read.
        kind: Option<Entry>,
    },
}

/// What a path on disk is, without following a symbolic link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A directory.
    Directory,
    /// A symbolic link, and where it points.
    Link(PathBuf),
    /// Anything else: a file, a socket, a device.
    Other,
}

impl<T: Copy + PartialEq> Rules<T> {
    /// No rules yet: every path gets `default`.
    pub(crate) fn new(default: T) -> Self {
        Self::inheriting(default, |value| value)
    }

    /// No rules yet; a rule gives the paths under it `inherit(value)`.
    pub(crate) fn inheriting(default: T, inherit: fn(T) -> T) -> Self {
        Self {
            by_path: BTreeMap::new(),
            default,
            inherit,
        }
    }

    /// Gives `path` and everything under it `value`, replacing a rule for
    /// the same path.
    pub(crate) fn set(&mut self, path: impl Into<PathBuf>, value: T) {
        self.by_path.insert(path.into(), value);
    }

    /// The same rules with each value turned into another by `map`. Below a
    /// rule, paths get the rule's mapped value.
    pub(crate) fn map<U: Copy + PartialEq>(&self, default: U, map: impl Fn(T) -> U) -> Rules<U> {
        let mut mapped = Rules::new(default);
        for (path, value) in &self.by_path {
            mapped.set(path.clone(), map(*value));
        }
        mapped
    }

    /// Drops every rule under `path`, leaving its own.
    #[cfg_attr(
        not(any(target_os = "linux", test)),
        expect(
            dead_code,
            reason = "only bubblewrap walks a read-only Folder on its own"
        )
    )]
    pub(crate) fn clear_under(&mut self, path: &Path) {
        self.by_path
            .retain(|rule, _| rule == path || !rule.starts_with(path));
    }

    /// The rule that decides `path`, the nearest at or above it, as its own
    /// path and value, or `None` under no rule.
    pub(crate) fn rule_over(&self, path: &Path) -> Option<(&Path, T)> {
        path.ancestors()
            .find_map(|ancestor| self.by_path.get_key_value(ancestor))
            .map(|(rule, value)| (rule.as_path(), *value))
    }

    /// Drops the rule for `path` itself, leaving those under it.
    pub(crate) fn remove(&mut self, path: &Path) {
        self.by_path.remove(path);
    }

    /// Whether `path` has a rule of its own.
    pub(crate) fn has(&self, path: &Path) -> bool {
        self.by_path.contains_key(path)
    }

    /// Each rule, a directory's before the rules under it. Where several
    /// hold a path, the last of them is the deepest and decides it.
    #[cfg_attr(
        not(target_os = "macos"),
        allow(
            dead_code,
            reason = "only Seatbelt is built from the rules themselves, and rustc 1.99 on Linux \
                      leaves an expect of it unfulfilled"
        )
    )]
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&Path, T)> + '_ {
        self.by_path
            .iter()
            .map(|(path, value)| (path.as_path(), *value))
    }

    /// The value `path` gets.
    pub(crate) fn get(&self, path: &Path) -> T {
        self.by_path
            .get(path)
            .copied()
            .unwrap_or_else(|| self.above(path))
    }

    /// What `path` gets from the rules above it, leaving out its own.
    /// The deepest rule above is the nearest ancestor that has one.
    fn above(&self, path: &Path) -> T {
        path.ancestors()
            .skip(1)
            .find_map(|ancestor| self.by_path.get(ancestor))
            .map_or(self.default, |value| (self.inherit)(*value))
    }

    /// Whether a rule under `path` changes what its part of the tree gets.
    fn mixed_under(&self, path: &Path) -> bool {
        self.by_path.iter().any(|(rule, value)| {
            rule.as_path() != path && rule.starts_with(path) && *value != self.above(rule)
        })
    }

    /// Walks the file system from `/`, reporting each directory whose
    /// contents are decided differently ([`Node::Mixed`], before its
    /// entries) and each path whose whole subtree is decided alike
    /// ([`Node::Uniform`]). Entries come in name order. A directory that
    /// can't be listed counts as empty.
    pub(crate) fn walk(&self, visit: impl FnMut(Node<T>)) {
        self.walk_from(Path::new("/"), visit);
    }

    /// [`Rules::walk`] from `path` rather than from `/`: `path` and what's
    /// under it.
    pub(crate) fn walk_from(&self, path: &Path, mut visit: impl FnMut(Node<T>)) {
        self.visit(path, &mut visit);
    }

    fn visit(&self, path: &Path, visit: &mut impl FnMut(Node<T>)) {
        let value = self.get(path);
        let kind = entry(path);
        if kind == Some(Entry::Directory) && self.mixed_under(path) {
            visit(Node::Mixed {
                path: path.to_owned(),
            });
            for child in children(path) {
                self.visit(&child, visit);
            }
        } else {
            visit(Node::Uniform {
                path: path.to_owned(),
                value,
                kind,
            });
        }
    }
}

/// What `path` is, or `None` if it isn't there.
pub(crate) fn entry(path: &Path) -> Option<Entry> {
    let metadata = fs::symlink_metadata(path).ok()?;
    Some(describe(metadata.file_type(), path))
}

fn describe(kind: FileType, path: &Path) -> Entry {
    if kind.is_symlink() {
        fs::read_link(path).map_or(Entry::Other, Entry::Link)
    } else if kind.is_dir() {
        Entry::Directory
    } else {
        Entry::Other
    }
}

/// The entries of `directory`, in name order.
fn children(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut children: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    children.sort();
    children
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use super::{Entry, Node, Rules};

    fn uniform<T: Copy>(nodes: &[Node<T>], under: &Path) -> Vec<(PathBuf, T)> {
        nodes
            .iter()
            .filter_map(|node| match node {
                Node::Uniform { path, value, .. } if path.starts_with(under) => {
                    Some((path.strip_prefix(under).unwrap().to_owned(), *value))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_deepest_rule_decides_and_the_default_covers_the_rest() {
        let mut rules = Rules::new(0);
        rules.set("/home/ada", 1);
        rules.set("/home/ada/.ssh", 2);

        assert_eq!(rules.get(Path::new("/etc")), 0);
        assert_eq!(rules.get(Path::new("/home/ada/Documents")), 1);
        assert_eq!(rules.get(Path::new("/home/ada/.ssh/id_ed25519")), 2);
        assert_eq!(rules.get(Path::new("/home/ada/.sshd")), 1);
    }

    #[test]
    fn a_rule_can_give_what_is_under_it_something_else() {
        let mut rules = Rules::inheriting('a', |value| if value == 'e' { 'o' } else { value });
        rules.set("/tmp", 'e');

        assert_eq!(rules.get(Path::new("/tmp")), 'e');
        assert_eq!(rules.get(Path::new("/tmp/x")), 'o');
    }

    #[test]
    fn the_walk_goes_into_directories_only_where_decisions_change() {
        let root = tempfile::tempdir().unwrap();
        // The walk doesn't follow links, such as macOS's `/var`.
        let home = fs::canonicalize(root.path()).unwrap().join("home");
        for directory in ["Documents", "Taxes", ".ssh"] {
            fs::create_dir_all(home.join(directory)).unwrap();
        }
        fs::write(home.join("Taxes/2026.pdf"), "").unwrap();
        fs::write(home.join("notes.txt"), "").unwrap();
        symlink("Taxes", home.join("link")).unwrap();
        let mut rules = Rules::new(false);
        rules.set(&home, true);
        rules.set(home.join(".ssh"), false);

        let mut nodes = Vec::new();
        rules.walk(|node| nodes.push(node));

        assert!(nodes.contains(&Node::Mixed { path: home.clone() }));
        assert_eq!(
            uniform(&nodes, &home),
            [
                (PathBuf::from(".ssh"), false),
                (PathBuf::from("Documents"), true),
                (PathBuf::from("Taxes"), true),
                (PathBuf::from("link"), true),
                (PathBuf::from("notes.txt"), true),
            ]
        );
        let link = nodes.iter().find_map(|node| match node {
            Node::Uniform { path, kind, .. } if path.ends_with("link") => kind.clone(),
            _ => None,
        });
        assert_eq!(link, Some(Entry::Link(PathBuf::from("Taxes"))));
    }

    #[test]
    fn a_subtree_decided_alike_is_reported_once() {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        fs::create_dir_all(root.join("a/b/c")).unwrap();
        let mut rules = Rules::new(false);
        rules.set(root.join("a"), true);
        rules.set(root.join("a/b"), true);

        let mut nodes = Vec::new();
        rules.walk(|node| nodes.push(node));

        assert_eq!(uniform(&nodes, &root), [(PathBuf::from("a"), true)]);
    }

    #[test]
    fn a_walk_from_a_directory_stays_in_it_and_cleared_rules_under_it_are_gone() {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::create_dir_all(root.join("c")).unwrap();
        let mut rules = Rules::new(false);
        rules.set(root.join("a"), true);
        rules.set(root.join("a/b"), false);
        rules.set(root.join("c"), true);

        let mut nodes = Vec::new();
        rules.walk_from(&root.join("a"), |node| nodes.push(node));
        let mut cleared = rules.clone();
        cleared.clear_under(&root.join("a"));

        assert_eq!(
            uniform(&nodes, &root),
            [(PathBuf::from("a/b"), false)],
            "{nodes:?}"
        );
        assert!(cleared.get(&root.join("a/b")));
        assert!(cleared.get(&root.join("c")));
    }
}
