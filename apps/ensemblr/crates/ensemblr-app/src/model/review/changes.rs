//! The Changes tab's rows (plan §1.3): a source's files flat or by folder,
//! conflicted ones in their own group at the top, each with its status and
//! whether its Viewed mark holds. Folders are compact, as a file manager's
//! breadcrumb: a folder whose only child is a folder shares its row.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::ChangeList;
use ensemblr_core::RepoPath;
use ensemblr_core::review::{ChangeStatus, ChangedFile, Lines};

/// How the files are laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Grouping {
    /// One row a file, by path.
    #[default]
    Flat,
    /// Under their folders.
    Folders,
}

/// A group of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// Files a stopped merge, rebase or cherry-pick left unmerged.
    Conflicts,
    /// Every other changed file.
    Changes,
}

/// One row of the Changes list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChangeRow {
    /// A group's heading, when there are conflicts.
    Heading {
        /// Which.
        group: Group,
        /// Its files.
        count: u32,
    },
    /// A folder, in the folder layout.
    Folder {
        /// Its path; a compact row's is the deepest folder's.
        path: RepoPath,
        /// What the row says: the folders it stands for, joined by `/`.
        label: String,
        /// How deep it sits.
        depth: u16,
        /// Its rows are hidden.
        collapsed: bool,
    },
    /// A file.
    File {
        /// Its index in the list's files.
        index: usize,
        /// How deep it sits.
        depth: u16,
        /// Its Viewed mark holds.
        viewed: bool,
    },
}

/// `list`'s rows laid out by `grouping`, with `collapsed` folders closed.
pub(crate) fn rows(
    list: &ChangeList,
    grouping: Grouping,
    collapsed: &BTreeSet<RepoPath>,
) -> Vec<ChangeRow> {
    let viewed: BTreeSet<&RepoPath> = list.viewed.iter().collect();
    let file = |index: usize, depth: u16| ChangeRow::File {
        index,
        depth,
        viewed: list
            .files
            .get(index)
            .is_some_and(|file| viewed.contains(&file.path)),
    };
    let (conflicts, changes): (Vec<usize>, Vec<usize>) = (0..list.files.len()).partition(|index| {
        list.files
            .get(*index)
            .is_some_and(|file| file.status == ChangeStatus::Conflicted)
    });
    let mut rows = Vec::new();
    if !conflicts.is_empty() {
        rows.push(heading(Group::Conflicts, &conflicts));
        rows.extend(conflicts.iter().map(|index| file(*index, 0)));
        if !changes.is_empty() {
            rows.push(heading(Group::Changes, &changes));
        }
    }
    match grouping {
        Grouping::Flat => rows.extend(changes.iter().map(|index| file(*index, 0))),
        Grouping::Folders => {
            let tree = Tree::of(&list.files, &changes);
            tree.flatten(None, 0, collapsed, &mut |row| match row {
                Flat::Folder(path, label, depth, closed) => rows.push(ChangeRow::Folder {
                    path,
                    label,
                    depth,
                    collapsed: closed,
                }),
                Flat::File(index, depth) => rows.push(file(index, depth)),
            });
        }
    }
    rows
}

fn heading(group: Group, files: &[usize]) -> ChangeRow {
    ChangeRow::Heading {
        group,
        count: u32::try_from(files.len()).unwrap_or(u32::MAX),
    }
}

/// How many of `list`'s files are viewed, of how many.
pub(crate) fn viewed(list: &ChangeList) -> (u32, u32) {
    let viewed: BTreeSet<&RepoPath> = list.viewed.iter().collect();
    let count = |files: usize| u32::try_from(files).unwrap_or(u32::MAX);
    let seen = list
        .files
        .iter()
        .filter(|file| viewed.contains(&file.path))
        .count();
    (count(seen), count(list.files.len()))
}

/// A file's `+a −r`, each side only when it isn't zero (DL §2.4); none for
/// a binary file or one too big to count.
pub(crate) const fn stats(file: &ChangedFile) -> Option<Lines> {
    match file.lines {
        Some(lines) if lines.added > 0 || lines.removed > 0 => Some(lines),
        _ => None,
    }
}

/// A directory of the folder layout.
#[derive(Default)]
struct Tree {
    folders: BTreeMap<String, Self>,
    files: Vec<usize>,
}

/// One flattened line of a [`Tree`].
enum Flat {
    Folder(RepoPath, String, u16, bool),
    File(usize, u16),
}

impl Tree {
    /// The folders `indices` of `files` sit in.
    fn of(files: &[ChangedFile], indices: &[usize]) -> Self {
        let mut root = Self::default();
        for &index in indices {
            let Some(file) = files.get(index) else {
                continue;
            };
            let path = file.path.as_str();
            let mut node = &mut root;
            if let Some((folders, _)) = path.rsplit_once('/') {
                for folder in folders.split('/') {
                    node = node.folders.entry(folder.to_owned()).or_default();
                }
            }
            node.files.push(index);
        }
        root
    }

    /// Calls `out` for each folder, then each file, depth first; folders
    /// with one folder and no files fold into their child's row.
    fn flatten(
        &self,
        parent: Option<&RepoPath>,
        depth: u16,
        collapsed: &BTreeSet<RepoPath>,
        out: &mut impl FnMut(Flat),
    ) {
        for (name, folder) in &self.folders {
            let (mut label, mut node) = (name.clone(), folder);
            let mut path = join(parent, name);
            while node.files.is_empty() && node.folders.len() == 1 {
                let Some((child, inner)) = node.folders.iter().next() else {
                    break;
                };
                label = format!("{label}/{child}");
                path = join(path.as_ref(), child);
                node = inner;
            }
            let Some(path) = path else { continue };
            let closed = collapsed.contains(&path);
            out(Flat::Folder(path.clone(), label, depth, closed));
            if !closed {
                node.flatten(Some(&path), depth + 1, collapsed, out);
            }
        }
        for &index in &self.files {
            out(Flat::File(index, depth));
        }
    }
}

/// `name` under `parent`.
fn join(parent: Option<&RepoPath>, name: &str) -> Option<RepoPath> {
    match parent {
        Some(parent) => parent.join(name).ok(),
        None => RepoPath::parse(name).ok(),
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing {
    use ensemblr_client::{ChangeList, ChangeTotals};
    use ensemblr_core::RepoPath;
    use ensemblr_core::review::{ChangeStatus, ChangedFile, ContentHash, DiffSource, Lines};

    /// A file at `path`, changed as `status`, `added` and `removed` lines.
    pub(crate) fn file(path: &str, status: ChangeStatus, added: u32, removed: u32) -> ChangedFile {
        let seed = u8::try_from(path.len() % 250).unwrap_or(0);
        ChangedFile {
            path: RepoPath::parse(path).unwrap_or_else(|_| panic!("{path} is a path")),
            status,
            lines: Some(Lines { added, removed }),
            binary: false,
            old: Some(ContentHash::from_bytes([seed; 20])),
            new: Some(ContentHash::from_bytes([seed.wrapping_add(1); 20])),
        }
    }

    /// A list of `files`, `viewed` of them viewed.
    pub(crate) fn list(files: Vec<ChangedFile>, viewed: &[&str]) -> ChangeList {
        let added = files
            .iter()
            .filter_map(|file| file.lines)
            .map(|lines| u64::from(lines.added))
            .sum();
        let removed = files
            .iter()
            .filter_map(|file| file.lines)
            .map(|lines| u64::from(lines.removed))
            .sum();
        ChangeList {
            source: DiffSource::AllChanges,
            base: None,
            totals: ChangeTotals {
                files: u32::try_from(files.len()).unwrap_or(0),
                added,
                removed,
                ahead: 2,
                behind: 0,
            },
            files,
            viewed: viewed
                .iter()
                .filter_map(|path| RepoPath::parse(path).ok())
                .collect(),
            operation: None,
            degraded: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ensemblr_core::RepoPath;
    use ensemblr_core::review::{ChangeStatus, Lines};

    use super::testing::{file, list};
    use super::{ChangeRow, Group, Grouping, rows, stats, viewed};

    fn sample() -> ensemblr_client::ChangeList {
        list(
            vec![
                file("src/merge.rs", ChangeStatus::Conflicted, 4, 4),
                file("README.md", ChangeStatus::Modified, 3, 0),
                file("src/ui/review/rows.rs", ChangeStatus::Added, 120, 0),
                file("src/ui/review/view.rs", ChangeStatus::Modified, 8, 2),
                file("src/lib.rs", ChangeStatus::Deleted, 0, 40),
            ],
            &["README.md"],
        )
    }

    #[test]
    fn conflicts_come_first_in_a_group_of_their_own() {
        let rows = rows(&sample(), Grouping::Flat, &BTreeSet::new());
        assert_eq!(
            rows[0],
            ChangeRow::Heading {
                group: Group::Conflicts,
                count: 1
            }
        );
        assert!(matches!(rows[1], ChangeRow::File { index: 0, .. }));
        assert_eq!(
            rows[2],
            ChangeRow::Heading {
                group: Group::Changes,
                count: 4
            }
        );
        assert_eq!(rows.len(), 7);
        assert!(matches!(
            rows[3],
            ChangeRow::File {
                index: 1,
                viewed: true,
                ..
            }
        ));
    }

    #[test]
    fn without_conflicts_there_are_no_headings() {
        let mut quiet = sample();
        quiet.files.remove(0);
        let rows = rows(&quiet, Grouping::Flat, &BTreeSet::new());
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| matches!(row, ChangeRow::File { .. })));
    }

    #[test]
    fn folders_are_compact_and_close() {
        let mut quiet = sample();
        quiet.files.remove(0);
        let open = rows(&quiet, Grouping::Folders, &BTreeSet::new());
        let labels: Vec<String> = open
            .iter()
            .map(|row| match row {
                ChangeRow::Folder { label, depth, .. } => format!("{depth}:{label}/"),
                ChangeRow::File { index, depth, .. } => {
                    format!("{depth}:{}", quiet.files[*index].path)
                }
                ChangeRow::Heading { .. } => "heading".to_owned(),
            })
            .collect();
        assert_eq!(
            labels,
            [
                "0:src/",
                "1:ui/review/",
                "2:src/ui/review/rows.rs",
                "2:src/ui/review/view.rs",
                "1:src/lib.rs",
                "0:README.md",
            ]
        );
        let closed: BTreeSet<RepoPath> = [RepoPath::parse("src/ui/review").unwrap()].into();
        assert_eq!(rows(&quiet, Grouping::Folders, &closed).len(), 4);
    }

    #[test]
    fn viewed_counts_marks_that_still_hold() {
        assert_eq!(viewed(&sample()), (1, 5));
    }

    #[test]
    fn a_row_shows_only_the_sides_that_changed() {
        let mut binary = file("logo.png", ChangeStatus::Modified, 0, 0);
        assert_eq!(stats(&binary), None);
        binary.lines = None;
        assert_eq!(stats(&binary), None);
        let added = file("a.rs", ChangeStatus::Added, 3, 0);
        assert_eq!(
            stats(&added),
            Some(Lines {
                added: 3,
                removed: 0
            })
        );
    }
}
