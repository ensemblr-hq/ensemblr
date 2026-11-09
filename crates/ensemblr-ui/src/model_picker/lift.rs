//! The room above a composer popup's trigger. Every popup the composer
//! opens sits just above the button that opened it, the standard gap
//! between them, over the composer where it reaches; a panel that grows
//! with its list (the Connectors panel) sizes to the room above that
//! button, which a probe over it measures as it paints.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, IntoElement, Pixels, Styled as _, canvas};

/// The trigger's top, as its probe last painted it. Clones share it.
#[derive(Clone, Debug, Default)]
pub struct Lift {
    trigger: Rc<Cell<Option<Pixels>>>,
}

impl Lift {
    /// A probe to lay over the popup's trigger (it fills its parent,
    /// which must be `relative`).
    #[must_use]
    pub fn trigger(&self) -> impl IntoElement {
        let top = self.trigger.clone();
        canvas(
            move |bounds: Bounds<Pixels>, _, _| top.set(Some(bounds.origin.y)),
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The trigger's top edge in the window, once its probe has painted:
    /// the room a popup opening above it has.
    #[must_use]
    pub fn top(&self) -> Option<Pixels> {
        self.trigger.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn the_room_is_above_the_trigger_once_it_has_painted() {
        let lift = Lift::default();
        assert_eq!(lift.top(), None, "before a paint, unknown");
        lift.clone().trigger.set(Some(px(680.)));
        assert_eq!(lift.top(), Some(px(680.)), "clones share the probe");
    }
}
