//! The connection itself: updates racing the subscribe response, responses
//! matched to requests, history paging, and a subscription that drops or
//! falls behind.

use super::{FakeDaemon, UPDATE_BUFFER, entry, task_id, task_info, task_state, text, within};
use concierge_client::{Client, ClientError, HistoryCursor, HistoryPage, TaskEvent};
use concierge_protocol::{Request, Response};

#[tokio::test]
async fn updates_that_arrive_before_the_subscribe_response_are_delivered() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::SubscribeTask { task: task_id() });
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

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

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

#[tokio::test]
async fn a_dropped_connection_is_reported_and_then_the_subscription_comes_back() {
    let daemon = FakeDaemon::bind();
    let server = async {
        for title in ["before", "after"] {
            let mut peer = daemon.accept().await;
            let frame = peer.request().await;
            assert_eq!(frame.request, Request::SubscribeTask { task: task_id() });
            peer.respond(
                frame.id,
                Response::TaskSubscribed {
                    state: Box::new(task_state(title)),
                },
            )
            .await;
            if title == "after" {
                return peer;
            }
            // Dropping the peer hangs up on the client.
        }
        unreachable!("the loop returns on its last round");
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_task(task_id()).await.unwrap();
        let first = subscription.next().await.unwrap();
        let second = subscription.next().await.unwrap();
        (first, second)
    };

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first, TaskEvent::Disconnected);
    assert_eq!(second, TaskEvent::Resubscribed(task_state("after")));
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
            Response::TaskSubscribed {
                state: Box::new(task_state("t")),
            },
        )
        .await;
        frame.id
    };
    let (id, subscription) =
        within(async { tokio::join!(opening, client.subscribe_task(task_id())) }).await;
    let mut subscription = subscription.unwrap();

    // One more update than the client holds, and nobody reading them.
    for number in 0..=UPDATE_BUFFER {
        peer.update(id, text(&number.to_string())).await;
    }
    let unsubscribe = within(peer.request()).await;

    assert_eq!(
        unsubscribe.request,
        Request::Unsubscribe { subscription: id }
    );
    for number in 0..UPDATE_BUFFER {
        let event = within(subscription.next()).await.unwrap();
        assert_eq!(event, TaskEvent::Update(text(&number.to_string())));
    }
    assert_eq!(
        within(subscription.next()).await.unwrap(),
        TaskEvent::Disconnected
    );
    let reopening = async {
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::SubscribeTask { task: task_id() });
        peer.respond(
            frame.id,
            Response::TaskSubscribed {
                state: Box::new(task_state("again")),
            },
        )
        .await;
    };
    let ((), event) = within(async { tokio::join!(reopening, subscription.next()) }).await;
    assert_eq!(event.unwrap(), TaskEvent::Resubscribed(task_state("again")));
}
