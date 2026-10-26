//! Linear: optional. Connecting it is phase 14's; until then the step
//! says where Linear stands and that connecting comes with it.

use ensemblr_core::setup::CheckId;
use ensemblr_ui::settings_parts::{group, row};
use gpui::{AnyElement, App, IntoElement as _, SharedString};

use super::parts::{Tone, pill};
use crate::model::onboarding::{Step, check, gate};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;

/// Linear's row.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let connected = gate(Step::Linear, report);
    let control = if connected {
        pill(words::CONNECTED, Tone::Good, cx)
    } else {
        let state = check(report, CheckId::Linear)
            .map_or(words::NOT_CONNECTED, |check| words::state(&check.state));
        pill(state, Tone::Neutral, cx)
    };
    let line = (!connected).then_some(SharedString::from(words::LINEAR_LATER));
    group(vec![row(words::LINEAR, line, control, None, cx)], cx).into_any_element()
}
