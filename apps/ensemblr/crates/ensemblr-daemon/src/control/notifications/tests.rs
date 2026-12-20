//! Notification sink behavior through control dispatch and app replay.

use ensemblr_control::{Code, Op};
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::modes::SessionModes;
use ensemblr_protocol::{ControlResponse, Response};
use serde_json::json;

use crate::control::ops::workspace::tests::fixture::Fixture;

/// Sends a message through `fixture`'s dispatcher as `origin`, returning its public reply.
async fn send(fixture: &Fixture, origin: &ensemblr_control::Origin) -> ensemblr_control::Reply {
    let args = ensemblr_control::args::parse(
        Op::MessageConcierge,
        json!({
            "reason": "need_decision", "message": "Please review the result"
        }),
    )
    .unwrap();
    crate::control::dispatch::dispatcher(&fixture.shared)
        .call(std::sync::Arc::new(origin.clone()), args)
        .await
}

/// Verifies no concierge persists replays and clears a notification.
#[tokio::test]
async fn no_concierge_persists_replays_and_clears_a_notification() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    let reply = send(&fixture, &origin).await.unwrap();
    assert_eq!(
        reply,
        json!({"status":"delivered", "delivered":"notification"})
    );
    let saved = super::unread(&fixture.shared).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].session, origin.session());
    assert_eq!(saved[0].reason, "need_decision");
    assert_eq!(
        fixture.shared.live.hub.activity(fixture.workspace).mark,
        Mark::NeedsYou {
            why: NeedsYou::Notification
        }
    );
    let (frames, _received) = tokio::sync::mpsc::channel(10);
    let outbox = crate::outbox::Outbox::new(crate::outbox::ConnectionId(42), frames);
    let response = crate::control::feed::subscribe(
        &fixture.shared,
        crate::outbox::Subscriber::new(ensemblr_protocol::RequestId(1), outbox),
        true,
    )
    .unwrap();
    assert!(
        matches!(response, Response::Control(ControlResponse::Subscribed { notifications, .. }) if notifications == saved)
    );
    let config = fixture.shared.config.clone();
    fixture.shared.close();
    let reopened = crate::shared::Shared::open(config).unwrap();
    assert_eq!(super::unread(&reopened).unwrap(), saved);
    assert_eq!(
        reopened.live.hub.activity(fixture.workspace).mark,
        Mark::NeedsYou {
            why: NeedsYou::Notification
        }
    );
    crate::control::handle(
        &reopened,
        &ensemblr_protocol::ControlRequest::ClearConciergeNotification {
            id: saved[0].id.clone(),
        },
    )
    .unwrap();
    crate::control::handle(
        &reopened,
        &ensemblr_protocol::ControlRequest::ClearConciergeNotification {
            id: saved[0].id.clone(),
        },
    )
    .unwrap();
    assert_eq!(
        super::unread(&reopened).unwrap(),
        Vec::<ensemblr_protocol::ConciergeNotification>::new()
    );
    assert_ne!(
        reopened.live.hub.activity(fixture.workspace).mark,
        Mark::NeedsYou {
            why: NeedsYou::Notification
        }
    );
    reopened.close();
}

/// Verifies terminal origin uses the same notification sink.
#[tokio::test]
async fn terminal_origin_uses_the_same_notification_sink() {
    let fixture = Fixture::new().await;
    let reply = send(&fixture, &fixture.terminal()).await.unwrap();
    assert_eq!(reply["delivered"], "notification");
    assert_eq!(super::unread(&fixture.shared).unwrap()[0].session, None);
}

/// Verifies fallback notifications keep three a minute limit.
#[tokio::test]
async fn fallback_notifications_keep_three_a_minute_limit() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    for _ in 0..3 {
        send(&fixture, &origin).await.unwrap();
    }
    assert_eq!(
        send(&fixture, &origin).await.unwrap_err().code,
        Code::DeniedRate
    );
    assert_eq!(super::unread(&fixture.shared).unwrap().len(), 3);
}

/// Runs a Bridge delivery for `delivered` and returns the sink and saved unread count.
async fn acknowledged(delivered: bool) -> (String, usize) {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    let mailbox = &fixture.shared.control.bridge.mailbox;
    let receive = async {
        let taken = mailbox
            .take(&ensemblr_bridge::ops::TakeConciergeMessages {
                wait_ms: Some(1000),
                acks: vec![],
            })
            .await;
        assert_eq!(taken.messages.len(), 1);
        mailbox
            .take(&ensemblr_bridge::ops::TakeConciergeMessages {
                wait_ms: Some(1000),
                acks: vec![ensemblr_bridge::ops::Ack {
                    id: taken.messages[0].id.clone(),
                    delivered,
                    reason: None,
                }],
            })
            .await;
    };
    let ((), reply) = tokio::join!(receive, send(&fixture, &origin));
    (
        reply.unwrap()["delivered"].as_str().unwrap().to_owned(),
        super::unread(&fixture.shared).unwrap().len(),
    )
}

/// Verifies selected concierge task delivery creates no notification.
#[tokio::test]
async fn selected_concierge_task_delivery_creates_no_notification() {
    assert_eq!(acknowledged(true).await, ("concierge".to_owned(), 0));
}

/// Verifies no selected concierge task persists a notification.
#[tokio::test]
async fn no_selected_concierge_task_persists_a_notification() {
    assert_eq!(acknowledged(false).await, ("notification".to_owned(), 1));
}

/// Verifies no acknowledgement persists a notification.
#[tokio::test]
async fn no_acknowledgement_persists_a_notification() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    tokio::time::pause();
    let poll = ensemblr_bridge::ops::TakeConciergeMessages {
        wait_ms: Some(1000),
        acks: vec![],
    };
    let receive = fixture.shared.control.bridge.mailbox.take(&poll);
    let (_taken, reply) = tokio::join!(receive, send(&fixture, &origin));
    assert_eq!(reply.unwrap()["delivered"], "notification");
    assert_eq!(super::unread(&fixture.shared).unwrap().len(), 1);
}

/// Verifies fallback notifications keep ten per session limit.
#[tokio::test]
async fn fallback_notifications_keep_ten_per_session_limit() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    for _ in 0..10 {
        send(&fixture, &origin).await.unwrap();
        fixture
            .shared
            .state
            .store()
            .local(|sql| {
                sql.execute("UPDATE control_ledger SET at = 0", [])?;
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(
        send(&fixture, &origin).await.unwrap_err().code,
        Code::DeniedQuota
    );
    assert_eq!(super::unread(&fixture.shared).unwrap().len(), 10);
}

/// Verifies full mailbox still refuses without a notification.
#[tokio::test]
async fn full_mailbox_still_refuses_without_a_notification() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    let mailbox = &fixture.shared.control.bridge.mailbox;
    let fill = async {
        let mut posted = Vec::new();
        for _ in 0..ensemblr_bridge::ops::PENDING_MAX {
            let shared = fixture.shared.clone();
            posted.push(tokio::spawn(async move {
                shared
                    .control
                    .bridge
                    .mailbox
                    .deliver(
                        None,
                        "progress".into(),
                        "held".into(),
                        ensemblr_bridge::ops::Sender {
                            workspace_id: "workspace".into(),
                            workspace_name: "workspace".into(),
                            project_id: "project".into(),
                            project_name: "project".into(),
                            session_id: None,
                            session_title: None,
                        },
                    )
                    .await
            }));
        }
        while mailbox.pending() < ensemblr_bridge::ops::PENDING_MAX {
            tokio::task::yield_now().await;
        }
        let reply = send(&fixture, &origin).await;
        for task in posted {
            task.abort();
        }
        reply
    };
    let poll = ensemblr_bridge::ops::TakeConciergeMessages {
        wait_ms: Some(1000),
        acks: vec![],
    };
    let receive = mailbox.take(&poll);
    let (_taken, reply) = tokio::join!(receive, fill);
    assert_eq!(reply.unwrap_err().code, Code::DeniedRate);
    assert_eq!(
        super::unread(&fixture.shared).unwrap(),
        Vec::<ensemblr_protocol::ConciergeNotification>::new()
    );
}

/// Verifies every connected app sees updates and clear keeps other messages.
#[tokio::test]
async fn every_connected_app_sees_updates_and_clear_keeps_other_messages() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    let mut first = fixture.app();
    let mut second = fixture.app();
    send(&fixture, &origin).await.unwrap();
    send(&fixture, &origin).await.unwrap();
    let saved = super::unread(&fixture.shared).unwrap();
    super::clear(&fixture.shared, &saved[0].id).unwrap();
    let expected = ensemblr_protocol::ControlUpdate::Notifications {
        notifications: vec![saved[1].clone()],
    };
    for frames in [&mut first, &mut second] {
        let changes = crate::control::ops::workspace::tests::fixture::updates(frames);
        assert_eq!(changes.last(), Some(&expected));
    }
    assert_eq!(
        fixture.shared.live.hub.activity(fixture.workspace).mark,
        Mark::NeedsYou {
            why: NeedsYou::Notification
        }
    );
}

/// Verifies concierge started manager and leaf keep their notification access.
#[tokio::test]
async fn concierge_started_manager_and_leaf_keep_their_notification_access() {
    use ensemblr_core::control::{Lineage, SpawnKind};
    let fixture = Fixture::new().await;
    let root = fixture.session(Lineage::ROOT, SessionModes::default());
    fixture.shared.control.bridge.started.record(
        root,
        crate::control::bridge::StartedBy {
            task: "task-1".into(),
            title: "Task".into(),
        },
    );
    let manager_lineage = Lineage::spawned(root, Some(&Lineage::ROOT), true, SpawnKind::Child);
    let manager = fixture.session(manager_lineage, SessionModes::default());
    let leaf_lineage = Lineage::spawned(manager, Some(&manager_lineage), true, SpawnKind::Child);
    let leaf = fixture.session(leaf_lineage, SessionModes::default());
    for (session, lineage) in [(manager, manager_lineage), (leaf, leaf_lineage)] {
        let origin = fixture.origin(session, lineage);
        assert_eq!(
            send(&fixture, &origin).await.unwrap()["delivered"],
            "notification"
        );
    }
    assert_eq!(super::unread(&fixture.shared).unwrap().len(), 2);
}

/// Verifies failed snapshot reads commit neither a new notification nor a clear.
#[tokio::test]
async fn persistence_failure_cannot_commit_an_unreported_notification_or_clear() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::default());
    send(&fixture, &origin).await.unwrap();
    let saved = super::unread(&fixture.shared).unwrap();
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE concierge_notifications SET body = 'invalid json'",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        send(&fixture, &origin).await.unwrap_err().code,
        Code::Internal
    );
    let count = fixture
        .shared
        .state
        .store()
        .read(|sql| {
            Ok(
                sql.query_row("SELECT COUNT(*) FROM concierge_notifications", [], |row| {
                    row.get::<_, i64>(0)
                })?,
            )
        })
        .unwrap();
    assert_eq!(count, 1);
    assert!(matches!(
        crate::control::handle(
            &fixture.shared,
            &ensemblr_protocol::ControlRequest::ClearConciergeNotification {
                id: saved[0].id.clone()
            }
        ),
        Err(ensemblr_protocol::Failure::Internal)
    ));
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE concierge_notifications SET body = ?1",
                [serde_json::to_string(&saved[0]).unwrap()],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(super::unread(&fixture.shared).unwrap(), saved);
}

/// Verifies a snapshot holds only the newest unread notifications and that
/// older ones return as newer ones are opened.
#[tokio::test]
async fn a_notification_snapshot_is_bounded_to_the_newest_and_older_ones_return_when_opened() {
    let fixture = Fixture::new().await;
    let total = super::MAX_SNAPSHOT_NOTIFICATIONS + 50;
    for n in 0..total {
        let notification = ensemblr_protocol::ConciergeNotification {
            id: format!("n{n:04}"),
            workspace: fixture.workspace,
            session: None,
            reason: "need_decision".to_owned(),
            message: "Please review".to_owned(),
        };
        super::persist(&fixture.shared, &notification).unwrap();
    }
    let snapshot = super::unread(&fixture.shared).unwrap();
    assert_eq!(snapshot.len(), super::MAX_SNAPSHOT_NOTIFICATIONS);
    assert_eq!(snapshot[0].id, "n0050");
    super::clear(&fixture.shared, &format!("n{:04}", total - 1)).unwrap();
    let snapshot = super::unread(&fixture.shared).unwrap();
    assert_eq!(snapshot.len(), super::MAX_SNAPSHOT_NOTIFICATIONS);
    assert_eq!(snapshot[0].id, "n0049");
}
