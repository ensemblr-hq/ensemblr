//! Dictation's walk through its phases, with a model directory of its own
//! and no microphone or network: recordings are stood in for by the
//! phases around them.

use std::cell::RefCell;
use std::fs::File;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use ensemblr_base::SpeechModelId;
use ensemblr_dictation::{Dictation, DictationError, Model, ModelState, partial_path};
use gpui::{AppContext as _, Entity, EntityId, TestAppContext};
use tempfile::TempDir;

use super::{Dictated, DictationModel, Phase, Progress, Step, install};
use crate::model::dictation::Recovery;

/// Stands in for a composer: only its id matters.
struct Composer;

/// Dictation with its model missing from a fresh directory, kept alive
/// for as long as the test runs.
fn missing_model(cx: &mut TestAppContext) -> (Entity<DictationModel>, TempDir) {
    let models = tempfile::tempdir().unwrap();
    let dictation = cx.update(|cx| install(models.path(), cx));
    (dictation, models)
}

fn composer(cx: &mut TestAppContext) -> EntityId {
    cx.new(|_| Composer).entity_id()
}

fn stage(
    dictation: &Entity<DictationModel>,
    phase: Phase,
    owner: EntityId,
    cx: &mut TestAppContext,
) {
    dictation.update(cx, |dictation, cx| dictation.stage(phase, owner, cx));
}

fn failed(recovery: Recovery, step: Step) -> Phase {
    Phase::Failed {
        message: "It went wrong.".to_owned(),
        recovery,
        step,
    }
}

fn is_idle(dictation: &Entity<DictationModel>, cx: &mut TestAppContext) -> bool {
    dictation.read_with(cx, |dictation, _| matches!(dictation.phase(), Phase::Idle))
}

fn is_confirming(dictation: &Entity<DictationModel>, cx: &mut TestAppContext) -> bool {
    dictation.read_with(cx, |dictation, _| {
        matches!(dictation.phase(), Phase::Confirming)
    })
}

/// The progress of the download on show, if one is.
fn download(dictation: &Entity<DictationModel>, cx: &mut TestAppContext) -> Option<Arc<Progress>> {
    dictation.read_with(cx, |dictation, _| match dictation.phase() {
        Phase::Downloading { progress, .. } => Some(Arc::clone(progress)),
        _ => None,
    })
}

#[gpui::test]
fn the_microphone_asks_before_downloading_a_missing_model(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);

    dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));

    assert!(is_confirming(&dictation, cx));
    dictation.read_with(cx, |dictation, _| assert!(dictation.is_owned_by(owner)));
}

#[gpui::test]
fn the_microphone_again_closes_the_question(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);

    dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
    dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));

    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn closing_a_failure_returns_to_idle(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    stage(&dictation, failed(Recovery::Retry, Step::Record), owner, cx);

    dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));

    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn another_composer_can_neither_finish_nor_cancel_what_one_started(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let (owner, other) = (composer(cx), composer(cx));

    for phase in [Phase::Confirming, Phase::Starting] {
        stage(&dictation, phase, owner, cx);
        dictation.update(cx, |dictation, cx| {
            dictation.toggle(other, cx);
            dictation.cancel(other, cx);
            dictation.release(other, cx);
        });
        dictation.read_with(cx, |dictation, _| {
            assert!(!matches!(dictation.phase(), Phase::Idle));
            assert!(dictation.is_owned_by(owner));
            assert!(!dictation.answers_to(other));
            assert!(!dictation.is_listening_for(other));
            assert!(!dictation.is_recording_for(other));
        });
    }
    assert!(dictation.read_with(cx, |dictation, _| dictation.is_listening_for(owner)));

    // Once nothing is going on, any composer can start dictating.
    dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
    assert!(dictation.read_with(cx, |dictation, _| dictation.answers_to(other)));
}

#[gpui::test]
fn the_microphone_or_escape_stops_the_microphone_starting(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);

    stage(&dictation, Phase::Starting, owner, cx);
    dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
    assert!(is_idle(&dictation, cx));

    stage(&dictation, Phase::Starting, owner, cx);
    dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn a_microphone_that_answers_after_it_was_stopped_is_dropped(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    stage(&dictation, Phase::Idle, owner, cx);

    dictation.update(cx, |dictation, cx| {
        dictation.start_recording(cx);
        let start = dictation.starts;
        dictation.cancel(owner, cx);
        // Stopped before it answered: what it says is dropped, a failure
        // included.
        dictation.started(start, Err(DictationError::NoMicrophone), cx);
    });
    assert!(is_idle(&dictation, cx));

    dictation.update(cx, |dictation, cx| {
        dictation.start_recording(cx);
        let stale = dictation.starts;
        dictation.go_idle(cx);
        dictation.start_recording(cx);
        // An answer to an earlier start doesn't stand for the latest one.
        dictation.started(stale, Err(DictationError::NoMicrophone), cx);
    });
    dictation.read_with(cx, |dictation, _| {
        assert!(matches!(dictation.phase(), Phase::Starting));
    });
}

#[gpui::test]
fn a_download_elsewhere_that_ends_without_the_model_is_offered_again(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    stage(
        &dictation,
        Phase::Downloading {
            progress: Arc::default(),
            ours: false,
        },
        owner,
        cx,
    );

    let going = dictation.update(cx, DictationModel::on_tick);

    assert!(!going);
    assert!(is_confirming(&dictation, cx));
}

#[gpui::test]
fn releasing_the_owner_stops_what_it_started(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);

    for phase in [
        Phase::Confirming,
        Phase::Starting,
        failed(Recovery::Retry, Step::Record),
        Phase::Downloading {
            progress: Arc::default(),
            ours: false,
        },
    ] {
        stage(&dictation, phase, owner, cx);
        dictation.update(cx, |dictation, cx| dictation.release(owner, cx));
        assert!(is_idle(&dictation, cx));
        dictation.read_with(cx, |dictation, _| assert!(!dictation.is_owned_by(owner)));
    }
}

#[gpui::test]
fn a_download_whose_owner_left_ends_without_starting_the_microphone(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    let progress = Arc::new(Progress::default());
    stage(
        &dictation,
        Phase::Downloading {
            progress: Arc::clone(&progress),
            ours: true,
        },
        owner,
        cx,
    );

    // The download goes on without its composer.
    dictation.update(cx, |dictation, cx| dictation.release(owner, cx));
    assert!(download(&dictation, cx).is_some());

    dictation.update(cx, |dictation, cx| dictation.downloaded(Ok(()), cx));
    assert!(is_idle(&dictation, cx));

    // Nor does a missing model ask anyone.
    stage(
        &dictation,
        Phase::Downloading {
            progress,
            ours: true,
        },
        owner,
        cx,
    );
    dictation.update(cx, |dictation, cx| {
        dictation.release(owner, cx);
        dictation.downloaded(Err(DictationError::ModelMissing), cx);
    });
    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn another_composer_takes_over_a_download_whose_composer_closed(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let (closed, next) = (composer(cx), composer(cx));
    let progress = Arc::new(Progress::default());
    stage(
        &dictation,
        Phase::Downloading {
            progress: Arc::clone(&progress),
            ours: true,
        },
        closed,
        cx,
    );
    dictation.update(cx, |dictation, cx| dictation.release(closed, cx));

    // The next composer's microphone works, and pressing it shows the
    // download there without starting another.
    assert!(dictation.read_with(cx, |dictation, _| dictation.answers_to(next)));
    dictation.update(cx, |dictation, cx| dictation.toggle(next, cx));
    dictation.read_with(cx, |dictation, _| assert!(dictation.is_owned_by(next)));
    let shown = download(&dictation, cx).unwrap();
    assert!(Arc::ptr_eq(&shown, &progress));

    // Once the model is in place, the microphone starts for it.
    dictation.update(cx, |dictation, cx| dictation.downloaded(Ok(()), cx));
    dictation.read_with(cx, |dictation, _| {
        assert!(matches!(dictation.phase(), Phase::Starting));
        assert!(dictation.is_listening_for(next));
        assert!(!dictation.is_owned_by(closed));
    });
}

#[gpui::test]
fn a_cancel_while_the_model_is_checked_and_loaded_does_not_start_the_microphone(
    cx: &mut TestAppContext,
) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    let progress = Arc::new(Progress::default());
    stage(
        &dictation,
        Phase::Downloading {
            progress: Arc::clone(&progress),
            ours: true,
        },
        owner,
        cx,
    );

    // The last chunk has arrived, so the download no longer asks the flag
    // and ends well all the same.
    progress.set(10, 10);
    dictation.update(cx, |dictation, cx| {
        dictation.cancel(owner, cx);
        dictation.downloaded(Ok(()), cx);
    });

    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn the_words_go_to_the_composer_that_asked_while_it_is_there(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let _listening = cx.update(|cx| {
        let heard = Rc::clone(&heard);
        cx.subscribe(&dictation, move |_, dictated: &Dictated, _| {
            heard
                .borrow_mut()
                .push((dictated.owner, dictated.text.clone()));
        })
    });

    stage(&dictation, Phase::Transcribing, owner, cx);
    dictation.update(cx, |dictation, cx| {
        dictation.transcribed(Ok("Book the train".to_owned()), cx);
    });
    assert_eq!(*heard.borrow(), [(owner, "Book the train".to_owned())]);
    assert!(is_idle(&dictation, cx));

    // A composer that closed while its words were transcribed gets none.
    stage(&dictation, Phase::Transcribing, owner, cx);
    dictation.update(cx, |dictation, cx| {
        dictation.release(owner, cx);
        dictation.transcribed(Ok("Lost words".to_owned()), cx);
    });
    assert_eq!(heard.borrow().len(), 1);
    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn downloading_again_shows_at_once_so_a_second_press_does_nothing(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    stage(
        &dictation,
        failed(Recovery::Redownload, Step::Record),
        owner,
        cx,
    );

    dictation.update(cx, DictationModel::retry);
    let first = download(&dictation, cx).unwrap();
    dictation.update(cx, DictationModel::retry);
    let second = download(&dictation, cx).unwrap();
    assert!(Arc::ptr_eq(&first, &second));

    // Cancelled while the old model was being removed, it never starts.
    dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
    assert!(first.cancelled.load(Ordering::Relaxed));
    cx.run_until_parked();
    assert!(is_idle(&dictation, cx));
}

#[gpui::test]
fn another_download_is_followed_until_it_ends(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    let model = dictation.read_with(cx, |dictation, _| {
        dictation.dictation.model_path().to_path_buf()
    });
    let partial = partial_path(&model);
    std::fs::create_dir_all(model.parent().unwrap()).unwrap();
    std::fs::write(&partial, b"part").unwrap();
    let theirs = || Phase::Downloading {
        progress: Arc::new(Progress::default()),
        ours: false,
    };
    let writer = File::open(&partial).unwrap();

    writer.lock().unwrap();
    stage(&dictation, theirs(), owner, cx);
    assert!(dictation.update(cx, DictationModel::on_tick));
    assert_eq!(download(&dictation, cx).unwrap().get().0, 4);

    writer.unlock().unwrap();
    assert!(!dictation.update(cx, DictationModel::on_tick));
    assert!(is_confirming(&dictation, cx));

    let ModelState::Partial { total, .. } =
        dictation.read_with(cx, |dictation, _| dictation.dictation.model_state())
    else {
        panic!("the partial file is there");
    };
    File::options()
        .write(true)
        .open(&partial)
        .unwrap()
        .set_len(total)
        .unwrap();
    std::fs::rename(&partial, &model).unwrap();
    stage(&dictation, theirs(), owner, cx);
    assert!(!dictation.update(cx, DictationModel::on_tick));
    dictation.read_with(cx, |dictation, _| {
        assert!(matches!(dictation.phase(), Phase::Starting));
    });
}

/// Writes a file of `id`'s size into `directory`, which is all the model's
/// state is read from.
fn put_model(directory: &std::path::Path, id: SpeechModelId) {
    let model = Model::of(id);
    File::create(directory.join(model.file_name))
        .unwrap()
        .set_len(model.size)
        .unwrap();
}

/// The model in use, to watch it leave memory.
fn in_use(dictation: &Entity<DictationModel>, cx: &mut TestAppContext) -> Weak<Dictation> {
    dictation.read_with(cx, |dictation, _| Arc::downgrade(&dictation.dictation))
}

fn size(dictation: &Entity<DictationModel>, cx: &mut TestAppContext) -> u64 {
    dictation.read_with(cx, |dictation, _| dictation.size())
}

#[gpui::test]
fn nothing_picked_asks_for_cohere_even_with_whisper_on_disk(cx: &mut TestAppContext) {
    let (dictation, models) = missing_model(cx);
    put_model(models.path(), SpeechModelId::WhisperBaseEn);
    let owner = composer(cx);

    dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));

    assert!(is_confirming(&dictation, cx));
    let cohere = Model::of(SpeechModelId::CohereTranscribe2Nano);
    assert_eq!(size(&dictation, cx), cohere.size);
}

#[gpui::test]
fn picking_a_model_closes_the_question_about_the_old_one(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
    let old = in_use(&dictation, cx);

    dictation.update(cx, |dictation, cx| {
        dictation.pick(SpeechModelId::WhisperBaseEn, cx);
    });

    assert!(is_idle(&dictation, cx));
    assert!(old.upgrade().is_none());
    let whisper = Model::of(SpeechModelId::WhisperBaseEn);
    assert_eq!(size(&dictation, cx), whisper.size);
}

#[gpui::test]
fn a_dictation_under_way_keeps_its_model_until_it_ends(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    let cohere = Model::of(SpeechModelId::CohereTranscribe2Nano).size;
    let downloading = || Phase::Downloading {
        progress: Arc::default(),
        ours: true,
    };

    for phase in [Phase::Starting, downloading(), Phase::Transcribing] {
        dictation.update(cx, |dictation, cx| {
            dictation.pick(SpeechModelId::default(), cx);
            dictation.go_idle(cx);
        });
        stage(&dictation, phase, owner, cx);
        let old = in_use(&dictation, cx);

        dictation.update(cx, |dictation, cx| {
            dictation.pick(SpeechModelId::WhisperBaseEn, cx);
        });
        assert_eq!(size(&dictation, cx), cohere);

        dictation.update(cx, DictationModel::go_idle);
        assert_ne!(size(&dictation, cx), cohere);
        assert!(old.upgrade().is_none());
    }
}

#[gpui::test]
fn trying_again_after_a_new_pick_starts_over_on_it(cx: &mut TestAppContext) {
    let (dictation, _models) = missing_model(cx);
    let owner = composer(cx);
    stage(&dictation, Phase::Transcribing, owner, cx);
    dictation.update(cx, |dictation, cx| {
        dictation.pick(SpeechModelId::WhisperBaseEn, cx);
        dictation.fail(&DictationError::ChecksumMismatch, Step::Download, cx);
    });

    dictation.update(cx, DictationModel::retry);

    assert!(is_confirming(&dictation, cx));
    let whisper = Model::of(SpeechModelId::WhisperBaseEn);
    assert_eq!(size(&dictation, cx), whisper.size);
}

#[gpui::test]
fn downloading_again_after_a_new_pick_replaces_the_file_that_failed(cx: &mut TestAppContext) {
    let (dictation, models) = missing_model(cx);
    put_model(models.path(), SpeechModelId::CohereTranscribe2Nano);
    let owner = composer(cx);
    stage(&dictation, Phase::Transcribing, owner, cx);
    dictation.update(cx, |dictation, cx| {
        dictation.pick(SpeechModelId::WhisperBaseEn, cx);
        let unreadable = DictationError::ModelUnreadable {
            path: "/m.gguf".into(),
        };
        dictation.fail(&unreadable, Step::Record, cx);
    });

    dictation.update(cx, DictationModel::retry);

    let progress = download(&dictation, cx).expect("downloads, rather than records");
    let cohere = Model::of(SpeechModelId::CohereTranscribe2Nano);
    assert_eq!(size(&dictation, cx), cohere.size);
    // Cancelled before the old file is gone, so nothing reaches the network.
    dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
    assert!(progress.cancelled.load(Ordering::Relaxed));
    cx.run_until_parked();
    assert!(!models.path().join(cohere.file_name).exists());
}
