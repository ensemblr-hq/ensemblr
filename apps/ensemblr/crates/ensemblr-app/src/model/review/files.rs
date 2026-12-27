//! All files' tree (plan §1.2): the folders the user opened, each listed a
//! page at a time as the daemon serves them, flattened into rows. Ignored
//! entries are dimmed; a folder's unlisted rest is one "N more" row; a
//! large folder (`node_modules`, or past 2,000 entries) doesn't open by
//! itself.

use std::collections::{BTreeSet, HashMap};

use ensemblr_client::{DirEntry, DirEntryKind, DirListing};
use ensemblr_core::RepoPath;

/// How many entries a page asks for (the daemon's most).
pub(crate) const PAGE: u32 = 500;

/// What one folder holds, as far as it has been listed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Listing {
    entries: Vec<DirEntry>,
    more: u32,
    /// How many first pages it took in: a later page asked before the
    /// last one belongs to a listing since replaced.
    generation: u32,
}

/// One row of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileRow {
    /// A file or a folder.
    Entry {
        /// The entry.
        entry: DirEntry,
        /// How deep it sits: 0 at the root.
        depth: u16,
        /// A folder that is open.
        open: bool,
    },
    /// A folder's next page, not listed yet.
    More {
        /// The folder; `None` for the root.
        dir: Option<RepoPath>,
        /// How many entries follow.
        count: u32,
        /// How deep its entries sit.
        depth: u16,
    },
    /// A folder whose first page is on its way.
    Loading {
        /// How deep its entries sit.
        depth: u16,
    },
    /// An open folder that holds nothing, where its `Loading` row was.
    Empty {
        /// How deep its entries would sit.
        depth: u16,
    },
}

/// The tree: what is listed and what is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FileTree {
    listings: HashMap<Option<RepoPath>, Listing>,
    open: BTreeSet<RepoPath>,
}

impl FileTree {
    /// Takes in a page the daemon listed: the first replaces what the
    /// folder held, a later one follows it. A later page asked twice, or
    /// before a relist, starts elsewhere than the folder ends: it is dropped,
    /// as one [`Self::follows`] refuses is before it comes here.
    pub(crate) fn receive(&mut self, page: DirListing, offset: u32) {
        let listing = self.listings.entry(page.dir).or_default();
        if offset == 0 {
            listing.entries.clear();
            listing.generation = listing.generation.wrapping_add(1);
        } else if usize::try_from(offset) != Ok(listing.entries.len()) {
            return;
        }
        listing.entries.extend(page.entries);
        listing.more = page.more;
    }

    /// Which listing of `dir` shows, noted as a page is asked for.
    pub(crate) fn generation(&self, dir: Option<&RepoPath>) -> u32 {
        self.listings
            .get(&dir.cloned())
            .map_or(0, |listing| listing.generation)
    }

    /// Whether a page of `dir` at `offset`, asked while `asked` was its
    /// [`Self::generation`], still follows what shows: a first page always
    /// does; a later one not once a relist replaced the listing it follows.
    pub(crate) fn follows(&self, dir: Option<&RepoPath>, offset: u32, asked: u32) -> bool {
        offset == 0 || self.generation(dir) == asked
    }

    /// How many entries of `dir` are listed: the next page's offset.
    pub(crate) fn listed(&self, dir: Option<&RepoPath>) -> u32 {
        self.listings.get(&dir.cloned()).map_or(0, |listing| {
            u32::try_from(listing.entries.len()).unwrap_or(u32::MAX)
        })
    }

    /// Opens `dir` or closes it; whether it is open now.
    pub(crate) fn toggle(&mut self, dir: &RepoPath) -> bool {
        if self.open.remove(dir) {
            false
        } else {
            self.open.insert(dir.clone());
            true
        }
    }

    /// The open folders, for listing them again.
    pub(crate) fn open_dirs(&self) -> impl Iterator<Item = &RepoPath> {
        self.open.iter()
    }

    /// The rows, depth first from the root.
    pub(crate) fn rows(&self) -> Vec<FileRow> {
        let mut rows = Vec::new();
        self.walk(None, 0, &mut rows);
        rows
    }

    /// Pushes `dir`'s rows, `depth` deep, and those of its open folders
    /// onto `rows`. An empty root pushes none: the tab says that itself.
    fn walk(&self, dir: Option<&RepoPath>, depth: u16, rows: &mut Vec<FileRow>) {
        let Some(listing) = self.listings.get(&dir.cloned()) else {
            rows.push(FileRow::Loading { depth });
            return;
        };
        if dir.is_some() && listing.entries.is_empty() && listing.more == 0 {
            rows.push(FileRow::Empty { depth });
        }
        for entry in &listing.entries {
            let open = entry.kind == DirEntryKind::Directory && self.open.contains(&entry.path);
            rows.push(FileRow::Entry {
                entry: entry.clone(),
                depth,
                open,
            });
            if open {
                self.walk(Some(&entry.path), depth + 1, rows);
            }
        }
        if listing.more > 0 {
            rows.push(FileRow::More {
                dir: dir.cloned(),
                count: listing.more,
                depth,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{DirEntry, DirEntryKind, DirListing};
    use ensemblr_core::RepoPath;

    use super::{FileRow, FileTree};

    fn entry(path: &str, kind: DirEntryKind, ignored: bool) -> DirEntry {
        DirEntry {
            path: RepoPath::parse(path).unwrap(),
            kind,
            ignored,
            large: path.ends_with("node_modules"),
        }
    }

    fn root() -> DirListing {
        DirListing {
            dir: None,
            entries: vec![
                entry("node_modules", DirEntryKind::Directory, true),
                entry("src", DirEntryKind::Directory, false),
                entry("README.md", DirEntryKind::File, false),
            ],
            more: 0,
        }
    }

    #[test]
    fn an_open_folder_lists_under_it_and_its_rest_is_one_row() {
        let mut tree = FileTree::default();
        assert_eq!(tree.rows(), [FileRow::Loading { depth: 0 }]);
        tree.receive(root(), 0);
        let src = RepoPath::parse("src").unwrap();
        assert!(tree.toggle(&src));
        // Opened, not listed yet.
        assert!(matches!(tree.rows()[2], FileRow::Loading { depth: 1 }));
        tree.receive(
            DirListing {
                dir: Some(src.clone()),
                entries: vec![entry("src/main.rs", DirEntryKind::File, false)],
                more: 700,
            },
            0,
        );
        let rows = tree.rows();
        assert_eq!(rows.len(), 5);
        assert!(matches!(&rows[2], FileRow::Entry { depth: 1, .. }));
        assert!(matches!(
            &rows[3],
            FileRow::More {
                count: 700,
                depth: 1,
                ..
            }
        ));
        assert_eq!(tree.listed(Some(&src)), 1);
        assert!(!tree.toggle(&src));
        assert_eq!(tree.rows().len(), 3);
    }

    #[test]
    fn an_empty_open_folder_says_so_where_its_listing_was() {
        let mut tree = FileTree::default();
        tree.receive(root(), 0);
        let src = RepoPath::parse("src").unwrap();
        tree.toggle(&src);
        let listing = tree.rows();
        assert_eq!(listing[2], FileRow::Loading { depth: 1 });
        tree.receive(
            DirListing {
                dir: Some(src),
                entries: Vec::new(),
                more: 0,
            },
            0,
        );
        let rows = tree.rows();
        assert_eq!(rows.len(), listing.len(), "nothing below it moves");
        assert_eq!(rows[2], FileRow::Empty { depth: 1 });
    }

    #[test]
    fn an_empty_root_has_no_row() {
        let mut tree = FileTree::default();
        tree.receive(
            DirListing {
                dir: None,
                entries: Vec::new(),
                more: 0,
            },
            0,
        );
        assert_eq!(tree.rows(), []);
    }

    #[test]
    fn a_later_page_follows_the_first() {
        let mut tree = FileTree::default();
        let mut first = root();
        first.more = 1;
        tree.receive(first, 0);
        tree.receive(
            DirListing {
                dir: None,
                entries: vec![entry("zeta.txt", DirEntryKind::File, false)],
                more: 0,
            },
            3,
        );
        assert_eq!(tree.listed(None), 4);
        assert!(
            !tree
                .rows()
                .iter()
                .any(|row| matches!(row, FileRow::More { .. }))
        );
    }

    #[test]
    fn a_page_that_doesnt_follow_what_is_listed_is_dropped() {
        let mut tree = FileTree::default();
        let mut first = root();
        first.more = 1;
        tree.receive(first, 0);
        let page = DirListing {
            dir: None,
            entries: vec![entry("zeta.txt", DirEntryKind::File, false)],
            more: 0,
        };
        tree.receive(page.clone(), 3);
        tree.receive(page, 3);
        assert_eq!(tree.listed(None), 4);
    }

    #[test]
    fn a_later_page_asked_before_a_relist_landed_is_refused() {
        let mut tree = FileTree::default();
        tree.receive(root(), 0);
        // The next page is asked for; a relist's first page lands first.
        let asked = tree.generation(None);
        tree.receive(root(), 0);
        assert!(!tree.follows(None, 3, asked), "it follows the old listing");
        assert!(tree.follows(None, 3, tree.generation(None)));
        assert!(tree.follows(None, 0, asked), "a first page always shows");
    }
}
