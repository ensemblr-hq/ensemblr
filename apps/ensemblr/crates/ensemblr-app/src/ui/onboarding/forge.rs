//! The forge step: git and either forge's CLI as B's setup check rows
//! (`ui::setup::check_row_in_step`). One forge installed and signed in is
//! enough, so the forge that is not ready is optional and quiet while the
//! other is, as a Harness is; the footer's Check again checks every row.

use ensemblr_core::forge::Forge;
use ensemblr_core::setup::CheckId;
use ensemblr_ui::settings_parts::group;
use gpui::{AnyElement, App, IntoElement as _};

use crate::model::onboarding::{check, forge_checks, forge_optional};
use crate::state::onboarding::Onboarding;
use crate::ui::setup::check_row_in_step;

/// The forge a row of `id` belongs to, `None` for git.
fn owner_of(id: CheckId) -> Option<Forge> {
    match id {
        CheckId::GhInstalled | CheckId::GhSignedIn => Some(Forge::Github),
        CheckId::GlabInstalled | CheckId::GlabSignedIn => Some(Forge::Gitlab),
        _ => None,
    }
}

/// The rows of git and both forges' CLIs, the forge that is not ready dimmed
/// while the other is.
///
/// # Arguments
///
/// * `onboarding`: the wizard's state, read for the report.
/// * `cx`: the app, for the theme.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let rows = forge_checks(report)
        .into_iter()
        .filter_map(|id| {
            let dimmed = owner_of(id).is_some_and(|forge| forge_optional(forge, report));
            check(report, id).map(|check| check_row_in_step(check, dimmed, true, cx))
        })
        .collect();
    group(rows, cx).into_any_element()
}
