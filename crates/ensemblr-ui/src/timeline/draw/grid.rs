//! The order a turn's file grid shows its tiles in, and how many make its
//! first row: what shows while the grid is folded.
//!
//! The grid is three runs, each wrapping into rows: the pictures, then the
//! other files, then the files found missing, which never take a place in
//! the first row while any other file is there. In each run the files the
//! turn changed come before those it created, documents before other files,
//! and the newest first.

use std::path::Path;

use super::READING_WIDTH;
use super::tiles::{CARD_WIDTH, DOCUMENT_WIDTH, GAP, is_picture, tile_size};
use crate::timeline::model::{FileLines, FileTile, TileChange, TileKind};

/// The extensions of the files a user is likely to open and read.
const DOCUMENTS: [&str; 19] = [
    "pdf", "doc", "docx", "odt", "rtf", "pages", "txt", "md", "markdown", "html", "htm", "ppt",
    "pptx", "key", "odp", "xls", "xlsx", "ods", "csv",
];

/// A turn's files in the grid's order, as its three runs.
#[derive(Debug)]
pub(super) struct Grid<'a> {
    /// The pictures that are there.
    pub pictures: Vec<&'a FileTile>,
    /// The other files that are there.
    pub others: Vec<&'a FileTile>,
    /// The files found missing, pictures first.
    pub missing: Vec<&'a FileTile>,
    /// A picture tile's size: every picture tile is as big.
    pub picture_size: (f32, f32),
}

impl<'a> Grid<'a> {
    /// `tiles`, oldest first, in the grid's order.
    pub(super) fn of(tiles: &'a [FileTile]) -> Self {
        let pictures_made = tiles.iter().filter(|tile| is_picture(tile)).count();
        // Newest first, then each run sorted stably by what comes first.
        let newest: Vec<&FileTile> = tiles.iter().rev().collect();
        let run = |missing: bool, picture: Option<bool>| {
            let mut run: Vec<&FileTile> = newest
                .iter()
                .copied()
                .filter(|tile| tile.missing == missing)
                .filter(|tile| picture.is_none_or(|picture| is_picture(tile) == picture))
                .collect();
            run.sort_by_key(|tile| {
                (
                    !is_picture(tile),
                    tile.change != TileChange::Changed,
                    !is_document(&tile.path),
                )
            });
            run
        };
        Self {
            pictures: run(false, Some(true)),
            others: run(false, Some(false)),
            missing: run(true, None),
            picture_size: tile_size(pictures_made),
        }
    }

    /// The three runs, in order.
    pub(super) fn runs(&self) -> [&[&'a FileTile]; 3] {
        [&self.pictures, &self.others, &self.missing]
    }

    /// How many tiles make the grid's first row in a column `width` px
    /// wide: as many of the files that are there, in order, as fit side by
    /// side, at least one. Missing files take it only when no other file
    /// is there.
    pub(super) fn first_row(&self, width: f32) -> usize {
        let there: Vec<&&FileTile> = self.pictures.iter().chain(&self.others).collect();
        let candidates = if there.is_empty() {
            self.missing.iter().collect()
        } else {
            there
        };
        let mut used = 0.;
        let mut fit = 0;
        for tile in candidates {
            let next = used + self.width_of(tile) + if fit == 0 { 0. } else { GAP };
            if next > width && fit > 0 {
                break;
            }
            used = next;
            fit += 1;
        }
        fit
    }

    /// Whether the grid folds in a column `width` px wide: it has more
    /// tiles than its first row.
    pub(super) fn folds(&self, width: f32) -> bool {
        self.len() > self.first_row(width)
    }

    /// How many tiles it has.
    pub(super) fn len(&self) -> usize {
        self.runs().iter().map(|run| run.len()).sum()
    }

    /// The first `count` tiles, in order.
    pub(super) fn first(&self, count: usize) -> impl Iterator<Item = &&'a FileTile> {
        self.runs().into_iter().flatten().take(count)
    }

    /// How wide `tile` draws.
    pub(super) fn width_of(&self, tile: &FileTile) -> f32 {
        match &tile.kind {
            TileKind::Picture(_) => self.picture_size.0,
            TileKind::File {
                lines: Some(FileLines::Markdown { .. }),
                ..
            } => DOCUMENT_WIDTH,
            TileKind::File { .. } => CARD_WIDTH,
        }
    }
}

/// Which of `tiles` a folded grid can show, as indices into `tiles`: its
/// first row in the widest column. A narrower column shows fewer of them,
/// and a tile that grows or turns out missing only ever makes room for one
/// further on, so an app can read just these files while the grid is
/// folded and the rest once the user shows them all.
#[must_use]
pub fn folded_row(tiles: &[FileTile]) -> Vec<usize> {
    let grid = Grid::of(tiles);
    grid.first(grid.first_row(READING_WIDTH))
        .filter_map(|shown| tiles.iter().position(|tile| std::ptr::eq(tile, *shown)))
        .collect()
}

/// Whether `path` is a document a user would open to read.
fn is_document(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            DOCUMENTS
                .iter()
                .any(|document| document.eq_ignore_ascii_case(extension))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::draw::tiles::TILE;

    fn tile(name: &str) -> FileTile {
        let picture = Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        FileTile {
            path: format!("/home/ada/{name}").into(),
            name: name.to_owned().into(),
            detail: "Created".into(),
            kind: if picture {
                TileKind::Picture(None)
            } else {
                TileKind::File {
                    icon: crate::file_icon::file(name),
                    lines: None,
                }
            },
            openable: true,
            faded: false,
            tooltip: name.to_owned().into(),
            marker: None,
            change: TileChange::Created,
            missing: false,
        }
    }

    fn changed(name: &str) -> FileTile {
        FileTile {
            change: TileChange::Changed,
            ..tile(name)
        }
    }

    fn missing(name: &str) -> FileTile {
        FileTile {
            missing: true,
            faded: true,
            openable: false,
            ..tile(name)
        }
    }

    fn names(run: &[&FileTile]) -> Vec<String> {
        run.iter().map(|tile| tile.name.to_string()).collect()
    }

    /// `count` pictures, `a-0.png` the oldest.
    fn pictures(count: usize) -> Vec<FileTile> {
        (0..count).map(|n| tile(&format!("a-{n}.png"))).collect()
    }

    #[test]
    fn pictures_come_first_changed_before_created_and_newest_first() {
        let tiles = [
            tile("old.png"),
            tile("notes.json"),
            changed("logo.png"),
            tile("new.png"),
        ];
        let grid = Grid::of(&tiles);
        assert_eq!(names(&grid.pictures), ["logo.png", "new.png", "old.png"]);
        assert_eq!(names(&grid.others), ["notes.json"]);
    }

    #[test]
    fn documents_come_before_other_files() {
        let tiles = [
            tile("report.pdf"),
            tile("script.py"),
            tile("totals.CSV"),
            tile("data.json"),
            changed("budget.xlsx"),
        ];
        let grid = Grid::of(&tiles);
        assert_eq!(
            names(&grid.others),
            [
                "budget.xlsx",
                "totals.CSV",
                "report.pdf",
                "data.json",
                "script.py"
            ]
        );
    }

    #[test]
    fn missing_files_go_last_and_never_take_the_first_row() {
        let tiles = [
            tile("old.png"),
            missing("gone.png"),
            changed("notes.md"),
            missing("moved.pdf"),
            tile("new.png"),
        ];
        let grid = Grid::of(&tiles);
        assert_eq!(names(&grid.pictures), ["new.png", "old.png"]);
        assert_eq!(names(&grid.others), ["notes.md"]);
        assert_eq!(names(&grid.missing), ["gone.png", "moved.pdf"]);
        let order: Vec<String> = grid
            .first(grid.len())
            .map(|tile| tile.name.to_string())
            .collect();
        assert_eq!(order.last().map(String::as_str), Some("moved.pdf"));
        // Even when the only file there is one that isn't a picture.
        let tiles = [missing("gone.png"), missing("lost.png"), tile("notes.md")];
        let grid = Grid::of(&tiles);
        let first = grid.first_row(READING_WIDTH);
        assert!(grid.first(grid.len()).take(first).all(|tile| !tile.missing));
        // A turn whose files are all missing still shows a first row.
        let tiles = [missing("gone.png"), missing("lost.png")];
        assert_eq!(Grid::of(&tiles).first_row(READING_WIDTH), 2);
    }

    #[test]
    fn the_first_row_holds_as_many_tiles_as_fit_the_column() {
        let twelve = pictures(12);
        let grid = Grid::of(&twelve);
        // The column is 720 at most, its widest at 1280 and at 2560 alike.
        assert_eq!(grid.first_row(READING_WIDTH), 3);
        // Three tiles and their gaps need 712; a column narrower holds two.
        assert_eq!(grid.first_row(3. * TILE.0 + 2. * GAP), 3);
        assert_eq!(grid.first_row(3. * TILE.0 + 2. * GAP - 1.), 2);
        assert_eq!(grid.first_row(480.), 2);
        // However narrow the column, one tile shows.
        assert_eq!(grid.first_row(200.), 1);
        // Two or four pictures draw wider, two to a row.
        assert_eq!(Grid::of(&pictures(4)).first_row(READING_WIDTH), 2);
        // Files that aren't pictures are cards, two to a row.
        let cards: Vec<FileTile> = (0..5).map(|n| tile(&format!("f-{n}.csv"))).collect();
        assert_eq!(Grid::of(&cards).first_row(READING_WIDTH), 2);
    }

    #[test]
    fn a_grid_folds_only_when_its_files_outrun_its_first_row() {
        let three = pictures(3);
        let grid = Grid::of(&three);
        assert!(!grid.folds(READING_WIDTH));
        assert!(grid.folds(480.));
        assert!(Grid::of(&pictures(12)).folds(READING_WIDTH));
        assert!(!Grid::of(&pictures(2)).folds(READING_WIDTH));
        // A picture and a file fit side by side, so nothing folds.
        let tiles = [tile("chart.png"), tile("totals.csv")];
        assert!(!Grid::of(&tiles).folds(READING_WIDTH));
        // A picture and a missing file: the missing one waits for Show all.
        let tiles = [tile("chart.png"), missing("totals.csv")];
        assert!(Grid::of(&tiles).folds(READING_WIDTH));
        assert!(!Grid::of(&[]).folds(READING_WIDTH));
    }

    #[test]
    fn a_folded_grid_shows_only_its_widest_first_row() {
        // Twelve pictures, oldest first: the three newest can show.
        assert_eq!(folded_row(&pictures(12)), [11, 10, 9]);
        // A changed picture leads; a missing one waits for Show all.
        let tiles = [
            tile("old.png"),
            missing("gone.png"),
            changed("logo.png"),
            tile("notes.json"),
        ];
        assert_eq!(folded_row(&tiles), [2, 0]);
        // With only missing files, the newest of them show.
        assert_eq!(folded_row(&[missing("a.csv"), missing("b.csv")]), [1, 0]);
        assert_eq!(folded_row(&[]), Vec::<usize>::new());
    }
}
