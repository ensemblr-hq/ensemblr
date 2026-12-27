//! The Dictation section of the General pane (ADR 0288): one row that picks
//! the speech model. Only where Concierge dictates itself, so not on macOS.

use ensemblr_base::SpeechModelId;
use ensemblr_ui::dictation::{model_description, model_name};
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use gpui::{AnyElement, App, IntoElement as _, SharedString};

use super::parts::{group, row, section};
use crate::state::dictation::dictation;
use crate::words::msg;

/// Returns the section, or `None` where this machine can't dictate. `cx`
/// reads the app's dictation.
pub(crate) fn dictation_section(cx: &App) -> Option<AnyElement> {
    let model = dictation(cx)?;
    if model.read(cx).is_hidden() {
        return None;
    }
    let chosen = model.read(cx).choice();
    let control = picker(
        "settings-dictation-model",
        SharedString::from(model_name(chosen).get()),
        false,
        picks(chosen),
        move |index, _, cx| {
            if let Some(picked) = SpeechModelId::ALL.get(index).copied() {
                model.update(cx, |model, cx| model.pick(picked, cx));
            }
        },
    )
    .into_any_element();
    let rows = vec![row(
        msg("settings-dictation-model").get(),
        Some(SharedString::from(model_description(chosen).get())),
        control,
        None,
        cx,
    )];
    Some(
        section(
            msg("settings-dictation-title").get(),
            None,
            group(rows, cx),
            cx,
        )
        .into_any_element(),
    )
}

/// Returns the picker's items, every model with the one for `chosen`
/// checked.
fn picks(chosen: SpeechModelId) -> Vec<Pick> {
    SpeechModelId::ALL
        .into_iter()
        .map(|id| Pick {
            label: SharedString::from(model_name(id).get()),
            detail: SharedString::default(),
            checked: id == chosen,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_base::SpeechModelId;

    use super::picks;

    #[test]
    fn the_picker_offers_both_models_and_checks_the_chosen_one() {
        for chosen in SpeechModelId::ALL {
            let checked: Vec<bool> = picks(chosen).iter().map(|pick| pick.checked).collect();
            assert_eq!(checked, SpeechModelId::ALL.map(|id| id == chosen));
        }
    }
}
