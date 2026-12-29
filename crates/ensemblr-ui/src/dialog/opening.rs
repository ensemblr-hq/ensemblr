//! One dialog's life, from the native open to the native close: the shell
//! around the view's body, Enter, the button's work, the refusal, the first
//! focus and leaving.
//!
//! gpui-component closes the newest dialog, whichever it is, so each window
//! keeps its open dialogs in order here and only ever closes the top one. A
//! dialog that is done while another covers it closes when it is uncovered.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::task::{Context as Polling, Poll, Waker};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EntityId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, WindowId, canvas, div, fill, point, px, size,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::dialog::{AlertDialog, DialogEntrance, DialogFooter};
use gpui_component::input::Enter;
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex, v_flex,
};

use super::place::{self, Spot};
use super::{BODY_FOOT, BODY_TOP, Dialog, RING_ROOM, Size, surface, width};
use crate::parts::{Dense, PrimaryAction as _};
use crate::probe::Probe as _;
use crate::settings_parts::alert;
use crate::space;
use crate::tooltip::Tipped as _;
use crate::words::msg;
use ensemblr_lang::Msg;

/// The × button's tooltip, and Cancel's words while the work runs: leaving
/// doesn't call it back.
const CLOSE: Msg = msg("ui-dialog-close");

/// The Cancel button's words.
pub(super) const CANCEL: Msg = msg("ui-dialog-cancel");

/// What a view's `submit` answers.
type Answer = Result<bool, SharedString>;

/// How the native dialog is built around the view.
pub(super) enum Shell {
    /// A dialog with the view's body in it.
    Sheet,
    /// An alert over a question, with what follows it: a click beside it
    /// doesn't dismiss it.
    Question(SharedString),
    /// An alert the user didn't open, with the view's body in it: Enter on
    /// the dialog itself presses nothing.
    Unasked,
}

/// Where a dialog stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Its button can be pressed.
    Idle,
    /// The work its button started hasn't answered.
    Working,
    /// It is to close, as soon as it is on top.
    Done,
    /// The user left it.
    Left,
}

/// What the stack needs to know of a dialog whatever its view.
struct Life {
    window: WindowId,
    spot: Spot,
    view: EntityId,
    state: Cell<State>,
    /// The dialog's own focus handle, which the native open focuses.
    own: OnceCell<FocusHandle>,
    /// The first focus still waits for the dialog to be uncovered.
    unfocused: Cell<bool>,
}

/// One open dialog. The native builder holds the only strong handle, so it
/// lives until the dialog has faded out.
struct Opening<V> {
    life: Life,
    view: Entity<V>,
    shell: FocusHandle,
    cancel: FocusHandle,
    ok: FocusHandle,
    /// The initial button variant, when the opening has a footer. Its guard
    /// also protects the backdrop through progress and retries.
    button: Option<ButtonVariant>,
    search: bool,
    /// It is an alert over a question, whose buttons are the regular size.
    question: bool,
    /// The user didn't open it: see [`Shell::Unasked`].
    unasked: bool,
    /// The button shows that its work is waited for, until the dialog is
    /// gone or the answer keeps it open.
    spinning: Cell<bool>,
    /// Why the last press was refused.
    reason: RefCell<Option<SharedString>>,
}

impl<V> Drop for Opening<V> {
    /// Forgets the dialog's place and its entry in its window's stack.
    fn drop(&mut self) {
        place::forget(self.life.spot);
        let _torn_down = STACKS.try_with(|stacks| {
            let mut stacks = stacks.borrow_mut();
            if let Some(stack) = stacks.get_mut(&self.life.window) {
                stack.retain(|entry| entry.strong_count() > 0);
                if stack.is_empty() {
                    stacks.remove(&self.life.window);
                }
            }
        });
    }
}

/// A dialog as its window's stack holds it, whatever its view.
trait Stacked {
    /// What the stack knows of it.
    fn life(&self) -> &Life;
    /// Presses its button in `window`, if it can be pressed, with `cx`.
    fn press(self: Rc<Self>, window: &mut Window, cx: &mut App);
    /// Leaves it without an answer, closing it in `window` with `cx`.
    fn leave(self: Rc<Self>, window: &mut Window, cx: &mut App);
    /// Gives the keyboard of `window` to what has it first, with `cx`.
    fn focus_first(&self, window: &mut Window, cx: &mut App);
}

thread_local! {
    /// Each window's open dialogs, the top one last.
    static STACKS: RefCell<HashMap<WindowId, Vec<Weak<dyn Stacked>>>> =
        RefCell::new(HashMap::new());
}

/// The top dialog of `window`.
fn top(window: &Window) -> Option<Rc<dyn Stacked>> {
    let id = window.window_handle().window_id();
    STACKS.with_borrow(|stacks| stacks.get(&id)?.last()?.upgrade())
}

/// Whether `life`'s dialog is the top one of `window`.
fn is_top(life: &Life, window: &Window) -> bool {
    top(window).is_some_and(|top| top.life().spot == life.spot)
}

/// Takes `top`, the top dialog of `window`, off the stack and closes it with
/// `cx`. Focus that had moved outside it stays where it was moved to, and a
/// dialog uncovered before its first focus gets it.
fn close(top: &dyn Stacked, window: &mut Window, cx: &mut App) {
    let life = top.life();
    STACKS.with_borrow_mut(|stacks| {
        if let Some(stack) = stacks.get_mut(&life.window) {
            stack.pop();
        }
    });
    let elsewhere = life
        .own
        .get()
        .filter(|own| !own.contains_focused(window, cx))
        .and_then(|_| window.focused(cx));
    window.close_dialog(cx);
    run_waiting(life.window, window, cx);
    if let Some(elsewhere) = elsewhere {
        elsewhere.focus(window, cx);
    }
    if let Some(under) = self::top(window).filter(|under| under.life().unfocused.get()) {
        window.defer(cx, move |window, cx| under.focus_first(window, cx));
    }
}

/// What [`when_clear`] holds until a window's last dialog closes.
type Waiting = Box<dyn FnOnce(&mut Window, &mut App)>;

thread_local! {
    /// What waits for each window to have no dialog.
    static WAITING: RefCell<HashMap<WindowId, Vec<Waiting>>> = RefCell::new(HashMap::new());
}

/// Runs `then` once `window` has no dialog of this module's left, after the
/// current event: at once when it has none now.
pub fn when_clear(
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    if top(window).is_none() {
        window.defer(cx, then);
        return;
    }
    let id = window.window_handle().window_id();
    WAITING.with_borrow_mut(|waiting| waiting.entry(id).or_default().push(Box::new(then)));
}

/// Hands what waits on the window of `id` to `window`'s next step, through
/// `cx`, once no dialog is left.
fn run_waiting(id: WindowId, window: &mut Window, cx: &mut App) {
    if top(window).is_some() {
        return;
    }
    for then in WAITING
        .with_borrow_mut(|waiting| waiting.remove(&id))
        .unwrap_or_default()
    {
        window.defer(cx, then);
    }
}

/// Closes, through `cx`, every done dialog at the top of `window`'s stack.
fn drain(window: &mut Window, cx: &mut App) {
    while let Some(done) = top(window).filter(|top| top.life().state.get() == State::Done) {
        close(&*done, window, cx);
    }
}

/// Opens `view` in `shell`, `size` wide, over any dialog already open in
/// `window`, with `cx`.
///
/// The first focus is given a step later, so that a menu the dialog came from
/// has first given the focus back to what it interrupted.
pub(super) fn open<V: Dialog>(
    shell: Shell,
    size: Size,
    view: &Entity<V>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, button) = view.update(cx, |view, cx| (view.title(cx), view.button(cx)));
    let opening = Rc::new(Opening {
        life: Life {
            window: window.window_handle().window_id(),
            spot: Spot::new(),
            view: view.entity_id(),
            state: Cell::new(State::Idle),
            own: OnceCell::new(),
            unfocused: Cell::new(false),
        },
        view: view.clone(),
        shell: cx.focus_handle(),
        search: title.is_none() && button.is_none(),
        cancel: cx.focus_handle().tab_stop(true),
        ok: cx.focus_handle().tab_stop(true),
        button: button
            .as_ref()
            .map(|_| view.update(cx, |view, cx| view.variant(cx))),
        question: matches!(shell, Shell::Question(_) | Shell::Unasked),
        unasked: matches!(shell, Shell::Unasked),
        spinning: Cell::new(false),
        reason: RefCell::new(None),
    });
    let parts = Parts {
        title: Part::new(&opening, Which::Title, cx),
        footer: opening
            .button
            .is_some()
            .then(|| Part::new(&opening, Which::Footer, cx)),
        search: title.is_none(),
    };
    let weak: Weak<Opening<V>> = Rc::downgrade(&opening);
    STACKS.with_borrow_mut(|stacks| stacks.entry(opening.life.window).or_default().push(weak));
    place::clear_shown(window);
    let held = Rc::clone(&opening);
    match shell {
        Shell::Sheet => window.open_dialog(cx, move |dialog, window, cx| {
            held.sheet(dialog, &parts, size, window, cx)
        }),
        Shell::Question(description) => window.open_alert_dialog(cx, move |alert, window, cx| {
            held.question(alert, &description, &parts, size, window, cx)
        }),
        Shell::Unasked => window.open_alert_dialog(cx, move |alert, window, cx| {
            held.question(alert, &SharedString::default(), &parts, size, window, cx)
        }),
    }
    if let Some(own) = window.focused(cx) {
        let _set = opening.life.own.set(own);
    }
    window.defer(cx, move |window, cx| opening.focus_first(window, cx));
}

/// Presses the button of `window`'s top dialog, for a control in its body: a
/// row clicked twice, a second way in. Runs after the current event, through
/// `cx`, so a listener may call it.
pub fn submit(window: &mut Window, cx: &mut App) {
    if let Some(top) = top(window) {
        window.defer(cx, move |window, cx| top.press(window, cx));
    }
}

/// Leaves `window`'s top dialog as Esc does, for a Cancel in its body and
/// the window's own Dismiss command. Runs after the current event, through
/// `cx`.
pub fn dismiss(window: &mut Window, cx: &mut App) {
    if let Some(top) = top(window) {
        window.defer(cx, move |window, cx| top.leave(window, cx));
    }
}

/// Whether `view`'s dialog is open and waiting for the work it submitted.
/// Its fields are off while it is, and work that must stop once the user
/// leaves asks it before its next step.
#[must_use]
pub fn working(view: EntityId) -> bool {
    STACKS.with_borrow(|stacks| {
        stacks
            .values()
            .flatten()
            .filter_map(Weak::upgrade)
            .any(|open| open.life().view == view && open.life().state.get() == State::Working)
    })
}

/// Closes `view`'s dialog in `window` through `cx`, without the user: at
/// once when it is on top, else when it is uncovered.
pub fn finish(view: EntityId, window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let found = STACKS.with_borrow(|stacks| {
        stacks
            .get(&id)?
            .iter()
            .filter_map(Weak::upgrade)
            .find(|open| open.life().view == view)
    });
    if let Some(found) = found {
        found.life().state.set(State::Done);
        drain(window, cx);
    }
}

/// The small views around the body, and which shell they are in.
struct Parts<V> {
    title: Entity<Part<V>>,
    footer: Option<Entity<Part<V>>>,
    /// No title and no buttons: the view runs edge to edge under a fixed top.
    search: bool,
}

impl<V: Dialog> Opening<V> {
    /// The native dialog around the view, `size` wide in `window`.
    fn sheet(
        self: &Rc<Self>,
        dialog: gpui_component::dialog::Dialog,
        parts: &Parts<V>,
        size: Size,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui_component::dialog::Dialog {
        let wide = width(size, window);
        let body = self.body().child(self.view.clone());
        let (confirmed, canceled) = (Rc::clone(self), Rc::clone(self));
        let dialog = dialog
            .overlay_closable(
                self.button
                    .is_none_or(|variant| variant == ButtonVariant::Primary),
            )
            .width(wide)
            .margin_top(self.life.spot.top(wide, window))
            .entrance(DialogEntrance::Fade)
            .p(px(if parts.search { 0. } else { space::DIALOG }))
            .bg(surface(cx))
            .border_color(edge(cx))
            .close_button(false)
            .on_ok(move |_, window, cx| {
                if is_top(&confirmed.life, window) {
                    cx.propagate();
                }
                false
            })
            .on_cancel(move |_, window, cx| {
                let canceled = Rc::clone(&canceled);
                window.defer(cx, move |window, cx| canceled.leave(window, cx));
                false
            });
        if parts.search {
            return dialog.child(body);
        }
        let dialog = dialog
            .title(parts.title.clone())
            .child(room(BODY_TOP))
            .child(body)
            .child(room(BODY_FOOT).child(foot_fade(surface(cx))))
            .child(self.life.spot.body_mark());
        match &parts.footer {
            Some(footer) => dialog.footer(footer.clone()),
            None => dialog,
        }
    }

    /// The native alert over a question, `size` wide in `window`, with
    /// `description` under its title.
    fn question(
        self: &Rc<Self>,
        alert: AlertDialog,
        description: &SharedString,
        parts: &Parts<V>,
        size: Size,
        window: &mut Window,
        cx: &mut App,
    ) -> AlertDialog {
        let wide = width(size, window);
        let (confirmed, canceled) = (Rc::clone(self), Rc::clone(self));
        let alert = alert
            .width(wide)
            .mt(self.life.spot.top(wide, window) - Spot::default_top(window))
            .entrance(DialogEntrance::Fade)
            .p(px(space::DIALOG))
            .bg(surface(cx))
            .border_color(edge(cx))
            .close_button(false)
            .on_ok(move |_, window, cx| {
                if is_top(&confirmed.life, window) {
                    cx.propagate();
                }
                false
            })
            .on_cancel(move |_, window, cx| {
                let canceled = Rc::clone(&canceled);
                window.defer(cx, move |window, cx| canceled.leave(window, cx));
                false
            })
            .title(parts.title.clone())
            .when(!description.is_empty(), |alert| {
                alert.description(description.clone())
            })
            .child(
                self.body()
                    .when(self.unasked, |body| body.child(self.view.clone()))
                    .child(self.life.spot.body_mark()),
            );
        match &parts.footer {
            Some(footer) => alert.footer(footer.clone()),
            None => alert,
        }
    }

    /// Wraps this opening's body so fresh field Enter actions reach the field
    /// first and held presses cannot arm controls or enter another opening.
    fn body(self: &Rc<Self>) -> gpui::Div {
        let (input, default, bubbled) = (Rc::clone(self), Rc::clone(self), Rc::clone(self));
        v_flex()
            .w_full()
            .key_context("DialogBody")
            .track_focus(&self.shell)
            .capture_key_down(move |event, window, cx| {
                if event.keystroke.key != "enter" {
                    return;
                }
                if event.is_held || !is_top(&input.life, window) {
                    cx.stop_propagation();
                } else if window.has_focused_input(cx)
                    && let Some(focus) = window.focused(cx)
                {
                    let enter = super::field_enter(&event.keystroke, cx);
                    focus.dispatch_action(&enter, window, cx);
                    cx.stop_propagation();
                }
            })
            .on_action(move |_: &Enter, window, cx| default.enter(window, cx))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "enter" && !event.is_held {
                    bubbled.enter(window, cx);
                }
            })
    }

    /// Defaults a passed Enter to this opening's idle, ready Primary button
    /// or titleless search result in `window` with `cx`. Focus must remain on
    /// its shell, a field or its exact initial control; deferred work rechecks
    /// the opening identity.
    fn enter(&self, window: &mut Window, cx: &mut App) {
        if !self.unasked
            && is_top(&self.life, window)
            && self.shell.contains_focused(window, cx)
            && (self.shell.is_focused(window)
                || window.has_focused_input(cx)
                || self
                    .view
                    .read(cx)
                    .first(cx)
                    .is_some_and(|first| first.is_focused(window)))
            && (self.button.is_some() || self.search)
            && self.variant(cx) == ButtonVariant::Primary
        {
            submit(window, cx);
        }
    }

    /// The view's button's look.
    fn variant(&self, cx: &mut App) -> ButtonVariant {
        self.view.update(cx, |view, cx| view.variant(cx))
    }

    /// Takes in the `answer` of the view's work, in `window` with `cx`. A
    /// refusal of a dialog with no buttons to say it over is a notification.
    fn settle(&self, answer: Answer, window: &mut Window, cx: &mut App) {
        if answer == Ok(true) {
            self.life.state.set(State::Done);
            drain(window, cx);
        } else {
            self.life.state.set(State::Idle);
            self.spinning.set(false);
            match answer {
                Err(why) if self.button.is_none() => {
                    window.push_notification(Notification::error(why), cx);
                }
                answer => {
                    self.reason.replace(answer.err());
                }
            }
            cx.notify(self.life.view);
        }
    }

    /// The title, with the × beside it when the dialog has no button.
    fn title(self: &Rc<Self>, cx: &mut App) -> AnyElement {
        let title = self.view.update(cx, |view, cx| view.title(cx));
        let title = title.unwrap_or_default();
        if self.button.is_some() {
            return title.into_any_element();
        }
        let closed = Rc::clone(self);
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .child(div().min_w_0().flex_1().child(title))
            .child(
                div().debug_selector(|| "dialog-close".to_owned()).child(
                    Button::new("dialog-close")
                        .outline()
                        .dense()
                        .icon(IconName::Close)
                        .tip(CLOSE)
                        .on_click(move |_, window, cx| {
                            let closed = Rc::clone(&closed);
                            window.defer(cx, move |window, cx| closed.leave(window, cx));
                        }),
                ),
            )
            .into_any_element()
    }

    /// Why the last press was refused, said over the buttons: under the body,
    /// a small window could scroll it out of sight.
    fn refusal(&self, cx: &App) -> Option<AnyElement> {
        let why = self.reason.borrow().clone()?;
        let color: Hsla = crate::theme::hues(cx).failed;
        Some(
            div()
                .debug_selector(|| "dialog-reason".to_owned())
                .child(alert(IconName::TriangleAlert, color, why, cx))
                .into_any_element(),
        )
    }

    /// Cancel and the dialog's own button, on the right. A question's are
    /// the regular size; a form's are dense.
    ///
    /// The second click of a double click on the button is not a second answer.
    fn footer(self: &Rc<Self>, cx: &mut App) -> AnyElement {
        let (canceled, submitted, captured) = (Rc::clone(self), Rc::clone(self), Rc::clone(self));
        let question = self.question;
        let (over, label, decline, ready, variant) = self.view.update(cx, |view, cx| {
            (
                view.over_buttons(cx),
                view.button(cx),
                view.decline(cx),
                view.ready(cx),
                view.variant(cx),
            )
        });
        let working = self.life.state.get() == State::Working;
        let cancel = Button::new("dialog-cancel")
            .track_focus(&self.cancel)
            .label(if working { CLOSE.get().into() } else { decline })
            .when(!question, |button| button.outline().dense())
            .on_click(move |_, window, cx| {
                let canceled = Rc::clone(&canceled);
                window.defer(cx, move |window, cx| canceled.leave(window, cx));
            });
        let ok = Button::new("dialog-ok")
            .track_focus(&self.ok)
            .label(label.unwrap_or_default())
            .loading(self.spinning.get())
            .when(!question, Dense::dense)
            .map(|button| {
                if variant == ButtonVariant::Primary {
                    button.primary_action(ready, cx)
                } else {
                    button.with_variant(variant).disabled(!ready)
                }
            })
            .on_click(move |event, window, cx| {
                if event.click_count() <= 1 {
                    let submitted = Rc::clone(&submitted);
                    window.defer(cx, move |window, cx| submitted.press(window, cx));
                }
            });
        let buttons = DialogFooter::new()
            .w_full()
            .child(
                div()
                    .debug_selector(|| "dialog-cancel".to_owned())
                    .child(cancel),
            )
            .child(
                div()
                    .debug_selector(|| "dialog-ok".to_owned())
                    .probe("dialog-ok")
                    .child(ok),
            )
            .child(self.life.spot.footer_mark());
        v_flex()
            .capture_key_down(move |event, window, cx| {
                if event.keystroke.key == "enter"
                    && (event.is_held || !is_top(&captured.life, window))
                {
                    cx.stop_propagation();
                }
            })
            .w_full()
            .gap(px(space::STACK))
            .children(over)
            .children(self.refusal(cx))
            .child(buttons)
            .into_any_element()
    }
}

impl<V: Dialog> Stacked for Opening<V> {
    fn life(&self) -> &Life {
        &self.life
    }

    /// Work already done closes the dialog at once, before anything its view
    /// deferred runs.
    fn press(self: Rc<Self>, window: &mut Window, cx: &mut App) {
        if !is_top(&self.life, window)
            || self.life.state.get() != State::Idle
            || !self.view.update(cx, |view, cx| view.ready(cx))
        {
            return;
        }
        self.life.state.set(State::Working);
        self.reason.take();
        cx.notify(self.life.view);
        let mut work = self.view.update(cx, |view, cx| view.submit(window, cx));
        if let Poll::Ready(answer) =
            Pin::new(&mut work).poll(&mut Polling::from_waker(Waker::noop()))
        {
            self.settle(answer, window, cx);
            return;
        }
        self.spinning.set(true);
        let (handle, opening) = (window.window_handle(), Rc::downgrade(&self));
        cx.spawn(async move |cx| {
            let answer = work.await;
            let _window_gone = handle.update(cx, |_, window, cx| {
                answered(opening.upgrade().as_deref(), answer, window, cx);
            });
        })
        .detach();
    }

    /// Leaves this opening in `window` using `cx` only while it is topmost.
    fn leave(self: Rc<Self>, window: &mut Window, cx: &mut App) {
        let state = self.life.state.get();
        if !is_top(&self.life, window) || !matches!(state, State::Idle | State::Working) {
            return;
        }
        self.view.update(cx, |view, cx| view.dismissed(window, cx));
        self.life.state.set(State::Left);
        cx.notify(self.life.view);
        close(&*self, window, cx);
        drain(window, cx);
    }

    /// Focuses this opening's initial control in `window` using `cx`,
    /// waiting when another opening covers it.
    fn focus_first(&self, window: &mut Window, cx: &mut App) {
        let covered = !is_top(&self.life, window);
        self.life.unfocused.set(covered);
        if covered {
            return;
        }
        let guarded = self.button.is_some() && self.variant(cx) != ButtonVariant::Primary;
        let first = self
            .view
            .read(cx)
            .first(cx)
            .or_else(|| guarded.then(|| self.cancel.clone()))
            .unwrap_or_else(|| self.shell.clone());
        first.focus(window, cx);
    }
}

/// Takes in the `answer` of work that was waited for, in `window` with `cx`.
/// `opening` is gone once its dialog has faded out; a refusal the user can no
/// longer read in the dialog is a notification.
fn answered<V: Dialog>(
    opening: Option<&Opening<V>>,
    answer: Answer,
    window: &mut Window,
    cx: &mut App,
) {
    match opening.map(|opening| (opening, opening.life.state.get())) {
        Some((opening, State::Working)) => opening.settle(answer, window, cx),
        Some((_, State::Idle | State::Done)) => {}
        Some((_, State::Left)) | None => {
            if let Err(why) = answer {
                window.push_notification(Notification::error(why), cx);
            }
        }
    }
}

/// Which part of the shell a [`Part`] draws.
#[derive(Debug, Clone, Copy)]
enum Which {
    Title,
    Footer,
}

/// A part of the shell that follows the dialog's view, so that a notify
/// redraws it.
struct Part<V> {
    opening: Weak<Opening<V>>,
    which: Which,
    _follows: Subscription,
}

impl<V: Dialog> Part<V> {
    /// The part `which` of `opening`'s shell.
    fn new(opening: &Rc<Opening<V>>, which: Which, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            opening: Rc::downgrade(opening),
            which,
            _follows: cx.observe(&opening.view, |_, _, cx| cx.notify()),
        })
    }
}

impl<V: Dialog> Render for Part<V> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(opening) = self.opening.upgrade() else {
            return div().into_any_element();
        };
        match self.which {
            Which::Title => opening.title(cx),
            Which::Footer => opening.footer(cx),
        }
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

/// The fade into `surface` over the last lines of a body that runs on under
/// its foot, as in a low window; nothing at the body's end.
///
/// It stands in the last row of the body, whose clip says where the foot is,
/// and paints there over the rows before it.
fn foot_fade(surface: Hsla) -> impl IntoElement {
    canvas(
        |bounds, window, _| {
            let clip = window.content_mask().bounds;
            (bounds.bottom() > clip.bottom() + px(1.)).then_some(clip)
        },
        move |_, clip, window, _| {
            let Some(clip) = clip else { return };
            let tall = px(crate::chrome::OVERLAY_FADE);
            let foot = Bounds::new(
                point(clip.left(), clip.bottom() - tall),
                size(clip.size.width, tall),
            );
            window.paint_quad(fill(foot, crate::chrome::fade_fill(surface)));
        },
    )
    .size_full()
}

/// [`RING_ROOM`] of empty height, inside the body's clip.
fn room(selector: &'static str) -> gpui::Div {
    div()
        .flex_none()
        .h(px(RING_ROOM))
        .debug_selector(move || selector.to_owned())
}
