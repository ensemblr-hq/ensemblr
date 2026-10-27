//! A call's spend of its tree's budgets (phase 12's §3.7), reserved on the
//! ledger before it runs and settled or refunded after: a handler that
//! fails refunds, one that answers keeps it, and a call dropped before its
//! handler ran (the caller hung up at a confirmation) refunds too.

use std::time::{SystemTime, UNIX_EPOCH};

use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Envelope, Op, Origin, Tree};

use crate::control::ledger::{self, Ask, Reservation};
use crate::control::ops::terminal::{open_terminals, unfinished_jobs};
use crate::control::server::run_id;
use crate::shared::Shared;

/// A reservation the call holds, if its op spends one.
pub(super) struct Spent<'a> {
    shared: &'a Shared,
    reservation: Option<Reservation>,
    started: bool,
}

impl Spent<'_> {
    /// The handler starts: from now on the effect may land.
    pub(super) const fn started(&mut self) {
        self.started = true;
    }

    /// The handler answered: kept when it did what it was asked.
    pub(super) fn finish(mut self, done: bool) {
        if let Some(reservation) = self.reservation.take() {
            end(self.shared, reservation, done);
        }
    }
}

impl Drop for Spent<'_> {
    fn drop(&mut self) {
        if let Some(reservation) = self.reservation.take() {
            end(self.shared, reservation, self.started);
        }
    }
}

fn end(shared: &Shared, reservation: Reservation, keep: bool) {
    if keep {
        ledger::settle(shared, reservation);
    } else {
        ledger::refund(shared, reservation);
    }
}

/// Reserves what `op` spends for `origin`.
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
            reservation: None,
            started: false,
        });
    };
    let tree = origin.tree();
    let key = match (spend, origin.session()) {
        (Spend::ConciergeMessage, Some(session)) => session.to_string(),
        _ => key(shared, &tree),
    };
    let observed = match spend {
        Spend::Terminal => open_terminals(shared, &tree),
        Spend::Queue => unfinished_jobs(shared, &tree),
        Spend::Spawn | Spend::ConciergeMessage => 0,
    };
    let ask = Ask {
        spend,
        key: &key,
        depth: origin.lineage.depth,
        observed,
        spelling: origin.spelling,
    };
    let limits = shared.state.user_config().control;
    let reservation = ledger::reserve(shared, ask, &limits, now())?;
    Ok(Spent {
        shared,
        reservation: Some(reservation),
        started: false,
    })
}

/// A tree's ledger key: a Concierge Task's counts per daemon run, as a
/// Workspace's terminals' do (ADR 0124).
fn key(shared: &Shared, tree: &Tree) -> String {
    match tree {
        Tree::Session(root) => root.to_string(),
        Tree::Workspace(run) => run.clone(),
        Tree::Concierge(task) => format!("concierge:{}:{task}", run_id(shared)),
        Tree::Bridge => "bridge".to_owned(),
    }
}

/// Now, in milliseconds since the epoch.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}
