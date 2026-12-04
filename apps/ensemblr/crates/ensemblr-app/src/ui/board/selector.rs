//! A paged Board's column selector: every column's mark, name and count,
//! the bell in the mark's place when a card in it needs the user, in one
//! row over the wells,
//! so the columns a narrow Board pages past stay in view. The columns on
//! the page wear the selected fill; a click, or Enter on one the keyboard
//! reached with Tab, pages to show it. A narrow Board has no other edge
//! control: the picker names every column.

use ensemblr_core::activity::Mark;
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::status_mark::{Shape, Tone, issue_mark, mark};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::BoardView;
use crate::model::board::{Column, PADDING, Page};
use crate::model::issue_mark::column_shape;
use crate::strings::board as words;

/// A choice's height.
const HEIGHT: f32 = 28.;

/// Between the picker and the columns under it.
const UNDER: f32 = 8.;

/// What the picker takes of the Board's height.
pub(super) const BLOCK: f32 = HEIGHT + UNDER;

/// Whether a card in `column` needs the user.
fn needs_you(view: &BoardView, column: &Column, cx: &Context<'_, BoardView>) -> bool {
    let store = view.app.read(cx).store();
    column.workspaces().any(|id| {
        store
            .workspace(id)
            .is_some_and(|summary| matches!(summary.activity.mark, Mark::NeedsYou { .. }))
    })
}

/// The selector over a paged Board's wells; a column's name cut short in
/// a narrow Board reads whole in its tip.
///
/// Each choice is a Tab stop, so the keyboard reaches every column.
pub(super) fn selector(
    view: &BoardView,
    page: Page,
    cx: &Context<'_, BoardView>,
) -> impl IntoElement + use<> {
    let choices: Vec<_> = view
        .columns
        .iter()
        .enumerate()
        .map(|(at, column)| {
            let (shown, kind) = (page.shows(at), column.kind);
            let needs = needs_you(view, column, cx);
            let ink = if shown {
                cx.theme().foreground
            } else {
                cx.theme().muted_foreground
            };
            h_flex()
                .id(ElementId::NamedInteger("board-pick".into(), at as u64))
                .role(gpui::Role::Tab)
                .min_w_0()
                .flex_shrink(1.)
                .h(px(HEIGHT))
                .px_2()
                .gap_2()
                .rounded_md()
                .cursor_pointer()
                .text_body()
                .text_color(ink)
                .when(shown, |choice| choice.bg(Fill::Selected.color(cx)))
                .when(!shown, |choice| {
                    choice.hover(|style| style.bg(Fill::Hover.color(cx)))
                })
                .active(|style| style.bg(Fill::Pressed.color(cx)))
                .child(if needs {
                    mark(Shape::NeedsYou, Tone::Needs, cx)
                } else {
                    issue_mark(column_shape(kind), cx)
                })
                .tip(words::column(column.kind))
                .child(div().min_w_0().truncate().child(words::column(column.kind)))
                .child(
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(ensemblr_ui::ink::meta(cx))
                        .child(column.cards.len().to_string()),
                )
                .debug_selector(move || format!("board-pick-{at}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.reveal_column(kind, cx);
                }))
                .reachable()
        })
        .collect();
    h_flex()
        .id("board-column-picker")
        .role(gpui::Role::TabList)
        .flex_none()
        .w_full()
        .min_w_0()
        .gap_1()
        .px(px(PADDING))
        .pb(px(UNDER))
        .children(choices)
}
