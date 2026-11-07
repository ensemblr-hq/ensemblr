//! Where the picker opens: above the composer's top edge with a gap,
//! never over its field. The composer's trigger sits in its toolbar, so
//! the Popover anchored on it rises by the distance from the trigger up
//! to the composer's top, which two probes measure as they paint.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, IntoElement, Pixels, Styled as _, canvas, px};

use crate::space;

/// gpui-component's Popover draws its 1 px ring outside its box.
const RING: f32 = 1.;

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
        probe(self.field.clone())
    }

    /// A probe to lay over the picker's trigger.
    #[must_use]
    pub fn trigger(&self) -> impl IntoElement {
        probe(self.trigger.clone())
    }

    /// The Popover's offset above its trigger: up to the composer's top,
    /// then the gap. Before both probes have painted, the gap alone.
    #[must_use]
    pub fn offset(&self) -> Pixels {
        let rise = match (self.field.get(), self.trigger.get()) {
            (Some(field), Some(trigger)) => (trigger - field).max(px(0.)),
            _ => px(0.),
        };
        rise + px(space::INLINE + RING)
    }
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
        assert_eq!(lift.offset(), px(89.), "80 up to the top, 8 of gap, 1 of ring");
    }
}
