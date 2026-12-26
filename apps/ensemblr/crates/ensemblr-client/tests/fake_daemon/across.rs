//! Operations across two daemons.

use ensemblr_client::Client;
use ensemblr_client::across::{self, AcrossError};
use ensemblr_protocol::frame::read_message;
use ensemblr_protocol::{ClientFrame, NewWorkspace, Request, Response, SourceRequest};

use super::{FakeDaemon, project_id, summary, within, workspace_id};

#[tokio::test]
async fn a_switch_whose_delete_reply_is_lost_keeps_the_new_workspace() {
    let (first, second) = (FakeDaemon::bind(), FakeDaemon::bind());
    let old = async {
        let mut peer = first.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::WorkspacesSubscribed {
                projects: Vec::new(),
                workspaces: vec![summary("old")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            },
        )
        .await;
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
        let new = NewWorkspace {
            id: None,
            project: project_id(),
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        };
        across::recreate_on(&from, workspace_id(), &to, new).await
    });

    let ((), after_create, lost) = within(async { tokio::join!(old, new, client) }).await;

    assert!(matches!(lost, Err(AcrossError::Client(_))), "{lost:?}");
    assert!(after_create.is_none(), "{after_create:?}");
}
