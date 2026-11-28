//! Settings › Integrations › Dictation (ADR 0142): the microphone's switch,
//! then the speech model: whether it's downloaded, its download's progress
//! and what went wrong, with Download, Resume, Cancel, Remove or Try
//! again. The daemon keeps the model; this row only shows what it says.

use ensemblr_client::SpeechModel;
use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::dictation::progress_fraction;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, row, section};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, Window, div};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::progress::Progress;
use gpui_component::{ActiveTheme as _, IconName};

use super::row::form::Form;
use crate::model::dictation::Trouble;
use crate::model::settings::panes::GroupId;
use crate::state::dictation::DictationModel;
use crate::strings::dictation as words;
use crate::strings::settings_rows as rows;

/// The Dictation group: its switch over the speech model's row.
pub(super) fn group(
    form: &Form,
    dictation: Option<&Entity<DictationModel>>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let extra = dictation
        .map(|dictation| vec![model_row(dictation, cx)])
        .unwrap_or_default();
    let body = form.body(&[SettingId::DictationEnabled], extra, window, cx);
    section(
        rows::group(GroupId::Dictation),
        rows::group_line(GroupId::Dictation),
        body,
        cx,
    )
    .into_any_element()
}

/// What the row shows: its line, its button and what goes under it.
struct Shown {
    line: String,
    button: Option<Button>,
    below: Option<AnyElement>,
}

/// The speech model's row.
fn model_row(dictation: &Entity<DictationModel>, cx: &App) -> AnyElement {
    let model = dictation.read(cx);
    let shown = match model.status() {
        None => Shown {
            line: words::CHECKING.get().to_owned(),
            button: None,
            below: None,
        },
        Some(status) => shown(status.model, status.size, dictation, cx),
    };
    let control = div().flex_none().children(shown.button).into_any_element();
    row(
        words::MODEL,
        Some(shown.line.into()),
        control,
        shown.below,
        cx,
    )
}

fn shown(model: SpeechModel, size: u64, dictation: &Entity<DictationModel>, cx: &App) -> Shown {
    match model {
        SpeechModel::Unavailable { why } => Shown {
            line: words::trouble(Trouble::Daemon(why)).to_owned(),
            button: None,
            below: None,
        },
        SpeechModel::Missing => Shown {
            line: words::missing(size),
            button: Some(button(
                "dictation-model-download",
                words::DOWNLOAD.get(),
                true,
                dictation,
            )),
            below: None,
        },
        SpeechModel::Partial { downloaded } => Shown {
            line: words::partial(downloaded, size),
            button: Some(button(
                "dictation-model-resume",
                words::RESUME.get(),
                true,
                dictation,
            )),
            below: None,
        },
        SpeechModel::Downloading { downloaded } => Shown {
            line: words::downloading(downloaded, size),
            button: Some(cancel(dictation)),
            below: Some(
                Progress::new("dictation-model-progress")
                    .value(progress_fraction(downloaded, size) * 100.)
                    .into_any_element(),
            ),
        },
        SpeechModel::Failed {
            problem,
            downloaded,
        } => Shown {
            line: if downloaded > 0 {
                words::partial(downloaded, size)
            } else {
                words::missing(size)
            },
            button: Some(button(
                "dictation-model-retry",
                words::TRY_AGAIN.get(),
                false,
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
            line: words::ready(size),
            button: Some(remove(dictation)),
            below: None,
        },
    }
}

/// Download, Resume or Try again: starts the download.
fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    dictation: &Entity<DictationModel>,
) -> Button {
    let dictation = dictation.clone();
    Button::new(id)
        .dense()
        .label(label)
        .map(|button| {
            if primary {
                button.primary()
            } else {
                button.outline()
            }
        })
        .on_click(move |_, _, cx| dictation.update(cx, DictationModel::download))
}

fn cancel(dictation: &Entity<DictationModel>) -> Button {
    let dictation = dictation.clone();
    Button::new("dictation-model-cancel")
        .dense()
        .outline()
        .label(words::CANCEL)
        .on_click(move |_, _, cx| dictation.update(cx, DictationModel::cancel_download))
}

fn remove(dictation: &Entity<DictationModel>) -> Button {
    let dictation = dictation.clone();
    Button::new("dictation-model-remove")
        .dense()
        .outline()
        .label(words::REMOVE)
        .tip(words::REMOVE_TIP)
        .on_click(move |_, _, cx| dictation.update(cx, DictationModel::remove))
}
