use super::{exchange, FakeDaemon, within, workspace_id};
use ensemblr_client::{AgentFailure, Client, ClientError, Failure, Restored};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_protocol::{AgentRequest, AgentResponse, Outcome, Request, Response};

const TURN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";
const BACKUP: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d2";

fn turn() -> TurnId {
    TURN.parse().unwrap()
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
