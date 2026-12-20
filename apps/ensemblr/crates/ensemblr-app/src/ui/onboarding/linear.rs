//! Linear: optional. The setup check says where it stands and the same
//! Connect action as Settings starts OAuth here.

use ensemblr_client::integrations::TrackerAccountState;
use ensemblr_core::setup::CheckId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::settings_parts::{group, row};
use gpui::{AnyElement, App, IntoElement as _, SharedString};
use gpui_component::button::Button;

use super::parts::{Tone, pill};
use crate::model::onboarding::{Step, check, gate};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;

/// Linear's row.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let shown = onboarding.app().read(cx);
    let linear = shown.issues();
    let sign_in = shown.linear();
    let connected = gate(Step::Linear, report)
        || linear.info.as_ref().is_some_and(|info| {
            info.linear
                .iter()
                .any(|account| account.state == TrackerAccountState::Connected)
        });
    let failure = linear.failure.clone().or_else(|| {
        (!linear.has_secret_store()).then(|| words::LINEAR_STORE_FIRST.get().to_owned())
    });
    let enabled = linear.has_client_id()
        && linear.has_secret_store()
        && !sign_in.sign_in_starting
        && sign_in.sign_in.is_none();
    let control = if connected {
        pill(words::CONNECTED.get(), Tone::Good, cx)
    } else {
        Button::new("onboarding-connect-linear")
            .primary_action(enabled, cx)
            .dense()
            .label(crate::strings::integrations::linear::CONNECT)
            .on_click(|_, window, cx| {
                window.dispatch_action(
                    crate::command::integrations::action(
                        crate::command::integrations::IntegrationsCommand::ConnectLinear,
                    ),
                    cx,
                );
            })
            .into_any_element()
    };
    let line = (!connected).then(|| {
        failure.map_or_else(
            || {
                let state = check(report, CheckId::Linear)
                    .map_or(words::NOT_CONNECTED.get(), |check| {
                        words::state(&check.state)
                    });
                SharedString::from(ensemblr_lang::join_sentences(&[
                    &format!("{state}."),
                    words::LINEAR_LATER.get(),
                ]))
            },
            SharedString::from,
        )
    });
    group(vec![row(words::LINEAR, line, control, None, cx)], cx).into_any_element()
}
