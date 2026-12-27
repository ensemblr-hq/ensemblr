//! ← and → in All files, as a file tree takes them: → opens a closed folder
//! and, on an open one, moves the keyboard to its first entry; ← closes an
//! open folder and, on a file or a closed folder, moves the keyboard to the
//! folder it sits in. They only move the keyboard or open and close a
//! folder: a file never opens on them.

use ensemblr_client::DirEntryKind;
use gpui::{Context, KeyDownEvent, ScrollStrategy, Window};

use super::FilesTab;
use crate::model::review::files::FileRow;

/// Which way `event` goes: `Some(true)` for a plain →, `Some(false)` for a
/// plain ←, `None` for any other key or one held with a modifier.
fn side(event: &KeyDownEvent) -> Option<bool> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    match event.keystroke.key.as_str() {
        "right" => Some(true),
        "left" => Some(false),
        _ => None,
    }
}

/// How deep `row` sits.
const fn depth(row: &FileRow) -> u16 {
    match row {
        FileRow::Entry { depth, .. }
        | FileRow::More { depth, .. }
        | FileRow::Loading { depth }
        | FileRow::Empty { depth } => *depth,
    }
}

/// The index of the folder `rows[from]` sits in: the nearest entry above it
/// one level up, `None` at the root.
fn parent(rows: &[FileRow], from: usize) -> Option<usize> {
    let up = depth(rows.get(from)?).checked_sub(1)?;
    rows.get(..from)?
        .iter()
        .rposition(|row| matches!(row, FileRow::Entry { depth, .. } if *depth == up))
}

/// The index of the first entry inside the open folder `rows[from]`: the row
/// after it, when that is an entry one level down.
fn first_child(rows: &[FileRow], from: usize) -> Option<usize> {
    let down = depth(rows.get(from)?) + 1;
    let at = from + 1;
    matches!(rows.get(at), Some(FileRow::Entry { depth, .. }) if *depth == down).then_some(at)
}

impl FilesTab {
    /// Answers ← and → while the keyboard is on a row of the list; whether
    /// the key was one of them and the keyboard was there, so it stops here.
    pub(super) fn branch(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(right) = side(event) else {
            return false;
        };
        let Some(from) = self.keys.from(&self.rows, &Self::stop, window, cx) else {
            return false;
        };
        cx.stop_propagation();
        let Some(row) = self.rows.get(from).cloned() else {
            return true;
        };
        let folder = match &row {
            FileRow::Entry { entry, open, .. } if entry.kind == DirEntryKind::Directory => {
                Some((entry, *open))
            }
            _ => None,
        };
        let target = match (folder, right) {
            (Some((_, true)), true) => first_child(&self.rows, from),
            (Some((entry, false)), true) | (Some((entry, true)), false) => {
                self.activate(entry, false, cx, window);
                None
            }
            (_, false) => parent(&self.rows, from),
            (_, true) => None,
        };
        if let Some(at) = target {
            self.go_to(at, window, cx);
        }
        true
    }

    /// Puts the keyboard on the entry at row `at`, scrolled into view.
    pub(super) fn go_to(&mut self, at: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(FileRow::Entry { entry, .. }) = self.rows.get(at) {
            let path = entry.path.clone();
            self.keys.focus(&path, window, cx);
            self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
            cx.notify();
        }
    }
}
