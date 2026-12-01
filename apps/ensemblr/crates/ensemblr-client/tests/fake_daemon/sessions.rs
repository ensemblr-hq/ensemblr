//! The Session requests (phase 6): each sends the request its name says,
//! and reads the answer the daemon gives it.

use super::{FakeDaemon, within};
use ensemblr_client::{Client, ClientError, Failure, HarnessInfo, Readiness, WorkspacesEvent};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_protocol::{Request, Response, Update};

const SESSION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

fn session_id() -> SessionId {
    SESSION.parse().unwrap()
}

#[tokio::test]
async fn a_message_and_a_steer_say_what_the_daemon_did_with_them() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let mut asked = Vec::new();
        for answer in [Disposition::Queue, Disposition::Steer] {
            let frame = peer.request().await;
            asked.push(frame.request);
            peer.respond(
                frame.id,
                Response::Sent {
                    disposition: answer,
                },
            )
            .await;
        }
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.refuse(frame.id, Failure::TurnRunning).await;
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.respond(frame.id, Response::Closed { dropped: 3 })
            .await;
        asked
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let sent = client.send_message(session_id(), "later").await.unwrap();
        let steered = client.steer(session_id(), "now").await.unwrap();
        let refused = client.send_message(session_id(), "blocked").await;
        let dropped = client.close_session(session_id()).await.unwrap();
        (sent, steered, refused, dropped)
    };

    let (asked, (sent, steered, refused, dropped)) =
        within(async { tokio::join!(server, client) }).await;

    let message = |text: &str, how| Request::SendMessage {
        prompt_id: None,
        session: session_id(),
        message: Message::text(text),
        how,
    };
    assert_eq!(
        asked,
        [
            message("later", SendHow::Auto),
            message("now", SendHow::Steer),
            message("blocked", SendHow::Auto),
            Request::CloseSession {
                session: session_id()
            },
        ]
    );
    assert_eq!(
        (sent, steered, dropped),
        (Disposition::Queue, Disposition::Steer, 3)
    );
    assert!(
        matches!(refused, Err(ClientError::Daemon(Failure::TurnRunning))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_summaries_subscription_starts_with_the_harnesses_and_follows_their_changes() {
    let daemon = FakeDaemon::bind();
    let harness = |readiness| HarnessInfo {
        harness: HarnessId::Codex,
        readiness,
        program: None,
        can_branch: true,
    };
    let ready = harness(Readiness::Ready {
        version: "0.163.0".to_owned(),
        fit: ensemblr_client::VersionFit::Tested,
    });
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::WorkspacesSubscribed {
                projects: Vec::new(),
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: vec![harness(Readiness::Unprobed)],
            },
        )
        .await;
        let update = Update::HarnessesChanged {
            harnesses: vec![ready.clone()],
        };
        peer.update(frame.id, update).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_workspaces().await.unwrap();
        let first = subscription.harnesses().to_vec();
        (first, subscription.next().await.unwrap())
    };

    let (_peer, (first, next)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first, [harness(Readiness::Unprobed)]);
    assert_eq!(next, WorkspacesEvent::HarnessesChanged(vec![ready]));
}

#[tokio::test]
async fn harness_recovery_methods_send_requests_and_return_session_summaries() {
    use ensemblr_protocol::{SessionState, SessionSummary};

    let daemon = FakeDaemon::bind();
    let summary = SessionSummary::new(
        session_id(),
        "0190f0e2-6c1e-7b1a-9f00-0000000000c2".parse().unwrap(),
        HarnessId::Codex,
        None,
        SessionState::Idle,
    );
    let server = async {
        let mut peer = daemon.accept().await;
        for request in [
            Request::RestartHarness {
                session: session_id(),
            },
            Request::ContinueAtReset {
                session: session_id(),
                on: true,
            },
        ] {
            let frame = peer.request().await;
            assert_eq!(frame.request, request);
            peer.respond(
                frame.id,
                Response::Session {
                    summary: summary.clone(),
                },
            )
            .await;
        }
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        assert_eq!(client.restart_harness(session_id()).await.unwrap(), summary);
        assert_eq!(
            client.continue_at_reset(session_id(), true).await.unwrap(),
            summary
        );
    };
    within(async { tokio::join!(server, client) }).await;
}
