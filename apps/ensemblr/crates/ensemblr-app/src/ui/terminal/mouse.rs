//! The mouse on a terminal (plan §5.3): a press, a drag and a release
//! select in the daemon's grid (a double click by word, a triple by line),
//! unless the program asked for the mouse and Shift isn't held, when they
//! are reported to it instead; the wheel goes to the daemon, which decides
//! what it means; the link key and a click open a link. On Linux a
//! finished selection is the primary selection, and a middle click pastes
//! it.

use ensemblr_client::TerminalOp;
use ensemblr_core::terminal::{
    Input, Mods, MouseButton as TerminalButton, MouseInput, MouseKind, MouseReport, SelectKind,
    SelectOp, Side,
};
use gpui::{
    Context, Modifiers, ModifiersChangedEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, ScrollEvent, Window,
};

use super::{MAC, TerminalView, send_paste};
use crate::model::terminal::cell_at;

/// Whether the link key and a click open `url`: on a terminal of another
/// Machine only the web, since a path in it isn't one here.
fn openable(url: &str, remote: bool) -> bool {
    !remote || ensemblr_ui::markdown::is_web(url)
}

/// What a held button is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pressed {
    /// No button is held.
    None,
    /// It selects; whether it has moved since the press.
    Selecting {
        /// It has dragged.
        moved: bool,
        /// Clicks in a row: two select a word, three a line.
        clicks: usize,
    },
    /// The program has the mouse.
    Reporting,
}

/// The modifiers as a terminal takes them.
const fn mods(held: Modifiers) -> Mods {
    Mods {
        ctrl: held.control,
        alt: held.alt,
        shift: held.shift,
    }
}

/// The key that makes a click open a link: ⌘ on macOS, Ctrl on Linux.
const fn link_key(held: Modifiers) -> bool {
    if MAC { held.platform } else { held.control }
}

impl TerminalView {
    /// The cell under `position`, if the grid has been drawn.
    fn cell(&self, position: Point<Pixels>) -> Option<(u16, u16, Side)> {
        let geometry = self.geometry.get()?;
        let x = (position.x - geometry.origin.x).as_f32();
        let y = (position.y - geometry.origin.y).as_f32();
        Some(cell_at(
            x,
            y,
            geometry.cell.width.as_f32(),
            geometry.cell.height.as_f32(),
            geometry.grid,
        ))
    }

    /// The program asked for the mouse, and Shift doesn't take it back.
    fn reporting(&self, held: Modifiers, cx: &Context<'_, Self>) -> bool {
        let model = self.model.read(cx);
        let asked = model
            .screen()
            .is_some_and(|screen| screen.modes().mouse != MouseReport::Off);
        model.takes_input() && asked && !held.shift
    }

    fn report(
        &self,
        kind: MouseKind,
        button: Option<TerminalButton>,
        at: (u16, u16),
        held: Modifiers,
        cx: &Context<'_, Self>,
    ) {
        let (line, col) = at;
        self.model.read(cx).input(Input::Mouse(MouseInput {
            kind,
            button,
            line,
            col,
            mods: mods(held),
        }));
    }

    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some((line, col, side)) = self.cell(event.position) else {
            return;
        };
        if link_key(event.modifiers) {
            let model = self.model.read(cx);
            let remote = model.is_remote();
            let url = model
                .screen()
                .and_then(|screen| screen.link_at(line, col))
                .map(|link| link.url.clone());
            if let Some(url) = url {
                // A remote terminal's `file://` link names a file on its disk.
                if openable(&url, remote) {
                    cx.open_url(&url);
                }
                return;
            }
        }
        self.focus(window, cx);
        if self.reporting(event.modifiers, cx) {
            let button = Some(TerminalButton::Left);
            self.report(MouseKind::Press, button, (line, col), event.modifiers, cx);
            self.pressed = Pressed::Reporting;
            return;
        }
        let kind = match event.click_count {
            2 => SelectKind::Semantic,
            count if count >= 3 => SelectKind::Lines,
            _ => SelectKind::Simple,
        };
        self.model.read(cx).act(TerminalOp::Select {
            select: SelectOp::Start {
                line,
                col,
                side,
                kind,
            },
        });
        self.pressed = Pressed::Selecting {
            moved: false,
            clicks: event.click_count,
        };
    }

    pub(super) fn moved(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some((line, col, side)) = self.cell(event.position) else {
            return;
        };
        match self.pressed {
            Pressed::Selecting { clicks, .. } if event.dragging() => {
                self.model.read(cx).act(TerminalOp::Select {
                    select: SelectOp::Update { line, col, side },
                });
                self.pressed = Pressed::Selecting {
                    moved: true,
                    clicks,
                };
            }
            Pressed::Reporting if event.dragging() => {
                let button = Some(TerminalButton::Left);
                self.report(MouseKind::Move, button, (line, col), event.modifiers, cx);
            }
            Pressed::None if !event.dragging() => {
                let motion = self
                    .model
                    .read(cx)
                    .screen()
                    .is_some_and(|screen| screen.modes().mouse == MouseReport::Motion);
                if motion && self.reporting(event.modifiers, cx) {
                    self.report(MouseKind::Move, None, (line, col), event.modifiers, cx);
                }
                self.hover(Some((line, col)), event.modifiers, cx);
            }
            Pressed::None | Pressed::Selecting { .. } | Pressed::Reporting => {}
        }
    }

    pub(super) fn release(
        &mut self,
        event: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let pressed = std::mem::replace(&mut self.pressed, Pressed::None);
        match pressed {
            Pressed::Reporting => {
                if let Some((line, col, _)) = self.cell(event.position) {
                    let button = Some(TerminalButton::Left);
                    self.report(MouseKind::Release, button, (line, col), event.modifiers, cx);
                }
            }
            // A click that didn't drag drops the selection.
            Pressed::Selecting {
                moved: false,
                clicks: 1,
            } => {
                self.model.read(cx).act(TerminalOp::Select {
                    select: SelectOp::Clear,
                });
            }
            Pressed::Selecting { .. } => self.to_primary(cx),
            Pressed::None => {}
        }
    }

    /// On Linux, the finished selection becomes the primary selection.
    fn to_primary(&self, cx: &mut Context<'_, Self>) {
        if MAC {
            return;
        }
        let copied = self.model.read(cx).copy();
        cx.spawn(async move |_, cx| {
            if let Some(text) = copied.await {
                cx.update(|cx| write_primary(cx, text));
            }
        })
        .detach();
    }

    /// A middle button press at `event`, on Linux: it is reported to a program
    /// that asked for the mouse, else it pastes the primary selection into
    /// `window`. `cx` reads the model.
    pub(super) fn middle(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if MAC || !self.model.read(cx).takes_input() {
            return;
        }
        if self.reporting(event.modifiers, cx) {
            if let Some((line, col, _)) = self.cell(event.position) {
                let button = Some(TerminalButton::Middle);
                self.report(MouseKind::Press, button, (line, col), event.modifiers, cx);
                self.middle_reported = true;
            }
            return;
        }
        if let Some(text) = read_primary(cx) {
            send_paste(&self.model, text, window, cx);
        }
    }

    /// The middle button came up at `event`, over the pane or not: a program
    /// told it went down is told it came up, so its click completes. `cx`
    /// reads the model.
    pub(super) fn middle_up(
        &mut self,
        event: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !std::mem::take(&mut self.middle_reported) {
            return;
        }
        if let Some((line, col, _)) = self.cell(event.position) {
            let button = Some(TerminalButton::Middle);
            self.report(MouseKind::Release, button, (line, col), event.modifiers, cx);
        }
    }

    pub(super) fn scrolled(
        &mut self,
        event: &ScrollEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(geometry), Some((line, col, _))) =
            (self.geometry.get(), self.cell(event.position))
        else {
            return;
        };
        let height = geometry.cell.height;
        self.wheel += (event.delta.pixel_delta(height).y / height).clamp(-1000., 1000.);
        let notches = self.wheel.trunc();
        self.wheel -= notches;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a whole number of notches, clamped to a thousand"
        )]
        let lines = notches as i32;
        if lines != 0 {
            self.model.read(cx).act(TerminalOp::Wheel {
                lines,
                line,
                col,
                mods: mods(event.modifiers),
            });
        }
        cx.stop_propagation();
    }

    pub(super) fn modifiers(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let at = self
            .cell(window.mouse_position())
            .map(|(line, col, _)| (line, col));
        self.hover(at, event.modifiers, cx);
    }

    /// Underlines the link under the pointer while the link key is held.
    fn hover(&mut self, at: Option<(u16, u16)>, held: Modifiers, cx: &mut Context<'_, Self>) {
        let link = at.filter(|_| link_key(held)).and_then(|(line, col)| {
            let screen = self.model.read(cx).screen()?;
            let link = screen.link_at(line, col)?;
            Some((line, link.start, link.end))
        });
        if link != self.link {
            self.link = link;
            cx.notify();
        }
    }
}

/// Makes `text` the primary selection, which only Linux has.
#[cfg(target_os = "linux")]
fn write_primary(cx: &mut gpui::App, text: String) {
    cx.write_to_primary(gpui::ClipboardItem::new_string(text));
}

/// Makes `text` the primary selection, which only Linux has.
#[cfg(not(target_os = "linux"))]
fn write_primary(_: &mut gpui::App, _: String) {}

/// The primary selection's text, which only Linux has.
#[cfg(target_os = "linux")]
fn read_primary(cx: &mut gpui::App) -> Option<String> {
    cx.read_from_primary().and_then(|item| item.text())
}

/// The primary selection's text, which only Linux has.
#[cfg(not(target_os = "linux"))]
fn read_primary(_: &mut gpui::App) -> Option<String> {
    None
}

#[cfg(test)]
mod link_tests {
    use super::openable;

    #[test]
    fn a_remote_terminal_opens_only_web_links() {
        assert!(openable("https://example.com/a", true));
        assert!(openable("http://example.com", true));
        assert!(openable("HTTPS://example.com", true));
        assert!(!openable("file:///home/x/a.png", true));
        assert!(!openable("mailto:a@b.c", true));
    }

    #[test]
    fn the_own_terminal_opens_what_it_always_did() {
        assert!(openable("file:///home/x/a.png", false));
        assert!(openable("https://example.com", false));
    }
}
