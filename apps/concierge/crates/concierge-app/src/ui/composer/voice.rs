//! Dictation in the composer: the microphone button, which pulses with the
//! input level while it records, and the status line above the buttons
//! that asks before the download, shows its progress, the time recorded,
//! and what went wrong (ADR 0027).

use ensemblr_ui::tooltip::Tipped as _;
use std::time::Duration;

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Entity, EntityId, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::progress::Progress;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::dictation::{
    DOWNLOAD_QUESTION, Recovery, TRANSCRIBING, elapsed_label, progress_fraction, progress_label,
};
use crate::state::dictation::{DictationModel, Phase};

/// The recording dot's size at silence; it grows with the level.
const DOT: f32 = 8.;

/// How much the dot grows at full level.
const DOT_GROWTH: f32 = 6.;

/// The least a status line's words keep before the buttons beside them
/// drop to the next line.
const WORDS_ROOM: f32 = 120.;

/// The microphone button; `None` where dictation can't run.
pub(super) fn microphone(
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    let model = dictation.read(cx);
    if model.is_hidden() {
        return None;
    }
    // Another composer's dictation is going on: this one waits it out.
    let ours = model.answers_to(owner);
    let level = match model.phase() {
        Phase::Recording(recording) if ours => Some(recording.level()),
        _ => None,
    };
    // A loading button takes no clicks, and the click is how a composer
    // takes over a download whose composer closed.
    let busy = model.is_owned_by(owner)
        && matches!(
            model.phase(),
            Phase::Downloading { .. } | Phase::Transcribing
        );
    let tooltip = if !ours {
        "Dictation is in use in another composer"
    } else if level.is_some() {
        "Finish dictating (Enter)"
    } else if matches!(model.phase(), Phase::Starting) {
        "Stop the microphone (Esc)"
    } else {
        "Dictate"
    };
    let dictation = dictation.clone();
    let button = Button::new("dictate")
        .icon(IconName::Mic)
        .tip(tooltip)
        .disabled(!ours)
        .loading(busy)
        .map(|button| {
            if level.is_some() {
                button.danger()
            } else {
                button.ghost()
            }
        })
        .on_click(move |_, _, cx| {
            dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
        });
    // A ring around the button that brightens as the user speaks.
    Some(
        div()
            .rounded_full()
            .p(px(2.))
            .when_some(level, |ring, level| {
                ring.bg(cx.theme().danger.opacity(0.12 + 0.5 * level))
            })
            .child(button)
            .into_any_element(),
    )
}

/// The status line for the dictation `owner` started; `None` when there is
/// nothing to say.
pub(super) fn status(
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    let model = dictation.read(cx);
    if !model.is_owned_by(owner) {
        return None;
    }
    let line = h_flex()
        .flex_wrap()
        .gap_x_2()
        .gap_y_1()
        .px_2()
        .min_h(px(28.))
        .text_body();
    let element = match model.phase() {
        Phase::Idle => return None,
        Phase::Confirming => line
            .child(
                Icon::new(IconName::Mic)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(words(DOWNLOAD_QUESTION))
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(action(
                        "dictation-not-now",
                        "Not now",
                        false,
                        dictation,
                        move |d, cx| {
                            d.cancel(owner, cx);
                        },
                    ))
                    .child(action(
                        "dictation-download",
                        "Download",
                        true,
                        dictation,
                        |d, cx| {
                            d.download(cx);
                        },
                    )),
            )
            .into_any_element(),
        Phase::Downloading { progress, ours } => {
            let (downloaded, total) = progress.get();
            downloading(line, downloaded, total, *ours, dictation)
        }
        Phase::Starting => line
            .text_color(cx.theme().muted_foreground)
            .child(ensemblr_ui::status_mark::spinner(
                12.,
                cx.theme().muted_foreground,
            ))
            .child("Starting the microphone…")
            .into_any_element(),
        Phase::Recording(recording) => listening(line, recording.level(), recording.elapsed(), cx),
        Phase::Transcribing => line
            .text_color(cx.theme().muted_foreground)
            .child(ensemblr_ui::status_mark::spinner(
                12.,
                cx.theme().muted_foreground,
            ))
            .child(TRANSCRIBING)
            .into_any_element(),
        Phase::Failed {
            message, recovery, ..
        } => failure(message, *recovery, dictation, owner, cx),
    };
    Some(element)
}

/// The download's progress, with a button that stops it.
fn downloading(
    line: Div,
    downloaded: u64,
    total: u64,
    ours: bool,
    dictation: &Entity<DictationModel>,
) -> AnyElement {
    let what = if ours {
        "Downloading the speech model"
    } else {
        "Another download of the speech model is running"
    };
    let label = if total == 0 {
        format!("{what}…")
    } else {
        format!("{what}… {}", progress_label(downloaded, total))
    };
    v_flex()
        .gap_1()
        .child(
            line.child(words(label))
                .child(h_flex().flex_none().child(action(
                    "dictation-cancel-download",
                    "Cancel",
                    false,
                    dictation,
                    DictationModel::cancel_download,
                ))),
        )
        .child(
            div().px_2().pb_1().child(
                Progress::new("dictation-download")
                    .value(progress_fraction(downloaded, total) * 100.)
                    .loading(total == 0),
            ),
        )
        .into_any_element()
}

/// A recording: a dot that grows with the input `level`, and the time.
fn listening(line: Div, level: f32, elapsed: Duration, cx: &App) -> AnyElement {
    let dot = DOT + DOT_GROWTH * level;
    line.child(
        div()
            .flex_none()
            .size(px(DOT + DOT_GROWTH))
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(dot)).rounded_full().bg(cx.theme().danger)),
    )
    .child("Listening")
    .child(
        div()
            .font_family(cx.theme().mono_font_family.clone())
            .text_color(cx.theme().muted_foreground)
            .child(elapsed_label(elapsed)),
    )
    .child(
        words("Enter finishes · Esc cancels")
            .text_small()
            .text_color(cx.theme().muted_foreground),
    )
    .into_any_element()
}

/// What went wrong, with what the user can do about it and a button that
/// closes it.
fn failure(
    message: &str,
    recovery: Recovery,
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> AnyElement {
    let (icon, colour) = if recovery == Recovery::Notice {
        (IconName::Info, cx.theme().muted_foreground)
    } else {
        (IconName::CircleAlert, cx.theme().danger)
    };
    let retry = match recovery {
        Recovery::Retry => Some("Try again"),
        Recovery::Redownload => Some("Download again"),
        Recovery::Download
        | Recovery::Notice
        | Recovery::Wait
        | Recovery::Quiet
        | Recovery::Hide => None,
    };
    h_flex()
        .flex_wrap()
        .items_start()
        .gap_x_2()
        .gap_y_1()
        .px_2()
        .py_1()
        .text_body()
        .child(Icon::new(icon).small().flex_none().text_color(colour))
        .child(words(message.to_owned()).text_color(colour))
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .children(retry.map(|label| {
                    action(
                        "dictation-retry",
                        label,
                        false,
                        dictation,
                        DictationModel::retry,
                    )
                }))
                .child(
                    Button::new("dictation-dismiss")
                        .ghost()
                        .dense()
                        .icon(IconName::Close)
                        .tip("Close")
                        .on_click({
                            let dictation = dictation.clone();
                            move |_, _, cx| {
                                dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
                            }
                        }),
                ),
        )
        .into_any_element()
}

/// A status line's words: they take what the buttons beside them leave, and
/// when that is under `WORDS_ROOM` the buttons drop to the next line.
fn words(text: impl Into<SharedString>) -> Div {
    div().flex_grow_1().min_w(px(WORDS_ROOM)).child(text.into())
}

/// A small button in the status line that runs `run` on the dictation.
fn action(
    id: &'static str,
    label: &'static str,
    primary: bool,
    dictation: &Entity<DictationModel>,
    run: impl Fn(&mut DictationModel, &mut gpui::Context<'_, DictationModel>) + 'static,
) -> impl IntoElement {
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
        .on_click(move |_, _, cx| dictation.update(cx, |dictation, cx| run(dictation, cx)))
}
