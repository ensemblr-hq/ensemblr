//! The strip's single drop target and landing line for Session tab drags.

use std::collections::HashMap;

use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{
    App, AppContext as _, Context, Div, DragMoveEvent, Entity, InteractiveElement as _, Pixels,
    Point, Stateful, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::ActiveTheme as _;

use super::{TabStrip, tab::DraggedTab};
use crate::model::chat::tabs::drag::{Landing, landing};
use crate::model::chat::{TabKey, tabs};

/// The width of the landing line in logical pixels.
const BAR: f32 = 2.;

/// Attaches the drag motion and drop listeners to the whole `strip`.
pub(super) fn wire(strip: Stateful<Div>, cx: &Context<'_, TabStrip>) -> Stateful<Div> {
    strip
        .on_drag_move(
            cx.listener(|this, event: &DragMoveEvent<DraggedTab>, _, cx| {
                let dragged = event.drag(cx);
                let over = event.bounds.contains(&event.event.position);
                let source = over.then_some((dragged.workspace, dragged.session));
                this.track_drag(source, cx);
            }),
        )
        .on_mouse_exit(cx.listener(|this, _, _, cx| this.track_drag(None, cx)))
        .on_drop(cx.listener(|this, dragged: &DraggedTab, window, cx| {
            let source = (dragged.workspace, dragged.session);
            let landing = this.landing(source, window.mouse_position(), cx);
            this.track_drag(None, cx);
            if let Some(landing) = landing {
                this.tabs.update(cx, |tabs, cx| {
                    tabs.move_tab(dragged.session, landing.before, cx);
                });
            }
        }))
}

/// Starts a drag from a tab or its close control, and shows the tab's chip.
pub(super) fn start(
    strip: WeakEntity<TabStrip>,
) -> impl Fn(&DraggedTab, Point<Pixels>, &mut Window, &mut App) -> Entity<DraggedTab> {
    move |dragged, _, window, cx| {
        let _gone = strip.update(cx, |this, cx| {
            let source = this
                .bounds
                .contains(&window.mouse_position())
                .then_some((dragged.workspace, dragged.session));
            this.track_drag(source, cx);
        });
        cx.new(|_| dragged.clone())
    }
}

impl TabStrip {
    /// Keeps the drag's `source` while it is over the strip and redraws if it changed.
    fn track_drag(&mut self, source: Option<(WorkspaceId, SessionId)>, cx: &mut Context<'_, Self>) {
        if self.dragging != source {
            self.dragging = source;
            cx.notify();
        }
    }

    /// Resolves `pointer` against the current tree and measured visible tabs.
    /// After a reorder or close, waits for the visible order to be measured again.
    fn landing(
        &self,
        (workspace, session): (WorkspaceId, SessionId),
        pointer: Point<Pixels>,
        cx: &App,
    ) -> Option<Landing> {
        if self.tabs.read(cx).workspace() != workspace || !self.bounds.contains(&pointer) {
            return None;
        }
        let app = self.app.read(cx);
        let tree = tabs::tree(app.store(), app.chat(), workspace);
        let shown = self.placed.iter().filter_map(|(key, bounds)| match key {
            TabKey::Session(session) => Some((*session, bounds)),
            TabKey::Draft(_) => None,
        });
        let measured: HashMap<_, _> = shown.clone().collect();
        let visible = tree
            .iter()
            .filter_map(|(id, _)| measured.contains_key(id).then_some(*id));
        if !visible.eq(shown.map(|(id, _)| id)) {
            return None;
        }
        landing(&tree, session, f32::from(pointer.x), |session| {
            let bounds = measured.get(&session)?;
            Some(f32::from(bounds.left())..f32::from(bounds.right()))
        })
    }

    /// Draws the landing bar at the edge under the pointer, or clears a drag ended elsewhere.
    pub(super) fn drag_bar(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> Option<Div> {
        if !cx.has_active_drag() {
            self.track_drag(None, cx);
        }
        let landing = self.landing(self.dragging?, window.mouse_position(), cx)?;
        let edge = px(landing.x) - self.bounds.left();
        let left = if landing.trailing {
            edge - px(BAR)
        } else {
            edge
        };
        Some(
            div()
                .debug_selector(|| "chat-tab-landing".to_owned())
                .absolute()
                .top_0()
                .bottom_0()
                .left(left)
                .w(px(BAR))
                .bg(cx.theme().foreground),
        )
    }
}
