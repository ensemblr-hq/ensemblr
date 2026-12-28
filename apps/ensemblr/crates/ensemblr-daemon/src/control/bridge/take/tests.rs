//! Delivery and the poll on a real daemon (ADR 0307, ADR 0304), on paused
//! time: the wait that runs out against the acknowledgement that arrives, a
//! late acknowledgement, the offers of unread notifications, and the Tasks an
//! answer says Ensemblr asks the user about.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_bridge::ops::{Ack, ConciergeMessage, Sender, TakeConciergeMessages, Taken};
use ensemblr_control::{Op, Origin};
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::modes::SessionModes;
use ensemblr_protocol::{
    ConciergeNotification, ConfirmationKind, ControlUpdate, PendingConfirmation,
};
use serde_json::json;
use tokio::task::JoinHandle;

use super::super::StartedBy;
use super::super::deliver::conclude;
use super::poll;
use crate::control::ops::workspace::tests::fixture::{Fixture, updates};
use crate::control::{feed, notifications};
use crate::shared::Shared;

/// A fixture on paused time with a root a Concierge Task started, and that
/// root's origin.
async fn steered() -> (Fixture, Origin) {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    fixture.shared.control.bridge.started.record(
        origin.session().unwrap(),
        StartedBy {
            task: "task-1".to_owned(),
            title: "Title task-1".to_owned(),
        },
    );
    tokio::time::pause();
    (fixture, origin)
}

/// Calls `message_concierge` with `text` as `origin` and returns the sink it
/// reports.
async fn write(fixture: &Fixture, origin: &Origin, text: &str) -> String {
    let args = ensemblr_control::args::parse(
        Op::MessageConcierge,
        json!({ "reason": "need_decision", "message": text }),
    )
    .unwrap();
    let reply = crate::control::dispatch::dispatcher(&fixture.shared)
        .call(Arc::new(origin.clone()), args)
        .await
        .unwrap();
    reply["delivered"].as_str().unwrap().to_owned()
}

/// One poll of a second that acknowledges `acks`.
async fn take(shared: &Arc<Shared>, acks: Vec<Ack>) -> Taken {
    let args = TakeConciergeMessages {
        wait_ms: Some(1_000),
        acks,
    };
    poll(shared, &args).await.unwrap()
}

/// A poll of 25 seconds on its own task, once it waits.
async fn waiting_poll(shared: &Arc<Shared>) -> JoinHandle<Taken> {
    let shared = Arc::clone(shared);
    let open = tokio::spawn(async move {
        let args = TakeConciergeMessages {
            wait_ms: Some(25_000),
            acks: Vec::new(),
        };
        poll(&shared, &args).await.unwrap()
    });
    run_others().await;
    open
}

/// Lets every spawned task run until it waits.
async fn run_others() {
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

/// The acknowledgement of `id`.
fn ack(id: &str, delivered: bool) -> Ack {
    Ack {
        id: id.to_owned(),
        delivered,
        reason: None,
    }
}

/// The unread notifications of `shared`.
fn unread(shared: &Shared) -> Vec<ConciergeNotification> {
    notifications::unread(shared).unwrap()
}

/// Whether `fixture`'s Workspace shows that a notification needs the user.
fn marked(fixture: &Fixture) -> bool {
    fixture.shared.live.hub.activity(fixture.workspace).mark
        == Mark::NeedsYou {
            why: NeedsYou::Notification,
        }
}

/// A message and the notification that stands in for it, under `id`.
fn pair(fixture: &Fixture, id: &str) -> (ConciergeMessage, ConciergeNotification) {
    let message = ConciergeMessage {
        id: id.to_owned(),
        task: Some("task-1".to_owned()),
        task_only: false,
        automatic: false,
        reason: "done".to_owned(),
        message: "shipped".to_owned(),
        sender: Sender {
            workspace_id: fixture.workspace.to_string(),
            workspace_name: "control-tests".to_owned(),
            project_id: "p".to_owned(),
            project_name: "repo".to_owned(),
            session_id: None,
            session_title: None,
        },
    };
    let notification = ConciergeNotification {
        id: id.to_owned(),
        workspace: fixture.workspace,
        session: None,
        reason: "done".to_owned(),
        message: "shipped".to_owned(),
        task: Some("task-1".to_owned()),
    };
    (message, notification)
}

#[tokio::test]
async fn an_ack_at_the_timeout_saves_no_notification() {
    let (fixture, _origin) = steered().await;
    let mailbox = &fixture.shared.control.bridge.mailbox;
    mailbox.heard();
    let (message, notification) = pair(&fixture, "message-1");
    let mut posted = mailbox.post(message).unwrap();
    assert_eq!(take(&fixture.shared, Vec::new()).await.messages.len(), 1);
    let answer = posted.answer().await;
    assert_eq!(answer, None, "the wait ran out");
    take(&fixture.shared, vec![ack("message-1", true)]).await;

    let sink = conclude(&fixture.shared, posted, answer, notification).unwrap();

    assert_eq!(sink, "concierge");
    assert_eq!(unread(&fixture.shared), Vec::new());
}

#[tokio::test]
async fn a_late_ack_clears_the_notification() {
    let (fixture, origin) = steered().await;
    let mut app = fixture.app();
    fixture.shared.control.bridge.mailbox.heard();
    let shared = Arc::clone(&fixture.shared);
    let handed_over = tokio::spawn(async move { take(&shared, Vec::new()).await });
    let sink = write(&fixture, &origin, "Which key?").await;
    let taken = handed_over.await.unwrap();
    assert_eq!(sink, "notification", "nothing came within the wait");
    assert_eq!(unread(&fixture.shared)[0].id, taken.messages[0].id);
    assert!(marked(&fixture));
    updates(&mut app);

    take(&fixture.shared, vec![ack(&taken.messages[0].id, true)]).await;

    assert_eq!(unread(&fixture.shared), Vec::new());
    assert!(!marked(&fixture));
    let cleared = ControlUpdate::Notifications {
        notifications: Vec::new(),
    };
    assert_eq!(updates(&mut app), [cleared]);
}

#[tokio::test]
async fn unread_notifications_are_offered_oldest_first_at_the_next_poll() {
    let (fixture, origin) = steered().await;
    assert_eq!(write(&fixture, &origin, "first").await, "notification");
    assert_eq!(write(&fixture, &origin, "second").await, "notification");
    let saved = unread(&fixture.shared);
    assert_eq!(saved[0].task.as_deref(), Some("task-1"));

    let offered = take(&fixture.shared, Vec::new()).await.messages;

    let ids: Vec<_> = offered.iter().map(|message| message.id.clone()).collect();
    assert_eq!(ids, [saved[0].id.clone(), saved[1].id.clone()]);
    assert_eq!(offered[0].message, "first");
    assert_eq!(offered[0].task.as_deref(), Some("task-1"));
    assert!(offered[0].task_only && !offered[0].automatic);
    assert_eq!(
        offered[0].sender.workspace_id,
        fixture.workspace.to_string()
    );
    assert_eq!(
        offered[0].sender.session_id,
        origin.session().map(|session| session.to_string())
    );
    assert_eq!(
        take(&fixture.shared, Vec::new()).await.messages,
        offered,
        "offered at every poll until it is acknowledged"
    );
}

#[tokio::test]
async fn a_cleared_offer_takes_its_needs_you_mark() {
    let (fixture, origin) = steered().await;
    write(&fixture, &origin, "first").await;
    let offered = take(&fixture.shared, Vec::new()).await.messages;

    let next = take(&fixture.shared, vec![ack(&offered[0].id, true)]).await;

    assert_eq!(next.messages, Vec::new());
    assert_eq!(unread(&fixture.shared), Vec::new());
    assert!(!marked(&fixture));
}

#[tokio::test]
async fn an_opened_notification_is_not_offered() {
    let (fixture, origin) = steered().await;
    write(&fixture, &origin, "first").await;
    notifications::clear(&fixture.shared, &unread(&fixture.shared)[0].id).unwrap();

    assert_eq!(take(&fixture.shared, Vec::new()).await.messages, Vec::new());
}

#[tokio::test]
async fn a_refused_offer_stays_unread_and_is_not_offered_again() {
    let (fixture, origin) = steered().await;
    write(&fixture, &origin, "first").await;
    let offered = take(&fixture.shared, Vec::new()).await.messages;

    let next = take(&fixture.shared, vec![ack(&offered[0].id, false)]).await;

    assert_eq!(next.messages, Vec::new());
    assert_eq!(unread(&fixture.shared).len(), 1);
    assert_eq!(unread(&fixture.shared)[0].task, None);
    assert!(marked(&fixture));
}

#[tokio::test]
async fn a_refusal_in_time_saves_the_notification_without_its_task() {
    let (fixture, _origin) = steered().await;
    let mailbox = &fixture.shared.control.bridge.mailbox;
    mailbox.heard();
    let (message, notification) = pair(&fixture, "message-1");
    let mut posted = mailbox.post(message).unwrap();
    take(&fixture.shared, Vec::new()).await;
    take(&fixture.shared, vec![ack("message-1", false)]).await;
    let answer = posted.answer().await;

    let sink = conclude(&fixture.shared, posted, answer, notification).unwrap();

    assert_eq!(sink, "notification");
    assert_eq!(unread(&fixture.shared)[0].task, None);
}

#[tokio::test]
async fn a_notification_without_a_task_is_never_offered() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    tokio::time::pause();
    write(&fixture, &origin, "from no Task's tree").await;

    assert_eq!(take(&fixture.shared, Vec::new()).await.messages, Vec::new());
    assert_eq!(unread(&fixture.shared).len(), 1);
}

#[tokio::test]
async fn an_offer_survives_a_restart_before_its_ack() {
    let (fixture, origin) = steered().await;
    write(&fixture, &origin, "first").await;
    let offered = take(&fixture.shared, Vec::new()).await.messages;
    let config = fixture.shared.config.clone();
    fixture.shared.close();

    let reopened = Shared::open(config).unwrap();

    assert_eq!(take(&reopened, Vec::new()).await.messages, offered);
    take(&reopened, vec![ack(&offered[0].id, true)]).await;
    assert_eq!(unread(&reopened), Vec::new());
    reopened.close();
}

#[tokio::test]
async fn a_row_saved_by_the_last_release_still_opens() {
    let fixture = Fixture::new().await;
    tokio::time::pause();
    let body = json!({
        "id": "0190-old",
        "workspace": fixture.workspace,
        "session": null,
        "reason": "done",
        "message": "saved before the update",
    })
    .to_string();
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO concierge_notifications (id, body) VALUES ('0190-old', ?1)",
                [&body],
            )?;
            Ok(())
        })
        .unwrap();

    assert_eq!(unread(&fixture.shared)[0].task, None);
    assert_eq!(take(&fixture.shared, Vec::new()).await.messages, Vec::new());
    notifications::clear(&fixture.shared, "0190-old").unwrap();
    assert_eq!(unread(&fixture.shared), Vec::new());
}

/// Raises a card for the Concierge Task `task` in `fixture`'s Workspace and
/// returns its id.
fn card(fixture: &Fixture, task: &str) -> ConfirmationId {
    let id = ConfirmationId::from_uuid(uuid::Uuid::now_v7());
    let pending = PendingConfirmation {
        id,
        workspace: Some(fixture.workspace),
        session: None,
        kind: ConfirmationKind::ControlWrite {
            op: "openTab".to_owned(),
        },
    };
    let _answered = feed::raise(&fixture.shared, pending, Some(task.to_owned()));
    id
}

#[tokio::test]
async fn a_poll_wakes_on_a_tasks_first_card_and_its_last_withdrawal() {
    let fixture = Fixture::new().await;
    tokio::time::pause();

    let open = waiting_poll(&fixture.shared).await;
    let first = card(&fixture, "task-1");
    assert_eq!(open.await.unwrap().confirming_tasks, ["task-1"]);

    let open = waiting_poll(&fixture.shared).await;
    let second = card(&fixture, "task-1");
    feed::withdraw(&fixture.shared, first);
    run_others().await;
    assert!(!open.is_finished(), "the set of Tasks is what it was");

    feed::answer(&fixture.shared, second, true).unwrap();
    assert_eq!(open.await.unwrap(), Taken::default());

    let open = waiting_poll(&fixture.shared).await;
    assert!(!open.is_finished(), "one change answers one poll");
    tokio::time::advance(Duration::from_secs(25)).await;
    assert_eq!(open.await.unwrap(), Taken::default());
}

#[tokio::test]
async fn every_answer_names_the_tasks_in_order_and_each_once() {
    let (fixture, origin) = steered().await;
    write(&fixture, &origin, "first").await;
    card(&fixture, "task-2");
    card(&fixture, "task-1");
    card(&fixture, "task-2");

    let offers = take(&fixture.shared, Vec::new()).await;
    assert_eq!(offers.messages.len(), 1);
    assert_eq!(offers.confirming_tasks, ["task-1", "task-2"]);

    let empty = take(&fixture.shared, vec![ack(&offers.messages[0].id, true)]).await;
    assert_eq!(empty.messages, Vec::new());
    assert_eq!(empty.confirming_tasks, ["task-1", "task-2"]);
}
