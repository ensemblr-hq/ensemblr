//! Operations across two daemons.

use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::{Client, ClientError, WorkspacesEvent};
use ensemblr_protocol::frame::read_message;
use ensemblr_protocol::{ClientFrame, NewWorkspace, Request, Response, SourceRequest};

use super::{FakeDaemon, project_id, summary, within, workspace_id};

/// The Workspace a switch asks the other daemon for.
fn new_workspace() -> NewWorkspace {
    NewWorkspace {
        id: None,
        project: project_id(),
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    }
}

/// The answer of a daemon whose one Workspace is untouched.
fn untouched() -> Response {
    Response::WorkspacesSubscribed {
        projects: Vec::new(),
        workspaces: vec![summary("old")],
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }
}

#[tokio::test]
async fn a_switch_whose_delete_reply_is_lost_keeps_the_new_workspace() {
    let (first, second) = (FakeDaemon::bind(), FakeDaemon::bind());
    let old = async {
        let mut peer = first.accept().await;
        let frame = peer.request().await;
        peer.respond(frame.id, untouched()).await;
        while !matches!(
            peer.request().await.request,
            Request::DeleteUntouchedWorkspace { .. }
        ) {}
    };
    let new = async {
        let mut peer = second.accept().await;
        let frame = peer.request().await;
        let made = Response::Workspace {
            summary: summary("new"),
            notices: Vec::new(),
        };
        peer.respond(frame.id, made).await;
        read_message::<ClientFrame, _>(&mut peer.stream)
            .await
            .unwrap()
    };
    let client = Box::pin(async {
        let from = Client::connect(&first.socket, "test").await.unwrap();
        let to = Client::connect(&second.socket, "test").await.unwrap();
        across::recreate_on(&from, workspace_id(), &to, new_workspace()).await
    });

    let ((), after_create, lost) = within(async { tokio::join!(old, new, client) }).await;

    assert!(matches!(lost, Err(AcrossError::Client(_))), "{lost:?}");
    assert!(after_create.is_none(), "{after_create:?}");
}

/// A subscription the test holds says when the first daemon is gone, so the
/// second answers the create only once the delete can't be sent.
#[tokio::test]
async fn a_switch_whose_delete_was_never_sent_deletes_the_new_workspace() {
    let (first, second) = (FakeDaemon::bind(), FakeDaemon::bind());
    let (first_socket, second_socket) = (first.socket.clone(), second.socket.clone());
    let (gone, is_gone) = tokio::sync::oneshot::channel();
    let daemons = async move {
        let mut old = first.accept().await;
        let mut new = second.accept().await;
        for _ in 0..2 {
            let frame = old.request().await;
            old.respond(frame.id, untouched()).await;
        }
        let create = new.request().await;
        drop((old, first));
        is_gone.await.unwrap();
        let made = Response::Workspace {
            summary: summary("new"),
            notices: Vec::new(),
        };
        new.respond(create.id, made).await;
        let delete = new.request().await;
        new.respond(delete.id, Response::Done).await;
        delete.request
    };
    let client = Box::pin(async {
        let from = Client::connect(&first_socket, "test").await.unwrap();
        let to = Client::connect(&second_socket, "test").await.unwrap();
        let mut held = from.subscribe_workspaces().await.unwrap();
        let ended = async {
            let ended = held.next().await;
            gone.send(()).unwrap();
            ended
        };
        tokio::join!(
            across::recreate_on(&from, workspace_id(), &to, new_workspace()),
            ended
        )
    });

    let (asked, (failed, ended)) = within(async { tokio::join!(daemons, client) }).await;

    assert!(
        matches!(ended, Ok(WorkspacesEvent::Disconnected)),
        "{ended:?}"
    );
    assert!(
        matches!(
            failed,
            Err(AcrossError::Client(ClientError::Unreachable { .. }))
        ),
        "{failed:?}"
    );
    assert!(
        matches!(asked, Request::DeleteUntouchedWorkspace { .. }),
        "{asked:?}"
    );
}
