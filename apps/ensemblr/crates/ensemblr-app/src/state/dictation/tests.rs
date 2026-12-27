use ensemblr_client::{DictationProblem, DictationStatus, ModelStatus, SpeechModel, SpeechModelId};
use gpui::{AppContext as _, Entity, EntityId, TestAppContext};

use super::{DictationModel, Phase, Step, offline};
use crate::model::chat::Preferences;
use crate::model::dictation::{Recovery, Trouble};
use crate::state::app::AppState;

const SIZE: u64 = 81_781_811;

const COHERE: SpeechModelId = SpeechModelId::CohereTranscribe2Nano;
const WHISPER: SpeechModelId = SpeechModelId::WhisperBaseEn;

/// The daemon's status with `selected` chosen, Cohere's model at `cohere`
/// and Whisper's at `whisper`.
fn both(selected: SpeechModelId, cohere: SpeechModel, whisper: SpeechModel) -> DictationStatus {
    DictationStatus {
        selected,
        models: [
            ModelStatus {
                id: COHERE,
                state: cohere,
                size: SIZE,
            },
            ModelStatus {
                id: WHISPER,
                state: whisper,
                size: SIZE / 2,
            },
        ],
    }
}

/// The status with the selected model at `model` and the other missing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every caller hands it on as the daemon's Option"
)]
fn status(model: SpeechModel) -> Option<DictationStatus> {
    Some(both(COHERE, model, SpeechModel::Missing))
}

/// Dictation with no daemon, the daemon having said `model`.
fn dictation(model: SpeechModel, cx: &mut TestAppContext) -> Entity<DictationModel> {
    let app = cx.new(|_| AppState::offline());
    let dictation = cx.update(|cx| offline(&app, cx));
    dictation.update(cx, |d, cx| d.stage(Phase::Idle, None, status(model), cx));
    dictation
}

/// Two composers' ids.
fn composers(cx: &mut TestAppContext) -> (EntityId, EntityId) {
    let one = cx.new(|_| ()).entity_id();
    let two = cx.new(|_| ()).entity_id();
    (one, two)
}

#[gpui::test]
fn the_microphone_asks_before_the_model_downloads(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, two) = composers(cx);

    dictation.update(cx, |d, cx| d.toggle(one, cx));

    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Confirming));
        assert!(d.is_owned_by(one));
        assert!(!d.answers_to(two), "another composer waits it out");
    });
}

#[gpui::test]
fn a_composer_that_closes_takes_its_question_with_it(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Partial { downloaded: 12 }, cx);
    let (one, two) = composers(cx);
    dictation.update(cx, |d, cx| d.toggle(one, cx));

    dictation.update(cx, |d, cx| d.release(two, cx));
    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Confirming)));
    dictation.update(cx, |d, cx| d.release(one, cx));

    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Idle));
        assert!(d.answers_to(two));
    });
}

#[gpui::test]
fn a_download_running_in_settings_is_joined_not_asked_about(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Downloading { downloaded: 40 }, cx);
    let (one, _) = composers(cx);

    dictation.update(cx, |d, cx| d.toggle(one, cx));

    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Downloading));
        assert_eq!(d.progress(), (40, SIZE));
    });
}

#[gpui::test]
fn nobody_adopts_a_transcription_whose_composer_closed(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Ready, cx);
    let (_, two) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.stage(Phase::Transcribing, None, status(SpeechModel::Ready), cx);
        d.toggle(two, cx);
    });
    dictation.read_with(cx, |d, _| {
        assert!(!d.is_owned_by(two));
        assert!(matches!(d.phase(), Phase::Transcribing));
    });
}

#[gpui::test]
fn a_download_request_that_fails_says_so(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.toggle(one, cx);
        d.download(cx);
    });
    dictation.read_with(cx, |d, _| {
        assert!(matches!(
            d.phase(),
            Phase::Failed {
                step: Step::Download,
                ..
            }
        ));
    });
}

#[gpui::test]
fn a_failed_download_offers_to_try_it_again(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Downloading { downloaded: 40 }, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| d.toggle(one, cx));

    dictation.update(cx, |d, cx| {
        d.received(
            both(
                COHERE,
                SpeechModel::Failed {
                    problem: DictationProblem::Network,
                    downloaded: 40,
                },
                SpeechModel::Missing,
            ),
            cx,
        );
    });

    dictation.read_with(cx, |d, _| {
        assert!(matches!(
            d.phase(),
            Phase::Failed {
                trouble: Trouble::Daemon(DictationProblem::Network),
                recovery: Recovery::Retry,
                step: Step::Download,
            }
        ));
    });
}

#[gpui::test]
fn with_no_daemon_to_ask_the_microphone_says_so(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let dictation = cx.update(|cx| offline(&app, cx));
    let (one, _) = composers(cx);

    dictation.update(cx, |d, cx| d.toggle(one, cx));

    dictation.read_with(cx, |d, _| {
        assert!(matches!(
            d.phase(),
            Phase::Failed {
                trouble: Trouble::Unreachable,
                ..
            }
        ));
    });
}

#[gpui::test]
fn dictation_the_daemon_cannot_run_hides_the_microphone(cx: &mut TestAppContext) {
    let dictation = dictation(
        SpeechModel::Unavailable {
            why: DictationProblem::UnsupportedProcessor,
        },
        cx,
    );
    assert!(dictation.read_with(cx, |d, _| d.is_hidden()));
}

#[gpui::test]
fn the_words_go_to_the_composer_that_asked(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Ready, cx);
    let (one, _) = composers(cx);
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&dictation, move |_, dictated: &super::Dictated, _| {
            seen.borrow_mut()
                .push((dictated.owner, dictated.text.clone()));
        })
        .detach();
    });
    dictation.update(cx, |d, cx| {
        d.stage(
            Phase::Transcribing,
            Some(one),
            status(SpeechModel::Ready),
            cx,
        );
        d.transcribed(Some(Ok("hello there".to_owned())), cx);
    });
    cx.run_until_parked();

    assert_eq!(*heard.borrow(), [(one, "hello there".to_owned())]);
    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Idle)));
}

/// A dictation of one composer, waiting on the selected Cohere's download
/// while Whisper's runs too.
fn waiting_on_cohere(cx: &mut TestAppContext) -> (Entity<DictationModel>, EntityId) {
    let dictation = dictation(SpeechModel::Downloading { downloaded: 40 }, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| d.toggle(one, cx));
    (dictation, one)
}

#[gpui::test]
fn the_first_press_asks_for_cohere_though_whisper_is_downloaded(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let status = both(COHERE, SpeechModel::Missing, SpeechModel::Ready);
        d.stage(Phase::Idle, None, Some(status), cx);
        d.toggle(one, cx);
    });
    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Confirming));
        assert_eq!(d.progress(), (0, SIZE), "the question names Cohere's size");
    });
}

#[gpui::test]
fn the_other_model_arriving_does_not_start_the_recording(cx: &mut TestAppContext) {
    let (dictation, _) = waiting_on_cohere(cx);
    dictation.update(cx, |d, cx| {
        let cohere = SpeechModel::Downloading { downloaded: 41 };
        d.received(both(COHERE, cohere, SpeechModel::Ready), cx);
    });
    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Downloading));
        assert_eq!(d.progress(), (41, SIZE));
    });
}

#[gpui::test]
fn switching_to_a_ready_model_while_waiting_starts_the_recording(cx: &mut TestAppContext) {
    let (dictation, _) = waiting_on_cohere(cx);
    dictation.update(cx, |d, cx| {
        let cohere = SpeechModel::Downloading { downloaded: 41 };
        d.received(both(WHISPER, cohere, SpeechModel::Ready), cx);
        assert!(matches!(d.phase(), Phase::Starting));
    });
}

#[gpui::test]
fn switching_to_a_missing_model_while_waiting_stops_the_wait(cx: &mut TestAppContext) {
    let (dictation, _) = waiting_on_cohere(cx);
    dictation.update(cx, |d, cx| {
        let cohere = SpeechModel::Downloading { downloaded: 41 };
        d.received(both(WHISPER, cohere, SpeechModel::Missing), cx);
    });
    dictation.read_with(cx, |d, _| assert!(matches!(d.phase(), Phase::Idle)));
}

#[gpui::test]
fn switching_models_closes_the_question_about_the_other_one(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.toggle(one, cx);
        let status = both(WHISPER, SpeechModel::Missing, SpeechModel::Ready);
        d.received(status, cx);
    });
    dictation.read_with(cx, |d, _| assert!(matches!(d.phase(), Phase::Idle)));
}

#[gpui::test]
fn downloading_the_other_model_leaves_the_question_alone(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.toggle(one, cx);
        d.download_model(WHISPER, cx);
    });
    dictation.read_with(cx, |d, _| assert!(matches!(d.phase(), Phase::Confirming)));
}

#[gpui::test]
fn dictation_follows_the_setting_as_it_changes(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let dictation = cx.update(|cx| offline(&app, cx));
    app.update(cx, |app, cx| {
        let preferences = Preferences {
            speech_model: WHISPER,
            ..Preferences::default()
        };
        app.take_config(preferences, cx);
    });
    cx.run_until_parked();
    assert_eq!(dictation.read_with(cx, |d, _| d.speech_model()), WHISPER);
}
