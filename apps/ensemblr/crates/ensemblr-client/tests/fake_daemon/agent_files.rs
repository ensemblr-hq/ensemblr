//! Checkpoints and linked directories (phase 11, Builder C): each call
//! sends the `agent` request its name says, and reads the daemon's answer.

use std::path::PathBuf;

use super::{FakeDaemon, within, workspace_id};
use ensemblr_client::{
    AgentFailure, CheckpointInfo, CheckpointPreview, Client, ClientError, Failure, FileChange,
    FileStatus, Linked, Restored,
};
use ensemblr_core::SessionId;
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::links::LinkProblem;
use ensemblr_protocol::{AgentRequest, AgentResponse, Outcome, Request, Response};

const SESSION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";
const TURN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";
const BACKUP: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d2";

fn session() -> SessionId {
    SESSION.parse().unwrap()
}

fn turn() -> TurnId {
    TURN.parse().unwrap()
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

fn agent(response: AgentResponse) -> Outcome {
    Outcome::Ok(Response::Agent(response))
}

#[tokio::test]
async fn a_workspaces_checkpoints_are_listed_for_one_session() {
    let checkpoint = CheckpointInfo {
        turn: turn(),
        session: Some(session()),
        prompt: "Fix the build".to_owned(),
        at: 1_761_000_000_000,
        files: Some(3),
    };
    let answer = agent(AgentResponse::Checkpoints {
        checkpoints: vec![checkpoint.clone()],
    });

    let (asked, listed) = exchange(answer, async |client| {
        client
            .list_checkpoints(workspace_id(), Some(session()))
            .await
    })
    .await;

    assert_eq!(
        asked,
        Request::Agent(AgentRequest::ListCheckpoints {
            workspace: workspace_id(),
            session: Some(session()),
        })
    );
    assert_eq!(listed.unwrap(), vec![checkpoint]);
}

#[tokio::test]
async fn a_preview_names_the_files_and_the_commits_since() {
    let preview = CheckpointPreview {
        files: vec![FileChange {
            path: "src/lib.rs".to_owned(),
            status: FileStatus::Modified,
            lines: None,
        }],
        commits_since: 2,
    };
    let answer = agent(AgentResponse::Preview {
        preview: preview.clone(),
    });

    let (asked, previewed) = exchange(answer, async |client| {
        client.preview_checkpoint(workspace_id(), turn()).await
    })
    .await;

    assert_eq!(
        asked,
        Request::Agent(AgentRequest::PreviewCheckpoint {
            workspace: workspace_id(),
            turn: turn(),
        })
    );
    assert_eq!(previewed.unwrap(), preview);
}

#[tokio::test]
async fn a_restore_asks_for_the_branch_and_reads_the_backup() {
    let answer = agent(AgentResponse::Restored {
        backup: BACKUP.parse().unwrap(),
        files: 4,
        branched: None,
    });

    let (asked, restored) = exchange(answer, async |client| {
        client
            .restore_checkpoint(workspace_id(), turn(), true)
            .await
    })
    .await;

    assert_eq!(
        asked,
        Request::Agent(AgentRequest::RestoreCheckpoint {
            workspace: workspace_id(),
            turn: turn(),
            branch: true,
        })
    );
    assert_eq!(
        restored.unwrap(),
        Restored {
            backup: BACKUP.parse().unwrap(),
            files: 4,
            branched: None,
        }
    );
}

#[tokio::test]
async fn a_restore_while_turns_run_is_refused_with_how_many() {
    let refused = Outcome::Err(Failure::Agent(AgentFailure::TurnsRunning { running: 2 }));

    let (_, restored) = exchange(refused, async |client| {
        client
            .restore_checkpoint(workspace_id(), turn(), false)
            .await
    })
    .await;

    assert!(
        matches!(
            restored,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::TurnsRunning { running: 2 }
            )))
        ),
        "{restored:?}"
    );
}

#[tokio::test]
async fn linked_directories_are_set_whole_and_say_when_they_wait() {
    let dirs = vec![PathBuf::from("/home/me/code/sibling")];
    let answer = agent(AgentResponse::Linked {
        dirs: dirs.clone(),
        pending: true,
    });

    let (asked, linked) = exchange(answer, async |client| {
        client.set_linked_directories(session(), dirs.clone()).await
    })
    .await;

    assert_eq!(
        asked,
        Request::Agent(AgentRequest::SetLinkedDirectories {
            session: session(),
            dirs: dirs.clone(),
        })
    );
    assert_eq!(
        linked.unwrap(),
        Linked {
            dirs,
            pending: true
        }
    );
}

#[tokio::test]
async fn a_directory_that_cant_be_linked_says_why() {
    let path = PathBuf::from("relative/dir");
    let refused = Outcome::Err(Failure::Agent(AgentFailure::LinkedDirectoryInvalid {
        path: path.clone(),
        reason: LinkProblem::NotAbsolute,
    }));

    let (_, linked) = exchange(refused, async |client| {
        client.set_linked_directories(session(), vec![path]).await
    })
    .await;

    assert!(
        matches!(
            linked,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::LinkedDirectoryInvalid {
                    reason: LinkProblem::NotAbsolute,
                    ..
                }
            )))
        ),
        "{linked:?}"
    );
}

#[tokio::test]
async fn the_recently_linked_directories_are_read_newest_first() {
    let dirs = vec![PathBuf::from("/b"), PathBuf::from("/a")];
    let answer = agent(AgentResponse::Recents { dirs: dirs.clone() });

    let (asked, recents) = exchange(answer, async |client| client.linked_recents().await).await;

    assert_eq!(asked, Request::Agent(AgentRequest::ListLinkedRecents));
    assert_eq!(recents.unwrap(), dirs);
}
