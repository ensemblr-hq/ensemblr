//! What a turn made or changed: files as tiles, or a diff summary.

use std::path::PathBuf;

use gpui::SharedString;

use super::Picture;

/// What a turn made or changed. One entry, two presentations.
#[derive(Debug, Clone, PartialEq)]
pub enum Changes {
    /// Files as tiles: pictures as thumbnails, the rest as file rows.
    Files {
        /// What the tiles add up to: "2 files created, 1 changed".
        tally: SharedString,
        /// The files.
        tiles: Vec<FileTile>,
    },
    /// A diff summary: each file with its +/−, its diff one click away.
    Diff(Vec<FileDiff>),
}

/// One file a turn made or changed, as a tile.
#[derive(Debug, Clone, PartialEq)]
pub struct FileTile {
    /// The file.
    pub path: PathBuf,
    /// Its name as the tile shows it.
    pub name: SharedString,
    /// The line under the name: "Created · CSV · 32 bytes".
    pub detail: SharedString,
    /// A picture or another file.
    pub kind: TileKind,
    /// Whether it opens on a click; a file gone or kept elsewhere doesn't.
    pub openable: bool,
    /// Whether it shows faded: gone, or only somewhere else.
    pub faded: bool,
    /// The tooltip: the path in full, or where it is.
    pub tooltip: SharedString,
    /// A debug selector of its own, such as `gone-output`.
    pub marker: Option<&'static str>,
}

/// What kind of tile a file gets.
#[derive(Debug, Clone, PartialEq)]
pub enum TileKind {
    /// A picture, with its thumbnail once read.
    Picture(Option<Picture>),
    /// Any other file: its icon, and for a text file its first lines.
    File {
        /// The icon's glyph, from the app's file kinds.
        icon: gpui::assets::IconName,
        /// Its first lines, when it is a text file.
        lines: Option<FileLines>,
    },
}

/// A text file's first lines on its tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileLines {
    /// Folded: the tile has a button that opens them.
    Folded,
    /// Its first lines, as written; empty until read.
    Lines(Vec<SharedString>),
    /// The start of a Markdown file, formatted or as its source, and
    /// whether the file goes on.
    Markdown {
        /// The start of the file.
        text: SharedString,
        /// Whether it shows as its source.
        source: bool,
        /// Whether the file goes on past it.
        more: bool,
    },
}

/// One file of a diff summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    /// The file, as the line names it.
    pub path: SharedString,
    /// Lines added.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
}

/// One line of a compact diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    /// Which side it is on.
    pub side: DiffSide,
    /// Its text.
    pub text: SharedString,
}

/// Which side of a diff a line is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffSide {
    /// Removed.
    Removed,
    /// Added.
    Added,
    /// Around the change.
    Context,
}
