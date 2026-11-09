//! The pull request's details, the list's first row: its title with Edit
//! beside it while it can change, its description cut to a few lines, its
//! branches, and what blocks the merge or what it merges. Without a pull
//! request the band says so and this row is empty.

use ensemblr_client::ChecksView;
use ensemblr_core::review::pr::{PrSnapshot, PrState};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::super::ChecksTab;
use crate::model::review::checks::{excerpt, tally, unresolved};
use crate::state::review::ReviewState;
use crate::strings::review::checks as words;

/// How many lines the title takes before its ellipsis.
const TITLE_LINES: usize = 2;
/// How many lines the description takes before its ellipsis.
const BODY_LINES: usize = 4;

/// The pull request's details, or nothing without one.
pub(super) fn details(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    cx: &App,
) -> AnyElement {
    let Some((checks, pr)) = checks.and_then(|checks| Some((checks, checks.pr.as_ref()?))) else {
        return gpui::Empty.into_any_element();
    };
    let meta = ensemblr_ui::ink::meta(cx);
    let body = excerpt(&pr.body);
    v_flex()
        .px_3()
        .pt_3()
        .gap_1()
        .child(title(tab, pr))
        .when(!body.is_empty(), |details| {
            details.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .line_clamp(BODY_LINES)
                    .text_ellipsis()
                    .child(body),
            )
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(meta)
                .child(words::branches(
                    pr.pr.number,
                    pr.pr.head.as_str(),
                    pr.pr.base.as_str(),
                )),
        )
        .children(merge_summary(review, checks, pr, cx))
        .into_any_element()
}

/// The title, Edit beside it while the pull request is open.
fn title(tab: &Entity<ChecksTab>, pr: &PrSnapshot) -> impl IntoElement {
    let editable = matches!(pr.state, PrState::Draft | PrState::Open);
    let edit = tab.clone();
    h_flex()
        .w_full()
        .items_start()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pt_1()
                .text_reading()
                .font_weight(FontWeight::MEDIUM)
                .line_clamp(TITLE_LINES)
                .text_ellipsis()
                .child(pr.title.clone()),
        )
        .when(editable, |row| {
            row.child(
                Button::new("pr-edit")
                    .ghost()
                    .dense()
                    .flex_none()
                    .icon(Icon::default().path("icons/pencil.svg"))
                    .tip(words::EDIT_PR)
                    .on_click(move |_, _, cx| edit.update(cx, ChecksTab::toggle_editing)),
            )
        })
}

/// What blocks the merge or what it merges, then what it leaves open, in
/// one small line, over an open pull request.
fn merge_summary(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    pr: &PrSnapshot,
    cx: &App,
) -> Option<AnyElement> {
    if !matches!(pr.state, PrState::Draft | PrState::Open) {
        return None;
    }
    let shown = &review.read(cx).shown().review;
    let conflicts = &checks.conflicts;
    let facts = words::MergeFacts {
        ahead: checks.git.ahead,
        base: pr.pr.base.as_str(),
        checks: tally(&pr.checks),
        conflicts: conflicts.in_progress.len() + conflicts.against_base.len(),
        open_todos: shown.todos.iter().filter(|todo| !todo.done).count(),
        unresolved: unresolved(shown),
    };
    let (verdict, details) = words::merge_summary(&facts);
    Some(
        h_flex()
            .flex_wrap()
            .gap_x_2()
            .text_small()
            .text_color(ensemblr_ui::ink::meta(cx))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground)
                    .child(verdict),
            )
            .children(details.map(|details| div().child(details)))
            .into_any_element(),
    )
}
