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
        let steered = client
            .send(session_id(), Message::text("now"), SendHow::Steer)
            .await
            .unwrap();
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

/// Builds an empty Session opening named `name` for replay ordering tests.
fn view(name: &str) -> Box<ensemblr_protocol::SessionView> {
    Box::new(ensemblr_protocol::SessionView {
        summary: ensemblr_protocol::SessionSummary {
            name: Some(name.to_owned()),
            ..ensemblr_protocol::SessionSummary::new(
                session_id(),
                super::WORKSPACE.parse().unwrap(),
                HarnessId::Codex,
                None,
                ensemblr_protocol::SessionState::Idle,
            )
        },
        detail: ensemblr_protocol::SessionDetail::default(),
        entries: vec![],
        live: vec![],
        earlier: false,
    })
}

#[tokio::test]
async fn resync_is_in_band_and_reconnect_replaces_the_opening_view() {
    use ensemblr_client::SessionEvent;
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::SessionSubscribed {
                view: view("opening"),
            },
        )
        .await;
        peer.update(
            frame.id,
            Update::SessionResync {
                view: view("resync"),
            },
        )
        .await;
        peer.update(frame.id, Update::SessionChanges { changes: vec![] })
            .await;
        drop(peer);
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::SessionSubscribed {
                view: view("fresh"),
            },
        )
        .await;
        peer.update(frame.id, Update::SessionChanges { changes: vec![] })
            .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut feed = client.subscribe_session(session_id()).await.unwrap();
        assert_eq!(feed.view(), &*view("opening"));
        assert_eq!(
            feed.next().await.unwrap(),
            SessionEvent::Resync(view("resync"))
        );
        assert_eq!(feed.view(), &*view("opening"));
        assert_eq!(feed.next().await.unwrap(), SessionEvent::Changes(vec![]));
        assert_eq!(feed.next().await.unwrap(), SessionEvent::Disconnected);
        assert_eq!(
            feed.next().await.unwrap(),
            SessionEvent::Resubscribed(view("fresh"))
        );
        assert_eq!(feed.view(), &*view("fresh"));
        assert_eq!(feed.next().await.unwrap(), SessionEvent::Changes(vec![]));
    };
    within(async { tokio::join!(server, client) }).await;
}
