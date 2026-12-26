//! A call's spend of its tree's budgets (phase 12's §3.7), reserved on the
//! ledger before it runs and settled or refunded after: a handler that
//! fails refunds, one that answers keeps it, and a call dropped before its
//! handler ran (the caller hung up at a confirmation) refunds too. A
//! `run_queued` settles once its job is in the queue ([`queued`]), which
//! counts it from then on, so a call that waits for its job doesn't count
//! it twice.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Envelope, Op, Origin, Tree};

use crate::control::ledger::{self, Ask, Reservation};
use crate::control::ops::terminal::open_terminals;
use crate::control::server::run_id;
use crate::shared::Shared;
use crate::state::lock;

/// A reservation not settled or refunded yet, shared with the handler.
type Held = Arc<Mutex<Option<Reservation>>>;

tokio::task_local! {
    /// The reservation of the call whose handler this task runs.
    static HELD: Held;
}

/// A reservation the call holds, if its op spends one.
pub(super) struct Spent<'a> {
    shared: &'a Shared,
    reservation: Held,
    /// Whether dropping it keeps the spend rather than refunding it.
    keep: bool,
}

impl Spent<'_> {
    /// The handler starts: from now on the effect may land.
    pub(super) const fn started(&mut self) {
        self.keep = true;
    }

    /// Runs `handler`, which may settle the reservation early ([`queued`]).
    pub(super) async fn run<F: Future>(&self, handler: F) -> F::Output {
        HELD.scope(Arc::clone(&self.reservation), handler).await
    }

    /// The handler answered: the spend is kept when it did what it was asked,
    /// as `done` says, else refunded as this drops.
    pub(super) fn finish(mut self, done: bool) {
        self.keep = done;
    }
}

impl Drop for Spent<'_> {
    /// Settles or refunds, as `keep` says, the reservation nothing settled
    /// early.
    fn drop(&mut self) {
        let reservation = lock(&self.reservation).take();
        if let Some(reservation) = reservation {
            end(self.shared, reservation, self.keep);
        }
    }
}

/// Runs `publish`, which puts the running call's job in the queue, and
/// settles the call's reservation with it under the ledger's lock: the
/// queue counts the job from then on, and no reserve in between counts it
/// twice. A `publish` that fails queued nothing, so the call keeps its
/// reservation and refunds it as it ends. Outside a call, only `publish`.
pub(crate) fn queued<T, E>(
    shared: &Shared,
    publish: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let Ok(Some(reservation)) = HELD.try_with(|held| lock(held).take()) else {
        return publish();
    };
    ledger::settle_with(shared, reservation, publish).map_err(|(error, reservation)| {
        let _kept = HELD.try_with(|held| lock(held).replace(reservation));
        error
    })
}

fn end(shared: &Shared, reservation: Reservation, keep: bool) {
    if keep {
        ledger::settle(shared, reservation);
    } else {
        ledger::refund(shared, reservation);
    }
}

/// Reserves in `shared`'s ledger what `op` spends for `origin`; nothing for
/// an op that spends none.
///
/// # Errors
///
/// The guardrails' refusal.
pub(super) fn reserve<'a>(
    shared: &'a Shared,
    origin: &Origin,
    op: Op,
) -> Result<Spent<'a>, Envelope> {
    let Some(spend) = Spend::of(op) else {
        return Ok(Spent {
            shared,
            reservation: Held::default(),
            keep: false,
        });
    };
    let tree = origin.tree();
    let key = match (spend, origin.session()) {
        (Spend::ConciergeMessage, Some(session)) => session.to_string(),
        _ => key(shared, &tree),
    };
    let observed = || match spend {
        Spend::Terminal => open_terminals(shared, &tree),
        Spend::Queue => crate::compute_queue::unfinished(shared, &tree),
        Spend::Spawn | Spend::ConciergeMessage => 0,
    };
    let ask = Ask {
        spend,
        key: &key,
        depth: origin.lineage.depth,
        observed: &observed,
        spelling: origin.spelling,
    };
    let limits = shared.state.user_config().control;
    let reservation = ledger::reserve(shared, ask, &limits, now())?;
    Ok(Spent {
        shared,
        reservation: Arc::new(Mutex::new(Some(reservation))),
        keep: false,
    })
}

/// A tree's ledger key: a Concierge Task's counts per daemon run, as a
/// Workspace's terminals' do (ADR 0124); an automation run's per run (ADR
/// 0251).
fn key(shared: &Shared, tree: &Tree) -> String {
    match tree {
        Tree::Session(root) => root.to_string(),
        Tree::Workspace(run) => run.clone(),
        Tree::Concierge(task) => format!("concierge:{}:{task}", run_id(shared)),
        Tree::Bridge => "bridge".to_owned(),
        Tree::Automation(run) => format!("automation:{run}"),
    }
}

/// Now, in milliseconds since the epoch.
pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}
