//! The dialogs both apps open. A dialog is a view that implements
//! [`Dialog`]: it says its title and its button's words, and answers
//! [`Dialog::submit`] when that button is pressed. [`open`] shows it,
//! [`confirm`] asks a [`Question`] before something that can't be undone,
//! and [`submit`], [`dismiss`] and [`working`] are for the view's own
//! controls. The module owns the rest (ADR 0266), and a source scan holds
//! both apps to it:
//!
//! - A question the user didn't open ([`ask`]) takes nothing by accident:
//!   Enter and Space on the dialog press nothing, so Tab goes to an answer
//!   first, and a click beside it doesn't answer. [`when_clear`] holds one
//!   back while another dialog is open, and [`finish`] withdraws it.
//! - A fresh Enter belongs to the focused control. Passed field actions and
//!   dialog focus default only to an idle ready Primary or a search result.
//!   A focused submit button alone activates other variants on release;
//!   held presses never arm another control or submit a neighbouring dialog.
//!   A multi-line field is no exception: it gets one newline for each fresh
//!   plain Enter, however long the key is held.
//! - A dialog with a button has Cancel beside it, which reads Close while it
//!   works, and an offer's own words with [`Dialog::decline`]; one without has a close × by its title; one with no title is a
//!   search, which has neither and runs edge to edge under a fixed top.
//! - Esc, Cancel and × leave at once, also while it works. The backdrop
//!   leaves ordinary sheets; alerts and sheets opened with guarded buttons
//!   ignore it through progress and retries. Work that must stop asks [`working`].
//! - An answer closes only its own dialog, once nothing is over it. A
//!   refusal is said above the buttons, or as a notification once the user
//!   has left or where there are no buttons.
//! - Focus goes to [`Dialog::first`], else to Cancel when the button isn't
//!   Primary, else to the dialog.
//! - Its surface is the page's in light and a step above it in dark, where
//!   the page and the dimmed window behind it are close.
//! - It sits centred top to bottom, measured as it draws, with a shadow the
//!   window frame lays under it.
//! - It fades in where it rests and out from there, never sliding: a dialog
//!   that moved as it opened would be measured on the move, and re-centre
//!   itself on every frame of the slide.
//! - [`Size`] is its width, 440, 560 or 720, never wider than the window
//!   allows.
//! - Its body keeps a ring's room above its first control and below its
//!   last, inside the part gpui-component clips, so a focused field's ring
//!   shows whole.

use gpui::base::motion::Transition;
use gpui::{
    AnyElement, App, AppContext as _, Context, Empty, Entity, FocusHandle, Hsla, IntoElement,
    Keystroke, Pixels, Render, SharedString, Task, Window, px,
};
use gpui_component::ActiveTheme as _;
use gpui_component::button::ButtonVariant;
use gpui_component::input::Enter;

mod opening;
mod place;
#[cfg(test)]
mod tests;

pub use opening::{dismiss, finish, submit, when_clear, working};
#[cfg(test)]
pub(crate) use place::shown;
pub(crate) use place::{begin_frame, clear_shown as forget_shown};

/// Binds field Enter to fresh key-down routing inside dialog bodies in `cx`.
pub(crate) fn bind_keys(cx: &mut App) {
    unbind_field_enter("DialogBody > Input", cx);
}

/// Takes the three keys gpui-base binds to a field's [`Enter`] away from the
/// fields `context` names, so Enter reaches key-down routing there, where a
/// held press is told from a fresh one. Called once, with `cx`, as the app
/// starts.
pub(crate) fn unbind_field_enter(context: &str, cx: &mut App) {
    use gpui::{Action as _, KeyBinding, Unbind};
    let secondary = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys(
        ["enter", "shift-enter", secondary]
            .map(|key| KeyBinding::new(key, Unbind(Enter::name_for_type().into()), Some(context))),
    );
}

/// The field's [`Enter`] that a key-down of Enter, `keystroke`, stands for,
/// the platform's secondary modifier read through `cx`.
pub(crate) fn field_enter(keystroke: &Keystroke, cx: &App) -> Enter {
    Enter {
        secondary: keystroke.modifiers.secondary(cx),
        shift: keystroke.modifiers.shift,
    }
}

/// A dialog's surface: the page's in light; one step up in dark, the
/// popovers' surface, so it lifts off the dimmed window.
fn surface(cx: &App) -> Hsla {
    let theme = cx.theme();
    if theme.is_dark() {
        theme.popover
    } else {
        theme.background
    }
}

/// The fade every dialog enters and leaves with, as gpui-component plays
/// [`DialogEntrance::Fade`]: the theme's normal duration on its entering
/// curve, both ways. What lies under a dialog (the window frame's dim and
/// shadow) fades on it too, so it comes and goes with the dialog.
pub(crate) fn fade(cx: &App) -> Transition {
    let motion = cx.theme().motion_tokens();
    let easing = motion.easing_enter.clone();
    Transition::new(motion.duration_normal).ease(move |t| easing.sample(t).clamp(0., 1.))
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
const SIDE: f32 = 24.;

/// The room a focused field's ring takes outside its border: the ring's 3
/// px and the 1 px border. gpui-component clips a dialog's body at its
/// edges, so the body keeps this much above its first control and below
/// its last.
const RING_ROOM: f32 = 4.;

/// The debug selectors of the ring room above a dialog's body and below
/// it, where the body's clip begins and ends.
const BODY_TOP: &str = "dialog-body-top";
/// See [`BODY_TOP`].
const BODY_FOOT: &str = "dialog-body-foot";

/// `size`'s width in `window`, narrower when the window is.
fn width(size: Size, window: &Window) -> Pixels {
    clamped(size, window.viewport_size().width)
}

/// `size`'s width in a window `wide`.
fn clamped(size: Size, wide: Pixels) -> Pixels {
    px(size.pixels()).min(wide - px(2. * SIDE)).max(px(0.))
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

/// A dialog's body, and what the module can't know about it. Most need the
/// first two and `submit`.
pub trait Dialog: Render + Sized {
    /// The title, read each draw. `None` makes it a search: no title, no
    /// buttons, a fixed top, and a body that runs edge to edge.
    fn title(&self, cx: &Context<'_, Self>) -> Option<SharedString>;

    /// The words on its button. With one, the dialog has Cancel beside it;
    /// without one, a × by its title. Whether it has one is settled as it
    /// opens; the words may follow its state.
    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        None
    }

    /// What stays in sight over the buttons while the body scrolls, such as
    /// where a form is saved. Only a dialog with a button draws it.
    fn over_buttons(&self, _cx: &Context<'_, Self>) -> Option<AnyElement> {
        None
    }

    /// Whether the button can be pressed now. Off, neither a click, Enter
    /// nor [`submit`] gets through.
    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        true
    }

    /// The button's look. Enter presses a `Primary` button only; with any
    /// other, Cancel has the first focus.
    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Primary
    }

    /// The words on the button beside it, which leaves the dialog. An offer
    /// says how it is turned down; everything else is Cancel. While the
    /// dialog works the button reads Close whatever this says.
    fn decline(&self, _cx: &Context<'_, Self>) -> SharedString {
        opening::CANCEL.get().into()
    }

    /// Does the button's work. `Ok(true)` closes this dialog, `Ok(false)`
    /// keeps it open with whatever the view now shows, `Err(why)` keeps it
    /// open and says why under the body.
    ///
    /// A task that is already done closes the dialog before anything deferred
    /// here runs, so a dialog that opens another, or acts on the window, does
    /// that in `window.defer`.
    fn submit(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        Task::ready(Ok(true))
    }

    /// What has the keyboard as it opens: a field, or a list the arrows move
    /// in.
    fn first(&self, _cx: &App) -> Option<FocusHandle> {
        None
    }

    /// The user is leaving without an answer: Cancel, ×, Esc or a click
    /// outside. [`working`] still answers for the work under way. Never
    /// called when the dialog closes itself.
    fn dismissed(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) {}
}

/// Opens `view` as a dialog `size` wide, over any already open in `window`.
pub fn open<V: Dialog>(size: Size, view: &Entity<V>, window: &mut Window, cx: &mut App) {
    opening::open(opening::Shell::Sheet, size, view, window, cx);
}

/// Opens `view` as an alert the user didn't ask for, over `window` using
/// `cx`: `view` is its body, [`Dialog::decline`] its refusal and
/// [`Dialog::button`] its answer. Enter on the dialog itself presses nothing.
pub fn ask<V: Dialog>(view: &Entity<V>, window: &mut Window, cx: &mut App) {
    opening::open(opening::Shell::Unasked, Size::Small, view, window, cx);
}

/// Asks `question`, and calls `act` once if the user presses its button.
pub fn confirm(
    question: Question,
    act: impl FnOnce(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let description = question.description.clone();
    let asked = cx.new(|_| Asked {
        question,
        act: Some(Box::new(act)),
    });
    opening::open(
        opening::Shell::Question(description),
        Size::Small,
        &asked,
        window,
        cx,
    );
}

/// What a [`confirm`] does once its button is pressed.
type Act = Box<dyn FnOnce(&mut App)>;

/// The view of a [`confirm`] question: the alert itself draws its words.
struct Asked {
    question: Question,
    act: Option<Act>,
}

impl Render for Asked {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

impl Dialog for Asked {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.question.title.clone())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.question.ok.clone())
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        self.question.variant
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        if let Some(act) = self.act.take() {
            window.defer(cx, |_, cx| act(cx));
        }
        Task::ready(Ok(true))
    }
}
