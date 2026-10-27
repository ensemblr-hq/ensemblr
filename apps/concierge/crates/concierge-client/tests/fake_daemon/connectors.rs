//! Picking the Bridge Task, which receives the messages Ensemblr's agents
//! send Concierge (ADR 0124).

use super::{FakeDaemon, task_id, within};
use concierge_client::{Client, ClientError};
use concierge_protocol::{Failure, FailureKind, Request, Response};

#[tokio::test]
async fn the_bridge_task_reaches_the_daemon_and_a_refusal_comes_back() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let set = peer.request().await;
        assert_eq!(
            set.request,
            Request::SetEnsemblrTask {
                task: Some(task_id()),
            }
        );
        peer.respond(set.id, Response::Done).await;
        let cleared = peer.request().await;
        assert_eq!(cleared.request, Request::SetEnsemblrTask { task: None });
        peer.respond(cleared.id, Response::Done).await;
        let archived = peer.request().await;
        peer.refuse(
            archived.id,
            Failure {
                kind: FailureKind::Archived,
                message: "that Task is archived".to_owned(),
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.set_ensemblr_task(Some(task_id())).await.unwrap();
        client.set_ensemblr_task(None).await.unwrap();
        client.set_ensemblr_task(Some(task_id())).await
    };

    let (_peer, refused) = within(async { tokio::join!(server, client) }).await;

    assert!(matches!(
        refused,
        Err(ClientError::Daemon(Failure {
            kind: FailureKind::Archived,
            ..
        }))
    ));
}
