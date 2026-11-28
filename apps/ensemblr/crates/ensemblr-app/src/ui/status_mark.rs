//! The 12 px mark a row, a card, a tab and the landing card show (phase 7,
//! Builder B; the design language, §2.3), drawn by `ensemblr_ui`'s marks,
//! which Concierge shares (ADR 0129, ADR 0138): an icon per state, the
//! working arc synced at 30 frames a second (ADR 0161).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::activity::Mark;
use gpui::{
    AnyElement, App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::Icon;

use ensemblr_ui::tooltip::Tipped as _;

pub(crate) use ensemblr_ui::status_mark::{SIZE, tone_color as color};

use crate::model::status::{TabGlyph, shape, tab_glyph, tone};
use crate::model::work_state::Standing;
use crate::model::workspace_mark::{WorkspaceMark, workspace_mark};
use crate::strings::sidebar as words;
use crate::strings::work_state as work_words;

/// A tab's icon (the dock's, the chat strip's).
pub(crate) const TAB_ICON: f32 = 14.;

/// A tab's icon for `mark`: `identity` in `ink` at rest, the spinner while
/// it works, and otherwise the mark's own icon at the tab's size: the bell
/// in the needs hue while it waits for the user, the crossed circle in the
/// failed hue when it failed.
pub(crate) fn tab_icon(identity: Icon, mark: Mark, ink: Hsla, cx: &App) -> AnyElement {
    let drawn = |color| ensemblr_ui::status_mark::glyph(shape(&mark), TAB_ICON, color);
    match tab_glyph(&mark) {
        TabGlyph::Identity => identity
            .size(px(TAB_ICON))
            .text_color(ink)
            .flex_none()
            .into_any_element(),
        TabGlyph::Spinner => drawn(ink),
        TabGlyph::Needs(_) | TabGlyph::Failed => drawn(color(tone(&mark), cx)),
    }
}

/// `mark`, drawn.
pub(crate) fn status_mark(mark: Mark, cx: &App) -> impl IntoElement {
    ensemblr_ui::status_mark::mark(shape(&mark), tone(&mark), cx)
}

/// `summary`'s one mark (`model::workspace_mark`) and what it says.
/// While the mark is a failure and `failed` names the Session that failed,
/// the tooltip names it too.
pub(crate) fn of_workspace(
    summary: &WorkspaceSummary,
    failed: Option<(String, &'static str)>,
) -> (WorkspaceMark, SharedString) {
    let mark = workspace_mark(summary.activity.mark, summary.pr, summary.lifecycle);
    let said = match (&mark, failed) {
        (WorkspaceMark::Agent(Mark::Failed { .. }), Some((session, said))) => {
            words::session_failed(&session, said)
        }
        _ => words::workspace_mark_name(mark, summary.pr_number),
    };
    (mark, said.into())
}

/// The spinner a busy Workspace's row and card show in its mark's place.
pub(crate) fn busy_glyph(cx: &App) -> AnyElement {
    use gpui_component::ActiveTheme as _;
    ensemblr_ui::status_mark::glyph(
        ensemblr_ui::status_mark::Shape::Working,
        SIZE,
        cx.theme().muted_foreground,
    )
}

/// The line a busy or missing Workspace's row, card and History row show
/// in place of their second: what runs, or that its worktree is gone;
/// `None` while it is ready.
pub(crate) fn work_line(standing: Standing, cx: &App) -> Option<gpui::Div> {
    use ensemblr_ui::type_ramp::TypeRamp as _;
    use gpui_component::ActiveTheme as _;
    let (text, ink) = match standing {
        Standing::Ready => return None,
        Standing::Busy(busy) => (work_words::doing(busy), cx.theme().muted_foreground),
        Standing::Missing => (
            work_words::MISSING.get(),
            ensemblr_ui::theme::hues(cx).failed_text,
        ),
    };
    Some(
        div()
            .w_full()
            .truncate()
            .text_small()
            .text_color(ink)
            .child(text),
    )
}

/// A Workspace's `mark`, drawn.
pub(crate) fn workspace_glyph(mark: WorkspaceMark, cx: &App) -> AnyElement {
    let (shape, tone) = mark.look();
    ensemblr_ui::status_mark::mark(shape, tone, cx)
}

/// A Workspace's `mark` with `said` in its tooltip, under `id`.
pub(crate) fn workspace_status_mark(
    id: impl Into<SharedString>,
    (mark, said): (WorkspaceMark, SharedString),
    cx: &App,
) -> AnyElement {
    div()
        .id(id.into())
        .flex_none()
        .tip(said)
        .child(workspace_glyph(mark, cx))
        .into_any_element()
}
