//! The dialogs both apps open: one shell, one geometry, one footer and one
//! question before a destructive action. Every dialog opens through
//! [`open`] or [`open_alert`] (a source scan holds both apps to it):
//!
//! - A [`Kind::Confirm`] asks before acting and has Cancel, so it has no
//!   close ×; a [`Kind::Form`] or [`Kind::Info`] keeps one, drawn as a
//!   button beside its title; a [`Kind::Search`] (the command palette) has
//!   neither title nor ×.
//! - Its surface is the page's in light and a step above it in dark, where
//!   the page and the dimmed window behind it are close.
//! - [`Size`] is a dialog's width, 440, 560 or 720, never wider than the
//!   window allows ([`width`]); [`PADDING`] is its inset.
//! - [`footer`] is Cancel and the dialog's own button, on the right, for
//!   gpui-component's `Dialog::footer`.
//! - [`confirm`] asks a [`Question`] before doing something that can't be
//!   undone: Enter or its button does it; Cancel, Esc or clicking away does
//!   nothing.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Hsla, IntoElement, ParentElement as _, Pixels, SharedString, Styled as _,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant};
use gpui_component::dialog::{AlertDialog, Dialog};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex};

use crate::parts::Dense as _;
use crate::tooltip::Tipped as _;

/// What a dialog is for, which says whether it has a close ×.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Asks before doing something, with Cancel beside its button: no ×.
    Confirm,
    /// Takes input and has its own buttons: a ×.
    Form,
    /// Shows something to read or pick from: a ×.
    Info,
    /// A search field over results, as the command palette: no title and
    /// no ×, the field says what it is and Esc closes it.
    Search,
}

impl Kind {
    /// Whether the dialog has a close × beside its title.
    #[must_use]
    pub const fn has_close(self) -> bool {
        matches!(self, Self::Form | Self::Info)
    }
}

/// A dialog's surface: the page's in light; one step up in dark, the
/// popovers' surface, so it lifts off the dimmed window.
#[must_use]
pub fn surface(cx: &App) -> Hsla {
    let theme = cx.theme();
    if theme.is_dark() {
        theme.popover
    } else {
        theme.background
    }
}

/// A dialog's edge: the border, and in dark the input's stronger grey, as
/// every floating surface takes ([`crate::chrome::floating`]). The
/// dialog's own animation sets its shadow.
fn edge(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        cx.theme().input
    } else {
        cx.theme().border
    }
}

/// A dialog's title `text`, with the close × as a button beside it when
/// `kind` has one. The dialog sets it in its one title style.
fn title(text: SharedString, kind: Kind) -> AnyElement {
    if !kind.has_close() {
        return text.into_any_element();
    }
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().min_w_0().flex_1().child(text))
        .child(
            Button::new("dialog-close")
                .outline()
                .dense()
                .icon(IconName::Close)
                .tip(CLOSE)
                .on_click(|_, window, cx| window.close_dialog(cx)),
        )
        .into_any_element()
}

/// The close button's tooltip.
const CLOSE: &str = "Close";

/// Opens a dialog of `kind`, `size` wide. `build` fills it and names its
/// title, each time it draws, so a title can follow its state: a failed
/// action retitles the dialog to say so.
pub fn open(
    kind: Kind,
    size: Size,
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(Dialog, &mut Window, &mut App) -> (SharedString, Dialog) + 'static,
) {
    open_with(size, window, cx, move |dialog, window, cx| {
        let (title, dialog) = build(dialog, window, cx);
        (title, kind, dialog)
    });
}

/// [`open`], with the kind named each draw too: a form that turns into a
/// question ("Remove grace@example.com?") becomes a [`Kind::Confirm`] and
/// loses its ×, and one that must not close yet (a recovery key showing
/// once) can drop it.
pub fn open_with(
    size: Size,
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(Dialog, &mut Window, &mut App) -> (SharedString, Kind, Dialog) + 'static,
) {
    window.open_dialog(cx, move |dialog, window, cx| {
        let dialog = dialog
            .width(width(size, window))
            .p(px(PADDING))
            .bg(surface(cx))
            .border_color(edge(cx))
            .close_button(false);
        let (text, kind, dialog) = build(dialog, window, cx);
        if kind == Kind::Search {
            dialog
        } else {
            dialog.title(title(text, kind))
        }
    });
}

/// Opens a confirmation `size` wide: its title, what follows, Cancel and
/// its button on the right, and no ×.
pub fn open_alert(
    size: Size,
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
) {
    window.open_alert_dialog(cx, move |alert, window, cx| {
        let alert = alert
            .width(width(size, window))
            .p(px(PADDING))
            .bg(surface(cx))
            .border_color(edge(cx))
            .close_button(false);
        build(alert, window, cx)
    });
}

/// A dialog's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// A question or a single field: 440.
    Small,
    /// A form or a short list: 560.
    Medium,
    /// A list to pick from, or two panes: 720.
    Large,
}

impl Size {
    /// Its width, unclamped.
    #[must_use]
    pub const fn pixels(self) -> f32 {
        match self {
            Self::Small => 440.,
            Self::Medium => 560.,
            Self::Large => 720.,
        }
    }
}

/// The room a dialog leaves the window on each side, at least.
pub const SIDE: f32 = 24.;

/// Every dialog's inset.
pub const PADDING: f32 = 20.;

/// `size`'s width in `window`, narrower when the window is.
#[must_use]
pub fn width(size: Size, window: &Window) -> Pixels {
    clamped(size, window.viewport_size().width)
}

/// `size`'s width in a window `wide`.
fn clamped(size: Size, wide: Pixels) -> Pixels {
    px(size.pixels()).min(wide - px(2. * SIDE)).max(px(0.))
}

/// `cancel`, then the dialog's own button `confirm`, on the right; while
/// `busy`, Cancel waits with it.
pub fn footer(cancel: impl Into<SharedString>, confirm: Button, busy: bool) -> AnyElement {
    h_flex()
        .w_full()
        .justify_end()
        .gap_2()
        .child(
            Button::new("dialog-cancel")
                .dense()
                .outline()
                .label(cancel.into())
                .disabled(busy)
                .on_click(|_, window, cx| window.close_dialog(cx)),
        )
        .child(confirm)
        .into_any_element()
}

/// A question before doing something: what it asks, what follows, and the
/// button that does it.
#[derive(Debug)]
pub struct Question {
    /// What it asks.
    pub title: SharedString,
    /// What follows.
    pub description: SharedString,
    /// The button's words.
    pub ok: SharedString,
    /// The button's look: `Danger` for what can't be undone.
    pub variant: ButtonVariant,
}

/// Asks the user `question` and calls `act` when they choose its button or
/// press Enter. Cancel, Escape or clicking away does nothing.
pub fn confirm(
    question: Question,
    act: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let act = Rc::new(act);
    open_alert(Size::Small, window, cx, move |alert, _, _| {
        let act = Rc::clone(&act);
        alert
            .confirm()
            .title(question.title.clone())
            .description(question.description.clone())
            .ok_text(question.ok.clone())
            .ok_variant(question.variant)
            .on_ok(move |_, _, cx| {
                act(cx);
                true
            })
    });
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::{Size, clamped};

    #[test]
    fn a_dialog_keeps_its_width_until_the_window_is_too_narrow() {
        assert_eq!(clamped(Size::Medium, px(1440.)), px(560.));
        assert_eq!(clamped(Size::Large, px(600.)), px(552.));
        assert_eq!(clamped(Size::Small, px(10.)), px(0.));
    }
}
