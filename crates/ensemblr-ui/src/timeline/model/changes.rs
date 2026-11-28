//! What a turn made or changed: files as tiles, or a diff summary.

use std::path::{Path, PathBuf};

use gpui::SharedString;

use super::Picture;

/// What a turn made or changed. One entry, two presentations.
#[derive(Debug, Clone, PartialEq)]
pub enum Changes {
    /// Files as tiles: pictures as thumbnails, the rest as file rows.
    /// More than fit one row of the grid fold to that row until the user
    /// shows them all.
    Files {
        /// What the tiles add up to: "2 files created, 1 changed".
        tally: SharedString,
        /// The files, in the order the turn made or changed them, oldest
        /// first. The grid shows them in its own order (`docs/timeline.md`).
        tiles: Vec<FileTile>,
        /// Whether the user showed them all. A turn starts folded.
        all: bool,
    },
    /// A diff summary: each file with its +/−, folded to chips at first.
    Diff {
        /// The files, biggest change first.
        files: Vec<FileDiff>,
        /// Whether the user showed the whole list.
        all: bool,
        /// Whether the Turn started from a Checkpoint and can show Restore.
        restore: bool,
    },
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
    /// Whether the turn created it or changed a file that was there.
    pub change: TileChange,
    /// Whether it is missing: deleted or moved since the turn made it.
    pub missing: bool,
    /// The tooltip: the path in full, or where it is.
    pub tooltip: SharedString,
    /// A debug selector of its own, such as `gone-output`.
    pub marker: Option<&'static str>,
}

/// What a turn did to a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TileChange {
    /// It made the file.
    #[default]
    Created,
    /// It changed a file that was there before.
    Changed,
}

/// What kind of tile a file gets.
#[derive(Debug, Clone, PartialEq)]
pub enum TileKind {
    /// A picture, with its thumbnail once read.
    Picture(Option<Picture>),
    /// Any other file: its icon, and for a text file its first lines.
    File {
        /// The file type's icon.
        icon: crate::file_icon::FileIcon,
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

impl FileDiff {
    /// Returns this file's name without its parent folders.
    #[must_use]
    pub fn name(&self) -> SharedString {
        let (_, name) = self
            .path
            .rsplit_once('/')
            .unwrap_or(("", self.path.as_ref()));
        name.to_owned().into()
    }

    /// Returns this file's parent folder with a trailing slash, if it has one.
    #[must_use]
    pub fn folder(&self) -> Option<SharedString> {
        let end = self.path.rfind('/')? + 1;
        self.path.get(..end).map(|folder| folder.to_owned().into())
    }
}

/// The two pieces of text on a changed file's chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChipLabel {
    /// The shortest folder suffix needed to distinguish the name, with a trailing slash.
    pub prefix: Option<SharedString>,
    /// The file's name.
    pub name: SharedString,
}

/// Returns one chip label for each of `files`, in their order.
#[must_use]
pub fn chip_labels(files: &[FileDiff]) -> Vec<ChipLabel> {
    let names: Vec<_> = files.iter().map(FileDiff::name).collect();
    files
        .iter()
        .zip(&names)
        .map(|(file, name)| ChipLabel {
            prefix: chip_prefix(file, name, files, &names),
            name: name.clone(),
        })
        .collect()
}

/// Returns the shortest folder suffix for `file` among `files` with the
/// same `name`, using their parallel `names`. A root file has no prefix.
/// A folder that is itself another folder's suffix uses its full path.
fn chip_prefix(
    file: &FileDiff,
    name: &SharedString,
    files: &[FileDiff],
    names: &[SharedString],
) -> Option<SharedString> {
    let mut peers = files
        .iter()
        .zip(names)
        .filter(|(other, other_name)| other.path != file.path && *other_name == name)
        .peekable();
    peers.peek()?;
    let folder = file.folder()?;
    let start = folder
        .strip_suffix('/')?
        .rmatch_indices('/')
        .map(|(at, _)| at + 1)
        .find(|&start| {
            file.path.get(start..).is_some_and(|suffix| {
                peers
                    .clone()
                    .all(|(peer, _)| !Path::new(peer.path.as_ref()).ends_with(suffix))
            })
        })
        .unwrap_or(0);
    folder.get(start..).map(|prefix| prefix.to_owned().into())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a diff for the display path `path` with no line changes.
    fn file(path: &str) -> FileDiff {
        FileDiff {
            path: path.to_owned().into(),
            added: 0,
            removed: 0,
        }
    }

    /// Returns the chip display text for each path in `paths`, in order.
    fn labels<const N: usize>(paths: [&str; N]) -> Vec<String> {
        chip_labels(&paths.map(file))
            .iter()
            .map(|label| format!("{}{}", label.prefix.as_deref().unwrap_or(""), label.name))
            .collect()
    }

    /// Sibling folders are enough to distinguish matching names.
    #[test]
    fn chips_distinguish_siblings() {
        assert_eq!(
            labels(["src/a/mod.rs", "src/b/mod.rs"]),
            ["a/mod.rs", "b/mod.rs"]
        );
    }

    /// Only the files with the shared trailing folder need a longer prefix.
    #[test]
    fn chips_add_depth_only_where_needed() {
        assert_eq!(
            labels(["a/src/mod.rs", "b/src/mod.rs", "c/tests/mod.rs"]),
            ["a/src/mod.rs", "b/src/mod.rs", "tests/mod.rs"]
        );
    }

    /// A root file keeps its bare name even when a nested file shares it.
    #[test]
    fn chips_distinguish_root_files() {
        assert_eq!(labels(["mod.rs", "src/mod.rs"]), ["mod.rs", "src/mod.rs"]);
        let root = file("mod.rs");
        assert_eq!(root.name().as_ref(), "mod.rs");
        assert_eq!(root.folder(), None);
    }

    /// Unique chip names omit their folder, which remains available for rows.
    #[test]
    fn unique_chips_have_no_prefix() {
        let nested = file("a/src/main.rs");
        assert_eq!(nested.name().as_ref(), "main.rs");
        assert_eq!(nested.folder().as_deref(), Some("a/src/"));
        let labels = chip_labels(&[nested, file("lib.rs")]);
        assert_eq!(labels[0].name.as_ref(), "main.rs");
        assert_eq!(labels[1].name.as_ref(), "lib.rs");
        assert!(labels.iter().all(|label| label.prefix.is_none()));
    }
}
