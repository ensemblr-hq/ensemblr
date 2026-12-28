//! Settings › Integrations › Dictation (ADR 0142, 0289): the microphone's
//! switch, the choice of speech model, then a row per model: whether it's
//! downloaded, its download's progress and what went wrong, with Download,
//! Resume, Cancel, Remove or Try again. The daemon keeps the models; these
//! rows only show what it says.

use ensemblr_client::{ModelStatus, SpeechModel, SpeechModelId};
use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::dictation::{model_description, model_name, progress_fraction};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, note, row, section};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, Window, div};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::progress::Progress;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, v_flex};

use super::row::form::Form;
use crate::model::dictation::Trouble;
use crate::model::settings::panes::GroupId;
use crate::state::dictation::DictationModel;
use crate::strings::dictation as words;
use crate::strings::settings_rows as rows;

/// The Dictation group: its settings over a row per speech model.
///
/// `form` draws the settings, `dictation` is the app's where it runs, and
/// the group is drawn in `window` and `cx`. Returns the section.
pub(super) fn group(
    form: &Form,
    dictation: Option<&Entity<DictationModel>>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let extra = dictation
        .map(|dictation| model_rows(dictation, cx))
        .unwrap_or_default();
    let body = form.body(
        &[SettingId::DictationEnabled, SettingId::DictationSpeechModel],
        extra,
        window,
        cx,
    );
    section(
        rows::group(GroupId::Dictation),
        rows::group_line(GroupId::Dictation),
        body,
        cx,
    )
    .into_any_element()
}

/// A row per model, or, where dictation can't run here, one row saying why.
fn model_rows(dictation: &Entity<DictationModel>, cx: &App) -> Vec<AnyElement> {
    let selected = dictation.read(cx).speech_model();
    let unavailable =
        dictation
            .read(cx)
            .status()
            .and_then(|status| match status.of(selected).state {
                SpeechModel::Unavailable { why } => Some((selected, why)),
                _ => None,
            });
    match unavailable {
        Some((model, why)) => vec![row(
            model_name(model).get(),
            Some(words::trouble(Trouble::Daemon(why)).into()),
            div().into_any_element(),
            None,
            cx,
        )],
        None => SpeechModelId::ALL
            .into_iter()
            .map(|model| model_row(model, dictation, cx))
            .collect(),
    }
}

/// What a model's row shows: its state's line, its button and what goes
/// under the line.
struct Shown {
    state: String,
    button: Option<Button>,
    below: Option<AnyElement>,
}

/// `model`'s row: its name over its languages, then where it stands.
fn model_row(model: SpeechModelId, dictation: &Entity<DictationModel>, cx: &App) -> AnyElement {
    let shown = match dictation.read(cx).status() {
        None => Shown {
            state: words::CHECKING.get().to_owned(),
            button: None,
            below: None,
        },
        Some(status) => shown(
            status.of(model),
            model == dictation.read(cx).speech_model(),
            dictation,
            cx,
        ),
    };
    let control = div().flex_none().children(shown.button).into_any_element();
    let below = v_flex()
        .gap_2()
        .child(note(shown.state, cx))
        .children(shown.below)
        .into_any_element();
    row(
        model_name(model).get(),
        Some(model_description(model).get().into()),
        control,
        Some(below),
        cx,
    )
}

/// What `status` puts in its model's row, its buttons acting on
/// `dictation`. Only the `selected` model's Download or Resume is filled, so
/// the card has one primary button.
fn shown(
    status: ModelStatus,
    selected: bool,
    dictation: &Entity<DictationModel>,
    cx: &App,
) -> Shown {
    let (model, size) = (status.id, status.size);
    match status.state {
        SpeechModel::Unavailable { why } => Shown {
            state: words::trouble(Trouble::Daemon(why)).to_owned(),
            button: None,
            below: None,
        },
        SpeechModel::Missing => Shown {
            state: words::missing(size),
            button: Some(button(
                "dictation-model-download",
                words::DOWNLOAD.get(),
                selected,
                model,
                dictation,
            )),
            below: None,
        },
        SpeechModel::Partial { downloaded } => Shown {
            state: words::partial(downloaded, size),
            button: Some(button(
                "dictation-model-resume",
                words::RESUME.get(),
                selected,
                model,
                dictation,
            )),
            below: None,
        },
        SpeechModel::Downloading { downloaded } => Shown {
            state: words::downloading(downloaded, size),
            button: Some(cancel(model, dictation)),
            below: Some(
                Progress::new(("dictation-model-progress", model as usize))
                    .value(progress_fraction(downloaded, size) * 100.)
                    .into_any_element(),
            ),
        },
        SpeechModel::Failed {
            problem,
            downloaded,
        } => Shown {
            state: if downloaded > 0 {
                words::partial(downloaded, size)
            } else {
                words::missing(size)
            },
            button: Some(button(
                "dictation-model-retry",
                words::TRY_AGAIN.get(),
                false,
                model,
                dictation,
            )),
            below: Some(alert(
                IconName::CircleAlert,
                cx.theme().danger,
                words::trouble(Trouble::Daemon(problem)),
                cx,
            )),
        },
        SpeechModel::Ready => Shown {
            state: words::ready(size),
            button: Some(remove(model, dictation).disabled(dictation.read(cx).is_using(model))),
            below: None,
        },
    }
}

/// Download, Resume or Try again: starts `model`'s download. `id` and
/// `label` name the button, which is filled when `primary`.
fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    model: SpeechModelId,
    dictation: &Entity<DictationModel>,
) -> Button {
    let dictation = dictation.clone();
    Button::new((id, model as usize))
        .dense()
        .label(label)
        .map(|button| {
            if primary {
                button.primary()
            } else {
                button.outline()
            }
        })
        .on_click(move |_, _, cx| {
            dictation.update(cx, |dictation, cx| dictation.download_model(model, cx));
        })
}

/// The button that stops `model`'s download.
fn cancel(model: SpeechModelId, dictation: &Entity<DictationModel>) -> Button {
    let dictation = dictation.clone();
    Button::new(("dictation-model-cancel", model as usize))
        .dense()
        .outline()
        .label(words::CANCEL)
        .on_click(move |_, _, cx| {
            dictation.update(cx, |dictation, cx| dictation.cancel_model(model, cx));
        })
}

/// The button that deletes `model`.
fn remove(model: SpeechModelId, dictation: &Entity<DictationModel>) -> Button {
    let dictation = dictation.clone();
    Button::new(("dictation-model-remove", model as usize))
        .dense()
        .outline()
        .label(words::REMOVE)
        .tip(words::REMOVE_TIP)
        .on_click(move |_, _, cx| {
            dictation.update(cx, |dictation, cx| dictation.remove(model, cx));
        })
}
