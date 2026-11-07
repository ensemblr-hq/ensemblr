//! The chat tab's requests (phase 8, Builder C): each sends the request its
//! name says, and reads the answer the daemon gives it.

use std::path::PathBuf;

use super::{FakeDaemon, within, workspace_id};
use ensemblr_client::{
    AttachmentProblem, AttachmentSource, Client, ClientError, Failure, FileMatch, IndexState,
    SessionState, SessionSummary, TimelinePage,
};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, Token};
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_protocol::{ChatTabRequest, ChatTabResponse, Outcome, Request, Response};

const SESSION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";
const OTHER: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c2";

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
async fn a_refused_attachment_says_why() {
    let problem = AttachmentProblem::TooLarge {
        bytes: 60 << 20,
        cap: 50 << 20,
    };
    let refusal = Outcome::Err(Failure::Attachment {
        problem: problem.clone(),
    });

    let (_, refused) = exchange(refusal, async |client| {
        client.attach_path(workspace_id(), "big.bin").await
    })
    .await;

    assert!(
        matches!(&refused, Err(ClientError::Daemon(Failure::Attachment { problem: got })) if *got == problem),
        "{refused:?}"
    );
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

#[tokio::test]
async fn moving_a_tab_answers_its_summary_with_the_new_rank() {
    let other: SessionId = OTHER.parse().unwrap();
    let moved = SessionSummary {
        rank: "b".to_owned(),
        ..SessionSummary::new(
            session_id(),
            workspace_id(),
            HarnessId::Codex,
            None,
            SessionState::Idle,
        )
    };
    let answer = Outcome::Ok(Response::Session {
        summary: moved.clone(),
    });

    let (asked, summary) = exchange(answer, async |client| {
        client.move_session(session_id(), Some(other)).await
    })
    .await;

    let expected = Request::ChatTab(ChatTabRequest::MoveSession {
        session: session_id(),
        before: Some(other),
    });
    assert_eq!(asked, expected);
    assert_eq!(summary.unwrap(), moved);
}

#[tokio::test]
async fn a_page_after_a_point_asks_with_after_alone() {
    let page = TimelinePage {
        entries: Vec::new(),
        more: true,
        more_after: false,
    };
    let answer = Outcome::Ok(Response::Timeline { page: page.clone() });

    let (asked, read) = exchange(answer, async |client| {
        client
            .read_timeline_after(session_id(), TimelineSeq(41), 100)
            .await
    })
    .await;

    let expected = Request::ReadTimeline {
        session: session_id(),
        before: None,
        after: Some(TimelineSeq(41)),
        limit: 100,
    };
    assert_eq!(asked, expected);
    assert_eq!(read.unwrap(), page);
}
