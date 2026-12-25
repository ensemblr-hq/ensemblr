//! Folders this Machine hasn't mapped, mapping and forgetting them, and
//! messages the daemon holds.

use super::{FakeDaemon, task_id, within};
use concierge_client::{Client, ClientError, FailureKind, FolderTarget, SendOutcome};
use concierge_core::ProjectId;
use concierge_protocol::{Failure, Request, Response};

#[tokio::test]
async fn a_message_goes_without_unmapped_folders_only_when_asked_to() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let mut requests = Vec::new();
        for _ in 0..2 {
            let frame = peer.request().await;
            requests.push(frame.request);
            peer.respond(frame.id, Response::Done).await;
        }
        (peer, requests)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client
            .send_message(task_id(), "Plain", Vec::new())
            .await
            .unwrap();
        client
            .send_message_past_unmapped(task_id(), "Anyway", Vec::new(), true)
            .await
            .unwrap();
    };

    let ((_peer, requests), ()) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        requests,
        [
            Request::SendMessage {
                task: task_id(),
                text: "Plain".to_owned(),
                attachments: Vec::new(),
                without_unmapped: false,
            },
            Request::SendMessage {
                task: task_id(),
                text: "Anyway".to_owned(),
                attachments: Vec::new(),
                without_unmapped: true,
            },
        ]
    );
}

#[tokio::test]
async fn a_message_to_a_task_with_unmapped_folders_is_refused_with_its_kind() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let failure = Failure::new(
            FailureKind::UnmappedFolders,
            "Receipts isn't on this Machine",
        );
        peer.refuse(frame.id, failure).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.send_message(task_id(), "Hello", Vec::new()).await
    };

    let (_peer, sent) = within(async { tokio::join!(server, client) }).await;

    match sent {
        Err(ClientError::Daemon(failure)) => {
            assert_eq!(failure.kind, FailureKind::UnmappedFolders);
        }
        other => panic!("expected the daemon's refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn mapping_and_forgetting_a_folder_send_the_target_the_folder_and_the_path() {
    let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-0000000000bb".parse().unwrap();
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let mut requests = Vec::new();
        for _ in 0..2 {
            let frame = peer.request().await;
            requests.push(frame.request);
            peer.respond(frame.id, Response::Done).await;
        }
        (peer, requests)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client
            .map_folder(
                FolderTarget::Project { id: project },
                "/home/ada/Receipts",
                Some("/Users/ada/Receipts".into()),
            )
            .await
            .unwrap();
        client
            .map_folder(
                FolderTarget::Task { id: task_id() },
                "/home/ada/Scans",
                None,
            )
            .await
            .unwrap();
    };

    let ((_peer, requests), ()) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        requests,
        [
            Request::MapFolder {
                target: FolderTarget::Project { id: project },
                folder: "/home/ada/Receipts".into(),
                path: Some("/Users/ada/Receipts".into()),
            },
            Request::MapFolder {
                target: FolderTarget::Task { id: task_id() },
                folder: "/home/ada/Scans".into(),
                path: None,
            },
        ]
    );
}

#[tokio::test]
async fn a_message_the_daemon_holds_is_told_apart_from_one_it_sent() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let first = peer.request().await;
        peer.respond(first.id, Response::Held).await;
        let second = peer.request().await;
        peer.respond(second.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let held = client.send_message(task_id(), "Wait", Vec::new()).await;
        let sent = client
            .send_message_past_unmapped(task_id(), "Go", Vec::new(), true)
            .await;
        (held.unwrap(), sent.unwrap())
    };

    let (_peer, (held, sent)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(held, SendOutcome::Held);
    assert_eq!(sent, SendOutcome::Sent);
}
