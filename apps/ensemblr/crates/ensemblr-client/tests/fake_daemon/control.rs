//! Phase 12's control requests (Builder B): answering a confirmation, the
//! server's status, and the control subscription, whose feed folds the
//! confirmations waiting and passes each focus request on.

use ensemblr_client::{
    Client, ClientError, ConfirmationKind, ControlEvent, ControlFailure, ControlStatus, Failure,
    FocusPanel, FocusTarget, PendingConfirmation, WorkOnIssue,
};
use ensemblr_core::control::ConfirmationId;
use ensemblr_protocol::{
    ControlRequest, ControlResponse, ControlUpdate, Request, Response, Update,
};

use super::{FakeDaemon, within, workspace_id};

fn id(n: u8) -> ConfirmationId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02x}")
        .parse()
        .unwrap()
}

/// Confirmation `n`, for a control write.
fn confirmation(n: u8) -> PendingConfirmation {
    PendingConfirmation {
        id: id(n),
        workspace: Some(workspace_id()),
        session: None,
        kind: ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned(),
        },
    }
}

#[tokio::test]
async fn a_confirmation_is_answered_and_the_status_read() {
    let daemon = FakeDaemon::bind();
    let status = ControlStatus {
        port: Some(41_000),
        origins: 3,
        dispatched: 12,
        dispatch_p99_us: 900,
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let mut asked = Vec::new();
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.respond(frame.id, Response::Done).await;
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.refuse(
            frame.id,
            Failure::Control(ControlFailure::UnknownConfirmation {
                confirmation: confirmation(1).id,
            }),
        )
        .await;
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.respond(
            frame.id,
            Response::Control(ControlResponse::Status { status }),
        )
        .await;
        (asked, peer)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let first = client.answer_confirmation(confirmation(1).id, true).await;
        let again = client.answer_confirmation(confirmation(1).id, false).await;
        let read = client.control_status().await;
        (first, again, read, client)
    };

    let ((asked, _peer), (first, again, read, _client)) =
        within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        asked,
        [
            Request::Control(ControlRequest::AnswerConfirmation {
                confirmation: confirmation(1).id,
                approve: true
            }),
            Request::Control(ControlRequest::AnswerConfirmation {
                confirmation: confirmation(1).id,
                approve: false
            }),
            Request::Control(ControlRequest::Status),
        ]
    );
    assert!(first.is_ok());
    assert!(matches!(
        again,
        Err(ClientError::Daemon(Failure::Control(
            ControlFailure::UnknownConfirmation { .. }
        )))
    ));
    assert_eq!(read.unwrap(), status);
}

/// Checks confirmation changes, focus, and delivery of held and live Linear updates.
#[tokio::test]
async fn the_control_feed_folds_confirmations_and_passes_focus_on() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let asked = frame.request.clone();
        peer.respond(
            frame.id,
            Response::Control(ControlResponse::Subscribed {
                pending: vec![confirmation(1)],
                notifications: vec![],
                work_on_issue: Some(WorkOnIssue::Opened {
                    workspace: workspace_id(),
                    seed: true,
                }),
            }),
        )
        .await;
        for update in [
            ControlUpdate::ConfirmationPending {
                confirmation: confirmation(2),
            },
            ControlUpdate::ConfirmationResolved {
                confirmation: id(99),
            },
            ControlUpdate::ConfirmationResolved {
                confirmation: confirmation(1).id,
            },
            ControlUpdate::WorkOnIssue {
                update: WorkOnIssue::Refused {
                    identifier: "TSC-419".to_owned(),
                    failure: Failure::Unsupported,
                },
            },
            ControlUpdate::Focus {
                workspace: workspace_id(),
                target: FocusTarget::Panel {
                    panel: FocusPanel::Checks,
                },
            },
        ] {
            peer.update(frame.id, Update::Control(update)).await;
        }
        (asked, peer)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut feed = client.subscribe_control().await.unwrap();
        let start = feed.pending().to_vec();
        let mut events = Vec::new();
        for _ in 0..5 {
            events.push(feed.next().await.unwrap());
        }
        (start, events, feed, client)
    };

    let ((asked, _peer), (start, events, feed, _client)) =
        within(async { tokio::join!(server, client) }).await;

    assert_eq!(asked, Request::Control(ControlRequest::Subscribe));
    assert_eq!(start, [confirmation(1)]);
    assert_eq!(
        events,
        [
            ControlEvent::WorkOnIssue(WorkOnIssue::Opened {
                workspace: workspace_id(),
                seed: true,
            }),
            ControlEvent::Confirmations(vec![confirmation(1), confirmation(2)]),
            ControlEvent::Confirmations(vec![confirmation(2)]),
            ControlEvent::WorkOnIssue(WorkOnIssue::Refused {
                identifier: "TSC-419".to_owned(),
                failure: Failure::Unsupported,
            }),
            ControlEvent::Focus {
                workspace: workspace_id(),
                target: FocusTarget::Panel {
                    panel: FocusPanel::Checks
                },
            },
        ]
    );
    assert_eq!(feed.pending(), [confirmation(2)]);
}

/// Verifies unread replay, live snapshots and the request used when the user opens a notification.
#[tokio::test]
async fn concierge_notifications_replay_update_and_clear() {
    let daemon = FakeDaemon::bind();
    let notice = ensemblr_protocol::ConciergeNotification {
        id: "notice-1".into(),
        workspace: workspace_id(),
        session: None,
        reason: "need_decision".into(),
        message: "Review this result".into(),
        task: None,
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::Control(ControlResponse::Subscribed {
                pending: vec![],
                notifications: vec![notice.clone()],
                work_on_issue: None,
            }),
        )
        .await;
        let clear = peer.request().await;
        assert_eq!(
            clear.request,
            Request::Control(ControlRequest::ClearConciergeNotification {
                id: notice.id.clone()
            })
        );
        peer.respond(clear.id, Response::Done).await;
        peer.update(
            frame.id,
            Update::Control(ControlUpdate::Notifications {
                notifications: vec![],
            }),
        )
        .await;
        drop(peer);
        reconnect_control(&daemon).await
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut feed = client.subscribe_control().await.unwrap();
        assert_eq!(feed.notifications(), std::slice::from_ref(&notice));
        assert_eq!(
            feed.next().await.unwrap(),
            ControlEvent::Notifications(vec![notice.clone()])
        );
        client
            .clear_concierge_notification(notice.id.clone())
            .await
            .unwrap();
        assert_eq!(
            feed.next().await.unwrap(),
            ControlEvent::Notifications(vec![])
        );
        assert_eq!(feed.notifications(), []);
        assert_eq!(feed.next().await.unwrap(), ControlEvent::Disconnected);
        assert_eq!(
            feed.next().await.unwrap(),
            ControlEvent::Resubscribed(vec![confirmation(2)])
        );
        assert_eq!(feed.notifications(), []);
        assert_eq!(
            feed.next().await.unwrap(),
            ControlEvent::Notifications(vec![])
        );
        assert_eq!(
            feed.next().await.unwrap(),
            ControlEvent::WorkOnIssue(WorkOnIssue::Opened {
                workspace: workspace_id(),
                seed: false
            })
        );
        assert_eq!(
            feed.next().await.unwrap(),
            ControlEvent::Focus {
                workspace: workspace_id(),
                target: FocusTarget::Panel {
                    panel: FocusPanel::Checks
                }
            }
        );
        client
    };
    let (_peer, _client) = within(async { tokio::join!(server, client) }).await;
}

/// Opens the replacement route on `daemon`, queuing a focus after its held issue.
/// Returns the peer so the test keeps that route connected.
async fn reconnect_control(daemon: &FakeDaemon) -> super::Peer {
    let mut peer = daemon.accept().await;
    let frame = peer.request().await;
    peer.respond(
        frame.id,
        Response::Control(ControlResponse::Subscribed {
            pending: vec![confirmation(2)],
            notifications: vec![],
            work_on_issue: Some(WorkOnIssue::Opened {
                workspace: workspace_id(),
                seed: false,
            }),
        }),
    )
    .await;
    peer.update(
        frame.id,
        Update::Control(ControlUpdate::Focus {
            workspace: workspace_id(),
            target: FocusTarget::Panel {
                panel: FocusPanel::Checks,
            },
        }),
    )
    .await;
    peer
}
