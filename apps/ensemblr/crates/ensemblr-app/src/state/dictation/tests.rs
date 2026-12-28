use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use ensemblr_client::{
    ClientError, DictationProblem, DictationStatus, Failure, ModelStatus, SpeechModel,
    SpeechModelId,
};
use gpui::{AppContext as _, Entity, EntityId, TestAppContext};
use serde_json::{Value, json};

use super::{DictationModel, Phase, Step, Take, offline, start};
use crate::model::Connection;
use crate::model::chat::Preferences;
use crate::model::dictation::{Recovery, Trouble};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::app::tests::places_in;
use crate::state::fake_daemon::{FakeDaemon, done, gate, subscribed, wait_until};

const SIZE: u64 = 81_781_811;

const COHERE: SpeechModelId = SpeechModelId::CohereTranscribe2Nano;
const WHISPER: SpeechModelId = SpeechModelId::WhisperBaseEn;

/// The daemon's status with Cohere's model at `cohere` and Whisper's at
/// `whisper`.
fn both(cohere: SpeechModel, whisper: SpeechModel) -> DictationStatus {
    DictationStatus {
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

/// The status with Cohere's model, the default, at `model` and the other
/// missing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every caller hands it on as the daemon's Option"
)]
fn status(model: SpeechModel) -> Option<DictationStatus> {
    Some(both(model, SpeechModel::Missing))
}

/// Dictation with no daemon, the daemon having said `model`.
fn dictation(model: SpeechModel, cx: &mut TestAppContext) -> Entity<DictationModel> {
    let app = cx.new(|_| AppState::offline());
    let dictation = cx.update(|cx| offline(&app, cx));
    dictation.update(cx, |d, cx| d.stage(Phase::Idle, None, status(model), cx));
    dictation
}

/// The preferences with `model` as the speech model.
fn preferring(model: SpeechModelId) -> Preferences {
    Preferences {
        speech_model: model,
        ..Preferences::default()
    }
}

/// Has the app under `dictation` prefer `model`.
fn select(dictation: &Entity<DictationModel>, model: SpeechModelId, cx: &mut TestAppContext) {
    let app = dictation.read_with(cx, |d, _| d.app.clone());
    app.update(cx, |app, cx| app.take_config(preferring(model), cx));
}

/// A recording at rest, which opens no microphone.
fn still() -> Phase {
    Phase::Recording(Take::Still {
        level: 0.0,
        elapsed: Duration::ZERO,
    })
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
        assert!(matches!(d.phase(), Phase::Downloading { .. }));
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
        let status = both(SpeechModel::Missing, SpeechModel::Ready);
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
        d.received(both(cohere, SpeechModel::Ready), cx);
    });
    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Downloading { .. }));
        assert_eq!(d.progress(), (41, SIZE));
    });
}

#[gpui::test]
fn switching_models_while_waiting_keeps_the_dictation_on_its_own(cx: &mut TestAppContext) {
    let (dictation, _) = waiting_on_cohere(cx);
    select(&dictation, WHISPER, cx);
    dictation.update(cx, |d, cx| {
        let cohere = SpeechModel::Downloading { downloaded: 41 };
        d.received(both(cohere, SpeechModel::Ready), cx);
        assert!(matches!(d.phase(), Phase::Downloading { .. }));
        assert_eq!(d.progress(), (41, SIZE), "Cohere's, not the selected one");

        d.received(both(SpeechModel::Ready, SpeechModel::Missing), cx);
        assert!(matches!(d.phase(), Phase::Starting));
    });
}

#[gpui::test]
fn switching_models_closes_the_question_about_the_other_one(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| d.toggle(one, cx));
    select(&dictation, WHISPER, cx);
    dictation.read_with(cx, |d, _| assert!(matches!(d.phase(), Phase::Idle)));
}

#[gpui::test]
fn a_download_from_settings_leaves_the_question_alone(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Missing, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.toggle(one, cx);
        d.download_model(WHISPER, cx);
        d.download_model(COHERE, cx);
    });
    dictation.read_with(cx, |d, _| assert!(matches!(d.phase(), Phase::Confirming)));
}

#[gpui::test]
fn a_model_is_in_use_from_the_microphone_to_the_words(cx: &mut TestAppContext) {
    let dictation = dictation(SpeechModel::Ready, cx);
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        for phase in [Phase::Starting, still(), Phase::Transcribing] {
            d.stage(phase, Some(one), status(SpeechModel::Ready), cx);
            assert!(d.is_using(COHERE));
            assert!(!d.is_using(WHISPER));
        }
        d.stage(Phase::Confirming, Some(one), status(SpeechModel::Ready), cx);
        assert!(!d.is_using(COHERE));
    });
}

/// A daemon that takes the app's subscription and answers each dictation
/// request with what `respond` says, each on its own, so one held back holds
/// no other.
fn daemon(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> FakeDaemon {
    FakeDaemon::concurrent(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("dictation") => respond(request),
        _ => done(),
    })
}

/// Dictation connected to `fake`, with the client's runtime and the app
/// state, which `cx` holds.
fn connected(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    Entity<AppState>,
    Entity<DictationModel>,
) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let places = places_in("ensemblr-app-test-dictation", fake.socket());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.connection() == Connection::Ready)
    });
    cx.update(|cx| start(&app, &io, cx));
    let dictation = cx
        .update(|cx| super::dictation(cx))
        .expect("the start made it");
    (runtime, app, dictation)
}

/// The outcome of a dictation request the daemon answers with `status`.
fn answered(status: DictationStatus) -> Value {
    json!({"ok": {"type": "dictation", "status": status}})
}

/// The dictation requests `fake` has of the kind `verb`.
fn sent(fake: &FakeDaemon, verb: &str) -> Vec<Value> {
    let mut requests = fake.requests("dictation");
    requests.retain(|request| request["dictation"] == verb);
    requests
}

/// The status the app holds.
fn held(dictation: &Entity<DictationModel>, cx: &mut TestAppContext) -> Option<DictationStatus> {
    dictation.read_with(cx, |d, _| d.status().copied())
}

#[gpui::test]
fn a_change_of_setting_asks_the_daemon_again(cx: &mut TestAppContext) {
    let fake = daemon(|_| answered(both(SpeechModel::Ready, SpeechModel::Missing)));
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());

    select(&dictation, WHISPER, cx);

    wait_until(cx, |_| sent(&fake, "status").len() > 1);
}

#[gpui::test]
fn a_recording_keeps_the_model_it_began_on(cx: &mut TestAppContext) {
    let fake = daemon(|request| match request["dictation"].as_str() {
        Some("prepare") => done(),
        Some("transcribe") => json!({"ok": {"type": "transcribed", "text": "hello"}}),
        _ => answered(both(SpeechModel::Ready, SpeechModel::Missing)),
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);

    dictation.update(cx, |d, cx| {
        let status = both(SpeechModel::Ready, SpeechModel::Missing);
        d.stage(still(), Some(one), Some(status), cx);
    });
    select(&dictation, WHISPER, cx);
    dictation.update(cx, |d, cx| {
        d.prepare(cx);
        d.toggle(one, cx);
    });

    wait_until(cx, |_| {
        !sent(&fake, "prepare").is_empty() && !sent(&fake, "transcribe").is_empty()
    });
    for verb in ["prepare", "transcribe"] {
        assert_eq!(sent(&fake, verb)[0]["model"], COHERE.word(), "{verb}");
    }
}

/// A dictation that began on Cohere and failed with `problem` after Whisper
/// was selected, on a fake daemon.
fn failed_after_a_switch(
    problem: DictationProblem,
    cx: &mut TestAppContext,
) -> (FakeDaemon, tokio::runtime::Runtime, Entity<DictationModel>) {
    let fake = daemon(|_| {
        let downloading = SpeechModel::Downloading { downloaded: 1 };
        answered(both(downloading, SpeechModel::Ready))
    });
    let (runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let before = both(SpeechModel::Ready, SpeechModel::Ready);
        d.stage(Phase::Transcribing, Some(one), Some(before), cx);
    });
    select(&dictation, WHISPER, cx);
    dictation.update(cx, |d, cx| {
        let refused = ClientError::Daemon(Failure::Dictation { problem });
        d.transcribed(Some(Err(refused)), cx);
    });
    (fake, runtime, dictation)
}

#[gpui::test]
fn downloading_again_replaces_the_model_that_failed(cx: &mut TestAppContext) {
    let (fake, _runtime, dictation) = failed_after_a_switch(DictationProblem::ModelUnreadable, cx);

    dictation.update(cx, DictationModel::retry);

    wait_until(cx, |_| !sent(&fake, "download").is_empty());
    for verb in ["remove", "download"] {
        assert_eq!(sent(&fake, verb)[0]["model"], COHERE.word(), "{verb}");
    }
}

#[gpui::test]
fn trying_a_download_again_is_of_the_model_that_failed(cx: &mut TestAppContext) {
    let (fake, _runtime, dictation) = failed_after_a_switch(DictationProblem::Network, cx);

    dictation.update(cx, |d, cx| {
        d.fail(
            Trouble::Daemon(DictationProblem::Network),
            Step::Download,
            cx,
        );
        d.retry(cx);
        assert_eq!(d.progress().1, SIZE, "waiting on Cohere");
    });

    wait_until(cx, |_| !sent(&fake, "download").is_empty());
    assert_eq!(sent(&fake, "download")[0]["model"], COHERE.word());
}

#[gpui::test]
fn a_request_waits_for_the_one_before_it_to_be_answered(cx: &mut TestAppContext) {
    let stale = both(SpeechModel::Missing, SpeechModel::Missing);
    let current = both(SpeechModel::Ready, SpeechModel::Missing);
    let (release, held_status) = gate();
    let answers = AtomicUsize::new(0);
    let fake = daemon(move |_| {
        if answers.fetch_add(1, Ordering::SeqCst) == 0 {
            held_status();
            answered(stale)
        } else {
            answered(current)
        }
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |_| !sent(&fake, "status").is_empty());

    dictation.update(cx, DictationModel::refresh);
    cx.run_until_parked();
    assert_eq!(sent(&fake, "status").len(), 1);
    drop(release);

    wait_until(cx, |cx| held(&dictation, cx) == Some(current));
}

#[gpui::test]
fn an_answer_from_before_the_download_does_not_end_the_wait_for_it(cx: &mut TestAppContext) {
    let stale = both(SpeechModel::Missing, SpeechModel::Missing);
    let downloading = SpeechModel::Downloading { downloaded: 1 };
    let current = both(downloading, SpeechModel::Missing);
    let (release_download, held_download) = gate();
    let (release_status, held_status) = gate();
    let fake = daemon(move |request| {
        if request["dictation"] == "download" {
            held_download();
            answered(current)
        } else {
            held_status();
            answered(stale)
        }
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |_| !sent(&fake, "status").is_empty());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let seen = both(SpeechModel::Missing, SpeechModel::Ready);
        d.stage(Phase::Confirming, Some(one), Some(seen), cx);
        d.download(cx);
    });

    release_status.send(()).expect("the daemon waits");
    wait_until(cx, |cx| {
        !sent(&fake, "download").is_empty()
            || dictation.read_with(cx, |d, _| !matches!(d.phase(), Phase::Downloading { .. }))
    });

    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Downloading { .. })));
    drop(release_download);
}

#[gpui::test]
fn a_download_asked_for_by_a_closed_composer_still_ends_for_the_next(cx: &mut TestAppContext) {
    let (release, held_download) = gate();
    let fake = daemon(move |request| {
        if request["dictation"] == "download" {
            held_download();
            let failed = SpeechModel::Failed {
                problem: DictationProblem::Network,
                downloaded: 0,
            };
            answered(both(failed, SpeechModel::Missing))
        } else {
            answered(both(SpeechModel::Missing, SpeechModel::Missing))
        }
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, two) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.toggle(one, cx);
        d.download(cx);
        d.release(one, cx);
        d.toggle(two, cx);
    });

    drop(release);

    wait_until(cx, |cx| {
        dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Failed { .. }))
    });
}

#[gpui::test]
fn a_composer_that_closes_before_the_first_status_leaves_the_microphone_off(
    cx: &mut TestAppContext,
) {
    let (release, held_status) = gate();
    let marker = SpeechModel::Partial { downloaded: 3 };
    let answers = AtomicUsize::new(0);
    let fake = daemon(move |_| {
        held_status();
        let whisper = if answers.fetch_add(1, Ordering::SeqCst) < 2 {
            SpeechModel::Missing
        } else {
            marker
        };
        answered(both(SpeechModel::Ready, whisper))
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    let (one, _) = composers(cx);

    dictation.update(cx, |d, cx| {
        d.toggle(one, cx);
        d.release(one, cx);
        d.refresh(cx);
    });
    drop(release);
    wait_until(cx, |cx| {
        held(&dictation, cx).is_some_and(|status| status.of(WHISPER).state == marker)
    });

    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Idle)));
}

#[gpui::test]
fn downloading_again_neither_records_nor_gives_up_on_a_refresh(cx: &mut TestAppContext) {
    let (release_remove, held_remove) = gate();
    let (release_download, held_download) = gate();
    let downloading = SpeechModel::Downloading { downloaded: 1 };
    let fake = daemon(move |request| match request["dictation"].as_str() {
        Some("remove") => {
            held_remove();
            answered(both(SpeechModel::Missing, SpeechModel::Missing))
        }
        Some("download") => {
            held_download();
            answered(both(downloading, SpeechModel::Missing))
        }
        _ => answered(both(SpeechModel::Ready, SpeechModel::Missing)),
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let ready = both(SpeechModel::Ready, SpeechModel::Missing);
        d.stage(Phase::Transcribing, Some(one), Some(ready), cx);
        let problem = DictationProblem::ModelUnreadable;
        d.transcribed(
            Some(Err(ClientError::Daemon(Failure::Dictation { problem }))),
            cx,
        );
        d.retry(cx);
    });

    dictation.update(cx, |d, cx| {
        d.received(both(SpeechModel::Ready, SpeechModel::Missing), cx);
        assert!(
            matches!(d.phase(), Phase::Downloading { .. }),
            "before the removal"
        );
    });
    release_remove.send(()).expect("the daemon waits");
    wait_until(cx, |_| !sent(&fake, "download").is_empty());
    dictation.update(cx, |d, cx| {
        d.received(both(SpeechModel::Missing, SpeechModel::Missing), cx);
        assert!(
            matches!(d.phase(), Phase::Downloading { .. }),
            "before the download"
        );
    });
    release_download.send(()).expect("the daemon waits");
    wait_until(cx, |cx| {
        held(&dictation, cx).is_some_and(|status| status.of(COHERE).state == downloading)
    });

    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Downloading { .. })));
}

#[gpui::test]
fn a_download_from_settings_does_not_fail_the_one_the_composer_confirms(cx: &mut TestAppContext) {
    let (release_whisper, held_whisper) = gate();
    let (release_cohere, held_cohere) = gate();
    let downloading = SpeechModel::Downloading { downloaded: 1 };
    let cohere_asked = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&cohere_asked);
    let fake = daemon(move |request| {
        let both_running = || both(downloading, downloading);
        match request["dictation"].as_str() {
            Some("download") if request["model"] == WHISPER.word() => {
                held_whisper();
                answered(both(SpeechModel::Missing, downloading))
            }
            Some("download") => {
                held_cohere();
                asked.store(true, Ordering::SeqCst);
                answered(both_running())
            }
            _ if asked.load(Ordering::SeqCst) => answered(both_running()),
            _ => answered(both(SpeechModel::Missing, SpeechModel::Missing)),
        }
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        d.download_model(WHISPER, cx);
        d.toggle(one, cx);
        d.download(cx);
    });

    release_whisper.send(()).expect("the daemon waits");
    wait_until(cx, |cx| {
        dictation.read_with(cx, |d, _| !matches!(d.phase(), Phase::Downloading { .. }))
            || held(&dictation, cx).is_some_and(|status| status.of(WHISPER).state == downloading)
    });
    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Downloading { .. })));
    release_cohere.send(()).expect("the daemon waits");
    wait_until(cx, |cx| {
        held(&dictation, cx).is_some_and(|status| status.of(COHERE).state == downloading)
    });

    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Downloading { .. })));
}

#[gpui::test]
fn a_press_after_a_change_of_setting_uses_the_new_model_at_once(cx: &mut TestAppContext) {
    let (release, held_status) = gate();
    let answers = AtomicUsize::new(0);
    let fake = daemon(move |_| {
        if answers.fetch_add(1, Ordering::SeqCst) > 0 {
            held_status();
        }
        answered(both(SpeechModel::Ready, SpeechModel::Missing))
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);

    select(&dictation, WHISPER, cx);
    dictation.update(cx, |d, cx| d.toggle(one, cx));

    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Confirming), "Whisper is missing");
        assert_eq!(d.progress(), (0, SIZE / 2), "the question names Whisper's");
    });
    drop(release);
}

#[gpui::test]
fn trying_again_after_a_removal_failed_removes_the_model_again(cx: &mut TestAppContext) {
    let removals = AtomicUsize::new(0);
    let fake = daemon(move |request| {
        if request["dictation"] == "remove" && removals.fetch_add(1, Ordering::SeqCst) == 0 {
            json!({"err": {"code": "dictation", "problem": "storage"}})
        } else {
            answered(both(SpeechModel::Ready, SpeechModel::Missing))
        }
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let ready = both(SpeechModel::Ready, SpeechModel::Missing);
        d.stage(Phase::Transcribing, Some(one), Some(ready), cx);
        let problem = DictationProblem::ModelUnreadable;
        d.transcribed(
            Some(Err(ClientError::Daemon(Failure::Dictation { problem }))),
            cx,
        );
        d.retry(cx);
    });
    wait_until(cx, |cx| {
        dictation.read_with(cx, |d, _| {
            matches!(
                d.phase(),
                Phase::Failed {
                    recovery: Recovery::Retry,
                    ..
                }
            )
        })
    });

    dictation.update(cx, DictationModel::retry);
    wait_until(cx, |_| !sent(&fake, "download").is_empty());

    assert_eq!(sent(&fake, "remove").len(), 2);
}

#[gpui::test]
fn several_requests_asked_at_once_reach_the_daemon_one_at_a_time(cx: &mut TestAppContext) {
    let (release, held_answer) = gate();
    let open = AtomicUsize::new(0);
    let entered = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let (count, highest) = (Arc::clone(&entered), Arc::clone(&most));
    let fake = daemon(move |request| {
        if request["dictation"] == "prepare" {
            return done();
        }
        count.fetch_add(1, Ordering::SeqCst);
        highest.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        held_answer();
        open.fetch_sub(1, Ordering::SeqCst);
        answered(both(SpeechModel::Ready, SpeechModel::Missing))
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    dictation.update(cx, |d, cx| {
        d.refresh(cx);
        d.download_model(WHISPER, cx);
        d.cancel_model(WHISPER, cx);
        d.remove(WHISPER, cx);
    });
    cx.run_until_parked();
    dictation.update(cx, |d, cx| d.prepare(cx));
    let asks = || {
        let all = fake.requests("dictation").into_iter();
        all.filter(|request| request["dictation"] != "prepare")
            .count()
    };
    wait_until(cx, |_| {
        !sent(&fake, "prepare").is_empty() && entered.load(Ordering::SeqCst) == asks()
    });
    assert_eq!(most.load(Ordering::SeqCst), 1);

    drop(release);
    wait_until(cx, |_| !sent(&fake, "remove").is_empty());

    assert_eq!(most.load(Ordering::SeqCst), 1);
}
