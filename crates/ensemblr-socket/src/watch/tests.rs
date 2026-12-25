//! Long-poll pinning, equality and cancellation regressions.
use super::{Watch, WatchFeed};
use std::collections::VecDeque;
use std::future::{pending, poll_fn};
use std::sync::Mutex;
use std::task::Poll;

#[derive(Debug)]
struct Source {
    pinned: bool,
    replies: Mutex<VecDeque<Result<u32, &'static str>>>,
    seen: Mutex<Vec<Option<u32>>>,
}
impl Watch for Source {
    type Snapshot = u32;
    type Error = &'static str;
    /// Records `after` and returns the next scripted result, waiting if exhausted.
    async fn watch(&self, after: Option<&u32>) -> Result<u32, &'static str> {
        self.seen.lock().unwrap().push(after.copied());
        let reply = self.replies.lock().unwrap().pop_front();
        match reply {
            Some(reply) => reply,
            None => pending().await,
        }
    }
    /// Allows an unpinned source to retry only a transient `error`.
    fn retry(&self, error: &&'static str) -> bool {
        !self.pinned && *error == "lost"
    }
}
/// Creates a source from `replies`, with the requested connection `pinned` policy.
fn source(pinned: bool, replies: impl IntoIterator<Item = Result<u32, &'static str>>) -> Source {
    Source {
        pinned,
        replies: Mutex::new(replies.into_iter().collect()),
        seen: Mutex::new(Vec::new()),
    }
}

#[tokio::test]
async fn long_poll_keeps_its_pin() {
    let mut feed = WatchFeed::open(source(
        false,
        [Ok(1), Ok(1), Ok(2), Err("lost"), Ok(2), Err("refused")],
    ))
    .await
    .unwrap();
    assert_eq!(*feed.snapshot(), 1);
    assert_eq!(feed.next().await, Ok(2));
    assert_eq!(feed.next().await, Ok(2));
    assert_eq!(feed.next().await, Err("refused"));
    assert_eq!(
        *feed.client.seen.lock().unwrap(),
        vec![None, Some(1), Some(1), Some(2), None, Some(2)]
    );
    let mut pinned = WatchFeed::open(source(true, [Ok(1), Err("lost"), Ok(3)]))
        .await
        .unwrap();
    assert_eq!(pinned.next().await, Err("lost"));
    assert_eq!(*pinned.snapshot(), 1);
    assert_eq!(*pinned.client.seen.lock().unwrap(), vec![None, Some(1)]);
    {
        let waiting = feed.next();
        tokio::pin!(waiting);
        poll_fn(|cx| {
            assert!(waiting.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
    }
    assert_eq!(*feed.snapshot(), 2);
}
