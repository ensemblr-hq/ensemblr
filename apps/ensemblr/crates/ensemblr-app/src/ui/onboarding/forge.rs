//! The forge step: git and either forge's CLI as B's setup check rows
//! (`ui::setup::check_row_in_step`). One forge installed and signed in is
//! enough, so a forge that isn't ready and that the user doesn't use, because
//! the other is ready or the daemon calls it irrelevant to their Projects, is
//! folded behind one quiet button instead of nagging; the button opens its
//! rows, to set it up on purpose. A forge that is ready is never folded: with
//! both ready, both show as ready. The footer's Check again checks every row.

use ensemblr_core::forge::Forge;
use ensemblr_core::setup::CheckId;
use ensemblr_ui::settings_parts::group;
use gpui::{AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::h_flex;

use crate::model::onboarding::{check, forge_checks, forge_optional, forge_quiet};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;
use crate::ui::setup::check_row_in_step;

/// The forge a row of `id` belongs to, `None` for git.
fn owner_of(id: CheckId) -> Option<Forge> {
    match id {
        CheckId::GhInstalled | CheckId::GhSignedIn => Some(Forge::Github),
        CheckId::GlabInstalled | CheckId::GlabSignedIn => Some(Forge::Gitlab),
        _ => None,
    }
}

/// The forges whose rows stay folded: quiet, and not opened by the user.
///
/// # Arguments
///
/// * `onboarding`: the wizard's state, read for the report and what is open.
pub(super) fn folded(onboarding: &Onboarding) -> Vec<Forge> {
    let report = onboarding.report();
    [Forge::Github, Forge::Gitlab]
        .into_iter()
        .filter(|forge| {
            forge_quiet(*forge, report) && !onboarding.wizard().forges_opened.contains(forge)
        })
        .collect()
}

/// The rows of git and the forges in use, then one quiet button for each
/// forge that is folded; a forge opened keeps its rows, dimmed while the
/// other is ready.
///
/// # Arguments
///
/// * `entity`: the wizard, told when a folded forge is opened.
/// * `onboarding`: the wizard's state, read for the report.
/// * `cx`: the app, for the theme.
pub(super) fn body(entity: &Entity<Onboarding>, onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let folded = folded(onboarding);
    let mut rows: Vec<AnyElement> = forge_checks(report)
        .into_iter()
        .filter(|id| owner_of(*id).is_none_or(|forge| !folded.contains(&forge)))
        .filter_map(|id| {
            let dimmed = owner_of(id).is_some_and(|forge| forge_optional(forge, report));
            check(report, id).map(|check| check_row_in_step(check, dimmed, true, cx))
        })
        .collect();
    rows.extend(folded.into_iter().map(|forge| {
        let entity = entity.clone();
        h_flex()
            .w_full()
            .px(px(ensemblr_ui::space::CARD))
            .py_2()
            .child(
                Button::new(gpui::SharedString::from(format!("forge-open-{forge:?}")))
                    .ghost()
                    .label(words::set_up_forge_too(forge))
                    .on_click(move |_, _, cx| {
                        entity.update(cx, |onboarding, cx| onboarding.open_forge(forge, cx));
                    }),
            )
            .into_any_element()
    }));
    group(rows, cx).into_any_element()
}
