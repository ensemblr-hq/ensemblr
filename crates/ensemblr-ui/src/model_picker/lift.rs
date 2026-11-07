//! Where the picker opens: above the composer's top edge with a gap,
//! never over its field. The composer's trigger sits in its toolbar, so
//! the Popover anchored on it rises by the distance from the trigger up
//! to the composer's top, which two probes measure as they paint.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Bounds, IntoElement, Pixels, Styled as _, canvas, px};

/// The two tops the picker's offset comes from. Clones share them.
#[derive(Clone, Debug, Default)]
pub struct Lift {
    field: Rc<Cell<Option<Pixels>>>,
    trigger: Rc<Cell<Option<Pixels>>>,
}

impl Lift {
    /// A lift for another trigger in the same composer: the same
    /// composer top, its own trigger probe.
    #[must_use]
    pub fn sibling(&self) -> Self {
        Self {
            field: self.field.clone(),
            trigger: Rc::default(),
        }
    }

    /// A probe to lay over the composer's frame (it fills its parent,
    /// which must be `relative`).
    #[must_use]
    pub fn field(&self) -> impl IntoElement {
        let top = self.field.clone();
        canvas(
            move |bounds: Bounds<Pixels>, window, _| {
                top.set(Some(bounds.origin.y));
                // Its toolbar's tips open above this edge.
                crate::tooltip::composer_top(bounds.origin.y, window);
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// A probe to lay over the picker's trigger.
    #[must_use]
    pub fn trigger(&self) -> impl IntoElement {
        probe(self.trigger.clone())
    }

    /// The composer's top edge in the window, once its probe has painted:
    /// what a popup rising above the composer has above it.
    #[must_use]
    pub fn top(&self) -> Option<Pixels> {
        self.field.get()
    }

    /// The Popover's offset above its trigger: up to the composer's top,
    /// then the gap. Before both probes have painted, the gap alone.
    #[must_use]
    pub fn offset(&self) -> Pixels {
        let rise = match (self.field.get(), self.trigger.get()) {
            (Some(field), Some(trigger)) => (trigger - field).max(px(0.)),
            _ => px(0.),
        };
        rise + px(crate::parts::POPOVER_OFFSET)
    }
}

/// The room a popup opened from the composer takes above the composer's
/// top edge: its box drawn `height` tall, plus the gap and its ring.
#[must_use]
pub fn rise(height: Pixels) -> f32 {
    f32::from(height) + crate::parts::POPOVER_OFFSET
}

/// A probe that hands `report` the height of the box it lies in each time
/// that box paints. Laid in a Popover (`.child(..)`), it measures the
/// popover's whole frame, its padding included, and only while it is open.
pub fn height_probe(report: impl Fn(Pixels, &mut App) + 'static) -> impl IntoElement {
    canvas(
        move |bounds: Bounds<Pixels>, _, cx| report(bounds.size.height, cx),
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn probe(top: Rc<Cell<Option<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds: Bounds<Pixels>, _, _| top.set(Some(bounds.origin.y)),
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picker_rises_from_its_trigger_past_the_composers_top() {
        let lift = Lift::default();
        assert_eq!(lift.offset(), px(9.), "before a paint, the gap alone");
        lift.field.set(Some(px(600.)));
        lift.trigger.set(Some(px(680.)));
        assert_eq!(
            lift.offset(),
            px(89.),
            "80 up to the top, 8 of gap, 1 of ring"
        );
    }
}
