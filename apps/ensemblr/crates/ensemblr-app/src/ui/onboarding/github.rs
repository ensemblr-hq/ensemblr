//! The forge step: which forge to set up (GitHub, GitLab or both), then git
//! and the chosen forge's CLI as B's setup check rows
//! (`ui::setup::check_row_in_step`), `glab`'s ahead of `gh`'s when GitLab is
//! chosen; the footer's Check again checks every row.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::group;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Entity, IntoElement as _, ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Selectable as _, h_flex, v_flex};

use crate::model::onboarding::{Forges, check};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;
use crate::ui::setup::check_row_in_step;

/// The forge choice over the rows of git and the chosen forge's CLI.
///
/// # Arguments
///
/// * `entity`: the wizard's state, told when a choice is clicked.
/// * `onboarding`: the wizard's state, read for the choice and the report.
pub(super) fn body(entity: &Entity<Onboarding>, onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let chosen = onboarding.wizard().forges;
    let rows = chosen
        .checks()
        .into_iter()
        .filter_map(|id| check(report, id))
        .map(|check| check_row_in_step(check, true, cx))
        .collect();
    v_flex()
        .gap_3()
        .child(choice(entity, chosen, cx))
        .child(group(rows, cx))
        .into_any_element()
}

/// The question and the three choices, the picked one selected.
fn choice(entity: &Entity<Onboarding>, chosen: Forges, cx: &App) -> AnyElement {
    let buttons = Forges::ALL.map(|forges| {
        let entity = entity.clone();
        Button::new(SharedString::from(format!("forge-{forges:?}")))
            .outline()
            .dense()
            .label(words::forges_choice(forges))
            .selected(forges == chosen)
            .on_click(move |_, _, cx| {
                entity.update(cx, |onboarding, cx| onboarding.pick_forges(forges, cx));
            })
    });
    v_flex()
        .gap_1()
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::FORGE_LABEL),
        )
        .child(h_flex().gap_2().children(buttons))
        .into_any_element()
}
