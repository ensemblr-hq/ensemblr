use super::{FakeDaemon, within, workspace_id};
use ensemblr_client::{AgentFailure, Client, ClientError, Failure, Restored};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_protocol::{AgentRequest, AgentResponse, Outcome, Request, Response};

const TURN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";
const BACKUP: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d2";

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
