//! Ctrl+V (⌘V on macOS) in a composer, caught before its text field sees it: copied files
//! and pictures become Attachments, and text pastes as it always did
//! (ADR 0035).
//!
//! GPUI reads the clipboard's text or picture at once. A picture is kept as
//! a file and attached. Text pastes at once unless it could be the paths a
//! file manager copied: then the clipboard is asked for its files off the
//! UI thread, and the paste either attaches them or goes on to the text
//! field after all, so the field still does its own pasting.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{App, ClipboardEntry, ClipboardItem, Entity, Focusable as _, Image, Task, Window};
use gpui_component::input::{Paste, TextareaState};

use crate::clipboard;
use crate::model::attachments::may_hold_files;

/// What a paste attaches: the files, or why a picture couldn't be kept.
pub(crate) type Pasted = Result<Vec<PathBuf>, String>;

/// Hands a paste to the composer as soon as it starts: what it attaches
/// once read, `None` when it attaches nothing. Send waits for it.
type Attach = Rc<dyn Fn(Task<Option<Pasted>>, &mut App)>;

/// Takes one text field's `Paste` first; see the module.
#[derive(Clone)]
pub(crate) struct PasteCatcher {
    input: Entity<TextareaState>,
    attach: Attach,
    /// Lets the next `Paste` by: the one sent on to the text field once the
    /// clipboard turned out to hold no files.
    passing: Rc<Cell<bool>>,
}

impl PasteCatcher {
    /// Catches the pastes into `input`, handing what they attach to
    /// `attach`.
    pub(crate) fn new(
        input: Entity<TextareaState>,
        attach: impl Fn(Task<Option<Pasted>>, &mut App) + 'static,
    ) -> Self {
        Self {
            input,
            attach: Rc::new(attach),
            passing: Rc::new(Cell::new(false)),
        }
    }

    /// Takes `Paste` in the capture phase, ahead of the text field, unless
    /// it is text for the field to paste.
    pub(crate) fn catch(&self, window: &mut Window, cx: &mut App) {
        if self.passing.replace(false) {
            return;
        }
        let read = cx.read_from_clipboard();
        if let Some(paths) = read.as_ref().and_then(copied_paths) {
            cx.stop_propagation();
            (self.attach)(Task::ready(Some(Ok(paths))), cx);
            return;
        }
        let text = read.as_ref().and_then(ClipboardItem::text);
        if let Some(image) = read.as_ref().and_then(picture).filter(|_| text.is_none()) {
            cx.stop_propagation();
            self.attach_picture(image, cx);
            return;
        }
        if !may_hold_files(text.as_deref()) {
            return;
        }
        let Some(files) = clipboard::copied_files(cx) else {
            return;
        };
        cx.stop_propagation();
        let this = self.clone();
        let has_text = text.is_some();
        let read = window.spawn(cx, async move |cx| {
            let files = files.await;
            if files.is_none() && has_text {
                let _closed = cx.update(|window, cx| this.paste_text(window, cx));
            }
            files.map(Ok)
        });
        (self.attach)(read, cx);
    }

    /// Keeps `image` as a file, then attaches it.
    fn attach_picture(&self, image: Image, cx: &mut App) {
        let kept = clipboard::keep_picture(image, cx);
        let kept = cx.spawn(async move |_| Some(kept.await.map(|path| vec![path])));
        (self.attach)(kept, cx);
    }

    /// Sends the paste on to the text field, if the user is still in it.
    fn paste_text(&self, window: &mut Window, cx: &mut App) {
        let focus = self.input.read(cx).focus_handle(cx);
        if focus.is_focused(window) {
            self.passing.set(true);
            focus.dispatch_action(&Paste, window, cx);
            self.passing.set(false);
        }
    }
}

/// The files GPUI read off the clipboard itself, where its platform reads
/// them.
fn copied_paths(item: &ClipboardItem) -> Option<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = item
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    (!paths.is_empty()).then_some(paths)
}

/// The picture on the clipboard, if GPUI read one.
fn picture(item: &ClipboardItem) -> Option<Image> {
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(image.clone()),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
