//! The Checks tab's top, over its rows: a merge that couldn't be prepared
//! and a refresh that failed, each a banner, and with no forge or before
//! it answered, one quiet line saying so. The pull request's band itself
//! sits in the title band (`ui::review::pr_band`, ADR 0155). The Checks
//! tab's one tool is Refresh.

use ensemblr_client::{ChecksView, RefreshProblem};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{h_flex, v_flex};

use crate::command::review::ReviewCommand;
use crate::model::review::checks::on_forge;
use crate::state::review::ReviewState;
use crate::strings::review::{self as review_words, checks as words};
use crate::ui::review::{commands, parts};

/// The tab's top for `review`, or nothing with nothing to say. A refresh that
/// failed may be why no forge is known, so its banner stands without that line.
pub(crate) fn head(review: &Entity<ReviewState>, cx: &App) -> Option<AnyElement> {
    let checks = review.read(cx).shown().checks.clone();
    let quiet: Option<SharedString> = match checks.as_deref() {
        None => Some(words::loading(None).into()),
        Some(checks) if !on_forge(checks) && checks.failure.is_none() => {
            Some(words::NO_FORGE.get().into())
        }
        Some(_) => None,
    };
    let banners: Vec<AnyElement> = merge_failed(review, cx)
        .into_iter()
        .chain(
            checks
                .as_deref()
                .and_then(|checks| refresh_failed(checks, cx)),
        )
        .collect();
    if quiet.is_none() && banners.is_empty() {
        return None;
    }
    Some(
        v_flex()
            .flex_none()
            .when_some(quiet, |head, quiet| {
                head.child(parts::quiet(quiet, cx).pt_3())
            })
            .when(!banners.is_empty(), |head| {
                head.child(v_flex().px_2().pt_3().gap_2().children(banners))
            })
            .into_any_element(),
    )
}

/// Why the merge couldn't be prepared, with Try again, which opens the
/// merge again.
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
                .children(failure.command.clone().map(|command| {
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

/// The banner for a refresh of `checks` that failed, with since when and the
/// sign-in command it asks for, drawn with `cx`: the tab never shows stale
/// green. `None` when the last refresh worked.
fn refresh_failed(checks: &ChecksView, cx: &App) -> Option<AnyElement> {
    let failure = checks.failure.clone()?;
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let sign_in = match &failure.problem {
        RefreshProblem::GhNotAuthenticated => Some(review_words::GH_SIGN_IN.get().to_owned()),
        RefreshProblem::GlabNotAuthenticated { host } => Some(review_words::glab_sign_in(
            (!host.is_empty()).then_some(host.as_str()),
        )),
        _ => None,
    };
    let body = v_flex()
        .gap_1()
        .child(words::refresh_failed(
            &failure.problem,
            &review_words::ago(failure.since, now),
        ))
        .when_some(sign_in, |line, command| {
            line.child(ensemblr_ui::parts::command_chip(
                "refresh-failed-command",
                command,
                cx,
            ))
        });
    Some(parts::failed_banner(body, cx).into_any_element())
}

/// The tool while Checks shows on a forge, or after a refresh that failed:
/// Refresh. `floating`, it comes after when the forge last answered, or that
/// there are no checks when it never could. The island stays without Refresh
/// before the Checks view comes and on no forge, so the tab's content starts
/// where every other's does. The band's chip opens the pull request on GitHub.
pub(crate) fn tools(review: &Entity<ReviewState>, floating: bool, cx: &App) -> Option<AnyElement> {
    let note = |text: SharedString| {
        floating.then(|| parts::island_row(parts::island_note(text, cx), vec![]).into_any_element())
    };
    let Some(checks) = review.read(cx).shown().checks.clone() else {
        return note(words::UPDATING.into());
    };
    if !on_forge(&checks) && checks.failure.is_none() {
        return note(words::NOTHING_TO_CHECK.into());
    }
    let refreshing = review.read(cx).refreshing();
    let review = review.clone();
    let refresh = Refresh::new("pr-refresh", refreshing)
        .map(|button| {
            button
                .probe("pr-refresh")
                .ghost()
                .dense()
                .tip(words::REFRESH)
        })
        .on_click(move |_, window, cx| {
            commands::run(ReviewCommand::RefreshChecks, &review, window, cx);
        })
        .into_any_element();
    if !floating {
        return Some(refresh);
    }
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let updated: SharedString = match checks.fetched_at {
        Some(then) if !refreshing => words::updated(&review_words::ago(then, now)).into(),
        None if !refreshing && checks.failure.is_some() => words::NOTHING_TO_CHECK.into(),
        _ => words::UPDATING.into(),
    };
    Some(parts::island_row(parts::island_note(updated, cx), vec![refresh]).into_any_element())
}
