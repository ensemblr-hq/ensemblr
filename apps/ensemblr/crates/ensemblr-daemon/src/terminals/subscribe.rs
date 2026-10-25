//! The clients that show a terminal: each subscription a watcher, whose
//! task sends the rows that changed at most once per [`FRAME`], the first
//! change after a quiet spell at once. A watcher keeps only what is owed,
//! never a queue, so a client that reads slowly gets fewer, larger frames
//! and costs the daemon nothing more.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ensemblr_core::terminal::{CellPx, GridSize, Palette, TerminalId};
use ensemblr_protocol::{Failure, RequestId, Response, TerminalResponse, Update};
use ensemblr_terminal::Watcher;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until};

use super::registry;
use crate::hub::FRAME;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

/// The longest a subscription whose client stays behind waits between
/// tries.
const BEHIND_MAX: Duration = Duration::from_millis(256);

/// One open terminal subscription.
#[derive(Debug)]
pub(super) struct Subscription {
    subscriber: Subscriber,
    wake: Arc<Notify>,
    ended: Arc<AtomicBool>,
}

impl Subscription {
    fn end(&self) {
        self.ended.store(true, Ordering::Release);
        self.wake.notify_one();
    }
}

/// Opens a subscription to `terminal` on screen at `size` → a full frame,
/// then the changed rows at most once per frame.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    terminal: TerminalId,
    size: GridSize,
    cell: CellPx,
    palette: Option<Palette>,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    let (_, handle) = registry::get(shared, terminal)?;
    if let Some(palette) = palette {
        handle.set_palette(palette);
    }
    let wake = Arc::new(Notify::new());
    let woken = Arc::clone(&wake);
    let watcher = handle.watch(size, cell, Arc::new(move || woken.notify_one()));
    let frame = watcher.take_frame().ok_or(Failure::Internal)?;
    let ended = Arc::new(AtomicBool::new(false));
    lock(&shared.terminals.subscriptions).push(Subscription {
        subscriber: subscriber.clone(),
        wake: Arc::clone(&wake),
        ended: Arc::clone(&ended),
    });
    tokio::spawn(deliver(watcher, subscriber, wake, ended));
    Ok(Response::Terminal(TerminalResponse::Subscribed {
        frame: Box::new(frame),
    }))
}

/// Sends what `watcher` is owed whenever it is told to ask, at most once
/// per [`FRAME`] and first a frame after the answer, until the
/// subscription ends or its client goes. A frame the client's queue had
/// no room for is owed again in full.
async fn deliver(
    watcher: Watcher,
    subscriber: Subscriber,
    wake: Arc<Notify>,
    ended: Arc<AtomicBool>,
) {
    let mut last = Instant::now();
    let mut wait = FRAME;
    loop {
        wake.notified().await;
        sleep_until(last + wait).await;
        if ended.load(Ordering::Acquire) {
            return;
        }
        last = Instant::now();
        let Some(frame) = watcher.take_frame() else {
            continue;
        };
        let update = Update::TerminalFrame {
            frame: Box::new(frame),
        };
        wait = match subscriber.send(update) {
            Delivery::Sent => FRAME,
            Delivery::Full => {
                watcher.resync();
                (wait * 2).min(BEHIND_MAX)
            }
            Delivery::Closed => return,
        };
    }
}

/// Ends the terminal subscription `subscription` on `connection`. Whether
/// there was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    leave(shared, |subscriber| subscriber.is(connection, subscription))
}

/// Ends every terminal subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    leave(shared, |subscriber| subscriber.connection() == connection);
}

fn leave(shared: &Shared, leaving: impl Fn(&Subscriber) -> bool) -> bool {
    let mut found = false;
    lock(&shared.terminals.subscriptions).retain(|subscription| {
        let leaves = leaving(&subscription.subscriber);
        if leaves {
            subscription.end();
            found = true;
        }
        !leaves
    });
    found
}
