//! Picking the Bridge Task, which receives the messages Ensemblr's agents
//! send Concierge (ADR 0124), and linking Ensemblr Projects.

use super::{FakeDaemon, task_id, within};
use concierge_client::{Client, ClientError};
use concierge_core::ProjectId;
use concierge_protocol::{
    EnsemblrLinkOwner, EnsemblrLinks, EnsemblrProjectInfo, Failure, FailureKind, Request, Response,
};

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
                sign_in: None,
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
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn website() -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
        id: "4f1c2b7e".to_owned(),
        name: "Website".to_owned(),
    }
}

#[tokio::test]
async fn linked_ensemblr_projects_are_set_and_ensemblrs_are_listed() {
    let project: ProjectId = "00000000-0000-0000-0000-000000000003".parse().unwrap();
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        for owner in [
            EnsemblrLinkOwner::Project { id: project },
            EnsemblrLinkOwner::Task { id: task_id() },
        ] {
            let set = peer.request().await;
            assert_eq!(
                set.request,
                Request::SetEnsemblrProjects(EnsemblrLinks {
                    owner,
                    projects: vec![website()],
                })
            );
            peer.respond(set.id, Response::Done).await;
        }
        let list = peer.request().await;
        assert_eq!(list.request, Request::ListEnsemblrProjects);
        peer.respond(
            list.id,
            Response::EnsemblrProjects {
                projects: vec![website()],
            },
        )
        .await;
        let refused = peer.request().await;
        peer.refuse(
            refused.id,
            Failure::new(FailureKind::EnsemblrUnavailable, "Ensemblr isn't running."),
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client
            .set_project_ensemblr_projects(project, vec![website()])
            .await
            .unwrap();
        client
            .set_task_ensemblr_projects(task_id(), vec![website()])
            .await
            .unwrap();
        let listed = client.ensemblr_projects().await.unwrap();
        (listed, client.ensemblr_projects().await)
    };

    let (_peer, (listed, refused)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(listed, [website()]);
    assert!(matches!(
        refused,
        Err(ClientError::Daemon(Failure {
            kind: FailureKind::EnsemblrUnavailable,
            ..
        }))
    ));
}
