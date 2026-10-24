//! The connection itself: updates racing the subscribe response, responses
//! matched to requests, refusals, and a subscription that drops, falls
//! behind or loses its Workspace.

use super::{
    FakeDaemon, UPDATE_BUFFER, changed, detail, project, project_id, summary, within, workspace_id,
};
use ensemblr_client::{Client, ClientError, Failure, WorkspaceEvent, WorkspacesEvent};
use ensemblr_protocol::{Request, Response, Update};

#[tokio::test]
async fn updates_that_arrive_before_the_subscribe_response_are_delivered() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::SubscribeWorkspaces);
        peer.update(frame.id, changed("early")).await;
        peer.respond(
            frame.id,
            Response::WorkspacesSubscribed {
                projects: vec![project("p")],
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            },
        )
        .await;
        peer.update(frame.id, changed("late")).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_workspaces().await.unwrap();
        assert_eq!(subscription.projects(), [project("p")]);
        let first = subscription.next().await.unwrap();
        let second = subscription.next().await.unwrap();
        (first, second)
    };

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first, WorkspacesEvent::WorkspaceChanged(summary("early")));
    assert_eq!(second, WorkspacesEvent::WorkspaceChanged(summary("late")));
}

#[tokio::test]
async fn each_response_goes_to_the_request_it_answers() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let first = peer.request().await;
        let second = peer.request().await;
        // Answer in the other order, each with a list that names the
        // request it answers.
        for frame in [second, first] {
            let Request::ListWorkspaces { archived, .. } = frame.request else {
                panic!("expected a workspace list request, got {:?}", frame.request);
            };
            let name = if archived { "archived" } else { "live" };
            peer.respond(
                frame.id,
                Response::Workspaces {
                    workspaces: vec![summary(name)],
                },
            )
            .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        tokio::join!(
            client.list_workspaces(Some(project_id()), false),
            client.list_workspaces(None, true)
        )
    };

    let (_peer, (live, archived)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(live.unwrap()[0].name.as_str(), "live");
    assert_eq!(archived.unwrap()[0].name.as_str(), "archived");
}

#[tokio::test]
async fn a_refusal_comes_back_as_the_daemons_code() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::ArchiveWorkspace {
                workspace: workspace_id()
            }
        );
        peer.refuse(frame.id, Failure::AlreadyArchived).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.archive_workspace(workspace_id()).await
    };

    let (_peer, archived) = within(async { tokio::join!(server, client) }).await;

    let error = archived.unwrap_err();
    assert!(
        matches!(error, ClientError::Daemon(Failure::AlreadyArchived)),
        "{error:?}"
    );
    assert!(!error.is_transient());
}

#[tokio::test]
async fn an_answer_that_doesnt_fit_the_request_is_unexpected() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.list_projects().await
    };

    let (_peer, projects) = within(async { tokio::join!(server, client) }).await;

    assert!(
        matches!(projects, Err(ClientError::Unexpected)),
        "{projects:?}"
    );
}

#[tokio::test]
async fn a_dropped_connection_is_reported_and_then_the_subscription_comes_back() {
    let daemon = FakeDaemon::bind();
    let server = async {
        for name in ["before", "after"] {
            let mut peer = daemon.accept().await;
            let frame = peer.request().await;
            assert_eq!(
                frame.request,
                Request::SubscribeWorkspace {
                    workspace: workspace_id()
                }
            );
            peer.respond(
                frame.id,
                Response::WorkspaceSubscribed {
                    detail: detail(name),
                },
            )
            .await;
            if name == "after" {
                return peer;
            }
            // Dropping the peer hangs up on the client.
        }
        unreachable!("the loop returns on its last round");
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_workspace(workspace_id()).await.unwrap();
        let first = subscription.next().await.unwrap();
        let second = subscription.next().await.unwrap();
        (first, second, subscription.detail().clone())
    };

    let (_peer, (first, second, kept)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first, WorkspaceEvent::Disconnected);
    assert_eq!(second, WorkspaceEvent::Resubscribed(detail("after")));
    assert_eq!(kept, *detail("after"));
}

#[tokio::test]
async fn a_detail_subscription_ends_when_its_workspace_is_deleted() {
    let daemon = FakeDaemon::bind();
    let client = Client::connect(&daemon.socket, "test");
    let (mut peer, client) = within(async { tokio::join!(daemon.accept(), client) }).await;
    let client = client.unwrap();
    let opening = async {
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::WorkspaceSubscribed {
                detail: detail("bach"),
            },
        )
        .await;
        peer.update(
            frame.id,
            Update::Detail {
                detail: detail("brahms"),
            },
        )
        .await;
        peer.update(
            frame.id,
            Update::WorkspaceRemoved {
                workspace: workspace_id(),
            },
        )
        .await;
    };
    let ((), subscription) =
        within(async { tokio::join!(opening, client.subscribe_workspace(workspace_id())) }).await;
    let mut subscription = subscription.unwrap();

    assert_eq!(
        within(subscription.next()).await.unwrap(),
        WorkspaceEvent::Changed(detail("brahms"))
    );
    assert_eq!(
        within(subscription.next()).await.unwrap(),
        WorkspaceEvent::Removed
    );
    // Ending it, the client tells the daemon, which no longer knows it.
    let unsubscribe = within(peer.request()).await;
    assert!(
        matches!(unsubscribe.request, Request::Unsubscribe { .. }),
        "{unsubscribe:?}"
    );
}

#[tokio::test]
async fn a_subscription_that_falls_too_far_behind_is_dropped_and_resubscribed() {
    let daemon = FakeDaemon::bind();
    let client = Client::connect(&daemon.socket, "test");
    let (mut peer, client) = within(async { tokio::join!(daemon.accept(), client) }).await;
    let client = client.unwrap();
    let opening = async {
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::WorkspacesSubscribed {
                projects: Vec::new(),
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            },
        )
        .await;
        frame.id
    };
    let (id, subscription) =
        within(async { tokio::join!(opening, client.subscribe_workspaces()) }).await;
    let mut subscription = subscription.unwrap();

    // One more update than the client holds, and nobody reading them.
    for number in 0..=UPDATE_BUFFER {
        peer.update(id, changed(&format!("w{number}"))).await;
    }
    let unsubscribe = within(peer.request()).await;

    assert_eq!(
        unsubscribe.request,
        Request::Unsubscribe { subscription: id }
    );
    for number in 0..UPDATE_BUFFER {
        let event = within(subscription.next()).await.unwrap();
        assert_eq!(
            event,
            WorkspacesEvent::WorkspaceChanged(summary(&format!("w{number}")))
        );
    }
    assert_eq!(
        within(subscription.next()).await.unwrap(),
        WorkspacesEvent::Disconnected
    );
    let reopening = async {
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::SubscribeWorkspaces);
        peer.respond(
            frame.id,
            Response::WorkspacesSubscribed {
                projects: vec![project("again")],
                workspaces: vec![summary("again")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            },
        )
        .await;
    };
    let ((), event) = within(async { tokio::join!(reopening, subscription.next()) }).await;
    assert_eq!(
        event.unwrap(),
        WorkspacesEvent::Resubscribed {
            projects: vec![project("again")],
            workspaces: vec![summary("again")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }
    );
}

#[tokio::test]
async fn stop_waits_until_the_daemon_has_closed_the_connection() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::Stop);
        peer.respond(frame.id, Response::Done).await;
        // Hanging up is what `stop` waits for.
        drop(peer);
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.stop().await
    };

    let ((), stopped) = within(async { tokio::join!(server, client) }).await;

    stopped.unwrap();
}
