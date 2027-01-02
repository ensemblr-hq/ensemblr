//! A first subscription lost to a dropped connection, with nothing after it
//! to ask again: what a view meets when its Machine wakes from sleep.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use ensemblr_client::Client;
use serde_json::Value;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::{FakeDaemon, PATIENCE, gate};
use crate::runtime;

/// Runs `pump` against a fake daemon that answers `answer`, and drops the
/// connection while the first request is still unanswered. Nothing else asks
/// again.
///
/// # Arguments
///
/// * `answer` - The outcome the daemon gives each request it gets to answer.
/// * `pump` - The subscription under test, from the client and the sender it
///   hands on to.
///
/// # Returns
///
/// The first thing the pump sends, or `None` when it gives up.
///
/// # Panics
///
/// When the daemon is never asked, or the pump neither sends nor ends within
/// [`PATIENCE`].
pub(crate) fn first_after_a_drop<T, F>(
    answer: Value,
    pump: impl FnOnce(Client, UnboundedSender<T>) -> F,
) -> Option<T>
where
    F: Future<Output = ()> + Send + 'static,
    T: Send + 'static,
{
    let (release, held) = gate();
    let (entered, asked) = mpsc::channel();
    let first = AtomicBool::new(true);
    let fake = FakeDaemon::concurrent(move |_| {
        if first.swap(false, Ordering::Relaxed) {
            entered.send(()).expect("the test waits to be asked");
            held();
        }
        answer.clone()
    });
    let runtime = runtime::start().expect("the runtime starts");
    let client = runtime
        .block_on(Client::connect(fake.socket(), "retry tests"))
        .expect("the fake welcomes the client");
    let (sender, mut receiver) = unbounded_channel();
    runtime.spawn(pump(client, sender));
    asked
        .recv_timeout(PATIENCE)
        .expect("the daemon was never asked");
    fake.drop_connections();
    release.send(()).expect("the first request is still held");
    runtime
        .block_on(async { tokio::time::timeout(PATIENCE, receiver.recv()).await })
        .expect("the pump answers or ends")
}
