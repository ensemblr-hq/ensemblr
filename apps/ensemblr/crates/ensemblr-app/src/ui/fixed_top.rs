//! The height of the top of a centre view that doesn't scroll, taken as it
//! is laid out: the Main window floats its toasts below it, over what
//! scrolls, however its lines wrap.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Context, Div, IntoElement, ParentElement as _, Styled as _, canvas, div};
use gpui_component::v_flex;

/// A view's fixed top, as tall as it last drew.
#[derive(Debug, Clone, Default)]
pub(crate) struct FixedTop(Rc<Cell<Option<f32>>>);

impl FixedTop {
    /// The height it last drew at, in px; none before it has drawn, when
    /// nothing can be placed below it yet.
    pub(crate) fn height(&self) -> Option<f32> {
        self.0.get()
    }

    /// `top` of the view `cx` draws, keeping its height here each time it is
    /// laid out. Returns the element to put in `top`'s place.
    ///
    /// A height that changed notifies the view once the draw is over, so
    /// the toasts move with it in the next one.
    pub(crate) fn measure<V: 'static>(&self, top: impl IntoElement, cx: &Context<'_, V>) -> Div {
        let kept = self.0.clone();
        let view = cx.entity().downgrade();
        let probe = canvas(
            move |bounds, _, cx| {
                let height = f32::from(bounds.size.height);
                if kept
                    .replace(Some(height))
                    .is_none_or(|last| (last - height).abs() > 0.5)
                {
                    let view = view.clone();
                    cx.defer(move |cx| {
                        let _gone = view.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, (), _, _| {},
        );
        v_flex()
            .relative()
            .flex_none()
            .child(top)
            .child(div().absolute().inset_0().child(probe.size_full()))
    }
}
