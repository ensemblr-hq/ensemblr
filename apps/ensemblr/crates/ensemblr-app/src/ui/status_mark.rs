//! The 12 px mark a row, a card, a tab and the landing card show (phase 7,
//! Builder B; the design language, §2.3), drawn by `ensemblr_ui`'s marks,
//! which Concierge shares (ADR 0129, ADR 0138): an icon per state, the
//! working arc synced at 30 frames a second (ADR 0161).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::activity::Mark;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::Icon;

use ensemblr_ui::tab_strip::Under;
use ensemblr_ui::tooltip::Tipped as _;

pub(crate) use ensemblr_ui::status_mark::{SIZE, tone_color as color};

use crate::model::status::{TabGlyph, shape, tab_glyph, tone};
use crate::model::work_state::Standing;
use crate::model::workspace_mark::{WorkspaceMark, workspace_mark};
use crate::strings::sidebar as words;
use crate::strings::work_state as work_words;

/// A tab's icon (the dock's, the chat strip's).
pub(crate) const TAB_ICON: f32 = 14.;

/// The running badge's disc: its spinner and the ring round it.
const BADGE: f32 = 11.;

/// The ring that sets the badge's spinner apart from the icon under it. The
/// spinner's own icon is inset in its box, which widens the ring on screen.
const BADGE_RING: f32 = 0.5;

/// How far the badge hangs past the icon's right and bottom edges, so the
/// icon's outline stays readable.
const BADGE_OUT: f32 = 5.;

/// A tab's icon for `mark`: `identity` in `ink` at rest; while it works,
/// the same with a spinner badge on its bottom-right corner, so running
/// tabs stay told apart by kind; otherwise the mark's own icon at the tab's
/// size: the bell in the needs hue while it waits for the user, the crossed
/// circle in the failed hue when it failed.
///
/// `under` holds the opaque fills the icon sits on, which the badge's ring
/// wears, and `group` the hover group whose pointer states change them.
/// Returns the element, [`TAB_ICON`] square.
pub(crate) fn tab_icon(
    identity: Icon,
    mark: Mark,
    ink: Hsla,
    (under, group): (Under, Option<SharedString>),
    cx: &App,
) -> AnyElement {
    let identity = identity.size(px(TAB_ICON)).text_color(ink).flex_none();
    match tab_glyph(&mark) {
        TabGlyph::Identity => identity.into_any_element(),
        TabGlyph::Spinner => div()
            .relative()
            .flex_none()
            .size(px(TAB_ICON))
            .child(identity)
            .child(running_badge(ink, under, group))
            .into_any_element(),
        TabGlyph::Needs(_) | TabGlyph::Failed => {
            ensemblr_ui::status_mark::glyph(shape(&mark), TAB_ICON, color(tone(&mark), cx))
        }
    }
}

/// The spinner in `ink` on a disc of the surface's fill, laid over an
/// icon's bottom-right corner; `under` and `group` as [`tab_icon`]'s.
/// Returns the disc.
fn running_badge(ink: Hsla, under: Under, group: Option<SharedString>) -> Stateful<Div> {
    div()
        .id("running-badge")
        .absolute()
        .right(px(-BADGE_OUT))
        .bottom(px(-BADGE_OUT))
        .size(px(BADGE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(under.rest)
        .when_some(group, |disc, group| {
            disc.group_hover(group.clone(), move |style| style.bg(under.hover))
                .group_active(group, move |style| style.bg(under.pressed))
        })
        .child(ensemblr_ui::status_mark::spinner(
            2.0f32.mul_add(-BADGE_RING, BADGE),
            ink,
        ))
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
    of_workspace_on(summary, failed, None)
}

/// [`of_workspace`] for a Workspace whose Project is on `forge`: a merge
/// request on GitLab, a pull request elsewhere.
pub(crate) fn of_workspace_on(
    summary: &WorkspaceSummary,
    failed: Option<(String, &'static str)>,
    forge: Option<ensemblr_core::forge::Forge>,
) -> (WorkspaceMark, SharedString) {
    let mark = workspace_mark(summary.activity.mark, summary.pr, summary.lifecycle);
    let said = match (&mark, failed) {
        (WorkspaceMark::Agent(Mark::Failed { .. }), Some((session, said))) => {
            words::session_failed(&session, said)
        }
        _ => words::workspace_mark_name(mark, summary.pr_number, forge),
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
pub(crate) fn work_line(standing: Standing, cx: &App) -> Option<Div> {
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
