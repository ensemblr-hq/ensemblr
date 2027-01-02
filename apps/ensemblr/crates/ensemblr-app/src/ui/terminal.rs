//! The terminal view (phase 9, Builder C): draws only the visible grid
//! from the screen's rows, through GPUI's line layout cache, in the
//! terminal font; takes keys, input methods, the mouse and the clipboard
//! for a Shell; and its context menu. A script's pane
//! takes no input and registers no handler.
//!
//! - `paint`: the grid, drawn.
//! - `input`: the input method's handler, which plain text goes through.
//! - `mouse`: selection, links, the wheel and mouse reports.
//! - `palette`: its colours.
//!
//! Keys: GPUI hands a keystroke to interceptors before any binding, so a
//! focused terminal registers one that sends every key but the app's
//! chords and plain text to its program (`docs/gpui.md` §Shortcuts). A
//! Linux Ctrl+B, Ctrl+R or Ctrl+K then reaches readline, not the app.

mod input;
mod mouse;
mod paint;
pub(crate) mod palette;

use ensemblr_ui::probe::Probe as _;
use std::cell::Cell;
use std::rc::Rc;

use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::terminal::{Input, MAX_PASTE, TerminalFont};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, ClipboardItem, Context, ElementInputHandler, Entity, FocusHandle, Font,
    FontStyle, FontWeight, InteractiveElement as _, IntoElement, Keystroke, MouseButton,
    ParentElement as _, Render, Styled as _, Subscription, Window, canvas, div,
};
use gpui_component::menu::ContextMenuExt as _;
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, WindowExt as _};

use crate::command::Ctx;
use crate::command::menus;
use crate::command::terminals::{TERMINAL_CONTEXT, TerminalCommand, passing_chords};
use crate::model::terminal::{is_app_chord, is_printable, key_from_gpui};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::terminal::{Fit, TerminalModel};
use crate::strings::terminals as words;
use crate::ui::chat::view::ChatTabsView;
pub(crate) use paint::resolve_font;
use paint::{Face, Geometry, Look};
use palette::{ColourSet, hsla};

/// macOS draws Option as composing; its command key is the app's.
const MAC: bool = cfg!(target_os = "macos");

/// One terminal on screen.
pub(crate) struct TerminalView {
    model: Entity<TerminalModel>,
    app: Entity<AppState>,
    layout: Entity<Layout>,
    focus: FocusHandle,
    face: Face,
    /// The font last asked for, already resolved by [`resolve_font`].
    font: TerminalFont,
    /// An input method's text, not yet committed.
    marked: Option<String>,
    /// The link under the pointer while the link key is held.
    link: Option<(u16, u16, u16)>,
    /// What the mouse is doing, between its press and its release.
    pressed: mouse::Pressed,
    /// The program was told the middle button went down and not yet that it
    /// came up.
    middle_reported: bool,
    /// Wheel notches not yet whole.
    wheel: f32,
    /// Where the grid sat at the last prepaint.
    geometry: Rc<Cell<Option<Geometry>>>,
    _subscriptions: Vec<Subscription>,
}

impl TerminalView {
    /// Returns a view of `model` in `window`, in `font` (resolved by
    /// [`resolve_font`]), over `app` and `layout`, whose subscriptions live in
    /// `cx`. One that takes typing intercepts the keys while it has the
    /// keyboard and reports its focus.
    pub(crate) fn new(
        model: Entity<TerminalModel>,
        app: Entity<AppState>,
        layout: Entity<Layout>,
        font: &TerminalFont,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let mut subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify())];
        if model.read(cx).takes_input() {
            subscriptions.push(intercept(&model, &focus, window, cx));
            subscriptions.push(cx.on_focus_in(&focus, window, |this, _, cx| {
                this.model.read(cx).focus(true);
                cx.notify();
            }));
            subscriptions.push(cx.on_focus_out(&focus, window, |this, _, _, cx| {
                this.model.read(cx).focus(false);
                this.marked = None;
                cx.notify();
            }));
        }
        Self {
            model,
            app,
            layout,
            focus,
            face: Face::new(font),
            font: font.clone(),
            marked: None,
            link: None,
            pressed: mouse::Pressed::None,
            middle_reported: false,
            wheel: 0.,
            geometry: Rc::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Draws in `font` (resolved by [`resolve_font`]) from the next frame on, keeping the entity, its
    /// focus, input method and selection.
    pub(crate) fn set_font(&mut self, font: &TerminalFont, cx: &mut Context<'_, Self>) {
        if &self.font == font {
            return;
        }
        self.font = font.clone();
        self.face = Face::new(font);
        cx.notify();
    }

    /// The model it shows.
    pub(crate) const fn model(&self) -> &Entity<TerminalModel> {
        &self.model
    }

    /// Returns whether it has the keyboard of `window`.
    pub(crate) fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// Gives it the keyboard, when it takes typing.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        if self.model.read(cx).takes_input() {
            self.focus.focus(window, cx);
        }
    }

    /// The context menu: Copy, Paste, Attach selection to chat, each
    /// disabled where it can't run.
    fn menu(
        &self,
    ) -> impl Fn(
        gpui_component::menu::PopupMenu,
        &mut Window,
        &mut Context<'_, gpui_component::menu::PopupMenu>,
    ) -> gpui_component::menu::PopupMenu
    + 'static {
        let (app, layout, model) = (self.app.clone(), self.layout.clone(), self.model.clone());
        move |menu, window, cx| {
            let mut ctx = Ctx::of(app.read(cx), layout.read(cx).saved(), true, cx);
            // Copy and Attach Selection need something selected here.
            ctx.terminals.terminal &= model.read(cx).has_selection();
            let model = model.clone();
            let run: menus::RunTerminal = Rc::new(move |command, window, cx| match command {
                TerminalCommand::TerminalCopy => copy(&model, cx),
                TerminalCommand::TerminalPaste => paste(&model, window, cx),
                // The rest run as their commands do, through the dock.
                other => window.dispatch_action(crate::command::terminals::action(other), cx),
            });
            menus::terminal_items(menu, &ctx, &run, window, cx)
        }
    }
}

/// The interceptor that sends a focused terminal's keys to its program.
fn intercept(
    model: &Entity<TerminalModel>,
    focus: &FocusHandle,
    window: &Window,
    cx: &mut App,
) -> Subscription {
    let (model, focus) = (model.clone(), focus.clone());
    let handle = window.window_handle();
    let passing = passing_chords(cx);
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle() != handle || !focus.is_focused(window) {
            return;
        }
        let keystroke = &event.keystroke;
        let passes = |chord: &Keystroke| {
            chord.key == keystroke.key && chord.modifiers == keystroke.modifiers
        };
        if is_app_chord(keystroke, MAC)
            || passing.iter().any(passes)
            || is_printable(keystroke, MAC)
        {
            return;
        }
        let Some((key, mods)) = key_from_gpui(keystroke) else {
            return;
        };
        model.read(cx).input(Input::Key { key, mods });
        cx.stop_propagation();
    })
}

/// Copies `model`'s selection to the clipboard.
pub(crate) fn copy(model: &Entity<TerminalModel>, cx: &mut App) {
    let copied = model.read(cx).copy();
    cx.spawn(async move |cx| {
        if let Some(text) = copied.await {
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
        }
    })
    .detach();
}

/// Readies the text system for `font`, bold and italic too, off the UI
/// thread, so the frame a terminal first shows in doesn't match it: that
/// opens every font face installed, about 9 ms on the bench's machine
/// (`docs/gpui.md` §Fonts).
pub(crate) fn prewarm(font: &TerminalFont, cx: &App) {
    let regular = Face::new(font).font;
    let bold = Font {
        weight: FontWeight::SEMIBOLD,
        ..regular.clone()
    };
    let fonts = [
        regular.clone(),
        Font {
            style: FontStyle::Italic,
            ..regular
        },
        bold.clone(),
        Font {
            style: FontStyle::Italic,
            ..bold
        },
    ];
    let text = cx.text_system().clone();
    cx.background_spawn(async move { text.prewarm_fonts(&fonts) })
        .detach();
}

/// Attaches `model`'s selection to `chat`'s open tab, as a terminal
/// selection in its composer's tray (phase 8's attachments).
pub(crate) fn attach_to_chat(
    model: &Entity<TerminalModel>,
    chat: &Entity<ChatTabsView>,
    window: gpui::AnyWindowHandle,
    cx: &mut App,
) {
    let copied = model.read(cx).copy();
    let chat = chat.downgrade();
    cx.spawn(async move |cx| {
        let Some(text) = copied.await.filter(|text| !text.is_empty()) else {
            cx.update(|cx| crate::state::toast::info(window, words::NOTHING_SELECTED, cx));
            return;
        };
        cx.update(|cx| {
            let composer = chat
                .upgrade()
                .and_then(|chat| chat.read(cx).current()?.read(cx).composer().cloned());
            if let Some(composer) = composer {
                composer.update(cx, |composer, cx| {
                    let name = words::SELECTION.get().to_owned();
                    composer.attach_text(text, AttachmentKind::TerminalSelection, name, cx);
                });
            }
        });
    })
    .detach();
}

/// Pastes the clipboard's text into `model`; one over the limit is refused
/// whole, here, before it crosses to the daemon.
pub(crate) fn paste(model: &Entity<TerminalModel>, window: &mut Window, cx: &mut App) {
    let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
        return;
    };
    send_paste(model, text, window, cx);
}

/// Pastes `text` into `model`, unless it is over the limit.
fn send_paste(model: &Entity<TerminalModel>, text: String, window: &mut Window, cx: &mut App) {
    if text.len() > MAX_PASTE {
        window.push_notification(Notification::error(words::too_large(None)), cx);
        return;
    }
    if !text.is_empty() {
        model.read(cx).input(Input::Paste(text));
    }
}

impl Render for TerminalView {
    /// Returns the terminal's grid in `window`, drawn with `cx`'s theme, with
    /// the mouse handlers of its pane.
    ///
    /// The model is updated only for a new fit: gpui-fast draws every view
    /// that read the model again after it is updated. The probe comes before
    /// the grid: one after a full-height child lands below it.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let takes_input = self.model.read(cx).takes_input();
        let palette = palette::palette(cx.theme().is_dark(), ColourSet::of(cx));
        let look = Look {
            face: self.face.clone(),
            palette,
            focused: self.focus.is_focused(window),
            cursor: takes_input,
            marked: self.marked.clone(),
            link: self.link,
            selection: Some(cx.theme().selection),
        };
        let (model, shared, view) = (self.model.clone(), Rc::clone(&self.geometry), cx.entity());
        let focus = self.focus.clone();
        let grid = canvas(
            move |bounds, window, cx| {
                let geometry = paint::geometry(bounds, &look.face, window);
                let fit = Fit {
                    size: geometry.grid,
                    cell: geometry.cell_px(),
                    palette: look.palette,
                };
                if model.read(cx).fitted() != Some(fit) {
                    model.update(cx, |model, _| model.fit(fit));
                }
                let screen = model.read(cx).screen();
                let prepared = paint::prepare(bounds, geometry, screen, &look, window, &shared);
                (prepared, geometry.cell.height)
            },
            move |bounds, (prepared, line_height), window, cx| {
                paint::paint(bounds, prepared, line_height, window, cx);
                if takes_input {
                    window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                }
            },
        )
        .size_full();
        div()
            .id("terminal")
            .size_full()
            .bg(hsla(palette.bg, 1.))
            .when(takes_input, |pane| {
                pane.key_context(TERMINAL_CONTEXT).track_focus(&self.focus)
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(Self::moved))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::middle))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::middle_up))
            .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::middle_up))
            .on_scroll(cx.listener(Self::scrolled))
            .on_modifiers_changed(cx.listener(Self::modifiers))
            .probe("terminal")
            .child(grid)
            .context_menu(self.menu())
    }
}

#[cfg(test)]
mod tests;
