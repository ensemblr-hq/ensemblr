//! Sending the user's messages: pending in the history from the moment
//! they go until the daemon's copy takes their place. A refused one stays
//! there to go again or back into the Composer, or goes back into the
//! draft at once for a box that still holds it (ADR 0052).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use concierge_client::{Author, Entry, EntryId, EntryKind, TaskInfo, TaskStatus, Update};
use concierge_core::MachineId;
use gpui::{Entity, TestAppContext};

use super::{MACHINE, attached, connected, info};
use crate::model::attachments::MAX_ATTACHMENTS;
use crate::model::draft::{Draft, DraftFor};
use crate::model::timeline::Item;
use crate::state::app::{DraftReturned, NOT_CONNECTED};
use crate::state::fake_daemon::{FakeDaemon, done, refused, refusing_when_released, wait_until};
use crate::state::now_ms;
use crate::state::task::{Refused, TaskFeed, TaskModel};

/// The daemon's copy of the user's message `text`, written now.
fn copy(sequence: u64, text: &str) -> TaskFeed {
    TaskFeed::Update(Update::Entry {
        entry: Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence,
            },
            at: now_ms(),
            kind: EntryKind::Message {
                author: Author::User,
                text: text.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
            subagent: None,
        },
    })
}

fn send(model: &Entity<TaskModel>, text: &str, refused: Refused, cx: &mut TestAppContext) -> bool {
    model.update(cx, |model, cx| {
        model.send(text.to_owned(), Vec::new(), refused, cx)
    })
}

/// Each pending message's text, and why the daemon refused it if it did.
type Shown = Vec<(String, Option<String>)>;

fn pending(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> Shown {
    model.read_with(cx, |model, _| {
        model
            .timeline()
            .pending()
            .iter()
            .map(|pending| (pending.text.clone(), pending.failed.clone()))
            .collect()
    })
}

/// The id of the first pending message.
fn first_pending(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> u64 {
    model.read_with(cx, |model, _| model.timeline().pending()[0].id)
}

fn is_sending(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> bool {
    model.read_with(cx, |model, _| model.is_sending())
}

#[gpui::test]
fn a_sent_message_shows_at_once_and_its_copy_takes_its_place(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    assert!(send(&model, "Plan my week", Refused::StaysInHistory, cx));

    assert_eq!(pending(&model, cx), [("Plan my week".to_owned(), None)]);
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().items(), Vec::<Item>::new());
        assert!(model.is_working());
    });

    // The daemon took it, and its copy hasn't come yet.
    wait_until(cx, |cx| !is_sending(&model, cx));
    assert_eq!(pending(&model, cx).len(), 1);
    model.read_with(cx, |model, _| assert!(model.is_working()));

    model.update(cx, |model, cx| model.receive(copy(1, "Plan my week"), cx));
    assert_eq!(pending(&model, cx), Shown::new());
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().items().len(), 1);
        // Claude is on it before the daemon says the Task works.
        assert!(model.is_working());
    });

    for status in [TaskStatus::Working, TaskStatus::Idle] {
        model.update(cx, |model, cx| {
            model.receive(TaskFeed::Update(Update::Status { status }), cx);
        });
    }
    model.read_with(cx, |model, _| assert!(!model.is_working()));
}

#[gpui::test]
fn no_message_goes_while_the_model_or_account_is_changing(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    // A model and its Thinking level are two requests: one sent between
    // them would run on the old level.
    model.update(cx, |model, _| model.changing_model = true);
    assert!(!send(&model, "Plan my week", Refused::StaysInHistory, cx));
    model.update(cx, |model, _| {
        model.changing_model = false;
        model.changing_account = true;
    });
    assert!(!send(&model, "Plan my week", Refused::StaysInHistory, cx));
    assert_eq!(pending(&model, cx), Shown::new());

    model.update(cx, |model, _| model.changing_account = false);
    assert!(send(&model, "Plan my week", Refused::StaysInHistory, cx));
}

#[gpui::test]
fn a_refused_message_stays_saying_why_and_goes_again_on_retry(cx: &mut TestAppContext) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("send_message") if counted.fetch_add(1, Ordering::SeqCst) == 0 => {
            refused("invalid_request", "This Task is archived.")
        }
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    send(&model, "Plan my week", Refused::StaysInHistory, cx);
    wait_until(cx, |cx| !is_sending(&model, cx));

    assert_eq!(
        pending(&model, cx),
        [(
            "Plan my week".to_owned(),
            Some("This Task is archived.".to_owned())
        )]
    );
    model.read_with(cx, |model, _| {
        // It says why where it is, not under the Composer.
        assert_eq!(model.error(), None);
        assert!(!model.is_working());
    });

    let id = first_pending(&model, cx);
    assert!(model.update(cx, |model, cx| model.resend(id, cx)));
    assert_eq!(pending(&model, cx), [("Plan my week".to_owned(), None)]);
    assert!(is_sending(&model, cx));

    wait_until(cx, |cx| !is_sending(&model, cx));
    // Taken this time, it waits for its copy.
    assert_eq!(pending(&model, cx), [("Plan my week".to_owned(), None)]);
    let sent = fake.requests("send_message");
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1]["text"], "Plan my week");
}

#[gpui::test]
fn a_refused_message_is_not_sent_again_when_the_task_cant_be_written(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    send(&model, "Hello", Refused::StaysInHistory, cx);
    let id = first_pending(&model, cx);
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TaskChanged {
                task: TaskInfo {
                    harness_missing: true,
                    can_change_harness: false,
                    ..info(TaskStatus::Idle)
                },
            }),
            cx,
        );
    });

    assert!(!model.update(cx, |model, cx| model.resend(id, cx)));
    assert!(!is_sending(&model, cx));
}

#[gpui::test]
fn a_message_sent_without_the_daemon_stays_saying_so(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    assert!(send(&model, "Hello", Refused::StaysInHistory, cx));

    assert_eq!(
        pending(&model, cx),
        [("Hello".to_owned(), Some(NOT_CONNECTED.to_string()))]
    );
    model.read_with(cx, |model, _| {
        assert!(!model.is_sending());
        assert_eq!(model.error(), None);
    });
}

#[gpui::test]
fn a_question_sent_without_the_daemon_goes_back_into_its_draft(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    send(&model, "Hello", Refused::BackToDraft, cx);

    assert_eq!(pending(&model, cx), Shown::new());
    model.read_with(cx, |model, cx| {
        assert!(!model.is_sending());
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
        let draft = model
            .app()
            .read(cx)
            .composer_draft(DraftFor::Task(model.id()))
            .map(|draft| draft.text().to_owned());
        assert_eq!(draft.as_deref(), Some("Hello"));
    });
}

/// The text and files of the draft the app keeps for `model`'s Task.
fn draft(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> Option<(String, Vec<PathBuf>)> {
    model.read_with(cx, |model, cx| {
        model
            .app()
            .read(cx)
            .composer_draft(DraftFor::Task(model.id()))
            .map(|draft| (draft.text().to_owned(), draft.files().to_vec()))
    })
}

#[gpui::test]
fn only_a_refused_message_can_be_taken_back_into_the_composer(cx: &mut TestAppContext) {
    let (fake, release, arrived) = refusing_when_released();
    let (model, _runtime) = connected(&fake, cx);
    let returned = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&returned);
    let app = model.read_with(cx, |model, _| model.app().clone());
    let _watching = cx.update(|cx| {
        cx.subscribe(&app, move |_, returned: &DraftReturned, _| {
            seen.borrow_mut().push(*returned);
        })
    });
    let report = PathBuf::from("/home/me/report.pdf");

    model.update(cx, |model, cx| {
        model.send(
            "Plan my week".to_owned(),
            vec![report.clone()],
            Refused::StaysInHistory,
            cx,
        );
    });
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));
    let id = first_pending(&model, cx);

    // On its way, it stays where it is.
    model.update(cx, |model, cx| model.take_back(id, cx));
    cx.run_until_parked();
    assert_eq!(pending(&model, cx).len(), 1);
    assert_eq!(draft(&model, cx), None);

    release.send(()).unwrap();
    wait_until(cx, |cx| !is_sending(&model, cx));
    model.update(cx, |model, cx| model.take_back(id, cx));
    cx.run_until_parked();

    assert_eq!(pending(&model, cx), Shown::new());
    // Through the draft, which an open Composer takes up again.
    assert_eq!(
        draft(&model, cx),
        Some(("Plan my week".to_owned(), vec![report]))
    );
    let task = model.read_with(cx, |model, _| model.id());
    assert_eq!(*returned.borrow(), [DraftReturned(task)]);
}

#[gpui::test]
fn a_refused_message_whose_attachments_wouldnt_fit_the_composer_stays(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    let held: Vec<PathBuf> = (0..MAX_ATTACHMENTS)
        .map(|n| PathBuf::from(format!("/home/me/scan-{n}.png")))
        .collect();
    model.update(cx, |model, cx| {
        let owner = DraftFor::Task(model.id());
        model.app().update(cx, |app, _| {
            app.save_composer_draft(owner, Draft::new(String::new(), 0, held.clone()));
        });
        // No daemon: it is refused at once.
        model.send(
            "The receipt".to_owned(),
            vec![PathBuf::from("/home/me/receipt.pdf")],
            Refused::StaysInHistory,
            cx,
        );
    });
    let id = first_pending(&model, cx);

    model.update(cx, |model, cx| model.take_back(id, cx));

    assert_eq!(pending(&model, cx).len(), 1);
    assert_eq!(draft(&model, cx), Some((String::new(), held)));
    model.read_with(cx, |model, _| {
        assert!(
            model
                .error()
                .is_some_and(|error| error.contains("at most 20"))
        );
    });
}
