//! The daemon's version and the restart it can be asked for.

use super::{FakeDaemon, within};
use concierge_client::Client;
use concierge_protocol::{Request, Response};

#[tokio::test]
async fn the_client_reports_the_version_in_the_daemons_welcome() {
    let daemon = FakeDaemon::bind();
    let server = async { daemon.accept().await };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.daemon_version().await.unwrap()
    };

    let (_peer, version) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(version, "fake");
}

#[tokio::test]
async fn asking_for_a_restart_says_how_many_tasks_it_waits_for() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RestartWhenIdle { now: false });
        peer.respond(frame.id, Response::Restarting { waiting: 3 })
            .await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::CancelRestart);
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let waiting = client.restart_daemon(false).await.unwrap();
        client.cancel_daemon_restart().await.unwrap();
        waiting
    };

    let (_peer, waiting) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(waiting, 3);
}

#[tokio::test]
async fn a_client_that_connects_later_sees_a_pending_restart() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RestartStatus);
        peer.respond(frame.id, Response::Restarting { waiting: 1 })
            .await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RestartStatus);
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let pending = client.daemon_restart_status().await.unwrap();
        let none = client.daemon_restart_status().await.unwrap();
        (pending, none)
    };

    let (_peer, (pending, none)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(pending, Some(1));
    assert_eq!(none, None);
}
