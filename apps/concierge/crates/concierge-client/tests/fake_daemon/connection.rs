//! The connection itself: updates racing the subscribe response, responses
//! matched to requests, history paging, and a subscription that drops or
//! falls behind.

use super::{FakeDaemon, entry, task_id, task_info, task_state, text, within};
use concierge_client::{Client, ClientError, HistoryCursor, HistoryPage, TaskEvent};
use concierge_protocol::{Request, Response};

#[tokio::test]
async fn updates_that_arrive_before_the_subscribe_response_are_delivered() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::SubscribeTask {
                task: task_id(),
                showing: None
            }
        );
        peer.update(frame.id, text("early")).await;
        peer.respond(
            frame.id,
            Response::TaskSubscribed {
                state: Box::new(task_state("t")),
            },
        )
        .await;
        peer.update(frame.id, text("late")).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_task(task_id()).await.unwrap();
        let first = subscription.next().await.unwrap();
        let second = subscription.next().await.unwrap();
        (first, second)
    };

    let (_peer, (first, second)) = Box::pin(within(async { tokio::join!(server, client) })).await;

    assert_eq!(first, TaskEvent::Update(text("early")));
    assert_eq!(second, TaskEvent::Update(text("late")));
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
            let Request::ListTasks { archived } = frame.request else {
                panic!("expected a task list request, got {:?}", frame.request);
            };
            let title = if archived { "archived" } else { "current" };
            peer.respond(
                frame.id,
                Response::Tasks {
                    tasks: vec![task_info(title)],
                },
            )
            .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        tokio::join!(client.list_tasks(false), client.list_tasks(true))
    };

    let (_peer, (current, archived)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(current.unwrap()[0].title.as_deref(), Some("current"));
    assert_eq!(archived.unwrap()[0].title.as_deref(), Some("archived"));
}

#[tokio::test]
async fn history_until_reads_every_page_and_keeps_the_entries_up_to_last_oldest_first() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        for _ in 0..2 {
            let frame = peer.request().await;
            let Request::History { before, .. } = frame.request else {
                panic!("expected a history request, got {:?}", frame.request);
            };
            let page = match before {
                None => HistoryPage {
                    entries: vec![entry(5), entry(4), entry(3)],
                    older: Some(HistoryCursor::new("page 2".to_owned())),
                },
                Some(cursor) => {
                    assert_eq!(cursor.as_str(), "page 2");
                    HistoryPage {
                        entries: vec![entry(2), entry(1)],
                        older: None,
                    }
                }
            };
            peer.respond(frame.id, Response::History { page }).await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.history_until(task_id(), Some(entry(4).id)).await
    };

    let (_peer, history) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(history.unwrap(), [entry(1), entry(2), entry(3), entry(4)]);
}

#[tokio::test]
async fn history_until_an_entry_that_isnt_there_is_an_error() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let page = HistoryPage {
            entries: vec![entry(2), entry(1)],
            older: None,
        };
        peer.respond(frame.id, Response::History { page }).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.history_until(task_id(), Some(entry(9).id)).await
    };

    let (_peer, history) = within(async { tokio::join!(server, client) }).await;

    assert!(
        matches!(history, Err(ClientError::Unexpected)),
        "{history:?}"
    );
}
