//! A Workspace's menu, opened where the user right-clicked or, from the
//! keyboard, beside its card, and closed when it is dismissed. The sidebar
//! and the Board open it the same way; its items come from the table.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, DismissEvent, Entity, Focusable as _, IntoElement,
    ParentElement as _, Pixels, Point, Subscription, Window, anchored, deferred, div, px,
};
use gpui_component::menu::PopupMenu;

use crate::command::handlers::run;
use crate::command::menus::{Run, workspace_items};
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;
use crate::state::layout::SavedLayout;

/// Returns what builds the card or row menu of `workspace`, or `None` when
/// the store `app` holds in `cx` no longer has it. The menu's commands are
/// read when it is built, under the view state `saved`, so a cursor the
/// caller moves first counts.
pub(crate) fn workspace_menu(
    app: &Entity<AppState>,
    saved: &SavedLayout,
    workspace: WorkspaceId,
    cx: &App,
) -> Option<impl FnOnce(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu + use<>> {
    let pinned = app.read(cx).store().workspace(workspace)?.pinned;
    let (app, saved) = (app.clone(), saved.clone());
    Some(
        move |menu, window: &mut Window, cx: &mut Context<'_, PopupMenu>| {
            let ctx = Ctx::of(app.read(cx), &saved, true, cx);
            let run = runner(app.clone());
            workspace_items(menu, &ctx, workspace, pinned, &run, window, cx)
        },
    )
}

/// An open menu.
pub(crate) struct OpenMenu {
    menu: Entity<PopupMenu>,
    at: Point<Pixels>,
    /// What the menu hangs from rather than opening at `at`.
    target: Option<Bounds<Pixels>>,
    _dismissed: Subscription,
}

impl OpenMenu {
    /// Builds a menu with `build`, opens it at `at` in `window` with the
    /// keyboard in it, and calls `closed` on the view of `cx` when it is
    /// dismissed. Returns the open menu.
    ///
    /// A dismissed menu gives the keyboard back, unless an item gave it to
    /// something else, a dialog's field say, which keeps it. The press that
    /// opened the menu is done with: a row or region behind it that takes the
    /// keyboard on a press would take it back from the menu, and ↑ and ↓ would
    /// move there instead.
    pub(crate) fn open<V: 'static>(
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, V>,
        build: impl FnOnce(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu,
        closed: fn(&mut V, &mut Context<'_, V>),
    ) -> Self {
        let back = window.focused(cx);
        let menu = PopupMenu::build(window, cx, build);
        let dismissed = cx.subscribe_in(
            &menu,
            window,
            move |view, menu, _: &DismissEvent, window, cx| {
                let kept = window.focused(cx).is_none()
                    || menu.focus_handle(cx).contains_focused(window, cx);
                if let Some(back) = back.as_ref().filter(|_| kept) {
                    window.focus(back, cx);
                }
                closed(view, cx);
            },
        );
        menu.focus_handle(cx).focus(window, cx);
        window.prevent_default();
        Self {
            menu,
            at,
            target: None,
            _dismissed: dismissed,
        }
    }

    /// Returns this menu hung from `target`: under it and left-aligned with
    /// it, or over it where the window has no room below, so it never covers
    /// `target`.
    pub(crate) fn hung_from(self, target: Bounds<Pixels>) -> Self {
        Self {
            target: Some(target),
            ..self
        }
    }

    /// Closes the menu from outside it, in `cx`, as a press beside it does:
    /// it gives the keyboard back, and its view hears of it.
    pub(crate) fn dismiss(&self, cx: &mut App) {
        self.menu.update(cx, |_, cx| cx.emit(DismissEvent));
    }

    /// The menu, drawn over everything at its place.
    pub(crate) fn render(&self) -> AnyElement {
        let place = match self.target {
            Some(target) => anchored().attach(target, Anchor::BottomLeft),
            None => anchored().position(self.at),
        };
        deferred(
            place
                .snap_to_window_with_margin(px(ensemblr_ui::menu::EDGE))
                .child(div().probe("open-menu").child(self.menu.clone())),
        )
        .with_priority(1)
        .into_any_element()
    }
}

/// What a Workspace menu's item does: the command, on its own Workspace,
/// once the menu has closed and given the keyboard back.
pub(crate) fn runner(app: Entity<AppState>) -> Run {
    std::rc::Rc::new(
        move |id: CommandId, workspace: WorkspaceId, window: &mut Window, cx: &mut App| {
            let app = app.clone();
            window.defer(cx, move |window, cx| run(id, &app, workspace, window, cx));
        },
    )
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, DismissEvent, FocusHandle, IntoElement, Render, TestAppContext, Window, div,
        point, px,
    };

    use super::OpenMenu;

    /// A view that opens a menu with the keyboard in it.
    struct Opener {
        focus: FocusHandle,
        menu: Option<OpenMenu>,
    }

    impl Render for Opener {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn a_menu_gives_the_keyboard_back_unless_an_item_moved_it(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (opener, window) = cx.add_window_view(|_, cx| Opener {
            focus: cx.focus_handle(),
            menu: None,
        });
        let field = window.update(|_, cx| cx.focus_handle());
        for moved in [false, true] {
            window.update(|window, cx| {
                opener.update(cx, |opener, cx| {
                    opener.focus.focus(window, cx);
                    let menu = OpenMenu::open(
                        point(px(0.), px(0.)),
                        window,
                        cx,
                        |menu, _, _| menu,
                        |_, _| {},
                    );
                    opener.menu = Some(menu);
                });
                if moved {
                    // An item opened a dialog whose field took the keyboard.
                    field.focus(window, cx);
                }
                if let Some(menu) = opener.read(cx).menu.as_ref().map(|open| open.menu.clone()) {
                    menu.update(cx, |_, cx| cx.emit(DismissEvent));
                }
            });
            window.run_until_parked();
            let (back, kept) = window.update(|window, cx| {
                (
                    opener.read(cx).focus.is_focused(window),
                    field.is_focused(window),
                )
            });
            assert_eq!((back, kept), (!moved, moved), "moved: {moved}");
        }
    }
}
