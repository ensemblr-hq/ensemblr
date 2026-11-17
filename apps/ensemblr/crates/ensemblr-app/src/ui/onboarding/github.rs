//! GitHub: git, `gh` and signed in to GitHub, each as B's setup check row
//! with its Install or Sign-in (`ui::setup::check_row_in_step`); the
//! footer's Check again checks all three.

use ensemblr_core::setup::CheckId;
use ensemblr_ui::settings_parts::group;
use gpui::{AnyElement, App, IntoElement as _};

use crate::model::onboarding::check;
use crate::state::onboarding::Onboarding;
use crate::ui::setup::check_row_in_step;

/// The three checks.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let rows = [CheckId::Git, CheckId::GhInstalled, CheckId::GhSignedIn]
        .into_iter()
        .filter_map(|id| check(report, id))
        .map(|check| check_row_in_step(check, true, cx))
        .collect();
    group(rows, cx).into_any_element()
}
