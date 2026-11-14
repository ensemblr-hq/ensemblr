//! Where the pointer heads. Moving from a model's row to one of its
//! levels, the pointer often crosses the rows between; a row it only
//! crosses on the way must not take the levels column over. A move that
//! heads for the column, inside the triangle the pointer's last place makes
//! with the column's left edge, highlights the row under it only once the
//! pointer rests there, as macOS menus treat a submenu.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{Bounds, Context, IntoElement, Pixels, Point, Styled as _, Task, canvas};

use super::ModelPicker;

/// How long the pointer rests on a row it reached heading for the levels
/// before that row is highlighted.
pub(super) const REST: Duration = Duration::from_millis(200);

impl ModelPicker {
    /// The pointer moved over the row at `row`, to `at`: the row is
    /// highlighted at once, unless the pointer heads for the levels
    /// column; then only once it rests there.
    pub(super) fn hover(&mut self, row: usize, at: Point<Pixels>, cx: &mut Context<'_, Self>) {
        let heading = self.aim.moved(row, at);
        if self.row == Some(row) || !heading {
            self.aim.settle();
            self.highlight(row, cx);
            return;
        }
        // Every move starts the wait again, so it ends only at rest.
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _closed = this.update(cx, |this, cx| {
                if this.aim.rests_on(row) {
                    this.highlight(row, cx);
                }
            });
        });
        self.aim.wait(wait);
    }
}

/// The pointer's way over the list.
#[derive(Default)]
pub(super) struct Aim {
    /// The levels column, as its probe last painted it.
    levels: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where the pointer was at its last move over the list.
    last: Option<Point<Pixels>>,
    /// The row under the pointer, while it is over the list.
    over: Option<usize>,
    /// The wait before a row the pointer reached heading for the levels
    /// is highlighted.
    waiting: Option<Task<()>>,
}

impl Aim {
    /// A probe to lay over the levels column (it fills its parent, which
    /// must be `relative`).
    pub(super) fn probe(&self) -> impl IntoElement {
        let levels = self.levels.clone();
        canvas(
            move |bounds: Bounds<Pixels>, _, _| levels.set(Some(bounds)),
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Forgets where the levels column was: the picker draws it again, or
    /// not at all where it is narrow.
    pub(super) fn redraw(&self) {
        self.levels.set(None);
    }

    /// The pointer moved over the row at `row`, to `at`: whether it heads
    /// for the levels column from where it was.
    pub(super) fn moved(&mut self, row: usize, at: Point<Pixels>) -> bool {
        self.over = Some(row);
        let from = self.last.replace(at);
        match (from, self.levels.get()) {
            (Some(from), Some(levels)) => toward(from, at, levels),
            _ => false,
        }
    }

    /// Waits on `wait` before highlighting a row, in place of any wait
    /// before.
    pub(super) fn wait(&mut self, wait: Task<()>) {
        self.waiting = Some(wait);
    }

    /// Whether the pointer still rests on `row`; the wait is over.
    pub(super) fn rests_on(&mut self, row: usize) -> bool {
        self.waiting = None;
        self.over == Some(row)
    }

    /// The pointer settled on a row, or left the list: no wait goes on.
    pub(super) fn settle(&mut self) {
        self.waiting = None;
    }

    /// The pointer left the list for the levels column: the row it last
    /// crossed stays unhighlighted.
    pub(super) fn left_list(&mut self) {
        self.last = None;
        self.over = None;
        self.waiting = None;
    }
}

/// Whether a move from `from` to `to` heads for `target`, which lies to
/// the right: `to` is inside the triangle `from` makes with the target's
/// left edge.
pub(super) fn toward(from: Point<Pixels>, to: Point<Pixels>, target: Bounds<Pixels>) -> bool {
    to.x > from.x && inside(to, [from, target.origin, target.bottom_left()])
}

/// Whether `point` is inside the triangle `corners`, its edges included.
fn inside(point: Point<Pixels>, [a, b, c]: [Point<Pixels>; 3]) -> bool {
    let side = |from: Point<Pixels>, to: Point<Pixels>| {
        f32::from(to.x - from.x) * f32::from(point.y - from.y)
            - f32::from(to.y - from.y) * f32::from(point.x - from.x)
    };
    let sides = [side(a, b), side(b, c), side(c, a)];
    let negative = sides.iter().any(|side| *side < 0.);
    let positive = sides.iter().any(|side| *side > 0.);
    !(negative && positive)
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::toward;

    /// A levels column 200 wide and 300 tall, its left edge at x = 400.
    fn levels() -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(400.), px(100.)), size(px(200.), px(300.)))
    }

    #[test]
    fn a_move_toward_the_levels_column_heads_for_it() {
        let from = point(px(200.), px(150.));
        assert!(
            toward(from, point(px(220.), px(160.)), levels()),
            "down and right"
        );
        assert!(
            toward(from, point(px(220.), px(147.)), levels()),
            "up and right"
        );
    }

    #[test]
    fn a_move_down_the_list_or_away_from_the_column_does_not() {
        let from = point(px(200.), px(150.));
        assert!(
            !toward(from, point(px(202.), px(190.)), levels()),
            "mostly down"
        );
        assert!(
            !toward(from, point(px(180.), px(160.)), levels()),
            "to the left"
        );
        assert!(!toward(from, from, levels()), "no move at all");
        assert!(
            !toward(from, point(px(220.), px(60.)), levels()),
            "past its top"
        );
    }
}
