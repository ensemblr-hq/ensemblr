//! The composer in a window of its own: its hold on the app's dictation,
//! what it started stops when it closes and only it gets its words, and
//! what another app shares with its Task lands in it as a draft.

use std::path::PathBuf;

use concierge_core::{Share, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualContext as _, VisualTestContext};
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::Composer;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::dictation::{self, Dictated, DictationModel, Phase};
use crate::state::task::TaskModel;

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

/// The app with dictation set up, its model directory and the runtime its
/// I/O runs on, both kept for as long as the test runs.
fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<DictationModel>, TempDir, Runtime) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let models = tempfile::tempdir().unwrap();
    let dictation = cx.update(|cx| dictation::install(models.path(), cx));
    (app, dictation, models, runtime)
}

/// A composer of its own Task, held by nothing but the handle returned.
fn composer(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Entity<Composer> {
    let id = TASK.parse::<TaskId>().unwrap();
    let task = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    cx.new_window_entity(|window, cx| Composer::new(task, window, cx))
}

/// What the composer's text field holds.
fn text(composer: &Entity<Composer>, cx: &mut VisualTestContext) -> String {
    composer.read_with(cx, |composer, cx| {
        composer.input.read(cx).value().to_string()
    })
}

#[gpui::test]
fn closing_a_composer_stops_the_microphone_it_was_starting(cx: &mut TestAppContext) {
    let (app, dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    let owner = composer.entity_id();
    dictation.update(cx, |dictation, cx| {
        dictation.stage(Phase::Starting, owner, cx);
    });
    assert!(dictation.read_with(cx, |dictation, _| dictation.is_listening_for(owner)));

    drop(composer);
    // A dropped entity is released when the app next finishes an update.
    cx.update(|_, _| {});
    cx.run_until_parked();

    dictation.read_with(cx, |dictation, _| {
        assert!(matches!(dictation.phase(), Phase::Idle));
        assert!(!dictation.is_owned_by(owner));
    });
}

#[gpui::test]
fn only_the_composer_that_started_a_dictation_gets_its_words(cx: &mut TestAppContext) {
    let (app, dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let (asked, other) = (composer(&app, cx), composer(&app, cx));
    let owner = asked.entity_id();

    dictation.update(cx, |_, cx| {
        cx.emit(Dictated {
            owner,
            text: "Book the train".to_owned(),
        });
    });
    cx.run_until_parked();

    assert_eq!(text(&asked, cx), "Book the train");
    assert_eq!(text(&other, cx), "");
}

/// What the composer holds as Attachments.
fn attachments(composer: &Entity<Composer>, cx: &mut VisualTestContext) -> Vec<PathBuf> {
    composer.read_with(cx, |composer, cx| {
        composer.state.read(cx).attachments().to_vec()
    })
}

#[gpui::test]
fn a_share_waiting_for_its_task_lands_in_the_composer_unsent(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let id = TASK.parse::<TaskId>().unwrap();
    app.update(cx, |app, cx| {
        let shared = Share::new()
            .with_file("/tmp/report.pdf")
            .with_title("Example")
            .with_link("https://example.com");
        app.share_to_task(id, shared, cx);
    });

    let composer = composer(&app, cx);
    cx.run_until_parked();

    assert_eq!(text(&composer, cx), "Example\nhttps://example.com");
    assert_eq!(
        attachments(&composer, cx),
        [PathBuf::from("/tmp/report.pdf")]
    );
    composer.read_with(cx, |composer, cx| {
        assert!(!composer.task.read(cx).is_sending());
    });
    app.update(cx, |app, _| assert_eq!(app.take_draft(id), None));
}

#[gpui::test]
fn a_share_for_an_open_composer_goes_after_what_it_holds(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    composer.update_in(cx, |composer, window, cx| {
        composer.type_text("Look at this:", window, cx);
    });

    app.update(cx, |app, cx| {
        let id = TASK.parse::<TaskId>().unwrap();
        app.share_to_task(id, Share::new().with_text("shared words"), cx);
    });
    cx.run_until_parked();

    assert_eq!(text(&composer, cx), "Look at this:\n\nshared words");
}
