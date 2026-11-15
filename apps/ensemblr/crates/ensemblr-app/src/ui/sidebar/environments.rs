//! Several Environments in the sidebar (phase 19, ADR 0189): the mark that
//! says which Machine a Workspace runs on, and the section at the foot of
//! the list for the Environments that can't be used right now, each with
//! why in a popover. Nothing here shows for someone with only their own
//! Environment.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::status_mark::{Shape, Tone as MarkTone, mark};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Context, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::Sidebar;
use crate::model::environment_picker::{Down, EnvState};
use crate::state::app::AppState;
use crate::state::environments::Slot;
use crate::strings::picker as words;

/// A section row's height: a dense row's.
const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::DENSE;

/// The mark's height: a step under a status pill, which stands in a taller
/// line.
const CHIP_HEIGHT: f32 = 16.;

/// The details popover's width.
const DETAILS_WIDTH: f32 = 300.;

/// The most lines of an error the popover shows; `ssh` can be wordy.
const DETAIL_LINES: usize = 8;

/// The Machine's name for a Workspace's row or card, while the app has more
/// than one Environment in its list; `None` for someone with one.
pub(crate) fn mark_text(app: &AppState, workspace: WorkspaceId) -> Option<String> {
    app.environment_mark(workspace)
}

/// The mark itself: the Machine's name in a small muted pill, its tip saying
/// what it is.
pub(crate) fn chip(id: ElementId, name: &str, cx: &App) -> impl IntoElement + use<> {
    div()
        .id(id)
        .flex_none()
        .max_w(px(110.))
        .tip(words::mark_tip(name))
        .child(
            div()
                .h(px(CHIP_HEIGHT))
                .px(px(6.))
                .flex()
                .items_center()
                .rounded_full()
                .bg(cx.theme().foreground.opacity(0.06))
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .whitespace_nowrap()
                .truncate()
                .child(name.to_owned()),
        )
}

/// The section for the Environments that aren't Ready, or nothing when
/// they all are.
pub(super) fn section(
    sidebar: &Sidebar,
    app: &AppState,
    cx: &Context<'_, Sidebar>,
) -> Option<AnyElement> {
    let down = app.down_environments();
    if down.is_empty() {
        return None;
    }
    Some(
        v_flex()
            .id("sidebar-environments")
            .probe("sidebar-environments")
            .flex_none()
            .px_2()
            .pb_1()
            .child(
                div()
                    .h(px(ROW_HEIGHT))
                    .flex()
                    .items_center()
                    .px_2()
                    .text_small()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(words::SECTION),
            )
            .children(
                down.into_iter()
                    .map(|row| environment_row(sidebar, &row, cx)),
            )
            .into_any_element(),
    )
}

/// One Environment that isn't Ready.
fn environment_row(sidebar: &Sidebar, row: &Down, cx: &Context<'_, Sidebar>) -> AnyElement {
    let slot = row.slot;
    let tag = slot_tag(slot);
    let retry = row.state == EnvState::Unreachable;
    let muted = cx.theme().muted_foreground;
    let glyph = match row.state {
        EnvState::Connecting => mark(Shape::Working, MarkTone::Ink, cx),
        EnvState::Incompatible(_) => mark(Shape::Failed, MarkTone::Failed, cx),
        _ => mark(Shape::Pending, MarkTone::Idle, cx),
    };
    let said: SharedString = match (row.state, &row.same_as) {
        (EnvState::Duplicate(_), Some(name)) => words::same_as(name).into(),
        (state, _) => words::state(state).into(),
    };
    let has_details = !matches!(row.state, EnvState::Connecting | EnvState::Duplicate(_));
    let app = sidebar.app.clone();
    h_flex()
        .id(ElementId::NamedInteger("environment-row".into(), tag))
        .probe(format!("environment-row-{tag}"))
        .h(px(ROW_HEIGHT))
        .gap_2()
        .px_2()
        .rounded_md()
        .text_body()
        .text_color(muted)
        .when(retry, |row| {
            row.cursor_pointer()
                .tip(words::RETRY_TIP)
                .hover(|style| style.bg(super::rows::hover_fill(cx)))
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.reconnect_environment(slot, cx));
                })
        })
        .child(
            div()
                .flex_none()
                .w(px(super::rows::SLOT))
                .flex()
                .justify_center()
                .child(glyph),
        )
        .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
        .child(div().flex_none().text_small().child(said))
        .when(has_details, |line| {
            line.child(details(sidebar, row, tag, cx))
        })
        .into_any_element()
}

/// The row's details button and the popover it opens: `ssh`'s own words, or
/// what the other Machine's `ensemblr daemon pipe` saw, with its log.
fn details(
    sidebar: &Sidebar,
    row: &Down,
    tag: u64,
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement + use<> {
    let open = sidebar.details_open == Some(row.slot);
    let slot = row.slot;
    let lines: Vec<String> = match row.state {
        EnvState::Incompatible(older) => vec![words::update(older, &row.name)],
        _ if row.details.is_empty() => vec![words::NO_DETAILS.to_owned()],
        _ => row.details.iter().take(DETAIL_LINES).cloned().collect(),
    };
    ensemblr_ui::chrome::overlay(
        Popover::new(ElementId::NamedInteger("environment-details".into(), tag)),
        cx,
    )
    .anchor(Anchor::BottomLeft)
    .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
    .open(open)
    .on_open_change(cx.listener(move |this, open: &bool, _, cx| {
        this.set_details_open(open.then_some(slot), cx);
    }))
    .trigger(
        Button::new(ElementId::NamedInteger(
            "environment-details-button".into(),
            tag,
        ))
        .ghost()
        .dense()
        .probe(format!("environment-details-{tag}"))
        .icon(Icon::new(gpui::assets::IconName::Info))
        .tip(Tip::new(words::DETAILS_TIP)),
    )
    .content(move |_, _, cx| panel(&lines, cx))
}

/// The popover's body.
fn panel(lines: &[String], cx: &App) -> AnyElement {
    v_flex()
        .w(px(DETAILS_WIDTH))
        .gap_1()
        .child(
            div()
                .text_small()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(words::DETAILS),
        )
        .children(lines.iter().map(|line| {
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().foreground)
                .child(line.clone())
        }))
        .into_any_element()
}

/// A stable number for a row's element ids.
const fn slot_tag(slot: Slot) -> u64 {
    match slot {
        Slot::Own => 0,
        Slot::Other(at) => at as u64 + 1,
    }
}
