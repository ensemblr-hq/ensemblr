//! Dictation's scenes (ADR 0142): the composer's microphone at rest, the
//! download question, the download, a recording, the transcription and a
//! failure; and Settings › Integrations with neither speech model
//! downloaded, one ready while the other downloads, both ready, and a
//! failed download.
//!
//! Every scene's app has an offline dictation whose models aren't
//! downloaded, as a new install has, so every composer shows the
//! microphone; these scenes put it where they show it.

use std::time::Duration;

use ensemblr_client::{
    DictationProblem, DictationStatus, ModelStatus, SessionDetail, SpeechModel, SpeechModelId,
};
use ensemblr_dictation::Model;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::chat::composer::{app_with, chat_window, open_session, three_tabs};
use super::surface::Surface;
use super::{Chromes, Scene};
use crate::model::chat::TabKey;
use crate::model::dictation::{Recovery, Trouble};
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::state::dictation::{Phase, Step, Take};

/// The probe of the speech model's picker.
const PICKER: &str = "app.dictation.speechModel";

/// The speech model's picker is the pane's second control, after
/// dictation's switch.
const PICKER_STOP: usize = 2;

/// Where a download that is a third done stands.
const THIRD: u64 = 27 * 1024 * 1024;

/// Dictation's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("dictation-composer-idle", idle),
        scene("dictation-composer-confirm", confirm),
        scene("dictation-composer-downloading", downloading),
        scene("dictation-composer-recording", recording),
        scene("dictation-composer-transcribing", transcribing),
        scene("dictation-composer-failed", failed),
        scene("dictation-settings-missing", settings_missing),
        scene("dictation-settings-downloading", settings_downloading),
        scene("dictation-settings-ready", settings_ready),
        scene("dictation-settings-failed", settings_failed),
        scene("dictation-settings-partial", settings_partial),
        scene("dictation-settings-checking", settings_checking),
        scene("dictation-settings-unavailable", settings_unavailable),
    ]
}

/// The speech model's picker under the pointer, with the keyboard on it and
/// open.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        Surface::both(
            "dictation-settings-picker-hover",
            settings_missing,
            Some(|d| d.hover(PICKER)),
        ),
        Surface::both(
            "dictation-settings-picker-focus",
            settings_missing,
            Some(|d| d.tab_into_pane(PICKER_STOP)),
        ),
        Surface::both(
            "dictation-settings-picker-open",
            settings_missing,
            Some(|d| d.click(PICKER)),
        ),
    ]
}

/// Sets every scene's offline dictation, its models not downloaded.
pub(super) fn install(cx: &mut App) {
    let app = cx.new(|_| AppState::offline());
    let dictation = crate::state::dictation::offline(&app, cx);
    dictation.update(cx, |d, cx| {
        d.stage(Phase::Idle, None, status(SpeechModel::Missing), cx);
    });
}

/// The daemon's status with Cohere selected, its model at `cohere` and
/// Whisper's at `whisper`.
fn both(cohere: SpeechModel, whisper: SpeechModel) -> DictationStatus {
    let states = [cohere, whisper];
    DictationStatus {
        selected: SpeechModelId::default(),
        models: std::array::from_fn(|index| {
            let id = SpeechModelId::ALL[index];
            ModelStatus {
                id,
                state: states[index],
                size: Model::of(id).size,
            }
        }),
    }
}

/// The status with the selected model at `model` and Whisper's missing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every caller hands it on as the daemon's Option"
)]
fn status(model: SpeechModel) -> Option<DictationStatus> {
    Some(both(model, SpeechModel::Missing))
}

/// The chat with its composer holding `draft`, dictation at `phase` for
/// it, the daemon having said `model`.
fn composer(
    draft: &'static str,
    phase: impl FnOnce() -> Phase + 'static,
    model: SpeechModel,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        move |_, composer, window, cx| {
            let Some(composer) = composer else {
                return;
            };
            if !draft.is_empty() {
                composer.update(cx, |composer, cx| composer.fill(draft, window, cx));
            }
            let owner = composer.entity_id();
            if let Some(dictation) = crate::state::dictation::dictation(cx) {
                dictation.update(cx, |d, cx| d.stage(phase(), Some(owner), status(model), cx));
            }
        },
    )
}

fn idle(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    composer(
        "Rename the dock's height setting and ",
        || Phase::Idle,
        SpeechModel::Ready,
        chrome,
        window,
        cx,
    )
}

fn confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    composer(
        "",
        || Phase::Confirming,
        SpeechModel::Missing,
        chrome,
        window,
        cx,
    )
}

fn downloading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    composer(
        "",
        || Phase::Downloading,
        SpeechModel::Downloading { downloaded: THIRD },
        chrome,
        window,
        cx,
    )
}

fn recording(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    composer(
        "Rename the dock's height setting and ",
        || {
            Phase::Recording(Take::Still {
                level: 0.6,
                elapsed: Duration::from_secs(14),
            })
        },
        SpeechModel::Ready,
        chrome,
        window,
        cx,
    )
}

fn transcribing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    composer(
        "Rename the dock's height setting and ",
        || Phase::Transcribing,
        SpeechModel::Ready,
        chrome,
        window,
        cx,
    )
}

fn failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    composer(
        "",
        || Phase::Failed {
            trouble: Trouble::NoMicrophone,
            recovery: Recovery::Retry,
            step: Step::Record,
        },
        SpeechModel::Ready,
        chrome,
        window,
        cx,
    )
}

/// Settings › Integrations, the daemon having said `status`.
fn settings(
    status: Option<DictationStatus>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let view = super::settings::usual_pane(Pane::Integrations, chrome, window, cx);
    if let Some(dictation) = crate::state::dictation::dictation(cx) {
        dictation.update(cx, |d, cx| d.stage(Phase::Idle, None, status, cx));
    }
    view
}

fn settings_missing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings(status(SpeechModel::Missing), chrome, window, cx)
}

fn settings_downloading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let downloading = SpeechModel::Downloading { downloaded: THIRD };
    let status = Some(both(downloading, SpeechModel::Ready));
    settings(status, chrome, window, cx)
}

fn settings_ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings(
        Some(both(SpeechModel::Ready, SpeechModel::Ready)),
        chrome,
        window,
        cx,
    )
}

fn settings_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let failed = SpeechModel::Failed {
        problem: DictationProblem::Network,
        downloaded: THIRD,
    };
    settings(status(failed), chrome, window, cx)
}

fn settings_partial(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let partial = SpeechModel::Partial { downloaded: THIRD };
    settings(status(partial), chrome, window, cx)
}

fn settings_checking(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings(None, chrome, window, cx)
}

fn settings_unavailable(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let unavailable = SpeechModel::Unavailable {
        why: DictationProblem::UnsupportedProcessor,
    };
    let status = Some(both(unavailable, unavailable));
    settings(status, chrome, window, cx)
}
