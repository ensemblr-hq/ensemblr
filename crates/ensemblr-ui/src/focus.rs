//! The keyboard's way around a window, in both apps: Tab and Shift+Tab move
//! between its controls, and a ring shows which one has the keyboard.
//!
//! gpui-component's controls are tab stops already and draw their own ring.
//! A row or tile the app draws itself becomes one with [`Reachable`]: GPUI
//! then clicks it on Enter or Space, as it does any focused element with a
//! click handler.

use gpui::{
    App, Div, InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement as _,
    RenderOnce, Stateful, Styled as _, Window, actions, div, prelude::*,
};
use gpui_component::ActiveTheme as _;
use gpui_component::input::{IndentInline, OutdentInline};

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
pub struct Reachable(Stateful<Div>);

/// Turns a clickable element into a [`Reachable`] one.
pub trait Reach {
    /// The element, reachable by the keyboard.
    #[must_use]
    fn reachable(self) -> Reachable;
}

impl Reach for Stateful<Div> {
    fn reachable(self) -> Reachable {
        Reachable(self)
    }
}

impl std::fmt::Debug for Reachable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reachable")
    }
}

impl Styled for Reachable {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for Reachable {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

impl InteractiveElement for Reachable {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.0.interactivity()
    }
}

impl StatefulInteractiveElement for Reachable {}

impl RenderOnce for Reachable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let element = self.0;
        let Some(id) = Element::id(&element) else {
            return element;
        };
        let mut element = element;
        let corners = element.style().corner_radii.clone();
        let focus = window
            .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        element
            // A screen reader announces it as what it is, not the window.
            .role(gpui::Role::Button)
            .track_focus(&focus.clone().tab_stop(true))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when(ringed, |element| element.child(ring(corners, cx)))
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
        .debug_selector(|| RING.to_owned());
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
        cx.update(|window, cx| window.focus_next(cx));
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
}
