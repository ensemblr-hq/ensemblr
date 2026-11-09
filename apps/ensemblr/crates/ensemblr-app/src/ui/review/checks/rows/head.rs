//! The Checks tab's status band, pinned over its rows (ADR 0149): tinted
//! for the pull request's tone, its number as a chip that opens it on
//! GitHub, its state, the one next action and a menu of the rest; under it
//! a merge that couldn't be prepared and a refresh that failed. The tab
//! strip's tool is Refresh.

use ensemblr_client::{ChecksView, RefreshProblem};
use ensemblr_core::review::pr::{PrPill, PrSnapshot, PrState};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::button;
use crate::command::CommandId;
use crate::command::review::ReviewCommand;
use crate::model::review::checks::{Next, next};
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

/// The band and the banners under it: the tab's pinned head.
pub(in crate::ui::review::checks) fn pinned(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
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
        Some(checks) => status(band, review, checks, cx),
    };
    let banners: Vec<AnyElement> = merge_failed(review, cx)
        .into_iter()
        .chain(checks.and_then(|checks| refresh_failed(checks, cx)))
        .collect();
    v_flex()
        .flex_none()
        .child(band)
        .when(!banners.is_empty(), |head| {
            head.child(v_flex().px_3().pt_2().gap_2().children(banners))
        })
        .into_any_element()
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
        .children(next_button(review, checks, cx))
        .children(more(review, checks, cx))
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

/// The one next action: primary, but Merge… outlined while the checks run.
/// Merge… has no icon: the merge glyph is the merged state's mark.
fn next_button(review: &Entity<ReviewState>, checks: &ChecksView, cx: &App) -> Option<Button> {
    const PR: &str = "icons/git-pull-request.svg";
    let next = next(checks);
    let (id, label, command, icon) = match next {
        Next::NotGithub => return None,
        Next::Create => (
            "pr-create",
            words::CREATE_PR,
            ReviewCommand::CreateOrUpdatePr,
            Some(PR),
        ),
        Next::MarkReady => (
            "pr-ready",
            words::MARK_READY,
            ReviewCommand::MarkPrReady,
            Some(PR),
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
    Some(if next == Next::Wait {
        button.outline()
    } else {
        button.primary()
    })
}

/// A row of the band's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Extra {
    /// Runs a command.
    Run(&'static str, ReviewCommand),
    /// Opens the pull request on GitHub.
    Open(String),
}

/// The actions the band's button doesn't show.
fn extras(checks: &ChecksView) -> Vec<Extra> {
    let label = |command| crate::strings::commands::label(CommandId::Review(command));
    let next = next(checks);
    let open = checks
        .pr
        .as_ref()
        .is_some_and(|pr| matches!(pr.state, PrState::Draft | PrState::Open));
    let mut rows = Vec::new();
    if open {
        rows.push(Extra::Run(
            words::MENU_UPDATE_PR,
            ReviewCommand::CreateOrUpdatePr,
        ));
        rows.push(Extra::Run(
            label(ReviewCommand::ReviewChanges),
            ReviewCommand::ReviewChanges,
        ));
        if !matches!(next, Next::Merge | Next::Wait) {
            rows.push(Extra::Run(
                label(ReviewCommand::MergePr),
                ReviewCommand::MergePr,
            ));
        }
    }
    if next == Next::Create {
        for command in [
            ReviewCommand::CreateDraftPr,
            ReviewCommand::CreatePrManually,
        ] {
            rows.push(Extra::Run(label(command), command));
        }
    }
    rows.extend(checks.pr.as_ref().map(|pr| Extra::Open(pr.pr.url.clone())));
    rows
}

/// The band's ⋮: the rest of the pull request's actions.
fn more(review: &Entity<ReviewState>, checks: &ChecksView, _: &App) -> Option<impl IntoElement> {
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
                let busy = review.read(cx).busy();
                let rows = extras.iter().map(|extra| match extra.clone() {
                    Extra::Run(label, command) => {
                        let review = review.clone();
                        Row::new(label)
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                commands::run(command, &review, window, cx);
                            })
                    }
                    Extra::Open(url) => {
                        Row::new(words::OPEN_ON_GITHUB).on_click(move |_, _, cx| cx.open_url(&url))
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

/// A refresh that failed, with since when: the tab never shows stale green.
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

/// The tab strip's tool while Checks shows: Refresh. The band's chip and
/// menu open the pull request on GitHub.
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

#[cfg(test)]
mod tests {
    use ensemblr_client::ChecksView;
    use ensemblr_core::review::pr::{PrPill, PrState};

    use super::{Extra, extras};
    use crate::command::review::ReviewCommand;
    use crate::model::review::checks::testing::view;

    fn commands(checks: &ChecksView) -> Vec<Option<ReviewCommand>> {
        extras(checks)
            .into_iter()
            .map(|extra| match extra {
                Extra::Run(_, command) => Some(command),
                Extra::Open(_) => None,
            })
            .collect()
    }

    #[test]
    fn the_menu_holds_what_the_bands_button_does_not() {
        let ready = view(PrState::Open, PrPill::Ready, Vec::new());
        assert_eq!(
            commands(&ready),
            [
                Some(ReviewCommand::CreateOrUpdatePr),
                Some(ReviewCommand::ReviewChanges),
                None,
            ]
        );
        let draft = view(PrState::Draft, PrPill::Draft, Vec::new());
        assert!(commands(&draft).contains(&Some(ReviewCommand::MergePr)));
        let none = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        assert_eq!(
            commands(&none),
            [
                Some(ReviewCommand::CreateDraftPr),
                Some(ReviewCommand::CreatePrManually),
            ]
        );
        assert_eq!(extras(&ChecksView::default()), Vec::<Extra>::new());
    }
}
