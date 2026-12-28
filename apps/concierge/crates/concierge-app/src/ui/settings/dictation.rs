//! The Dictation section of the General pane (ADR 0289): one row that picks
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
    use gpui::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, TestAppContext, Window,
        div,
    };

    use super::{dictation_section, picks};
    use crate::state::dictation::install;

    /// The section alone, so the picker is the window's only tab stop.
    struct Section;

    impl Render for Section {
        /// Draws the section.
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            div().children(dictation_section(cx))
        }
    }

    #[gpui::test]
    fn the_keyboard_picks_the_other_model(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let models = tempfile::tempdir().unwrap();
        let dictation = cx.update(|cx| install(models.path(), cx));
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Section);
            gpui::base::Root::new(view, window, cx)
        });
        ensemblr_ui::test_support::draw(cx);

        cx.update(Window::focus_next);
        ensemblr_ui::test_support::draw(cx);
        assert!(cx.update(|window, cx| window.focused(cx)).is_some());
        for keys in ["enter", "down down enter"] {
            cx.simulate_keystrokes(keys);
            ensemblr_ui::test_support::draw(cx);
        }

        let chosen = dictation.read_with(cx, |dictation, _| dictation.choice());
        assert_eq!(chosen, SpeechModelId::WhisperBaseEn);
    }

    #[test]
    fn the_picker_offers_both_models_and_checks_the_chosen_one() {
        for chosen in SpeechModelId::ALL {
            let checked: Vec<bool> = picks(chosen).iter().map(|pick| pick.checked).collect();
            assert_eq!(checked, SpeechModelId::ALL.map(|id| id == chosen));
        }
    }
}
