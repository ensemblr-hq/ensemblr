//! DEC 2026 synchronized updates' timeouts. A program that starts one
//! (Claude Code's TUI does, every frame) and never ends it gets its output
//! parsed when the update times out. One thread for every terminal sleeps
//! until the earliest deadline; a reader blocked on its PTY can't.

use std::sync::{Condvar, Mutex, Once, PoisonError, Weak};
use std::time::Instant;

use crate::{Inner, lock};

/// The deadlines, each with its terminal.
static DUE: Mutex<Vec<(Instant, Weak<Inner>)>> = Mutex::new(Vec::new());
/// Wakes the timer for a sooner deadline.
static WAKE: Condvar = Condvar::new();
static START: Once = Once::new();

/// Ends `terminal`'s synchronized update at `at` unless it ended sooner.
pub(crate) fn arm(at: Instant, terminal: Weak<Inner>) {
    START.call_once(|| {
        let started = std::thread::Builder::new()
            .name("ens-pty-sync".to_owned())
            .spawn(run);
        if let Err(error) = started {
            tracing::error!(%error, "couldn't start the terminals' sync timer");
        }
    });
    lock(&DUE).push((at, terminal));
    WAKE.notify_one();
}

fn run() {
    let mut due = lock(&DUE);
    loop {
        let now = Instant::now();
        let mut ready = Vec::new();
        due.retain(|(at, terminal)| {
            let waits = *at > now;
            if !waits {
                ready.push(terminal.clone());
            }
            waits
        });
        if !ready.is_empty() {
            // Never a terminal's lock under this one: its reader takes them
            // the other way round.
            drop(due);
            for terminal in ready.iter().filter_map(Weak::upgrade) {
                terminal.sync_due(now);
            }
            due = lock(&DUE);
            continue;
        }
        due = match due.iter().map(|(at, _)| *at).min() {
            Some(next) => {
                WAKE.wait_timeout(due, next.saturating_duration_since(now))
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => WAKE.wait(due).unwrap_or_else(PoisonError::into_inner),
        };
    }
}
