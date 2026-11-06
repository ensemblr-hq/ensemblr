//! Linear: optional. The setup check says where it stands and the same
//! Connect action as Settings starts OAuth here.

use ensemblr_client::integrations::LinearAccountState;
use ensemblr_core::setup::CheckId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{group, row};
use gpui::{AnyElement, App, IntoElement as _, SharedString};
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};

use super::parts::{Tone, pill};
use crate::model::onboarding::{Step, check, gate};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;

/// Linear's row.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let shown = onboarding.app().read(cx);
    let linear = shown.linear();
    let connected = gate(Step::Linear, report)
        || linear.info.as_ref().is_some_and(|info| {
            info.linear
                .iter()
                .any(|account| account.state == LinearAccountState::Connected)
        });
    let failure = linear.failure.clone().or_else(|| {
        (!linear.has_secret_store())
            .then(|| "Choose a secret store in Settings before connecting Linear.".to_owned())
    });
    let enabled = linear.has_client_id()
        && linear.has_secret_store()
        && !linear.sign_in_starting
        && linear.sign_in.is_none();
    let control = if connected {
        pill(words::CONNECTED, Tone::Good, cx)
    } else {
        Button::new("onboarding-connect-linear")
            .primary()
            .dense()
            .label(crate::strings::integrations::linear::CONNECT)
            .disabled(!enabled)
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
                    .map_or(words::NOT_CONNECTED, |check| words::state(&check.state));
                SharedString::from(format!("{state}. {}", words::LINEAR_LATER))
            },
            SharedString::from,
        )
    });
    group(vec![row(words::LINEAR, line, control, None, cx)], cx).into_any_element()
}
