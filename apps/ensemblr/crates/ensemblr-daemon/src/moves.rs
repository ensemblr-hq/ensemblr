//! The Move's daemon side (ADR 0194): sending a Workspace to another
//! Environment. The app drives both ends (ADR 0189); this answers
//! `Request::Move`.
//!
//! - The source: `depart` (check, prepare, read, finish, abandon, status),
//!   `hold` (the Workspace is refused changes from Prepare until Finish or
//!   Abandon) and `busy` (what refuses a Move).
//! - The target: `arrive` (receive, write, apply, commit, discard, pending,
//!   and recovery at start) and `state` (the Workspace's events and local
//!   rows, exported and imported).
//! - Both: `ledger` (the Moves each side has seen, kept across restarts)
//!   and `pack`, the package's format.
//!
//! The source's `Finish` is the commit point. Before it a failure rolls
//! back, after it the Move rolls forward.

mod arrive;
mod busy;
mod depart;
pub(crate) mod hold;
pub(crate) mod ledger;
pub(crate) mod pack;
mod state;

use std::sync::Arc;
use std::time::Duration;

use ensemblr_protocol::{Failure, MoveFailure, MoveRequest, MoveResponse, Response};

pub(crate) use self::arrive::arriving_in;
pub(crate) use self::busy::turn_runs;

/// At start: sweeps the source's leftover packages, then rolls back
/// half-applied arrivals.
pub(crate) fn recover(shared: &Arc<Shared>) {
    depart::sweep_leftovers(shared);
    arrive::recover(shared);
}

use crate::shared::Shared;

/// The most one package may be: 4 GiB. `Prepare` refuses above it.
pub(crate) const MOVE_MOST: u64 = 4 * 1024 * 1024 * 1024;

/// How long a hold lasts without a `Read`, `Status` or `Finish` for its
/// Move. An expired hold is abandoned.
pub(crate) const HOLD_EXPIRES: Duration = Duration::from_mins(10);

/// The answer to a request about a Move.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: MoveRequest,
) -> Result<Response, Failure> {
    dispatch(shared, request)
        .await
        .map(Response::Move)
        .map_err(Failure::Move)
}

async fn dispatch(shared: &Arc<Shared>, request: MoveRequest) -> Result<MoveResponse, MoveFailure> {
    match request {
        MoveRequest::Check { workspace } => depart::check(shared, workspace)
            .await
            .map(MoveResponse::Checked),
        MoveRequest::Prepare { workspace, to } => depart::prepare(shared, workspace, to)
            .await
            .map(|prepared| MoveResponse::Prepared(Box::new(prepared))),
        MoveRequest::Read { mv, offset, len } => depart::read(shared, mv, offset, len)
            .await
            .map(MoveResponse::Chunk),
        MoveRequest::Finish { mv } => depart::finish(shared, mv)
            .await
            .map(|()| MoveResponse::Finished),
        MoveRequest::Abandon { mv } => depart::abandon(shared, mv)
            .await
            .map(|()| MoveResponse::Abandoned),
        MoveRequest::Status { mv } => Ok(MoveResponse::State {
            state: depart::status(shared, mv),
        }),
        MoveRequest::Receive { manifest, project } => arrive::receive(shared, *manifest, project)
            .await
            .map(|chunk| MoveResponse::Receiving { chunk }),
        MoveRequest::Write { mv, offset, bytes } => arrive::write(shared, mv, offset, &bytes)
            .await
            .map(|received| MoveResponse::Received { received }),
        MoveRequest::Apply { mv } => arrive::apply(shared, mv)
            .await
            .map(|worktree| MoveResponse::Applied { worktree }),
        MoveRequest::Commit { mv } => arrive::commit(shared, mv)
            .await
            .map(|summary| MoveResponse::Committed(Box::new(summary))),
        MoveRequest::Discard { mv } => arrive::discard(shared, mv)
            .await
            .map(|()| MoveResponse::Discarded),
        MoveRequest::Pending => Ok(MoveResponse::Pending {
            arrivals: arrive::pending(shared),
        }),
    }
}

/// What every stub of C1 and C2 answers until it is built.
fn not_built<T>() -> Result<T, MoveFailure> {
    Err(MoveFailure::Failed {
        reason: "not built".to_owned(),
    })
}
