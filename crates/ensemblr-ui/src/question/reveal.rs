//! Keeps the choice the keyboard is on in view while the card scrolls: the
//! row measures itself as it is drawn, and when the keyboard moved to it the
//! card scrolls just far enough to show it. A new step starts at the top.

use gpui::{Bounds, Context, IntoElement, Pixels, Styled as _, WeakEntity, canvas, point, px};

use super::QuestionCard;
use super::form::Step;

impl QuestionCard {
    /// Brings the row of `choice` on `step`, drawn at `row`, into view if
    /// the keyboard moved to it since the last time. Row bounds are adjusted
    /// from their drawn offset to the new offset before clamping.
    fn reveal(
        &mut self,
        step: Step,
        choice: usize,
        row: Bounds<Pixels>,
        cx: &mut Context<'_, Self>,
    ) {
        let view = self.scroll.bounds();
        let new_step = self.revealed.is_none_or(|(was, _)| was != step);
        self.revealed = Some((step, choice));
        let was = self.scroll.offset();
        let mut offset = if new_step { point(was.x, px(0.)) } else { was };
        let top = row.top() + (offset.y - was.y);
        let bottom = top + row.size.height;
        if bottom > view.bottom() {
            offset.y -= bottom - view.bottom();
        } else if top < view.top() {
            offset.y += view.top() - top;
        }
        offset.y = offset.y.min(px(0.)).max(-self.scroll.max_offset().y);
        if offset != was {
            self.scroll.set_offset(offset);
            cx.notify();
        }
    }
}

/// A box that fills the row of `choice` on `step` and reports where it is
/// drawn, so the card can bring it into view. The row must be `relative`.
pub(super) fn marker(
    card: WeakEntity<QuestionCard>,
    step: Step,
    choice: usize,
) -> impl IntoElement {
    canvas(
        move |bounds, _, cx| {
            let Some(card) = card.upgrade() else {
                return;
            };
            let state = card.read(cx);
            if state.revealed == Some((step, choice)) || state.scroll.bounds().size.height <= px(0.)
            {
                return;
            }
            card.update(cx, |card, cx| card.reveal(step, choice, bounds, cx));
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
