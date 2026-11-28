//! The mark a Session's live work leaves on its chat tab and its Agents row
//! (phase 22): a 12 px glyph and the count while background work runs, `◎`
//! while a goal is active. The quiet ink of a line's meta, like the
//! worktree mark (ADR 0208); the tip says what runs.

use ensemblr_ui::icon_size;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ElementId, InteractiveElement as _, ParentElement as _, SharedString, Stateful,
    Styled as _, div, px,
};
use gpui_component::{Icon, h_flex};

use crate::model::activity_marks::Marks;
use crate::strings::activity_marks as words;

/// The mark of `marks`, named `id` in the tree; `None` when there is
/// nothing to show.
pub(crate) fn mark(
    id: impl Into<SharedString>,
    marks: Option<Marks>,
    cx: &App,
) -> Option<Stateful<gpui::Div>> {
    let marks = marks?;
    Some(drawn(id.into(), marks, words::tip(marks), cx))
}

/// The mark of the chats a tab strip hides, in its "N more" button: the
/// same glyphs, and a tip that says the counts belong to hidden chats.
pub(crate) fn hidden(
    id: impl Into<SharedString>,
    marks: Option<Marks>,
    cx: &App,
) -> Option<Stateful<gpui::Div>> {
    let marks = marks?;
    Some(drawn(id.into(), marks, words::hidden_tip(marks), cx))
}

/// `marks` drawn as the row named `id`, with `tip`.
fn drawn(id: SharedString, marks: Marks, tip: String, cx: &App) -> Stateful<gpui::Div> {
    h_flex()
        .id(ElementId::from(id.clone()))
        .probe(id)
        .flex_none()
        .items_center()
        .gap_1()
        .text_small()
        .text_color(ensemblr_ui::ink::meta(cx))
        .tip(tip)
        .when(marks.tasks > 0, |row| {
            row.child(
                Icon::default()
                    .path("icons/list-checks.svg")
                    .size(px(icon_size::META))
                    .text_color(ensemblr_ui::ink::meta(cx)),
            )
            .child(div().child(marks.tasks.to_string()))
        })
        .when(marks.goal, |row| {
            row.child(
                Icon::default()
                    .path("icons/circle-dot.svg")
                    .size(px(icon_size::META))
                    .text_color(ensemblr_ui::ink::meta(cx)),
            )
        })
}
