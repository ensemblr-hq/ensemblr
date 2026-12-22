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
//! - It sits centred top to bottom, measured as it draws ([`place`]),
//!   with a shadow the window frame lays under it; a [`Kind::Search`]
//!   keeps the top it sets, so its field stays put as results change.
//! - It fades in where it rests and out from there ([`fade`]), never
//!   sliding: a dialog that moved as it opened would be measured on the
//!   move, and re-centre itself on every frame of the slide.
//! - [`Size`] is a dialog's width, 440, 560 or 720, never wider than the
//!   window allows ([`width`]); [`PADDING`] is its inset.
//! - Its body keeps [`RING_ROOM`] above its first control and below its
//!   last, inside the part gpui-component clips, so a focused field's ring
//!   shows whole; a [`Kind::Search`] takes that room out of its inset, so
//!   its field sits where it did.
//! - [`list`] frames a list of results: [`LIST_INSET`] above its first row
//!   and below its last, [`list_height`] whole rows, never a sliced one.
//! - [`footer`] is Cancel and the dialog's own button, on the right, for
//!   gpui-component's `Dialog::footer`.
//! - [`confirm`] asks a [`Question`] before doing something that can't be
//!   undone: Enter or its button does it; Cancel, Esc or clicking away does
//!   nothing.

use std::rc::Rc;

use gpui::base::motion::Transition;
use gpui::{
    AnyElement, App, Div, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant};
use gpui_component::dialog::{AlertDialog, Dialog, DialogEntrance};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex};

use crate::parts::Dense as _;
use crate::tooltip::Tipped as _;
use crate::words::msg;
use ensemblr_lang::Msg;

mod close;
mod place;

pub use close::{Opened, newest};
pub use place::EDGE;

/// Where `window`'s open dialog was last laid out, for the window frame
/// to lay a shadow under it: gpui-component's own is too faint to show on
/// a dimmed dark window.
#[must_use]
pub fn shown(window: &Window) -> Option<gpui::Bounds<Pixels>> {
    place::shown(window)
}

/// Where the frame of `window` lays its dialog's shadow this frame, as a
/// frame with a dialog open begins: the newest dialog's box, unless that
/// dialog closed.
#[must_use]
pub fn begin_frame(window: &mut Window) -> Option<gpui::Bounds<Pixels>> {
    place::begin_frame(window)
}

/// Forgets where `window`'s last dialog was, once none is open: a dialog
/// opened some other way must never get a closed one's shadow.
pub fn forget_shown(window: &Window) {
    place::clear_shown(window);
}

/// A mark for a footer [`footer`] doesn't build, so the dialog counts it
/// when it centres itself: add it to the footer's children.
#[must_use]
pub fn footer_mark() -> Option<Div> {
    place::footer_mark()
}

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

/// The fade every dialog enters and leaves with, as gpui-component plays
/// [`DialogEntrance::Fade`]: the theme's normal duration on its entering
/// curve, both ways. What lies under a dialog (the window frame's dim and
/// shadow) fades on it too, so it comes and goes with the dialog.
#[must_use]
pub fn fade(cx: &App) -> Transition {
    let motion = cx.theme().motion_tokens();
    let easing = motion.easing_enter.clone();
    Transition::new(motion.duration_normal).ease(move |t| easing.sample(t).clamp(0., 1.))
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
const CLOSE: Msg = msg("ui-dialog-close");

/// The confirm button of an alert whose builder names no text of its own.
const OK: Msg = msg("ui-dialog-ok");

/// The Cancel button of an alert; gpui-component ships its own words for
/// only some of the languages.
const CANCEL: Msg = msg("ui-dialog-cancel");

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
        // No title above the field: the ring's room comes out of the inset.
        let dialog = if kind == Kind::Search {
            if let Some(spot) = place::building() {
                spot.set_foot(SEARCH_PADDING);
                spot.set_fixed();
            }
            dialog.pt(px(SEARCH_PADDING)).pb(px(SEARCH_PADDING))
        } else {
            dialog
        };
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
    let spot = place::Spot::new(PADDING);
    place::clear_shown(window);
    close::opened(spot, window);
    window.open_dialog(cx, move |dialog, window, cx| {
        close::built(spot, window, cx);
        let wide = width(size, window);
        let dialog = dialog
            .width(wide)
            .margin_top(spot.top(wide, window))
            .entrance(DialogEntrance::Fade)
            .p(px(PADDING))
            .bg(surface(cx))
            .border_color(edge(cx))
            .close_button(false)
            .child(room(BODY_TOP));
        let (text, kind, dialog) = spot.building(|| build(dialog, window, cx));
        let dialog = dialog.child(room(BODY_FOOT)).child(spot.body_mark());
        if kind == Kind::Search {
            dialog
        } else {
            dialog.title(title(text, kind))
        }
    });
}

/// Opens a confirmation `size` wide: its title, what follows, Cancel and
/// its button on the right, and no ×. An alert takes no top of its own: its
/// box moves from the tenth down gpui-component puts it at.
pub fn open_alert(
    size: Size,
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
) {
    let spot = place::Spot::new(place::UNMARKED_FOOT);
    place::clear_shown(window);
    close::opened(spot, window);
    window.open_alert_dialog(cx, move |alert, window, cx| {
        close::built(spot, window, cx);
        let wide = width(size, window);
        let alert = alert
            .ok_text(OK.get())
            .cancel_text(CANCEL.get())
            .width(wide)
            .mt(spot.top(wide, window) - spot.default_top(window))
            .entrance(DialogEntrance::Fade)
            .p(px(PADDING))
            .bg(surface(cx))
            .border_color(edge(cx))
            .close_button(false);
        spot.building(|| build(alert, window, cx))
            .child(spot.body_mark())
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

/// The room a focused field's ring takes outside its border: the ring's 3
/// px and the 1 px border. gpui-component clips a dialog's body at its
/// edges, so the body keeps this much above its first control and below
/// its last.
pub const RING_ROOM: f32 = 4.;

/// [`PADDING`] less [`RING_ROOM`]: a [`Kind::Search`] dialog's own inset,
/// so its field sits [`PADDING`] in with its ring whole. A dialog that
/// runs its parts edge to edge sets its own.
pub const SEARCH_PADDING: f32 = PADDING - RING_ROOM;

/// The room above a list's first row and below its last ([`list`]).
pub const LIST_INSET: f32 = crate::space::INLINE;

/// The debug selectors of the ring room above a dialog's body and below
/// it, where the body's clip begins and ends.
pub const BODY_TOP: &str = "dialog-body-top";
/// See [`BODY_TOP`].
pub const BODY_FOOT: &str = "dialog-body-foot";

/// [`RING_ROOM`] of empty height, inside the body's clip.
fn room(selector: &'static str) -> Div {
    div()
        .flex_none()
        .h(px(RING_ROOM))
        .debug_selector(move || selector.to_owned())
}

/// `list` as a dialog's results under a rule, running to the dialog's
/// foot: [`LIST_INSET`] above its first row, and below its last to the
/// dialog's edge, the body's [`RING_ROOM`] counted. The dialog sets no
/// bottom inset of its own ([`at_foot`]). The list clips its rows at its
/// own edges, so a row scrolled half out is cut there, inside the inset;
/// give it [`list_height`].
pub fn list(list: impl IntoElement) -> Div {
    div()
        .w_full()
        .pt(px(LIST_INSET))
        .pb(px(LIST_INSET - RING_ROOM))
        .child(list)
}

/// `dialog` with no bottom inset, for a [`list`] that runs to its foot.
#[must_use]
pub fn at_foot(dialog: Dialog) -> Dialog {
    if let Some(spot) = place::building() {
        spot.set_foot(0.);
    }
    dialog.pb(px(0.))
}

/// A list's height: `count` rows `row` tall, at most `most` of them, so it
/// shows whole rows and never a sliced one.
#[must_use]
pub fn list_height(count: usize, row: f32, most: usize) -> Pixels {
    let rows = u16::try_from(count.min(most)).unwrap_or(u16::MAX);
    px(row * f32::from(rows))
}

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
        .children(place::footer_mark())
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
