//! A turn's Outputs as the shared timeline's file tiles: pictures as
//! thumbnails once read, every other file as a card with its kind and
//! size, a text file's first lines folded until the user opens them, an
//! opened Markdown file formatted or as its source. An Output found gone
//! shows faded and opens nothing until it is back; one only another
//! Machine has says where it is.

use concierge_core::OutputChange;
use ensemblr_ui::file_icon::file_at;
use ensemblr_ui::timeline::{
    Changes, Entry, FileLines, FileTile, Id, Line, TileChange, TileKind, folded_row,
};
use gpui::{App, Entity};

use crate::model::previews::{Found, PreviewKind, file_line};
use crate::model::rows::{OutputFile, tally};
use crate::state::previews::{Content, Preview};
use crate::ui::parts::file_name;
use crate::ui::task_view::TaskView;
use crate::words::{tr, tr_with};

/// The Outputs of the turn whose first item is `turn`, the history's row
/// `index`; `all` when the user showed them all.
pub(super) fn outputs(
    view: &Entity<TaskView>,
    (index, turn): (usize, usize),
    (files, all): (&[OutputFile], bool),
    cx: &mut App,
) -> Line {
    // The Machine each file is only on, if any: just this row's names.
    let (previews, machines) = {
        let this = view.read(cx);
        let elsewhere = this.model.read(cx).elsewhere_files();
        let machines: Vec<Option<String>> = files
            .iter()
            .map(|file| elsewhere.get(&file.path).cloned())
            .collect();
        (this.previews.clone(), machines)
    };
    // Folded, only the first row's files are read: the rest show the last
    // preview made, if any, until the user shows them all.
    let mut tiles: Vec<FileTile> = files
        .iter()
        .zip(&machines)
        .map(|(file, machine)| {
            let preview = if all || machine.is_some() {
                None
            } else {
                previews.read(cx).peek(&file.path)
            };
            tile(file, preview.as_ref(), machine.as_deref())
        })
        .collect();
    let read: Vec<usize> = if all {
        (0..files.len()).collect()
    } else {
        folded_row(&tiles)
    };
    for index in read {
        let (Some(file), Some(machine)) = (files.get(index), machines.get(index)) else {
            continue;
        };
        // A file only another Machine has has nothing to read here.
        if machine.is_none() {
            let preview = previews.update(cx, |previews, cx| {
                previews.get(&file.path, file.revision, cx)
            });
            if let Some(slot) = tiles.get_mut(index) {
                *slot = tile(file, preview.as_ref(), None);
            }
        }
    }
    Line::new(
        Id::new(turn.to_string(), index),
        Entry::Changes(Changes::Files {
            tally: tally(files).into(),
            tiles,
            all,
        }),
    )
}

/// `file`'s tile, from its `preview` once read; `machine` when only that
/// Machine has it.
fn tile(file: &OutputFile, preview: Option<&Preview>, machine: Option<&str>) -> FileTile {
    let picture = PreviewKind::of(&file.path) == PreviewKind::Image;
    let found = if file.gone {
        Found::Missing
    } else {
        preview.map_or(Found::Pending, |preview| preview.found)
    };
    let detail = match machine {
        Some(machine) => tr_with("timeline-output-on-machine", &[("machine", machine.into())]),
        None if picture && file.gone => tr("timeline-file-missing").to_owned(),
        None if picture => verb(file.change).to_owned(),
        None => file_line(&file.path, Some(file.change), found),
    };
    let kind = if picture {
        TileKind::Picture(preview.and_then(|preview| match &preview.content {
            Content::Image(image) => Some(image.clone()),
            _ => None,
        }))
    } else {
        TileKind::File {
            icon: file_at(&file.path),
            lines: lines(file, preview, machine),
        }
    };
    let tooltip = match machine {
        Some(machine) => tr_with(
            "timeline-output-on-machine-path",
            &[
                ("machine", machine.into()),
                ("path", file.path.display().to_string().into()),
            ],
        ),
        None => file.path.display().to_string(),
    };
    FileTile {
        path: file.path.clone(),
        name: file_name(&file.path).into(),
        detail: detail.into(),
        kind,
        openable: machine.is_none() && !file.gone,
        faded: machine.is_some() || found == Found::Missing,
        change: change_of(file.change),
        missing: machine.is_none() && found == Found::Missing,
        tooltip: tooltip.into(),
        marker: match machine {
            Some(_) => Some("elsewhere-output"),
            None if file.gone => Some("gone-output"),
            None => None,
        },
    }
}

/// A text file's first lines, folded until opened. A file found gone, or
/// one only another Machine has, has none to open, whatever its last
/// preview showed; one that turned out not to be text loses them.
fn lines(file: &OutputFile, preview: Option<&Preview>, machine: Option<&str>) -> Option<FileLines> {
    if file.gone || machine.is_some() {
        return None;
    }
    let opened = match preview.map(|preview| &preview.content) {
        Some(Content::Text(lines)) => {
            FileLines::Lines(lines.iter().map(|line| line.clone().into()).collect())
        }
        Some(Content::Markdown { text, more }) => FileLines::Markdown {
            text: text.clone(),
            source: file.source,
            more: *more,
        },
        None if PreviewKind::of(&file.path) == PreviewKind::Text => FileLines::Lines(Vec::new()),
        Some(_) | None => return None,
    };
    Some(if file.open { opened } else { FileLines::Folded })
}

/// What the Task did to a file, as a tile says it.
const fn change_of(change: OutputChange) -> TileChange {
    match change {
        OutputChange::Created => TileChange::Created,
        OutputChange::Changed => TileChange::Changed,
    }
}

/// What the Task did to a file, in a word.
fn verb(change: OutputChange) -> &'static str {
    match change {
        OutputChange::Created => tr("timeline-file-created"),
        OutputChange::Changed => tr("timeline-file-changed"),
    }
}
