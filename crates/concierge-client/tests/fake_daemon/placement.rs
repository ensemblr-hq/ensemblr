//! Picking a new Task's Account, moving a thing to another Account and
//! asking what a message takes from one (ADR 0097).

use super::{FakeDaemon, task_id, task_info, within};
use concierge_client::{AccountThing, Client, NewTask, ReachPlace, ReachWarning};
use concierge_core::{AccountChoice, AccountId};
use concierge_protocol::{AccountMove, Request, Response};

const ACCOUNT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

fn account() -> AccountChoice {
    AccountChoice::Account(ACCOUNT.parse::<AccountId>().unwrap())
}

#[tokio::test]
async fn the_account_requests_reach_the_daemon_as_asked() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let created = peer.request().await;
        let Request::CreateTask(new) = created.request else {
            panic!("expected a new Task, got {:?}", created.request);
        };
        assert_eq!(new.account, Some(AccountChoice::ThisMachineOnly));
        peer.respond(
            created.id,
            Response::Task {
                task: Box::new(task_info("new")),
            },
        )
        .await;
        let picked = peer.request().await;
        assert_eq!(
            picked.request,
            Request::SetAccount {
                task: task_id(),
                account: account(),
            }
        );
        peer.respond(picked.id, Response::Done).await;
        let moved = peer.request().await;
        assert_eq!(
            moved.request,
            Request::MoveToAccount(AccountMove {
                thing: AccountThing::Task { id: task_id() },
                account: AccountChoice::ThisMachineOnly,
            })
        );
        peer.respond(moved.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client
            .create_task_from(NewTask {
                account: Some(AccountChoice::ThisMachineOnly),
                ..NewTask::default()
            })
            .await
            .unwrap();
        client.set_account(task_id(), account()).await.unwrap();
        client
            .move_to_account(
                AccountThing::Task { id: task_id() },
                AccountChoice::ThisMachineOnly,
            )
            .await
    };

    let (_peer, moved) = within(async { tokio::join!(server, client) }).await;

    moved.unwrap();
}

#[tokio::test]
async fn reach_answers_a_warning_or_none_for_each_path() {
    let daemon = FakeDaemon::bind();
    let warning = ReachWarning {
        from: account(),
        place: ReachPlace::Scratch,
        server: "https://work.example.com".to_owned(),
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let Request::AccountReach { task, paths } = frame.request else {
            panic!("expected a question about reach, got {:?}", frame.request);
        };
        assert_eq!((task, paths.len()), (task_id(), 2));
        peer.respond(
            frame.id,
            Response::AccountReach {
                warnings: vec![None, Some(warning.clone())],
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client
            .account_reach(task_id(), vec!["/a.md".into(), "/b.md".into()])
            .await
    };

    let (_peer, warnings) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(warnings.unwrap(), vec![None, Some(warning)]);
}
