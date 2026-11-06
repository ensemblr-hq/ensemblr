//! A Workspace's menu, opened where the user right-clicked or, from the
//! keyboard, beside its card, and closed when it is dismissed. The sidebar
//! and the Board open it the same way; its items come from the table.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, Focusable as _, IntoElement,
    ParentElement as _, Pixels, Point, Subscription, Window, anchored, deferred, div, px,
};
use gpui_component::menu::PopupMenu;

use crate::command::CommandId;
use crate::command::handlers::run;
use crate::command::menus::Run;
use crate::state::app::AppState;

/// Between a menu and the window's edges.
const MARGIN: f32 = 8.;

/// An open menu.
pub(crate) struct OpenMenu {
    menu: Entity<PopupMenu>,
    at: Point<Pixels>,
    _dismissed: Subscription,
}

impl OpenMenu {
    /// Builds a menu with `build`, opens it at `at` with the keyboard in
    /// it, and calls `closed` on the view when it is dismissed.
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
            move |view, _, _: &DismissEvent, window, cx| {
                if let Some(back) = &back {
                    window.focus(back, cx);
                }
                closed(view, cx);
            },
        );
        menu.focus_handle(cx).focus(window, cx);
        // The press that opened it is done: a row or region behind it that
        // takes the keyboard on a press would take it back from the menu,
        // and ↑ and ↓ would move there instead.
        window.prevent_default();
        Self {
            menu,
            at,
            _dismissed: dismissed,
        }
    }

    /// The menu, drawn over everything at its place.
    pub(crate) fn render(&self) -> AnyElement {
        deferred(
            anchored()
                .position(self.at)
                .snap_to_window_with_margin(px(MARGIN))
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
