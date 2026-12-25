//! Subscription ordering, cancellation and reconnection regressions.
use crate::frame::{read_message, write_message};
use crate::{CallError, Connection, Incoming, Live, Protocol, Step};
use std::cell::Cell;
use std::future::{pending, poll_fn};
use std::task::Poll;
use std::time::Duration;
use tokio::io::{DuplexStream, ReadHalf, WriteHalf, duplex, split};

/// A tiny wire with distinguishable responses, deltas and retirement.
enum Wire {}
impl Protocol for Wire {
    type Request = String;
    type Response = String;
    type Update = String;
    type Failure = String;
    type ClientFrame = (u64, String);
    type ServerFrame = (u64, String);
    /// Frames `request` under `id`.
    fn frame(id: u64, request: String) -> Self::ClientFrame {
        (id, request)
    }
    /// Ends `subscription` on the peer.
    fn unsubscribe(subscription: u64) -> String {
        format!("end {subscription}")
    }
    /// Routes a scripted `frame` by its tag.
    fn incoming((id, text): Self::ServerFrame) -> Incoming<Self> {
        match text.as_str() {
            "end" => Incoming::Ended {
                subscription: id,
                failure: text,
            },
            "open" => Incoming::Response {
                id,
                outcome: Ok(text),
            },
            _ => Incoming::Update {
                subscription: id,
                update: text,
            },
        }
    }
    /// Reports an unencodable request.
    fn unsendable() -> String {
        "bad".into()
    }
}

type Peer = (ReadHalf<DuplexStream>, WriteHalf<DuplexStream>);
/// Creates a client connection and its peer for a scripted exchange.
fn pair() -> (Connection<Wire>, Peer) {
    let (a, b) = duplex(65536);
    let (reader, writer) = split(a);
    (Connection::start(reader, writer), split(b))
}
/// Opens on `connection`, delivering `early` before the answer through `peer`.
async fn open(connection: &Connection<Wire>, peer: &mut Peer, early: &[&str]) -> Live<Wire> {
    let subscription = connection.subscribe("subscribe".into());
    tokio::pin!(subscription);
    let id = tokio::select! {
        result = &mut subscription => panic!("early answer {result:?}"),
        request = async {
            loop {
                let request = read_message::<(u64, String), _>(&mut peer.0).await.unwrap().unwrap();
                if request.1 == "subscribe" { break request.0; }
            }
        } => request,
    };
    for value in early {
        write_message(&mut peer.1, &(id, value)).await.unwrap();
    }
    write_message(&mut peer.1, &(id, "open")).await.unwrap();
    subscription.await.unwrap().0
}
/// Declines every permanent scripted error.
fn transient(error: &str) -> bool {
    error == "retry"
}
/// An opener that proves reads and gap reporting do not dial eagerly.
async fn no_open() -> Result<(Live<Wire>, String), &'static str> {
    panic!("unexpected dial")
}

#[tokio::test]
async fn one_gap_then_fresh_state() {
    let (connection, mut peer) = pair();
    let mut live = open(&connection, &mut peer, &["one", "two"]).await;
    drop(peer);
    let mut state = "old".to_owned();
    assert_eq!(
        live.follow(&mut state, no_open, |e| transient(e))
            .await
            .unwrap(),
        Step::Update("one".into())
    );
    assert_eq!(
        live.next(no_open, |e| transient(e)).await.unwrap(),
        Step::Update("two".into())
    );
    assert_eq!(
        live.next(no_open, |e| transient(e)).await.unwrap(),
        Step::Disconnected
    );
    assert!(!live.connected());
    let (fresh_connection, mut peer) = pair();
    let replacement = Cell::new(Some(open(&fresh_connection, &mut peer, &["delta"]).await));
    let step = live
        .follow(
            &mut state,
            || std::future::ready(Ok::<_, &str>((replacement.take().unwrap(), "new".into()))),
            |e| transient(e),
        )
        .await
        .unwrap();
    assert_eq!(step, Step::Resubscribed("new".into()));
    assert_eq!(state, "new");
    assert!(live.connected());
    assert_eq!(
        live.next(no_open, |e| transient(e)).await.unwrap(),
        Step::Update("delta".into())
    );
    drop(peer);
    assert_eq!(
        live.next(no_open, |e| transient(e)).await.unwrap(),
        Step::Disconnected
    );
}

#[tokio::test(start_paused = true)]
async fn only_transient_opens_wait() {
    let (connection, mut peer) = pair();
    let mut live = open(&connection, &mut peer, &[]).await;
    live.end();
    let replacement = Cell::new(Some(open(&connection, &mut peer, &[]).await));
    let attempts = Cell::new(0);
    let started = tokio::time::Instant::now();
    let result = live
        .next(
            || {
                let count = attempts.get();
                attempts.set(count + 1);
                std::future::ready(if count < 8 {
                    Err("retry")
                } else {
                    Ok((replacement.take().unwrap(), 7))
                })
            },
            |e| transient(e),
        )
        .await;
    assert_eq!(result, Ok(Step::Resubscribed(7)));
    assert_eq!(attempts.get(), 9);
    assert_eq!(started.elapsed(), Duration::from_millis(9100));
    live.end();
    let now = tokio::time::Instant::now();
    assert_eq!(
        live.next(
            || std::future::ready(Err::<(Live<Wire>, ()), _>("permanent")),
            |e| transient(e)
        )
        .await,
        Err("permanent")
    );
    assert_eq!(now.elapsed(), Duration::ZERO);
    let replacement = Cell::new(Some(open(&connection, &mut peer, &[]).await));
    let now = tokio::time::Instant::now();
    assert_eq!(
        live.next(
            || std::future::ready(Ok::<_, &str>((replacement.take().unwrap(), 1))),
            |e| transient(e)
        )
        .await,
        Ok(Step::Resubscribed(1))
    );
    assert_eq!(now.elapsed(), Duration::ZERO);
}

#[tokio::test]
async fn cancelled_open_leaves_no_watcher() {
    let (connection, mut peer) = pair();
    {
        let opening = connection.subscribe("subscribe".into());
        tokio::pin!(opening);
        tokio::select! {
            result = &mut opening => panic!("unexpected {result:?}"),
            request = read_message::<(u64, String), _>(&mut peer.0) => assert_eq!(request.unwrap().unwrap().0, 1),
        }
    }
    assert_eq!(
        read_message::<(u64, String), _>(&mut peer.0)
            .await
            .unwrap()
            .unwrap()
            .1,
        "end 1"
    );
    write_message(&mut peer.1, &(1, "open")).await.unwrap();
    let mut live = open(&connection, &mut peer, &[]).await;
    {
        let read = live.next(no_open, |e| transient(e));
        tokio::pin!(read);
        poll_fn(|cx| {
            assert!(read.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
    }
    live.end();
    assert_eq!(
        read_message::<(u64, String), _>(&mut peer.0)
            .await
            .unwrap()
            .unwrap()
            .1,
        "end 3"
    );
    let mut state = "old".to_owned();
    {
        let reopening = live.follow(
            &mut state,
            || pending::<Result<(Live<Wire>, String), &str>>(),
            |e| transient(e),
        );
        tokio::pin!(reopening);
        poll_fn(|cx| {
            assert!(reopening.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
    }
    assert_eq!(state, "old");
    assert!(!live.connected());
}

#[tokio::test]
async fn overflow_and_retirement_reopen_only_the_lost_route() {
    for retire in [false, true] {
        let (connection, mut peer) = pair();
        let mut live = open(&connection, &mut peer, &[]).await;
        let mut other = open(&connection, &mut peer, &[]).await;
        if retire {
            write_message(&mut peer.1, &(1, "prefix")).await.unwrap();
            write_message(&mut peer.1, &(1, "end")).await.unwrap();
        } else {
            for _ in 0..1025 {
                write_message(&mut peer.1, &(1, "delta")).await.unwrap();
            }
        }
        write_message(&mut peer.1, &(2, "barrier")).await.unwrap();
        assert_eq!(
            other.next(no_open, |e| transient(e)).await.unwrap(),
            Step::Update("barrier".into())
        );
        let count = if retire { 1 } else { 1024 };
        for _ in 0..count {
            assert!(matches!(
                live.next(no_open, |e| transient(e)).await.unwrap(),
                Step::Update(_)
            ));
        }
        assert_eq!(
            live.next(no_open, |e| transient(e)).await.unwrap(),
            Step::Disconnected
        );
        if !retire {
            assert_eq!(
                read_message::<(u64, String), _>(&mut peer.0)
                    .await
                    .unwrap()
                    .unwrap()
                    .1,
                "end 1"
            );
        }
        other.end();
        assert_eq!(
            read_message::<(u64, String), _>(&mut peer.0)
                .await
                .unwrap()
                .unwrap()
                .1,
            "end 2"
        );
    }
}

#[tokio::test]
async fn termination_before_answer_is_a_refusal() {
    let (connection, mut peer) = pair();
    let opening = connection.subscribe("subscribe".into());
    tokio::pin!(opening);
    let id = tokio::select! {
        result = &mut opening => panic!("unexpected {result:?}"),
        request = read_message::<(u64, String), _>(&mut peer.0) => request.unwrap().unwrap().0,
    };
    write_message(&mut peer.1, &(id, "end")).await.unwrap();
    assert!(matches!(opening.await, Err(CallError::Daemon(_))));
    let mut other = open(&connection, &mut peer, &[]).await;
    other.end();
    assert_eq!(
        read_message::<(u64, String), _>(&mut peer.0)
            .await
            .unwrap()
            .unwrap()
            .1,
        "end 2"
    );
}

#[tokio::test(start_paused = true)]
async fn cancelled_backoff_keeps_the_snapshot_and_retries_immediately() {
    let (connection, mut peer) = pair();
    let mut live = open(&connection, &mut peer, &[]).await;
    live.end();
    let mut state = "old".to_owned();
    let attempts = Cell::new(0);
    {
        let read = live.follow(
            &mut state,
            || {
                attempts.set(attempts.get() + 1);
                std::future::ready(Err::<(Live<Wire>, String), _>("retry"))
            },
            |e| transient(e),
        );
        tokio::pin!(read);
        poll_fn(|cx| {
            assert!(read.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
    }
    assert_eq!(attempts.get(), 1);
    assert_eq!(state, "old");
    let replacement = Cell::new(Some(open(&connection, &mut peer, &[]).await));
    let now = tokio::time::Instant::now();
    assert_eq!(
        live.follow(
            &mut state,
            || std::future::ready(Ok::<_, &str>((replacement.take().unwrap(), "new".into()))),
            |e| transient(e)
        )
        .await
        .unwrap(),
        Step::Resubscribed("new".into())
    );
    assert_eq!(now.elapsed(), Duration::ZERO);
    assert_eq!(state, "new");
}
