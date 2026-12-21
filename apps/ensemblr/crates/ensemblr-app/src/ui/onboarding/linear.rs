//! The optional Trackers step: Linear and Kaneo account rows.

use ensemblr_client::integrations::TrackerAccountState;
use ensemblr_core::setup::{CheckId, SetupReport};
use ensemblr_ui::parts::Dense as _;

use ensemblr_ui::settings_parts::{group, row};
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, SharedString, Styled as _};
use gpui_component::{Disableable as _, Icon, button::Button, v_flex};

use super::parts::{Tone, pill};
use crate::model::onboarding::check;
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;

/// Renders both Tracker rows from `onboarding` and `cx`; returns the step body.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let shown = onboarding.app().read(cx);
    let linear = shown.issues();
    let sign_in = shown.linear();
    let any = |state: TrackerAccountState| {
        linear
            .info
            .as_ref()
            .is_some_and(|info| info.linear.iter().any(|account| account.state == state))
    };
    let waiting = any(TrackerAccountState::WaitingForFleet);
    let connected = !waiting
        && check(report, CheckId::Linear)
            .is_some_and(|c| c.state == ensemblr_core::setup::CheckState::Passed)
        || any(TrackerAccountState::Connected);
    let failure = linear.linear_failure.clone().or_else(|| {
        (!linear.has_secret_store()).then(|| words::LINEAR_STORE_FIRST.get().to_owned())
    });
    let enabled = linear.has_client_id()
        && linear.has_secret_store()
        && !sign_in.sign_in_starting
        && sign_in.sign_in.is_none();
    let app = onboarding.app().clone();
    let control = if connected {
        pill(words::CONNECTED.get(), Tone::Good, cx)
    } else {
        Button::new("onboarding-connect-linear")
            .outline()
            .disabled(!enabled)
            .dense()
            .icon(Icon::default().path("icons/linear.svg"))
            .label(if waiting {
                crate::strings::integrations::linear::CONNECT_AGAIN
            } else {
                crate::strings::integrations::linear::CONNECT
            })
            .on_click(move |_, window, cx| {
                app.update(cx, |app, cx| {
                    app.connect_linear(Some(window.window_handle()), cx);
                });
            })
            .into_any_element()
    };
    let line = (!connected).then(|| {
        failure.map_or_else(
            || {
                if waiting {
                    crate::strings::integrations::linear::WAITING_LINE.into()
                } else {
                    unconnected(report, CheckId::Linear)
                }
            },
            SharedString::from,
        )
    });
    let app = onboarding.app().clone();
    let kaneo_connected = check(report, CheckId::Kaneo)
        .is_some_and(|c| c.state == ensemblr_core::setup::CheckState::Passed)
        || linear.info.as_ref().is_some_and(|info| {
            info.kaneo
                .iter()
                .any(|a| a.state == ensemblr_client::integrations::KaneoAccountState::Connected)
        });
    let kaneo = Button::new("wizard-connect-kaneo")
        .outline()
        .dense()
        .icon(Icon::default().path("icons/kaneo.svg"))
        .label(crate::strings::integrations::kaneo::CONNECT)
        .on_click(move |_, window, cx| {
            crate::ui::integrations::kaneo::open(&app, None, window, cx);
        });
    let shared = crate::ui::integrations::in_fleet(linear.info.as_ref());
    let rows = group(
        vec![
            row(words::LINEAR, line, control, None, cx),
            row(
                crate::strings::integrations::kaneo::NAME,
                (!kaneo_connected).then(|| unconnected(report, CheckId::Kaneo)),
                if kaneo_connected {
                    pill(words::CONNECTED.get(), Tone::Good, cx)
                } else {
                    kaneo.into_any_element()
                },
                None,
                cx,
            ),
        ],
        cx,
    );
    v_flex()
        .gap_2()
        .children(shared.then(|| crate::ui::integrations::fleet_line(cx)))
        .child(rows)
        .into_any_element()
}

/// Returns the line of a tracker that isn't connected: where the check `id`
/// stands in `report`, then that connecting can wait.
fn unconnected(report: &SetupReport, id: CheckId) -> SharedString {
    let state = check(report, id).map_or(words::NOT_CONNECTED.get(), |check| {
        words::state(&check.state)
    });
    SharedString::from(ensemblr_lang::join_sentences(&[
        &format!("{state}."),
        words::LINEAR_LATER.get(),
    ]))
}
