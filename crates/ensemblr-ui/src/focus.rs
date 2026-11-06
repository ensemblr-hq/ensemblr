//! The keyboard's way around a window, in both apps: Tab and Shift+Tab move
//! between its controls, and a ring shows which one has the keyboard.
//!
//! gpui-component's controls are tab stops already and draw their own ring.
//! A row or tile the app draws itself becomes one with [`Reachable`]: GPUI
//! then clicks it on Enter or Space, as it does any focused element with a
//! click handler.

use gpui::{
    App, Div, FocusHandle, InteractiveElement, IntoElement, KeyBinding, MouseButton, RenderOnce,
    Stateful, Styled as _, Window, actions, div, prelude::*,
};
use gpui_component::ActiveTheme as _;
use gpui_component::input::{IndentInline, OutdentInline};

use crate::probe::Probe as _;

actions!(
    ensemblr_focus,
    [
        /// Moves the keyboard to the window's next control.
        FocusNext,
        /// Moves the keyboard to the window's previous control.
        FocusPrevious
    ]
);

/// Binds Tab and Shift+Tab. A view that steps through its own parts on Tab
/// (the Question card, the share picker) handles these actions itself; it
/// sits deeper than the window's root, so it hears them first.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    // With nothing focused the press reaches only the window's root, above
    // the views that move the keyboard: the app moves it instead. GPUI holds
    // the window while it dispatches, so the move waits for it.
    cx.on_action(|_: &FocusNext, cx| move_in_active_window(cx, true));
    cx.on_action(|_: &FocusPrevious, cx| move_in_active_window(cx, false));
}

/// Moves the keyboard to the active window's next control, or its
/// previous one, once GPUI lets go of the window.
fn move_in_active_window(cx: &mut App, forward: bool) {
    let Some(window) = cx.active_window() else {
        return;
    };
    cx.defer(move |cx| {
        let moved = window.update(cx, |_, window, cx| {
            if forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
        });
        if moved.is_err() {
            tracing::debug!("the window that took Tab closed before the keyboard moved");
        }
    });
}

/// A window's root moves the keyboard on [`FocusNext`] and [`FocusPrevious`],
/// and on the indent actions a text field takes Tab for and passes on when
/// it has nothing to indent (one line, or not code).
pub trait TabStops: InteractiveElement + Sized {
    /// Handles Tab and Shift+Tab for the whole window.
    #[must_use]
    fn tab_stops(self) -> Self {
        self.on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .on_action(|_: &IndentInline, window, cx| window.focus_next(cx))
            .on_action(|_: &OutdentInline, window, cx| window.focus_prev(cx))
    }
}

impl<T: InteractiveElement> TabStops for T {}

/// A list of [`Reachable`] rows: ↑ and ↓ move the keyboard to the row
/// before or after, as Shift+Tab and Tab do, and Enter clicks it.
pub trait ArrowKeys: InteractiveElement + Sized {
    /// ↑ and ↓ move between the rows inside.
    #[must_use]
    fn arrow_keys(self) -> Self {
        self.on_key_down(|event, window, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            match event.keystroke.key.as_str() {
                "up" => window.focus_prev(cx),
                "down" => window.focus_next(cx),
                _ => return,
            }
            cx.stop_propagation();
        })
    }
}

impl<T: InteractiveElement> ArrowKeys for T {}

/// A clickable row or tile that the keyboard reaches too: a tab stop, clicked
/// by Enter or Space, ringed while the keyboard is on it, a button to a
/// screen reader. A press of the
/// pointer leaves the keyboard where it was, so clicking a row doesn't take
/// it from the composer.
#[derive(IntoElement)]
pub struct Reachable {
    element: Stateful<Div>,
    /// The view's own handle, when it needs to know where the keyboard is.
    focus: Option<FocusHandle>,
    /// A press of the pointer gives it the keyboard.
    taking_focus: bool,
}

/// Turns a clickable element into a [`Reachable`] one.
pub trait Reach {
    /// The element, reachable by the keyboard.
    #[must_use]
    fn reachable(self) -> Reachable;

    /// The element, reachable by the keyboard through `focus`, a handle the
    /// view keeps: it can then ask [`keyboard_within`] whether to show what
    /// otherwise shows only under the pointer.
    #[must_use]
    fn reachable_by(self, focus: &FocusHandle) -> Reachable;
}

impl Reach for Stateful<Div> {
    fn reachable(self) -> Reachable {
        Reachable {
            element: self,
            focus: None,
            taking_focus: false,
        }
    }

    fn reachable_by(self, focus: &FocusHandle) -> Reachable {
        Reachable {
            focus: Some(focus.clone()),
            ..self.reachable()
        }
    }
}

impl Reachable {
    /// A press of the pointer gives it the keyboard too, as a list's row
    /// takes it in a native list, so ↑ and ↓ go on from the row clicked.
    #[must_use]
    pub fn taking_focus(self) -> Self {
        Self {
            taking_focus: true,
            ..self
        }
    }
}

/// Whether the keyboard is on `focus` or on a control inside it, moved
/// there by a key: what a row shows its hover-only controls for, so Tab
/// can reach them (a hidden control is never a tab stop).
pub fn keyboard_within(focus: &FocusHandle, window: &Window, cx: &App) -> bool {
    focus.contains_focused(window, cx) && window.last_input_was_keyboard()
}

impl std::fmt::Debug for Reachable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reachable")
    }
}

impl Styled for Reachable {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.element.style()
    }
}

impl ParentElement for Reachable {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.element.extend(elements);
    }
}

impl InteractiveElement for Reachable {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.element.interactivity()
    }
}

impl StatefulInteractiveElement for Reachable {}

impl RenderOnce for Reachable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            element,
            focus,
            taking_focus,
        } = self;
        let Some(id) = Element::id(&element) else {
            return element;
        };
        let focus = focus.unwrap_or_else(|| {
            window
                .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let element = element
            // A screen reader announces it as what it is, not the window.
            .role(gpui::Role::Button)
            .track_focus(&focus.clone().tab_stop(true))
            .when(!taking_focus, |element| {
                element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            });
        ring_when_on(element, &focus, window, cx)
    }
}

/// `element` wearing the keyboard ring while the keyboard is on `focus`,
/// moved there by a key: for a card or panel that takes the keyboard
/// itself rather than through a row. `element` must be `relative`.
pub fn ring_when_on<E: Styled + ParentElement>(
    mut element: E,
    focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> E {
    if focus.is_focused(window) && window.last_input_was_keyboard() {
        let corners = element.style().corner_radii.clone();
        element.child(ring(corners, cx))
    } else {
        element
    }
}

/// The ring a control the keyboard is on wears: the theme's ring color just
/// inside its edge, with the control's own corners, so a list that clips
/// its rows can't cut it off.
fn ring(corners: gpui::CornersRefinement<gpui::AbsoluteLength>, cx: &App) -> Div {
    let mut ring = div()
        .absolute()
        .inset_0()
        .border_2()
        .border_color(cx.theme().ring)
        .debug_selector(|| RING.to_owned())
        .probe(RING);
    ring.style().corner_radii = corners;
    ring
}

/// The ring's name for tests and snapshots.
pub const RING: &str = "keyboard-ring";

#[cfg(test)]
mod tests {
    use gpui::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, Styled as _, TestAppContext, Window, div, point, px,
    };
    use gpui_component::menu::{ContextMenuExt as _, PopupMenuItem};

    use super::Reach as _;

    /// A row with a right-click menu, made reachable when `reach`.
    struct Row {
        reach: bool,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let row = div().id("row").size(px(120.));
            let menu =
                |menu: gpui_component::menu::PopupMenu, _: &mut Window, _: &mut Context<'_, _>| {
                    menu.item(PopupMenuItem::new("Rename"))
                        .item(PopupMenuItem::new("Delete"))
                };
            let row = if self.reach {
                row.reachable().context_menu(menu).into_any_element()
            } else {
                row.context_menu(menu).into_any_element()
            };
            div().size_full().child(row)
        }
    }

    fn right_click(reach: bool, cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let row = cx.new(|_| Row { reach });
            gpui::base::Root::new(row, window, cx)
        });
        cx.run_until_parked();
        let at = point(px(10.), px(10.));
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }

    #[gpui::test]
    fn a_plain_rows_menu_opens(cx: &mut TestAppContext) {
        right_click(false, cx);
    }

    #[gpui::test]
    fn a_reachable_rows_menu_opens(cx: &mut TestAppContext) {
        right_click(true, cx);
    }

    /// Two reachable rows in a list that takes the arrows.
    struct List;

    impl Render for List {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            use super::ArrowKeys as _;
            use gpui::StatefulInteractiveElement as _;
            div()
                .size_full()
                .arrow_keys()
                .children((0_usize..2).map(|at| {
                    div()
                        .id(("row", at))
                        .size(px(40.))
                        .on_click(|_, _, _| {})
                        .reachable()
                }))
        }
    }

    #[gpui::test]
    fn down_and_up_move_the_keyboard_between_rows(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let list = cx.new(|_| List);
            gpui::base::Root::new(list, window, cx)
        });
        cx.run_until_parked();
        cx.update(Window::focus_next);
        cx.run_until_parked();
        let first = cx.update(|window, cx| window.focused(cx));
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        let second = cx.update(|window, cx| window.focused(cx));
        assert_ne!(first, second, "down moved on");
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
        assert_eq!(cx.update(|window, cx| window.focused(cx)), first);
    }

    /// A reachable row that counts its clicks, through a handle the view
    /// keeps, taking the keyboard on a press when `taking`, with a button
    /// inside.
    struct Kept {
        focus: gpui::FocusHandle,
        inner: gpui::FocusHandle,
        taking: bool,
        clicks: std::rc::Rc<std::cell::Cell<u32>>,
    }

    impl Render for Kept {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            use gpui::StatefulInteractiveElement as _;
            let clicks = self.clicks.clone();
            let inner = self.inner.clone().tab_stop(true);
            let row = div()
                .id("kept")
                .size(px(80.))
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child(div().id("inner").size(px(20.)).track_focus(&inner))
                .reachable_by(&self.focus);
            let row = if self.taking { row.taking_focus() } else { row };
            div().size_full().child(row)
        }
    }

    fn kept(
        taking: bool,
        cx: &mut TestAppContext,
    ) -> (
        gpui::FocusHandle,
        std::rc::Rc<std::cell::Cell<u32>>,
        &mut gpui::VisualTestContext,
    ) {
        cx.update(gpui_component::init);
        let (focus, inner) = cx.update(|cx| (cx.focus_handle(), cx.focus_handle()));
        let clicks = std::rc::Rc::default();
        let view = Kept {
            focus: focus.clone(),
            inner,
            taking,
            clicks: std::rc::Rc::clone(&clicks),
        };
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| view);
            gpui::base::Root::new(view, window, cx)
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (focus, clicks, cx)
    }

    fn drawn(cx: &mut gpui::VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }

    /// Presses and lets go of `key`, as a keyboard does: GPUI clicks on the
    /// release, which `simulate_keystrokes` doesn't send.
    fn press(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.simulate_keystrokes(key);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });
        drawn(cx);
    }

    #[gpui::test]
    fn enter_and_space_click_the_row_the_keyboard_is_on(cx: &mut TestAppContext) {
        let (focus, clicks, cx) = kept(false, cx);
        cx.update(|window, cx| window.focus(&focus, cx));
        drawn(cx);
        press("enter", cx);
        press("space", cx);
        assert_eq!(clicks.get(), 2);
    }

    #[gpui::test]
    fn a_press_leaves_the_keyboard_where_it_was_unless_the_row_takes_it(cx: &mut TestAppContext) {
        for taking in [false, true] {
            let mut app = cx.clone();
            let (focus, _, cx) = kept(taking, &mut app);
            let at = point(px(70.), px(70.));
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            let has = cx.update(|window, _| focus.is_focused(window));
            assert_eq!(has, taking, "taking_focus is {taking}");
        }
    }

    #[gpui::test]
    fn the_keyboard_is_within_a_row_on_a_control_inside_it(cx: &mut TestAppContext) {
        let (focus, _, cx) = kept(false, cx);
        cx.update(|window, cx| window.focus(&focus, cx));
        drawn(cx);
        cx.simulate_keystrokes("tab");
        drawn(cx);
        let (on_row, within) = cx.update(|window, cx| {
            (
                focus.is_focused(window),
                super::keyboard_within(&focus, window, cx),
            )
        });
        assert!(!on_row, "Tab moved on to the button inside");
        assert!(within, "the keyboard is still within the row");
    }

    /// A list that takes the arrows, its row with a menu whose items count
    /// which ran.
    struct MenuList {
        ran: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>,
    }

    impl Render for MenuList {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            use super::ArrowKeys as _;
            let ran = self.ran.clone();
            div().size_full().arrow_keys().child(
                div()
                    .id("row")
                    .size(px(120.))
                    .reachable()
                    .context_menu(move |menu, _, _| {
                        let (first, second) = (ran.clone(), ran.clone());
                        menu.item(
                            PopupMenuItem::new("First")
                                .on_click(move |_, _, _| first.borrow_mut().push("First")),
                        )
                        .item(
                            PopupMenuItem::new("Second")
                                .on_click(move |_, _, _| second.borrow_mut().push("Second")),
                        )
                    }),
            )
        }
    }

    #[gpui::test]
    fn the_arrows_reach_a_menu_open_inside_a_list_that_takes_them(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let ran = std::rc::Rc::default();
        let list = MenuList {
            ran: std::rc::Rc::clone(&ran),
        };
        let (_, cx) = cx.add_window_view(|window, cx| {
            let list = cx.new(|_| list);
            gpui::base::Root::new(list, window, cx)
        });
        cx.update(|window, _| window.activate_window());
        drawn(cx);
        let at = point(px(10.), px(10.));
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        drawn(cx);
        cx.simulate_keystrokes("down down enter");
        drawn(cx);
        assert_eq!(
            *ran.borrow(),
            ["Second"],
            "↓ moved through the menu, not the list"
        );
    }
}
