//! The chat tab's requests (phase 8, Builder C): each sends the request its
//! name says, and reads the answer the daemon gives it.

use std::path::PathBuf;

use super::{FakeDaemon, within, workspace_id};
use ensemblr_client::{AttachmentSource, Client, ClientError, FileMatch, IndexState};
use ensemblr_core::SessionId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, Token};
use ensemblr_protocol::{ChatTabRequest, ChatTabResponse, Outcome, Request, Response};

const SESSION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

fn session_id() -> SessionId {
    SESSION.parse().unwrap()
}

fn file(path: &str) -> Attachment {
    Attachment {
        kind: AttachmentKind::File,
        name: "lib.rs".to_owned(),
        path: PathBuf::from(path),
        bytes: 12,
        preview: None,
    }
}

/// Runs `call` against a daemon that answers its one request with
/// `outcome`: what the client asked, and what `call` made of the answer.
async fn exchange<T>(outcome: Outcome, call: impl AsyncFnOnce(&Client) -> T) -> (Request, T) {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        match outcome {
            Outcome::Ok(response) => peer.respond(frame.id, response).await,
            Outcome::Err(failure) => peer.refuse(frame.id, failure).await,
        }
        frame.request
    };
    let client = Box::pin(async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        call(&client).await
    });
    within(async { tokio::join!(server, client) }).await
}

fn chat_tab(response: ChatTabResponse) -> Outcome {
    Outcome::Ok(Response::ChatTab(response))
}

#[tokio::test]
async fn a_message_goes_whole_with_how_to_send_it() {
    let message = Message {
        text: "see lib.rs".to_owned(),
        tokens: vec![Token {
            range: 4..10,
            attachment: file("src/lib.rs"),
        }],
        tray: Vec::new(),
    };
    let answer = Outcome::Ok(Response::Sent {
        disposition: Disposition::Steer,
    });

    let (asked, sent) = exchange(answer, async |client| {
        client
            .send(session_id(), message.clone(), SendHow::Queue)
            .await
    })
    .await;

    let expected = Request::SendMessage {
        prompt_id: None,
        session: session_id(),
        message,
        how: SendHow::Queue,
    };
    assert_eq!(asked, expected);
    assert_eq!(sent.unwrap(), Disposition::Steer);
}

#[tokio::test]
async fn a_workspace_path_and_a_dropped_file_are_attached() {
    let dropped = AttachmentSource::External {
        path: PathBuf::from("/tmp/drop/lib.rs"),
        remove_after: true,
    };
    let stored = file(".context/attachments/ab/lib.rs");

    let (path_asked, referenced) = exchange(
        chat_tab(ChatTabResponse::Attached {
            attachment: file("src/lib.rs"),
        }),
        async |client| client.attach_path(workspace_id(), "src/lib.rs").await,
    )
    .await;
    let (drop_asked, copied) = exchange(
        chat_tab(ChatTabResponse::Attached {
            attachment: stored.clone(),
        }),
        async |client| {
            client
                .store_attachment(workspace_id(), dropped.clone())
                .await
        },
    )
    .await;

    let store = |source| {
        Request::ChatTab(ChatTabRequest::StoreAttachment {
            workspace: workspace_id(),
            source,
        })
    };
    let in_worktree = AttachmentSource::Workspace {
        path: PathBuf::from("src/lib.rs"),
    };
    assert_eq!(path_asked, store(in_worktree));
    assert_eq!(drop_asked, store(dropped));
    assert_eq!(referenced.unwrap(), file("src/lib.rs"));
    assert_eq!(copied.unwrap(), stored);
}

#[tokio::test]
async fn a_file_search_reads_its_matches_and_the_index_state() {
    let found = FileMatch {
        path: PathBuf::from("src/lib.rs"),
        dir: false,
        positions: vec![4, 5],
    };
    let answer = chat_tab(ChatTabResponse::FileMatches {
        matches: vec![found.clone()],
        state: IndexState::Building,
    });

    let (asked, matches) = exchange(answer, async |client| {
        client.search_files(workspace_id(), "lib", 20).await
    })
    .await;
    let (_, unexpected) = exchange(
        Outcome::Ok(Response::Closed { dropped: 0 }),
        async |client| client.search_files(workspace_id(), "", 5).await,
    )
    .await;

    let expected = Request::ChatTab(ChatTabRequest::SearchFiles {
        workspace: workspace_id(),
        query: "lib".to_owned(),
        limit: 20,
    });
    assert_eq!(asked, expected);
    let matches = matches.unwrap();
    assert_eq!(
        (matches.matches, matches.state),
        (vec![found], IndexState::Building)
    );
    assert!(
        matches!(unexpected, Err(ClientError::Unexpected)),
        "{unexpected:?}"
    );
}
