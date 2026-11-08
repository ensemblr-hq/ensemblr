//! The keys the composer takes before its field does (`docs/gpui.md` §Text
//! fields): ↑ ↓ ↵ ⇥ ⎋ while a popup is open, ⇥ and ⇧⇥ to move the
//! keyboard on to the toolbar and back otherwise, ↵ or ⌘↵ as config.json's
//! send key says (the other Enter, and ⇧↵ always, break the line), ⎋ for
//! the model picker, and a paste: files and a picture become attachments,
//! text longer than [`ensemblr_core::attachment::AUTO_CONVERT_CHARS`] goes
//! to the tray while config.json says so, other text pastes as usual.

use std::path::PathBuf;

use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::followup::SendHow;
use gpui::{ClipboardEntry, Context, Focusable as _, Window};
use gpui_component::input::{Enter, Escape, IndentInline, MoveDown, MoveUp, OutdentInline, Paste};

use super::ComposerView;
use crate::model::chat::SendKey;
use crate::model::chat::composer::converts;
use crate::state::chat::composer::ComposerState;
use crate::strings::chat::composer as words;

impl ComposerView {
    /// The model picker is open: the keys are its own, and the composer's
    /// captures let them through.
    const fn picking(&self) -> bool {
        self.picker.is_some()
    }

    fn popup_open(&self, cx: &gpui::App) -> bool {
        self.state
            .read(cx)
            .popup()
            .is_some_and(crate::state::chat::composer::Popup::has_items)
    }

    pub(super) fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.step(-1, cx);
    }

    pub(super) fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.step(1, cx);
    }

    /// Moves the popup's selection, keeping it in view.
    fn step(&self, delta: isize, cx: &mut Context<'_, Self>) {
        if self.picking() || !self.popup_open(cx) {
            return;
        }
        self.state
            .update(cx, |state, cx| state.move_selection(delta, cx));
        if let Some(popup) = self.state.read(cx).popup() {
            self.popup_scroll.scroll_to_item(popup.selected);
        }
        cx.stop_propagation();
    }

    /// A plain Enter picks from the popup; otherwise the send key's Enter
    /// sends and any other falls through to the field, which breaks the
    /// line.
    pub(super) fn on_enter(
        &mut self,
        enter: &Enter,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.picking() {
            return;
        }
        if !enter.shift && !enter.secondary && self.finish_dictation(cx) {
            cx.stop_propagation();
            return;
        }
        if !enter.shift && !enter.secondary && self.popup_open(cx) {
            self.on_tab(&IndentInline, window, cx);
            return;
        }
        let sends = match self.facts.send_with {
            SendKey::Enter => !enter.shift && !enter.secondary,
            SendKey::ModEnter => !enter.shift && enter.secondary,
        };
        if sends {
            self.send(SendHow::Auto, window, cx);
            cx.stop_propagation();
        }
    }

    /// Tab picks from an open popup; otherwise it moves the keyboard on to
    /// the toolbar, as Tab does everywhere else, rather than indenting.
    pub(super) fn on_tab(
        &mut self,
        _: &IndentInline,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.tab_key(true, window, cx);
    }

    /// Shift+Tab moves an open popup's selection back; otherwise it moves
    /// the keyboard back, as Tab moves it on.
    pub(super) fn on_shift_tab(
        &mut self,
        _: &OutdentInline,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.tab_key(false, window, cx);
    }

    /// Tab (`forward`) or Shift+Tab: an open popup's selection first, then
    /// the keyboard's place. Shift+Tab in a popup steps back and lets the
    /// key go on, as it always did.
    fn tab_key(&mut self, forward: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.picking() {
            return;
        }
        match (self.popup_open(cx), forward) {
            (true, true) => {
                self.state.update(cx, ComposerState::pick_selected);
            }
            (true, false) => return self.step(-1, cx),
            (false, true) => window.focus_next(cx),
            (false, false) => window.focus_prev(cx),
        }
        cx.stop_propagation();
    }

    /// Escape closes the nearest layer: the picker handles its own, then a
    /// recording, then the popup. With nothing open it does nothing; it never clears the draft or stops
    /// the agent (DL §4.3).
    pub(super) fn on_escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<'_, Self>) {
        if self.picking() {
            return;
        }
        if self.cancel_dictation(cx) || self.state.update(cx, ComposerState::dismiss) {
            cx.stop_propagation();
        }
    }

    /// Takes a paste first: see the module.
    pub(super) fn on_paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.picking() {
            return;
        }
        let Some(read) = cx.read_from_clipboard() else {
            return;
        };
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut picture = None;
        for entry in read.entries() {
            match entry {
                ClipboardEntry::ExternalPaths(copied) => {
                    paths.extend(copied.paths().iter().cloned());
                }
                ClipboardEntry::Image(image) => picture = Some(image.clone()),
                ClipboardEntry::String(_) => {}
            }
        }
        let text = read.text();
        if paths.is_empty() {
            paths = text.as_deref().map(file_uris).unwrap_or_default();
        }
        if !paths.is_empty() {
            self.state
                .update(cx, |state, cx| state.attach_paths(paths, cx));
        } else if let (Some(image), None) = (picture, text.as_ref()) {
            self.state
                .update(cx, |state, cx| state.attach_picture(image, cx));
        } else if let Some(text) = text.filter(|text| converts(text, self.facts.auto_convert)) {
            self.state.update(cx, |state, cx| {
                state.attach_text(
                    text,
                    AttachmentKind::Text,
                    words::PASTED_TEXT.to_owned(),
                    cx,
                );
            });
        } else {
            return;
        }
        cx.stop_propagation();
        // The field keeps the keyboard.
        let focus = self.input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }
}

/// The files a `text/uri-list` copied as text names (a file manager's copy
/// on Linux arrives so, `docs/gpui.md` §Clipboard): every line a
/// `file://` URI, or nothing.
// shortcut: plain absolute paths stay text, as they may be meant as text;
// read the clipboard's `text/uri-list` itself (Concierge's clipboard.rs)
// if file managers that copy bare paths turn out common.
fn file_uris(text: &str) -> Vec<PathBuf> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() || !lines.iter().all(|line| line.starts_with("file://")) {
        return Vec::new();
    }
    lines
        .into_iter()
        .filter_map(|line| line.strip_prefix("file://"))
        .map(|path| PathBuf::from(unescape(path)))
        .collect()
}

/// A URI's `%XX` escapes undone.
fn unescape(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let escaped = (byte == b'%')
            .then(|| bytes.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(decoded) = escaped {
            out.push(decoded);
            at += 3;
        } else {
            out.push(byte);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::file_uris;

    #[test]
    fn a_file_managers_copy_is_files_and_plain_text_is_text() {
        assert_eq!(
            file_uris("file:///home/me/My%20Shot.png\nfile:///tmp/a.txt\n"),
            vec![
                PathBuf::from("/home/me/My Shot.png"),
                PathBuf::from("/tmp/a.txt")
            ]
        );
        let none: Vec<PathBuf> = Vec::new();
        assert_eq!(file_uris("/home/me/a.txt"), none);
        assert_eq!(file_uris("see file:///tmp/a.txt"), none);
        assert_eq!(file_uris(""), none);
    }
}
