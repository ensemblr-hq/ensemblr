//! Where the reader is, read off the screen. A virtual list keeps its
//! scroll position to itself, so the rail measures instead: the viewport
//! notes its bounds as it paints, and every row the list lays out notes
//! its own after it. The row at the viewport's top is the rail's anchor.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{Bounds, Div, IntoElement, ParentElement as _, Pixels, Styled as _, canvas, div};

use super::model::SLACK;

/// What the last frame measured.
#[derive(Debug, Default)]
struct Seen {
    viewport: Option<Bounds<Pixels>>,
    /// The top of each row laid out this frame, in window px.
    rows: BTreeMap<usize, f32>,
}

/// The rail's measurements, shared between the viewport, the rows and the
/// rail. Clones share them.
#[derive(Debug, Clone, Default)]
pub struct Probe(Rc<RefCell<Seen>>);

impl Probe {
    /// Notes the viewport's bounds. Put it in the scrolling area, before
    /// the list, so it paints first; it fills its parent and draws nothing.
    #[must_use]
    pub fn viewport(&self) -> impl IntoElement {
        let probe = self.clone();
        canvas(
            move |bounds, _, _| probe.saw_viewport(bounds),
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// `row`, the list's row at `index`, noting where it lays out.
    #[must_use]
    pub fn row(&self, index: usize, row: impl IntoElement) -> Div {
        let probe = self.clone();
        div().relative().child(row).child(
            canvas(
                move |bounds, _, _| probe.saw_row(index, bounds),
                |_, (), _, _| {},
            )
            // Pinned to the corner: unpinned, it would sit after the row.
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }

    /// The row the reader is at: the last laid out that starts at or above
    /// the viewport's top, give or take [`SLACK`]. `None` before a frame.
    #[must_use]
    pub fn anchor(&self) -> Option<usize> {
        let seen = self.0.borrow();
        let top = f32::from(seen.viewport?.origin.y) + SLACK;
        seen.rows
            .iter()
            .rev()
            .find(|(_, start)| **start <= top)
            .or_else(|| seen.rows.iter().next())
            .map(|(index, _)| *index)
    }

    /// Whether the row at `index` starts above the viewport's top, as the
    /// last frame laid it out. A row the frame didn't lay out doesn't.
    #[must_use]
    pub fn starts_above(&self, index: usize) -> bool {
        let seen = self.0.borrow();
        let (Some(viewport), Some(start)) = (seen.viewport, seen.rows.get(&index)) else {
            return false;
        };
        *start < f32::from(viewport.origin.y)
    }

    /// The viewport's width and height, in px. `None` before a frame.
    #[must_use]
    pub fn size(&self) -> Option<(f32, f32)> {
        let viewport = self.0.borrow().viewport?;
        Some((
            f32::from(viewport.size.width),
            f32::from(viewport.size.height),
        ))
    }

    /// A new frame: its viewport, and no row yet.
    pub(super) fn saw_viewport(&self, bounds: Bounds<Pixels>) {
        let mut seen = self.0.borrow_mut();
        seen.viewport = Some(bounds);
        seen.rows.clear();
    }

    /// The row at `index` laid out at `bounds`.
    pub(super) fn saw_row(&self, index: usize, bounds: Bounds<Pixels>) {
        self.0
            .borrow_mut()
            .rows
            .insert(index, f32::from(bounds.origin.y));
    }
}
