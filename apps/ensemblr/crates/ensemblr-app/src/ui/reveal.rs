//! A control that shows only under the pointer (a todo's remove): clear rather than hidden while it waits, since a hidden
//! control is no tab stop, and shown while the keyboard is on it, so Tab
//! reaches it and the user sees where the keyboard went.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div,
};

/// The slot of a control `group`'s hover shows.
#[derive(IntoElement)]
pub(crate) struct Reveal {
    id: ElementId,
    group: SharedString,
    control: AnyElement,
    held: bool,
}

impl Reveal {
    /// `control`, shown while `group` is hovered or the keyboard is on it.
    pub(crate) fn new(
        id: impl Into<ElementId>,
        group: SharedString,
        control: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            group,
            control: control.into_any_element(),
            held: false,
        }
    }

    /// Keeps the control shown while `held`, pointer or not: a row whose
    /// card is open stays as it is under the pointer.
    pub(crate) fn held(mut self, held: bool) -> Self {
        self.held = held;
        self
    }
}

impl RenderOnce for Reveal {
    /// Draws the control in a focusable slot that is transparent until its
    /// group is hovered, `held` is set, or the keyboard is inside the slot.
    ///
    /// Only the keyboard inside the slot shows it: GPUI's `in_focus` also
    /// holds while a region around it has the keyboard, so the slot asks
    /// `contains_focused` of its own handle.
    ///
    /// # Arguments
    /// `window` and `cx` read and create the slot's keyed focus handle.
    ///
    /// # Returns
    /// The slot element wrapping the control.
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let group = self.group;
        let shown = self.held || focus.contains_focused(window, cx);
        div()
            .id(self.id)
            .flex_none()
            .track_focus(&focus)
            .when(!shown, |slot| {
                slot.opacity(0.).group_hover(group, |slot| slot.opacity(1.))
            })
            .child(self.control)
    }
}
