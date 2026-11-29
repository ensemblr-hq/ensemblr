//! The user's message in the history from the moment it's sent: above the
//! row that says Claude is at work, never under it, and drawn where the
//! daemon's copy will be, so nothing moves when the copy takes its place.
//! One the daemon refused says why, and goes back into the Composer on Edit.
//! Sending scrolls the history down to the message, wherever it was.

use std::time::{SystemTime, UNIX_EPOCH};

use concierge_client::{Author, Entry, EntryKind, NoticeRemedy, TaskStatus, Update};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

use super::{Kept, attach, draw, entry, history, shown, task_view};
use crate::model::rows::{Activity, Row, activity};
use crate::state::app::{ListFeed, NOT_CONNECTED};
use crate::state::fake_daemon::{FakeDaemon, done, refused};
use crate::state::task::{Refused, TaskFeed, TaskModel};

/// A window too short for the whole history, so it scrolls.
const WINDOW_HEIGHT: f32 = 400.;

/// Connects the app `model` belongs to to `fake`.
fn connect(model: &Entity<TaskModel>, fake: &FakeDaemon, kept: &Kept, cx: &mut VisualTestContext) {
    let client = fake.client(&kept.runtime, cx);
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
}

/// The daemon's copy of the user's message `text`, written now.
fn copy(sequence: u64, text: &str) -> TaskFeed {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    TaskFeed::Update(Update::Entry {
        entry: Entry {
            at: u64::try_from(now.as_millis()).unwrap(),
            ..entry(
                sequence,
                EntryKind::Message {
                    author: Author::User,
                    text: text.to_owned(),
                    attachments: Vec::new(),
                    mentions: Vec::new(),
                    sender: None,
                },
            )
        },
    })
}

fn send(model: &Entity<TaskModel>, text: &str, cx: &mut VisualTestContext) {
    model.update(cx, |model, cx| {
        model.send(text.to_owned(), Vec::new(), Refused::StaysInHistory, cx);
    });
}

/// What the row under everything says Claude is doing.
fn doing(model: &Entity<TaskModel>, cx: &mut VisualTestContext) -> Activity {
    model.read_with(cx, |model, _| {
        activity(model.timeline(), model.is_on_a_turn())
    })
}

#[gpui::test]
fn a_sent_message_shows_above_the_working_row_and_its_copy_takes_its_place(
    cx: &mut TestAppContext,
) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (view, model, cx, kept) = task_view(cx);
    connect(&model, &fake, &kept, cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);
    let before = shown(&view, cx);
    assert!(!before.contains(&Row::Working));

    send(&model, "Make the bars red", cx);
    draw(cx);

    let id = model.read_with(cx, |model, _| model.timeline().pending()[0].id);
    let sent = shown(&view, cx);
    assert_eq!(
        sent.get(before.len()..),
        Some([Row::Pending { id, failed: false }, Row::Working].as_slice())
    );
    assert_eq!(doing(&model, cx), Activity::Sending);
    // Drawn as the copy will be: the history's five items, then this.
    let pending = cx.debug_bounds("user-message-5").unwrap();

    model.update(cx, |model, cx| {
        model.receive(copy(7, "Make the bars red"), cx);
    });
    draw(cx);

    let copied = shown(&view, cx);
    assert_eq!(copied.len(), sent.len());
    assert!(
        matches!(copied.get(before.len()), Some(Row::Item { item: 5, .. })),
        "{copied:?}"
    );
    assert_eq!(copied.last(), Some(&Row::Working));
    assert_eq!(doing(&model, cx), Activity::Thinking);
    assert_eq!(cx.debug_bounds("user-message-5"), Some(pending));

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Working,
            }),
            cx,
        );
    });
    draw(cx);
    assert_eq!(shown(&view, cx), copied);
    assert_eq!(doing(&model, cx), Activity::Thinking);
}

#[gpui::test]
fn sending_from_further_up_the_history_scrolls_it_to_the_message(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    cx.simulate_resize(size(px(800.), px(WINDOW_HEIGHT)));
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);
    let rows = view.read_with(cx, |view, _| view.rows.clone());
    rows.update(cx, |rows, cx| {
        rows.scroll_to_item(0, cx);
    });
    draw(cx);
    assert!(rows.read_with(cx, |rows, _| rows.is_scrolled_up()));

    // No daemon: it is refused at once, and stays at the end saying why.
    send(&model, "Make the bars red", cx);
    draw(cx);

    assert!(rows.read_with(cx, |rows, _| rows.is_following_tail()));
    let selector = not_sent(&model, cx);
    let sent = cx.debug_bounds(selector).unwrap();
    assert!(
        sent.top() >= px(0.) && sent.bottom() <= px(WINDOW_HEIGHT),
        "{sent:?}"
    );
}

#[gpui::test]
fn a_refused_message_says_why_and_goes_back_into_the_composer_on_edit(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);

    // No daemon: it is refused at once.
    send(&model, "Make the bars red", cx);
    draw(cx);

    let id = model.read_with(cx, |model, _| model.timeline().pending()[0].id);
    let rows = shown(&view, cx);
    assert_eq!(rows.last(), Some(&Row::Pending { id, failed: true }));
    assert!(!rows.contains(&Row::Working));
    // The first message the view sent: its line says why it didn't go.
    assert_eq!(id, 0);
    let selector = not_sent(&model, cx);
    assert!(cx.debug_bounds(selector).is_some());
    model.read_with(cx, |model, _| {
        let pending = model.timeline().pending_message(id).unwrap();
        assert_eq!(pending.failed.as_deref(), Some(NOT_CONNECTED.get()));
    });

    let composer = view.read_with(cx, |view, _| view.composer().clone());
    model.update(cx, |model, cx| model.take_back(id, cx));
    draw(cx);

    assert!(!shown(&view, cx).contains(&Row::Pending { id, failed: true }));
    composer.read_with(cx, |composer, cx| {
        assert_eq!(composer.state().read(cx).text(), "Make the bars red");
    });
}

#[gpui::test]
fn the_continue_link_of_a_stopped_turn_sends_continue_and_then_goes(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (view, model, cx, kept) = task_view(cx);
    connect(&model, &fake, &kept, cx);
    // The next message, half typed: Continue doesn't send or clear it.
    let composer = view.read_with(cx, |view, _| view.composer().clone());
    composer.update_in(cx, |composer, window, cx| {
        composer.type_text("Book the train", window, cx);
    });
    let stopped = vec![entry(
        1,
        EntryKind::Notice {
            text: "Claude stopped because the Task moved out of its Project.".to_owned(),
            remedy: Some(NoticeRemedy::Continue),
        },
    )];
    attach(&model, stopped, TaskStatus::Idle, cx);
    draw(cx);

    let link = cx.debug_bounds("notice-remedy-0").unwrap();
    cx.simulate_click(link.center(), Modifiers::none());
    draw(cx);

    let pending: Vec<String> = model.read_with(cx, |model, _| {
        model
            .timeline()
            .pending()
            .iter()
            .map(|pending| pending.text.clone())
            .collect()
    });
    assert_eq!(pending, ["Continue"]);
    // The turn is picked up again: a second Continue would answer twice.
    assert_eq!(cx.debug_bounds("notice-remedy-0"), None);
    composer.read_with(cx, |composer, cx| {
        assert_eq!(composer.state().read(cx).text(), "Book the train");
    });
}

/// The selector of the line under the first refused message, which is
/// keyed by the item its copy would become: the one after the history's
/// last.
pub(super) fn not_sent(model: &Entity<TaskModel>, cx: &mut VisualTestContext) -> &'static str {
    let key = model.read_with(cx, |model, _| model.timeline().items().len());
    Box::leak(format!("not-sent-{key}").into_boxed_str())
}
