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
fn switching_models_while_waiting_keeps_the_dictation_on_its_own(cx: &mut TestAppContext) {
    let (dictation, _) = waiting_on_cohere(cx);
    dictation.update(cx, |d, cx| {
        let cohere = SpeechModel::Downloading { downloaded: 41 };
        d.received(both(WHISPER, cohere, SpeechModel::Ready), cx);
        assert!(matches!(d.phase(), Phase::Downloading));
        assert_eq!(d.progress(), (41, SIZE), "Cohere's, not the selected one");

        d.received(both(WHISPER, SpeechModel::Ready, SpeechModel::Missing), cx);
        assert!(matches!(d.phase(), Phase::Starting));
    });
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
fn a_change_of_setting_asks_the_daemon_again_and_the_composer_follows(cx: &mut TestAppContext) {
    let whisper_selected = Arc::new(AtomicBool::new(false));
    let selected = Arc::clone(&whisper_selected);
    let fake = daemon(move |_| {
        let selected = if selected.load(Ordering::SeqCst) {
            WHISPER
        } else {
            COHERE
        };
        answered(both(selected, SpeechModel::Ready, SpeechModel::Missing))
    });
    let (_runtime, app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());

    whisper_selected.store(true, Ordering::SeqCst);
    app.update(cx, |app, cx| {
        let preferences = Preferences {
            speech_model: WHISPER,
            ..Preferences::default()
        };
        app.take_config(preferences, cx);
    });

    wait_until(cx, |cx| {
        held(&dictation, cx).is_some_and(|status| status.selected == WHISPER)
    });
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| d.toggle(one, cx));
    dictation.read_with(cx, |d, _| {
        assert!(matches!(d.phase(), Phase::Confirming), "Whisper is missing");
        assert_eq!(d.progress(), (0, SIZE / 2), "the question names Whisper's");
    });
}

#[gpui::test]
fn a_recording_keeps_the_model_it_began_on(cx: &mut TestAppContext) {
    let fake = daemon(|request| match request["dictation"].as_str() {
        Some("prepare") => done(),
        Some("transcribe") => json!({"ok": {"type": "transcribed", "text": "hello"}}),
        _ => answered(both(COHERE, SpeechModel::Ready, SpeechModel::Missing)),
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);

    dictation.update(cx, |d, cx| {
        let take = Take::Still {
            level: 0.0,
            elapsed: Duration::ZERO,
        };
        let status = both(COHERE, SpeechModel::Ready, SpeechModel::Missing);
        d.stage(Phase::Recording(take), Some(one), Some(status), cx);
        d.received(both(WHISPER, SpeechModel::Ready, SpeechModel::Missing), cx);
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
        answered(both(
            WHISPER,
            SpeechModel::Downloading { downloaded: 1 },
            SpeechModel::Ready,
        ))
    });
    let (runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |cx| held(&dictation, cx).is_some());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let before = both(COHERE, SpeechModel::Ready, SpeechModel::Ready);
        d.stage(Phase::Transcribing, Some(one), Some(before), cx);
        d.received(both(WHISPER, SpeechModel::Ready, SpeechModel::Ready), cx);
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

/// A fake daemon that answers its first status request with `stale` once the
/// test lets it go, and every later one with `current`, at once. `asked`
/// counts them as the answers start.
fn daemon_holding_the_first_status(
    stale: DictationStatus,
    current: DictationStatus,
) -> (FakeDaemon, std::sync::mpsc::Sender<()>, Arc<AtomicUsize>) {
    let (release, held) = gate();
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let fake = daemon(move |request| match request["dictation"].as_str() {
        Some("status") if count.fetch_add(1, Ordering::SeqCst) == 0 => {
            held();
            answered(stale)
        }
        Some("status") => answered(current),
        _ => answered(current),
    });
    (fake, release, asked)
}

#[gpui::test]
fn an_answer_to_an_older_request_does_not_replace_a_newer_one(cx: &mut TestAppContext) {
    let stale = both(COHERE, SpeechModel::Missing, SpeechModel::Missing);
    let current = both(COHERE, SpeechModel::Ready, SpeechModel::Missing);
    let (fake, release, asked) = daemon_holding_the_first_status(stale, current);
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |_| asked.load(Ordering::SeqCst) == 1);
    dictation.update(cx, DictationModel::refresh);
    wait_until(cx, |cx| held(&dictation, cx) == Some(current));

    release.send(()).expect("the daemon waits");
    wait_until(cx, |cx| {
        held(&dictation, cx) != Some(current) || sent(&fake, "status").len() > 2
    });

    assert_eq!(held(&dictation, cx), Some(current));
}

#[gpui::test]
fn an_answer_from_before_the_download_does_not_end_the_wait_for_it(cx: &mut TestAppContext) {
    let stale = both(COHERE, SpeechModel::Missing, SpeechModel::Missing);
    let downloading = SpeechModel::Downloading { downloaded: 1 };
    let current = both(COHERE, downloading, SpeechModel::Missing);
    let (release_download, held_download) = gate();
    let (release_status, held_status) = gate();
    let fake = daemon(move |request| match request["dictation"].as_str() {
        Some("download") => {
            held_download();
            answered(current)
        }
        _ => {
            held_status();
            answered(stale)
        }
    });
    let (_runtime, _app, dictation) = connected(&fake, cx);
    wait_until(cx, |_| !sent(&fake, "status").is_empty());
    let (one, _) = composers(cx);
    dictation.update(cx, |d, cx| {
        let seen = both(COHERE, SpeechModel::Missing, SpeechModel::Ready);
        d.stage(Phase::Confirming, Some(one), Some(seen), cx);
        d.download(cx);
    });

    release_status.send(()).expect("the daemon waits");
    wait_until(cx, |cx| {
        sent(&fake, "status").len() > 1
            || dictation.read_with(cx, |d, _| !matches!(d.phase(), Phase::Downloading))
    });

    assert!(dictation.read_with(cx, |d, _| matches!(d.phase(), Phase::Downloading)));
    drop((release_download, release_status));
}
