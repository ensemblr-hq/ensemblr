//! The pull request's status band (ADR 0150), over the right panel's tab
//! strip whichever tab shows: tinted for the pull request's tone, its
//! number as a chip that opens it on GitHub, its state, the one next action
//! and a ⋮ menu of the rest; under it a merge that couldn't be prepared and
//! a refresh that failed. While the Workspace's agents work, a spinner
//! holds the action's place, and the menu's merge and pull request rows
//! wait. With the right panel closed, [`compact`] puts the chip, the
//! state's mark, the action and the menu at the chat tab strip's end, from
//! the same model (`model::review::checks`). The Checks tab's strip tool is
//! Refresh.

use ensemblr_client::{ChecksView, RefreshProblem};
use ensemblr_core::review::pr::{PrPill, PrSnapshot};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::button;
use crate::command::review::ReviewCommand;
use crate::command::{CommandId, handlers};
use crate::model::review::checks::{Next, Primary, extras, next, primary};
use crate::state::review::ReviewState;
use crate::strings::review::{self as review_words, checks as words};
use crate::ui::review::{commands, parts};

/// The band's height with one line in it.
const BAND: f32 = 44.;
/// How much of its tone's hue the band's fill keeps.
const BAND_TINT: f32 = 0.12;
/// How much of it the chip's fill keeps.
const CHIP_TINT: f32 = 0.10;
/// How much of it the chip's edge keeps.
const CHIP_EDGE: f32 = 0.35;
/// The pull request icon on Create PR and Mark ready.
const PR_ICON: &str = "icons/git-pull-request.svg";

/// The band and the banners under it, over the right panel's tab strip.
/// `working`: one of the Workspace's agents is inside a turn.
pub(crate) fn pinned(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    working: bool,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let band = parts::hairline_bottom(
        h_flex()
            .w_full()
            .min_h(px(BAND))
            .px_3()
            .py_2()
            .gap_2()
            .items_center(),
        window,
        cx,
    );
    let band = match checks {
        None => band.child(quiet_status(words::LOADING, cx)),
        Some(checks) if !checks.github => band.child(
            div()
                .flex_1()
                .min_w_0()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::NOT_GITHUB),
        ),
        Some(checks) => status(band, review, checks, working, cx),
    };
    let banners: Vec<AnyElement> = merge_failed(review, cx)
        .into_iter()
        .chain(checks.and_then(|checks| refresh_failed(checks, cx)))
        .collect();
    v_flex()
        .flex_none()
        .child(band)
        .when(!banners.is_empty(), |head| {
            head.child(v_flex().px_3().py_2().gap_2().children(banners))
        })
        .into_any_element()
}

/// The band's essentials at the chat tab strip's end, while the right
/// panel is closed (Ensemblr 0.2's header button): the chip, the state's
/// mark, the action or the agents' spinner, and the ⋮ menu. Nothing outside
/// GitHub or before GitHub answered.
pub(crate) fn compact(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    working: bool,
    cx: &App,
) -> Option<AnyElement> {
    if !checks.github {
        return None;
    }
    let tone = checks.pill.map_or(parts::Tone::Neutral, parts::pr_tone);
    Some(
        h_flex()
            .flex_none()
            .gap_1()
            .items_center()
            .children(checks.pr.as_ref().map(|pr| chip(pr, tone, cx)))
            .child(state_mark(checks.pill, cx))
            .children(action(review, checks, working, cx))
            .children(more(review, checks, working))
            .into_any_element(),
    )
}

/// A muted status in the band, where the pull request's would be.
fn quiet_status(text: &'static str, cx: &App) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_body()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// The band over a GitHub repository: tint, chip, state and actions.
fn status(
    band: gpui::Div,
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    working: bool,
    cx: &App,
) -> gpui::Div {
    let tone = checks.pill.map_or(parts::Tone::Neutral, parts::pr_tone);
    let state = match (&checks.pr, checks.pill) {
        (None, _) => quiet_status(words::NO_PR, cx).into_any_element(),
        (Some(_), pill) => div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_body()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(status_ink(pill, cx))
            .child(pill.map_or("", words::pill))
            .into_any_element(),
    };
    band.when_some(tint(tone, cx), gpui::Styled::bg)
        .children(checks.pr.as_ref().map(|pr| chip(pr, tone, cx)))
        .child(state)
        .children(action(review, checks, working, cx))
        .children(more(review, checks, working))
}

/// The band's fill for `tone`: green or red, else none.
fn tint(tone: parts::Tone, cx: &App) -> Option<Hsla> {
    let hues = ensemblr_ui::theme::hues(cx);
    match tone {
        parts::Tone::Finished => Some(hues.finished.opacity(BAND_TINT)),
        parts::Tone::Failed => Some(hues.failed.opacity(BAND_TINT)),
        parts::Tone::Neutral | parts::Tone::Needs => None,
    }
}

/// The state's ink: green while it can merge or has, red while failing,
/// muted once closed.
fn status_ink(pill: Option<PrPill>, cx: &App) -> Hsla {
    let hues = ensemblr_ui::theme::hues(cx);
    match pill {
        Some(PrPill::Ready | PrPill::Merged) => hues.finished_text,
        Some(PrPill::Failing) => hues.failed_text,
        Some(PrPill::Closed) => cx.theme().muted_foreground,
        Some(PrPill::Draft | PrPill::Open | PrPill::Checking) | None => cx.theme().foreground,
    }
}

/// The state as the sidebar's pull request mark, its words in the
/// tooltip: the compact copy's stand-in for the band's state.
fn state_mark(pill: Option<PrPill>, cx: &App) -> AnyElement {
    let said: SharedString = pill.map_or(words::NO_PR, words::pill).into();
    let mark = crate::model::workspace_mark::workspace_mark(
        ensemblr_core::activity::Mark::Idle,
        pill,
        ensemblr_core::Lifecycle::Live,
    );
    div()
        .id("pr-state")
        .flex_none()
        .px_1()
        .tip(said)
        .child(crate::ui::status_mark::workspace_glyph(mark, cx))
        .into_any_element()
}

/// The pull request's number in a chip of its tone; a click opens it on
/// GitHub.
fn chip(pr: &PrSnapshot, tone: parts::Tone, cx: &App) -> impl IntoElement {
    let hues = ensemblr_ui::theme::hues(cx);
    let (edge, fill, ink) = match tone {
        parts::Tone::Finished => (
            hues.finished.opacity(CHIP_EDGE),
            Some(hues.finished.opacity(CHIP_TINT)),
            hues.finished_text,
        ),
        parts::Tone::Failed => (
            hues.failed.opacity(CHIP_EDGE),
            Some(hues.failed.opacity(CHIP_TINT)),
            hues.failed_text,
        ),
        parts::Tone::Neutral | parts::Tone::Needs => {
            (cx.theme().border, None, cx.theme().foreground)
        }
    };
    let url = pr.pr.url.clone();
    h_flex()
        .id("pr-chip")
        .probe("pr-chip")
        .flex_none()
        .h(px(parts::ROW))
        .px_2()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(edge)
        .when_some(fill, gpui::Styled::bg)
        .text_color(ink)
        .cursor_pointer()
        .hover(|style| style.opacity(0.8))
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::SEMIBOLD)
                .font_family(cx.theme().mono_font_family.clone())
                .font_features(parts::tnum())
                .child(format!("#{}", pr.pr.number)),
        )
        .child(Icon::new(IconName::ExternalLink).size_3p5())
        .tip(words::OPEN_ON_GITHUB)
        .on_click(move |_, _, cx| cx.open_url(&url))
}

/// The action slot: the one next action, primary but Merge… outlined while
/// the checks run, or a spinner while the Workspace's agents work. Merge…
/// has no icon: the merge glyph is the merged state's mark.
fn action(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    working: bool,
    cx: &App,
) -> Option<AnyElement> {
    let next = match primary(next(checks), working)? {
        Primary::AgentsWorking => return Some(agents_working(cx)),
        Primary::Act(next) => next,
    };
    let (id, label, command, icon) = match next {
        Next::NotGithub => return None,
        Next::Archive => return archive_button(review, cx),
        Next::Create => (
            "pr-create",
            words::CREATE_PR,
            ReviewCommand::CreateOrUpdatePr,
            Some(PR_ICON),
        ),
        Next::MarkReady => (
            "pr-ready",
            words::MARK_READY,
            ReviewCommand::MarkPrReady,
            Some(PR_ICON),
        ),
        Next::Fix => ("pr-fix", words::FIX, ReviewCommand::FixErrors, None),
        Next::Resolve => (
            "pr-resolve",
            words::RESOLVE,
            ReviewCommand::ResolveConflicts,
            None,
        ),
        Next::Merge | Next::Wait => ("pr-merge", words::MERGE, ReviewCommand::MergePr, None),
    };
    let button = button(id, label, command, review, cx)
        .flex_none()
        .when_some(icon, |button, icon| button.icon(Icon::default().path(icon)));
    Some(
        if next == Next::Wait {
            button.outline()
        } else {
            button.primary()
        }
        .into_any_element(),
    )
}

/// The spinner in the action's place while the Workspace's agents work:
/// nobody merges under a running agent (Ensemblr 0.2).
fn agents_working(cx: &App) -> AnyElement {
    div()
        .id("pr-agents-working")
        .probe("pr-agents-working")
        .flex_none()
        .h(px(parts::ROW))
        .px_2()
        .flex()
        .items_center()
        .tip(words::AGENTS_WORKING)
        .child(ensemblr_ui::status_mark::spinner(
            14.,
            cx.theme().muted_foreground,
        ))
        .into_any_element()
}

/// Archive…, the merged pull request's action: the sidebar's dialog.
fn archive_button(review: &Entity<ReviewState>, cx: &App) -> Option<AnyElement> {
    let state = review.read(cx);
    let workspace = state.shown().workspace?;
    let app = state.app().clone();
    Some(
        Button::new("pr-archive")
            .probe("pr-archive")
            .primary()
            .dense()
            .flex_none()
            .icon(Icon::default().path("icons/archive.svg"))
            .label(crate::strings::commands::label(CommandId::ArchiveWorkspace))
            .on_click(move |_, window, cx| {
                handlers::run(CommandId::ArchiveWorkspace, &app, workspace, window, cx);
            })
            .into_any_element(),
    )
}

/// The band's ⋮: the rest of the pull request's actions. A row waits while
/// a request is on its way, and a merge or pull request row while the
/// Workspace's agents are `working`.
fn more(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    working: bool,
) -> Option<impl IntoElement> {
    let extras = extras(checks);
    if extras.is_empty() {
        return None;
    }
    let review = review.clone();
    Some(
        Button::new("pr-more")
            .probe("pr-more")
            .ghost()
            .dense()
            .flex_none()
            .icon(IconName::EllipsisVertical)
            .tip(words::MORE_ACTIONS)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let state = review.read(cx);
                let busy = state.busy();
                // Archive… runs as the sidebar's menu runs it, once the
                // menu's click is over.
                let run = crate::ui::sidebar::menu::runner(state.app().clone());
                let workspace = state.shown().workspace;
                let rows = extras.iter().map(|&extra| {
                    let row = Row::new(words::menu_row(extra));
                    if let Some(command) = extra.command() {
                        let review = review.clone();
                        row.disabled(busy || extra.waits(working))
                            .on_click(move |_, window, cx| {
                                commands::run(command, &review, window, cx);
                            })
                    } else {
                        let run = std::rc::Rc::clone(&run);
                        row.disabled(workspace.is_none())
                            .on_click(move |_, window, cx| {
                                if let Some(workspace) = workspace {
                                    run(CommandId::ArchiveWorkspace, workspace, window, cx);
                                }
                            })
                    }
                });
                Menu::new().rows(rows).build(menu, window, cx)
            }),
    )
}

/// Why the merge couldn't be prepared, under the band, with Try again,
/// which opens the merge again.
fn merge_failed(review: &Entity<ReviewState>, cx: &App) -> Option<AnyElement> {
    let failure = review.read(cx).merge_failure()?.clone();
    let retry = review.clone();
    let body = h_flex()
        .w_full()
        .items_start()
        .justify_between()
        .gap_2()
        .child(
            v_flex()
                .min_w_0()
                .gap_1()
                .child(format!(
                    "{} {}",
                    review_words::dialogs::MERGE_FAILED_LINE,
                    failure.why
                ))
                .children(failure.command.map(|command| {
                    ensemblr_ui::parts::command_chip("merge-failed-command", command, cx)
                })),
        )
        .child(
            Button::new("merge-try-again")
                .outline()
                .dense()
                .flex_none()
                .label(review_words::surface::TRY_AGAIN)
                .on_click(move |_, window, cx| {
                    crate::ui::review::dialogs::merge(retry.clone(), window, cx);
                }),
        );
    Some(parts::failed_banner(body, cx).into_any_element())
}

/// A refresh that failed, with since when: the band never shows stale
/// green.
fn refresh_failed(checks: &ChecksView, cx: &App) -> Option<AnyElement> {
    let failure = checks.failure?;
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let body = v_flex()
        .gap_1()
        .child(words::refresh_failed(
            failure.problem,
            &review_words::ago(failure.since, now),
        ))
        // gh's sign-in, ready to copy.
        .when(
            failure.problem == RefreshProblem::GhNotAuthenticated,
            |line| {
                line.child(ensemblr_ui::parts::command_chip(
                    "refresh-failed-command",
                    review_words::GH_SIGN_IN,
                    cx,
                ))
            },
        );
    Some(parts::failed_banner(body, cx).into_any_element())
}

/// The tab strip's tool while Checks shows: Refresh. The band's chip opens
/// the pull request on GitHub.
pub(crate) fn tools(review: &Entity<ReviewState>, cx: &App) -> Option<AnyElement> {
    let checks = review.read(cx).shown().checks.clone()?;
    if !checks.github {
        return None;
    }
    let review = review.clone();
    Some(
        Button::new("pr-refresh")
            .probe("pr-refresh")
            .ghost()
            .dense()
            .icon(IconName::RefreshCw)
            .tip(words::REFRESH)
            .on_click(move |_, window, cx| {
                commands::run(ReviewCommand::RefreshChecks, &review, window, cx);
            })
            .into_any_element(),
    )
}
