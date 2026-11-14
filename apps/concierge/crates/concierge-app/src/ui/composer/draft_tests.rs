//! Each Task's draft: what a composer held comes back when its Task opens
//! again, a sent message leaves it, one that couldn't go out comes back
//! into it once its Task closes, and a Share goes after it (ADR 0043,
//! 0052).

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use concierge_core::{Share, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualContext as _, VisualTestContext};
use tokio::runtime::Runtime;

use super::Composer;
use crate::model::composer::Edit;
use crate::model::draft::DraftFor;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, refusing_when_released, wait_until};
use crate::state::task::TaskModel;

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const OTHER: &str = "0190f0e2-6c1e-7b1a-9f00-000000000002";

fn id(task: &str) -> TaskId {
    task.parse().unwrap()
}

/// The app with no daemon behind it, and the runtime its I/O runs on.
fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    (cx.new(|_| AppState::new(io)), runtime)
}

/// A new composer of `task`, as opening the Task in the Main window makes.
fn open(app: &Entity<AppState>, task: &str, cx: &mut VisualTestContext) -> Entity<Composer> {
    let model = cx.new(|cx| TaskModel::new(id(task), app.clone(), cx));
    let composer = cx.new_window_entity(|window, cx| Composer::of_task(model, window, cx));
    cx.run_until_parked();
    composer
}

/// Closes `composer`, as opening another Task does.
fn close(composer: Entity<Composer>, cx: &mut VisualTestContext) {
    drop(composer);
    cx.update(|_, _| {});
    cx.run_until_parked();
}

/// Puts `text` in the field with the cursor at `cursor`.
fn write(composer: &Entity<Composer>, text: &str, cursor: usize, cx: &mut VisualTestContext) {
    composer.update_in(cx, |composer, window, cx| {
        let edit = Edit {
            text: text.to_owned(),
            cursor,
        };
        composer.apply(edit, window, cx);
    });
    cx.run_until_parked();
}

fn attach(composer: &Entity<Composer>, file: &str, cx: &mut VisualTestContext) {
    composer.update(cx, |composer, cx| {
        composer.state.update(cx, |state, cx| {
            state.add_attachments([PathBuf::from(file)], cx);
        });
    });
    cx.run_until_parked();
}

/// The field's text and cursor, and the Attachments.
fn holds(composer: &Entity<Composer>, cx: &mut VisualTestContext) -> (String, usize, Vec<PathBuf>) {
    composer.read_with(cx, |composer, cx| {
        let input = composer.input.read(cx);
        (
            input.value().to_string(),
            input.cursor(),
            composer.state.read(cx).attachments().to_vec(),
        )
    })
}

#[gpui::test]
fn switching_task_and_back_brings_back_the_text_the_cursor_and_the_attachments(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let first = open(&app, TASK, cx);
    write(&first, "Book the train", 4, cx);
    attach(&first, "/tmp/ticket.pdf", cx);
    close(first, cx);

    let other = open(&app, OTHER, cx);
    assert_eq!(holds(&other, cx), (String::new(), 0, Vec::new()));
    close(other, cx);
    let again = open(&app, TASK, cx);

    assert_eq!(
        holds(&again, cx),
        (
            "Book the train".to_owned(),
            4,
            vec![PathBuf::from("/tmp/ticket.pdf")]
        )
    );
}

#[gpui::test]
fn taking_everything_out_of_the_field_leaves_no_draft(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = open(&app, TASK, cx);
    write(&composer, "Book the train", 14, cx);

    write(&composer, "", 0, cx);

    app.read_with(cx, |app, _| {
        assert_eq!(app.composer_draft(DraftFor::Task(id(TASK))), None);
    });
}

#[gpui::test]
fn a_message_the_daemon_took_leaves_its_tasks_draft(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let cx = cx.add_empty_window();
    let composer = open(&app, TASK, cx);
    write(&composer, "Book the train", 14, cx);
    attach(&composer, "/tmp/ticket.pdf", cx);

    composer.update(cx, |composer, cx| composer.send(cx));
    // It leaves the field at once, for the history.
    composer.read_with(cx, |composer, cx| {
        assert!(composer.input.read(cx).value().is_empty());
        assert_eq!(composer.state.read(cx).attachments(), Vec::<PathBuf>::new());
    });
    wait_until(cx, |cx| {
        composer.read_with(cx, |composer, cx| !composer.task.read(cx).is_sending())
    });

    assert_eq!(fake.requests("send_message").len(), 1);
    app.read_with(cx, |app, _| {
        assert_eq!(app.composer_draft(DraftFor::Task(id(TASK))), None);
    });
    close(composer, cx);
    let again = open(&app, TASK, cx);
    assert_eq!(holds(&again, cx), (String::new(), 0, Vec::new()));
}

#[gpui::test]
fn a_message_that_couldnt_go_out_comes_back_in_the_draft_once_its_task_closes(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = open(&app, TASK, cx);
    write(&composer, "Book the train", 14, cx);

    // No daemon takes it.
    composer.update(cx, |composer, cx| composer.send(cx));
    cx.run_until_parked();
    close(composer, cx);

    let again = open(&app, TASK, cx);
    assert_eq!(holds(&again, cx).0, "Book the train");
}

#[gpui::test]
fn a_message_refused_after_its_task_was_opened_again_lands_in_the_open_composer(
    cx: &mut TestAppContext,
) {
    let (fake, release, arrived) = refusing_when_released();
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let cx = cx.add_empty_window();
    let composer = open(&app, TASK, cx);
    write(&composer, "Book the train", 14, cx);
    composer.update(cx, |composer, cx| composer.send(cx));
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));

    // The user clicks another Task and comes back before the daemon answers.
    close(composer, cx);
    let again = open(&app, TASK, cx);
    write(&again, "And a hotel", 11, cx);
    release.send(()).unwrap();
    wait_until(cx, |cx| {
        again.read_with(cx, |composer, cx| {
            composer.input.read(cx).value() != "And a hotel"
        })
    });

    let text = "And a hotel\n\nBook the train";
    assert_eq!(holds(&again, cx), (text.to_owned(), text.len(), Vec::new()));
    // A keystroke saves the field, message and all.
    write(&again, text, 0, cx);
    app.read_with(cx, |app, _| {
        let draft = app.composer_draft(DraftFor::Task(id(TASK)));
        assert_eq!(draft.map(crate::model::draft::Draft::text), Some(text));
    });
}

#[gpui::test]
fn a_share_for_a_task_with_a_draft_goes_after_it(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let first = open(&app, TASK, cx);
    write(&first, "Look at this:", 13, cx);
    attach(&first, "/tmp/a.png", cx);
    close(first, cx);

    app.update(cx, |app, cx| {
        let shared = Share::new()
            .with_text("shared words")
            .with_file("/tmp/a.png")
            .with_file("/tmp/b.pdf");
        app.share_to_task(id(TASK), shared, cx);
    });
    let again = open(&app, TASK, cx);

    let text = "Look at this:\n\nshared words";
    assert_eq!(
        holds(&again, cx),
        (
            text.to_owned(),
            text.len(),
            vec![PathBuf::from("/tmp/a.png"), PathBuf::from("/tmp/b.pdf")]
        )
    );
    app.read_with(cx, |app, _| {
        let draft = app.composer_draft(DraftFor::Task(id(TASK))).unwrap();
        assert_eq!(draft.text(), text);
        assert_eq!(draft.files().len(), 2);
    });
}
