use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _, Render,
    SharedString, Styled as _, Task, TestAppContext, VisualTestContext, Window, div, point, px,
};
use gpui_component::WindowExt as _;
use gpui_component::button::ButtonVariant;
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use tokio::sync::oneshot;

use super::{Dialog, Size, clamped, dismiss, open as show, working};

type Answer = Result<bool, SharedString>;

/// A dialog's view whose work and answers a test sets.
struct Probe {
    name: &'static str,
    field: Entity<InputState>,
    multiline: Entity<TextareaState>,
    radio: crate::settings_parts::choices::RadioFocus,
    button: bool,
    ready: bool,
    variant: ButtonVariant,
    /// Whether its field takes the keyboard first.
    field_first: bool,
    /// What a press waits for; with none, it answers `now`.
    later: Option<oneshot::Receiver<Answer>>,
    now: Answer,
    /// Where a press sends the keyboard.
    focuses: Option<FocusHandle>,
    /// The dialog a press opens once this one is gone.
    opens: Option<Entity<Probe>>,
    presses: usize,
    child: FocusHandle,
    choices: usize,
    /// One entry per dismissal: whether the work still counted as under way.
    dismissals: Rc<RefCell<Vec<bool>>>,
}

impl Render for Probe {
    /// Draws the field and the Rebase control with this test context.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let name = self.name;
        let choose = cx.weak_entity();
        let menu = choose.clone();
        div()
            .debug_selector(move || name.to_owned())
            .when(name != "multiline", |body| {
                body.child(Input::new(&self.field))
            })
            .when(name == "multiline", |body| {
                body.child(Textarea::new(&self.multiline))
            })
            .when(name == "radio", |body| {
                body.child(crate::settings_parts::choices::radios(
                    crate::settings_parts::choices::Radios {
                        id: "radio",
                        focus: &self.radio,
                        chosen: Some(0),
                        locked: false,
                    },
                    vec![crate::settings_parts::choices::Choice {
                        label: "Choice".into(),
                        detail: "".into(),
                        enabled: true,
                    }],
                    move |_, _, cx| {
                        let _gone = choose.update(cx, |probe, _| probe.choices += 1);
                    },
                    window,
                    cx,
                ))
            })
            .when(name == "menu", |body| {
                body.child(crate::settings_parts::choices::picker(
                    "menu",
                    "Choose",
                    false,
                    vec![crate::settings_parts::choices::Pick {
                        label: "Choice".into(),
                        detail: "".into(),
                        checked: false,
                    }],
                    move |_, _, cx| {
                        let _gone = menu.update(cx, |probe, _| probe.choices += 1);
                    },
                ))
            })
            .child(
                gpui_component::button::Button::new("child")
                    .track_focus(&self.child)
                    .label("Rebase")
                    .on_click(cx.listener(|probe, _, _, _| probe.choices += 1)),
            )
    }
}

impl Dialog for Probe {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        (self.name != "search").then(|| self.name.into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        self.button.then(|| "Go".into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.ready
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        self.variant
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> Task<Answer> {
        self.presses += 1;
        if let Some(focuses) = &self.focuses {
            focuses.focus(window, cx);
        }
        if let Some(next) = self.opens.take() {
            window.defer(cx, move |window, cx| {
                show(Size::Small, &next, window, cx);
            });
        }
        match self.later.take() {
            Some(later) => cx.spawn(async move |_, _| later.await.unwrap_or(Ok(false))),
            None => Task::ready(self.now.clone()),
        }
    }

    fn first(&self, cx: &gpui::App) -> Option<FocusHandle> {
        self.field_first.then(|| {
            if self.name == "multiline" {
                self.multiline.focus_handle(cx)
            } else {
                self.field.focus_handle(cx)
            }
        })
    }

    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.dismissals.borrow_mut().push(working(cx.entity_id()));
    }
}

/// What lies under the dialogs: something else to hold the keyboard.
struct Behind {
    handle: FocusHandle,
}

impl Render for Behind {
    /// Draws the outside focus target with the supplied render context.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().track_focus(&self.handle)
    }
}

/// A window with the dialog layer over `Behind`, its motion reduced.
fn window(cx: &mut TestAppContext) -> (Entity<Behind>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let behind = Rc::new(RefCell::new(None));
    let made = Rc::clone(&behind);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let body = cx.new(|cx| Behind {
            handle: cx.focus_handle(),
        });
        made.replace(Some(body.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    let behind = behind.borrow_mut().take().expect("the body was built");
    (behind, window)
}

/// Draws until what was deferred has happened and shows.
fn settle(window: &mut VisualTestContext) {
    for _ in 0..3 {
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// A probe called `name`, changed by `set`, open in `window`.
fn probe(
    window: &mut VisualTestContext,
    name: &'static str,
    set: impl FnOnce(&mut Probe),
) -> Entity<Probe> {
    let probe = unopened(window, name, set);
    let shown = probe.clone();
    window.update(|window, cx| show(Size::Small, &shown, window, cx));
    settle(window);
    probe
}

/// A probe called `name`, changed by `set`, not opened.
fn unopened(
    window: &mut VisualTestContext,
    name: &'static str,
    set: impl FnOnce(&mut Probe),
) -> Entity<Probe> {
    window.update(|window, cx| {
        let field = cx.new(|cx| InputState::new(window, cx));
        let multiline = cx.new(|cx| TextareaState::new(window, cx));
        cx.new(|cx| {
            let mut probe = Probe {
                name,
                field,
                multiline,
                radio: crate::settings_parts::choices::RadioFocus::new(cx),
                button: true,
                ready: true,
                variant: ButtonVariant::Primary,
                field_first: true,
                later: None,
                now: Ok(true),
                focuses: None,
                opens: None,
                presses: 0,
                child: cx.focus_handle().tab_stop(true),
                choices: 0,
                dismissals: Rc::default(),
            };
            set(&mut probe);
            probe
        })
    })
}

/// Returns whether `selector` is drawn in `window`.
fn shows(window: &mut VisualTestContext, selector: &'static str) -> bool {
    window.debug_bounds(selector).is_some()
}

/// Clicks `selector` in `window` and draws its deferred changes.
fn click(window: &mut VisualTestContext, selector: &'static str) {
    let at = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
        .center();
    window.simulate_click(at, Modifiers::none());
    settle(window);
}

/// Enter as a key press and release, so a focused button takes it.
fn enter(window: &mut VisualTestContext) {
    let keystroke = Keystroke::parse("enter").expect("enter parses");
    window.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    window.simulate_event(KeyUpEvent { keystroke });
    settle(window);
}

/// Sends `keys` into `window` and draws its deferred changes.
fn keys(window: &mut VisualTestContext, keys: &str) {
    window.simulate_keystrokes(keys);
    settle(window);
}

/// Returns whether `window` still has a dialog.
fn open(window: &mut VisualTestContext) -> bool {
    window.update(gpui_component::WindowExt::has_active_dialog)
}

/// Returns how many submissions `probe` received in `window`.
fn presses(window: &mut VisualTestContext, probe: &Entity<Probe>) -> usize {
    probe.read_with(window, |probe, _| probe.presses)
}

/// Makes the next press of `probe` wait, and returns how to answer it.
fn hold(window: &mut VisualTestContext, probe: &Entity<Probe>) -> oneshot::Sender<Answer> {
    let (sender, receiver) = oneshot::channel();
    probe.update(window, |probe, _| probe.later = Some(receiver));
    sender
}

/// Answers `sender` with `answer` and draws the result in `window`.
fn answer(window: &mut VisualTestContext, sender: oneshot::Sender<Answer>, answer: Answer) {
    sender.send(answer).expect("the dialog waits");
    settle(window);
}

#[gpui::test]
fn enter_and_the_button_start_the_work_once(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    for button_first in [true, false] {
        let dialog = probe(window, "once", |_| {});
        let answered = hold(window, &dialog);
        if button_first {
            click(window, "dialog-ok");
            keys(window, "enter");
        } else {
            keys(window, "enter");
            click(window, "dialog-ok");
        }
        assert_eq!(presses(window, &dialog), 1);
        answer(window, answered, Ok(true));
        assert!(!open(window));
    }

    let off = probe(window, "off", |probe| probe.ready = false);
    click(window, "dialog-ok");
    keys(window, "enter");
    window.update(super::submit);
    settle(window);
    assert_eq!(presses(window, &off), 0);
    assert!(open(window));
}

#[gpui::test]
fn a_refusal_keeps_the_dialog_and_its_words(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let dialog = probe(window, "refused", |probe| probe.now = Err("no".into()));
    window.simulate_input("kept");
    keys(window, "enter");

    assert!(shows(window, "dialog-reason"));
    let typed = dialog.read_with(window, |probe, cx| probe.field.read(cx).value());
    assert_eq!(typed, "kept");

    let _waits = hold(window, &dialog);
    keys(window, "enter");
    assert!(!shows(window, "dialog-reason"));
}

#[gpui::test]
fn a_finished_dialog_waits_under_another(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let other = window.cx.add_window(|window, cx| {
        let body = cx.new(|cx| Behind {
            handle: cx.focus_handle(),
        });
        gpui::base::Root::new(body, window, cx)
    });
    let mut other = VisualTestContext::from_window(other.into(), &window.cx);
    let elsewhere = probe(&mut other, "elsewhere", |_| {});

    let first = probe(window, "first", |_| {});
    let first_answer = hold(window, &first);
    keys(window, "enter");
    let second = probe(window, "second", |_| {});
    let second_answer = hold(window, &second);
    keys(window, "enter");
    probe(window, "third", |_| {});

    answer(window, first_answer, Ok(true));
    answer(window, second_answer, Ok(true));
    assert!(shows(window, "first") && shows(window, "second") && shows(window, "third"));

    keys(window, "escape");
    assert!(!open(window));
    assert!(open(&mut other));
    assert_eq!(presses(&mut other, &elsewhere), 0);
}

#[gpui::test]
fn an_answer_after_leaving_closes_nothing(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    window.update(|_, cx| cx.set_reduce_motion(false));

    let left = probe(window, "left", |_| {});
    let answered = hold(window, &left);
    keys(window, "enter");
    keys(window, "escape");
    probe(window, "next", |_| {});
    answer(window, answered, Ok(true));
    assert!(shows(window, "next"));
    keys(window, "escape");

    let refused = probe(window, "refused late", |_| {});
    let answered = hold(window, &refused);
    keys(window, "enter");
    keys(window, "escape");
    answer(window, answered, Err("too late".into()));
    let said = window.update(|window, cx| window.notifications(cx).len());
    assert_eq!(said, 1);
}

/// A way out of a dialog: its name, whether its probe has a button, and the
/// gesture.
type Way = (&'static str, bool, fn(&mut VisualTestContext));

#[gpui::test]
fn every_way_out_says_so_once(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let ways: [Way; 5] = [
        ("cancel", true, |window| click(window, "dialog-cancel")),
        ("close", false, |window| click(window, "dialog-close")),
        ("escape", true, |window| keys(window, "escape")),
        ("backdrop", true, |window| {
            window.simulate_click(point(px(5.), px(300.)), Modifiers::none());
            settle(window);
        }),
        ("dismiss", true, |window| {
            window.update(dismiss);
            window.update(dismiss);
            settle(window);
        }),
    ];
    for (name, button, leave) in ways {
        let dialog = probe(window, "way out", |probe| probe.button = button);
        let dismissals = dialog.read_with(window, |probe, _| Rc::clone(&probe.dismissals));
        let _waits = button.then(|| {
            let waits = hold(window, &dialog);
            keys(window, "enter");
            assert_eq!(presses(window, &dialog), 1, "{name}");
            waits
        });
        leave(window);
        assert!(!open(window), "{name}");
        assert_eq!(*dismissals.borrow(), [button], "{name}");
    }
}

#[gpui::test]
fn enter_never_presses_a_danger_button_it_isnt_on(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    for variant in [ButtonVariant::Danger, ButtonVariant::Secondary] {
        let guard = |probe: &mut Probe| {
            probe.variant = variant;
            probe.field_first = false;
        };
        let left = probe(window, "guarded", guard);
        enter(window);
        assert_eq!(presses(window, &left), 0);
        assert!(!open(window), "Enter on the first focus cancels");

        let pressed = probe(window, "guarded", guard);
        keys(window, "tab");
        enter(window);
        assert_eq!(presses(window, &pressed), 1);
        assert!(!open(window));
    }
}

#[gpui::test]
fn a_dialog_opened_by_a_submit_stays_open(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let next = unopened(window, "next", |_| {});
    probe(window, "opener", |probe| probe.opens = Some(next));
    keys(window, "enter");
    assert!(shows(window, "next"));
    assert!(!shows(window, "opener"));
}

#[gpui::test]
fn the_first_focus_survives_the_menu_it_came_from(cx: &mut TestAppContext) {
    let (behind, window) = window(cx);
    let dialog = unopened(window, "named", |_| {});
    let menu_was_over = behind.read_with(window, |behind, _| behind.handle.clone());
    let shown = dialog.clone();
    window.update(|window, cx| {
        show(Size::Small, &shown, window, cx);
        menu_was_over.focus(window, cx);
    });
    settle(window);
    window.simulate_input("typed");
    let typed = dialog.read_with(window, |probe, cx| probe.field.read(cx).value());
    assert_eq!(typed, "typed");
}

#[gpui::test]
fn focus_moved_elsewhere_stays_there(cx: &mut TestAppContext) {
    let (behind, window) = window(cx);
    let elsewhere = behind.read_with(window, |behind, _| behind.handle.clone());
    let target = elsewhere.clone();
    probe(window, "moves", |probe| probe.focuses = Some(target));
    keys(window, "enter");
    assert!(!open(window));
    assert!(window.update(|window, _| elsewhere.is_focused(window)));
}

#[gpui::test]
fn working_ends_when_the_user_leaves(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let dialog = probe(window, "busy", |_| {});
    let id = dialog.entity_id();
    assert!(!working(id));
    let _waits = hold(window, &dialog);
    keys(window, "enter");
    assert!(working(id));
    keys(window, "escape");
    assert!(!working(id));
    assert!(!working(unopened(window, "never", |_| {}).entity_id()));
}

#[test]
fn a_dialog_keeps_its_width_until_the_window_is_too_narrow() {
    assert_eq!(clamped(Size::Medium, px(1440.)), px(560.));
    assert_eq!(clamped(Size::Large, px(600.)), px(552.));
    assert_eq!(clamped(Size::Small, px(10.)), px(0.));
}

#[gpui::test]
fn enter_on_a_body_button_only_chooses_that_button(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let dialog = probe(window, "merge", |_| {});
    let child = dialog.read_with(window, |probe, _| probe.child.clone());
    window.update(|window, cx| child.focus(window, cx));
    enter(window);
    assert_eq!(presses(window, &dialog), 0);
    assert_eq!(dialog.read_with(window, |probe, _| probe.choices), 1);
    assert!(open(window));
}

#[gpui::test]
fn a_guarded_sheet_keeps_pending_work_when_the_backdrop_is_pressed(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let guarded = probe(window, "guarded", |probe| {
        probe.variant = ButtonVariant::Danger;
        probe.field_first = false;
    });
    let _answer = hold(window, &guarded);
    click(window, "dialog-ok");
    guarded.update(window, |probe, _| probe.variant = ButtonVariant::Primary);
    window.simulate_click(point(px(5.), px(300.)), Modifiers::none());
    settle(window);
    assert!(working(guarded.entity_id()));
    assert!(open(window));
    keys(window, "escape");
    assert!(!open(window));
    assert_eq!(
        guarded.read_with(window, |probe, _| probe.dismissals.borrow().len()),
        1
    );
}

#[gpui::test]
fn a_titled_buttonless_view_and_external_focus_have_no_default(cx: &mut TestAppContext) {
    let (behind, window) = window(cx);
    let view = probe(window, "view", |probe| {
        probe.button = false;
        probe.field_first = false;
    });
    enter(window);
    assert_eq!(presses(window, &view), 0);
    assert!(open(window));
    let outside = behind.read_with(window, |behind, _| behind.handle.clone());
    window.update(|window, cx| outside.focus(window, cx));
    enter(window);
    assert_eq!(presses(window, &view), 0);
    window.update(dismiss);
    settle(window);
    let search = probe(window, "search", |probe| probe.button = false);
    enter(window);
    assert_eq!(presses(window, &search), 1);
}

#[gpui::test]
fn multiline_editing_and_radio_choice_never_submit(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let multiline = probe(window, "multiline", |_| {});
    enter(window);
    assert_eq!(presses(window, &multiline), 0);
    assert_eq!(
        multiline.read_with(window, |probe, cx| probe.multiline.read(cx).value()),
        "\n"
    );
    keys(window, "escape");
    let radio = probe(window, "radio", |_| {});
    let focus = radio.read_with(window, |probe, _| probe.radio.handle().clone());
    window.update(|window, cx| focus.focus(window, cx));
    enter(window);
    assert_eq!(radio.read_with(window, |probe, _| probe.choices), 1);
    assert_eq!(presses(window, &radio), 0);
}

#[gpui::test]
fn an_open_picker_owns_enter_before_the_dialog(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let menu = probe(window, "menu", |_| {});
    click(window, "menu");
    keys(window, "down");
    enter(window);
    assert_eq!(menu.read_with(window, |probe, _| probe.choices), 1);
    assert_eq!(presses(window, &menu), 0);
}

#[gpui::test]
fn held_enter_cannot_submit_a_dialog_opened_by_the_fresh_press(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let next = unopened(window, "next", |_| {});
    let shown = next.clone();
    let first = probe(window, "opener", |probe| probe.opens = Some(shown));
    keys(window, "enter");
    window.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").expect("Enter"),
        is_held: true,
        prefer_character_input: false,
    });
    settle(window);
    assert_eq!(presses(window, &first), 1);
    assert_eq!(presses(window, &next), 0);
}

#[gpui::test]
fn a_covered_footer_cannot_submit_its_neighbour(cx: &mut TestAppContext) {
    let (_, window) = window(cx);
    let lower = probe(window, "lower", |_| {});
    window.update(Window::focus_prev);
    settle(window);
    let footer = window.update(|window, cx| window.focused(cx).expect("footer focus"));
    let upper = probe(window, "upper", |_| {});
    window.update(|window, cx| footer.focus(window, cx));
    enter(window);
    assert_eq!(presses(window, &upper), 0);
    assert_eq!(presses(window, &lower), 0);
}

#[gpui::test]
fn a_field_action_after_focus_left_has_no_default(cx: &mut TestAppContext) {
    let (behind, window) = window(cx);
    let shown = probe(window, "primary", |_| {});
    let field = shown.read_with(window, |probe, cx| probe.field.focus_handle(cx));
    let outside = behind.read_with(window, |behind, _| behind.handle.clone());
    for external in [true, false] {
        window.update(|window, cx| {
            if external {
                outside.focus(window, cx);
            } else {
                window.blur(cx);
            }
            field.dispatch_action(
                &gpui_component::input::Enter {
                    secondary: false,
                    shift: false,
                },
                window,
                cx,
            );
        });
        settle(window);
        assert_eq!(presses(window, &shown), 0);
    }
}
