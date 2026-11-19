//! `/v1/turns`: which Machine runs each Task's turn (ADR 0077).

use std::time::Duration;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use ensemblr_base::MachineId;
use ensemblr_sync::wire::{
    MachineRef, Push, TURN_LEASE, TurnClaim, TurnRelease, TurnRenewal, Turns,
};
use tokio::time::MissedTickBehavior;
use uuid::Uuid;

use super::extract::{Authenticated, JsonBody};
use super::{ApiError, AppState};
use crate::clock::millis;
use crate::rate::Rule;
use crate::store::{Claimed, Ended, Renewed};

fn task_id(text: &str) -> Result<Uuid, ApiError> {
    text.parse()
        .map_err(|_| ApiError::invalid("that isn't an id"))
}

/// `GET /v1/turns`: the turns running in the Account.
pub(super) async fn turns(
    State(state): State<AppState>,
    signed_in: Authenticated,
) -> Result<Json<Turns>, ApiError> {
    let account = signed_in.owner.account.id;
    let app = signed_in.owner.app;
    let now = state.now();
    let leases = state
        .store(move |store| store.live_turns(account, app, now))
        .await?;
    Ok(Json(Turns {
        turns: leases.iter().map(crate::store::Lease::info).collect(),
    }))
}

/// `POST /v1/turns/{task}`: claims the turn.
pub(super) async fn claim(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(task): Path<String>,
) -> Result<Json<TurnClaim>, ApiError> {
    let task = task_id(&task)?;
    let account = signed_in.owner.account.id;
    let machine = signed_in.owner.machine;
    let app = signed_in.owner.app;
    let now = state.now();
    // A claim for a Task the server holds nothing of still leaves a row.
    state
        .0
        .limits
        .admit(
            &[(Rule::TurnClaimsPerAccount, account.to_string().as_str())],
            now,
        )
        .map_err(ApiError::rate_limited)?;
    let expires = now.saturating_add(millis(TURN_LEASE));
    let claimed = state
        .store(move |store| store.claim_turn((account, task), (machine, app), now, expires))
        .await?;
    match claimed {
        Claimed::Taken(holder) => Ok(Json(TurnClaim::Taken {
            holder: holder.info(),
        })),
        Claimed::Granted {
            lease,
            started,
            cut_off,
            announce_cut_off,
        } => {
            if let Some(old) = &cut_off {
                tracing::info!(%task, from = %old.id, to = %machine, "a turn was taken over");
            }
            if let (Some(old), true) = (&cut_off, announce_cut_off) {
                let ended = Push::TurnEnded {
                    task,
                    machine: old.id,
                    cut_off: true,
                };
                state
                    .notify_turn(account, task, (machine, app), ended)
                    .await;
            }
            if started {
                tracing::debug!(%task, %machine, "a turn started");
                let started = Push::TurnStarted { turn: lease.info() };
                state
                    .notify_turn(account, task, (machine, app), started)
                    .await;
            }
            Ok(Json(granted(lease.number, cut_off)))
        }
    }
}

/// The answer that says the asking Machine holds the turn under `lease`.
fn granted(lease: u64, cut_off: Option<MachineRef>) -> TurnClaim {
    TurnClaim::Granted {
        lease,
        lease_seconds: u32::try_from(TURN_LEASE.as_secs()).unwrap_or(u32::MAX),
        cut_off,
    }
}

/// `PUT /v1/turns/{task}`: renews the turn, if the Machine still holds it
/// under the lease it names. Anything else is [`TurnClaim::Lost`]: the turn
/// is never granted afresh here, so a Machine that was cut off can't take
/// it back by renewing.
pub(super) async fn renew(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(task): Path<String>,
    JsonBody(renewal): JsonBody<TurnRenewal>,
) -> Result<Json<TurnClaim>, ApiError> {
    let task = task_id(&task)?;
    let account = signed_in.owner.account.id;
    let machine = signed_in.owner.machine;
    let app = signed_in.owner.app;
    let now = state.now();
    let expires = now.saturating_add(millis(TURN_LEASE));
    let renewed = state
        .store(move |store| store.renew_turn(account, task, machine, renewal.lease, (now, expires)))
        .await?;
    match renewed {
        Renewed::Held(lease) => Ok(Json(granted(lease.number, None))),
        Renewed::Lost { announce } => {
            tracing::info!(%task, %machine, "a turn was renewed after it was lost");
            if announce {
                let ended = Push::TurnEnded {
                    task,
                    machine,
                    cut_off: true,
                };
                state
                    .notify_turn(account, task, (machine, app), ended)
                    .await;
            }
            Ok(Json(TurnClaim::Lost))
        }
    }
}

/// `DELETE /v1/turns/{task}?lease=`: lets the turn go, if the Machine holds
/// it under that lease. Letting go of a turn the Machine doesn't hold, or
/// holds under another lease, changes nothing, and letting go of one that
/// ended already only removes it: the others heard.
pub(super) async fn release(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(task): Path<String>,
    release: Result<Query<TurnRelease>, QueryRejection>,
) -> Result<StatusCode, ApiError> {
    let task = task_id(&task)?;
    let Query(release) = release.map_err(|_| {
        ApiError::invalid("letting go of a turn names its lease, as ?lease=<number>")
    })?;
    let machine = signed_in.owner.machine;
    let app = signed_in.owner.app;
    let released = state
        .store(move |store| store.release_turn(task, machine, release.lease))
        .await?;
    // Told as the Account the lease is kept under, which still shares the
    // Task when the one releasing it no longer does.
    if let Some(account) = released {
        tracing::debug!(%task, %machine, "a turn ended");
        let ended = Push::TurnEnded {
            task,
            machine,
            cut_off: false,
        };
        state
            .notify_turn(account, task, (machine, app), ended)
            .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Tells the Account's other Machines that `ended` leases were cut off.
pub(crate) async fn announce_cut_off(state: &AppState, ended: Vec<Ended>) {
    for lease in ended {
        let push = Push::TurnEnded {
            task: lease.task,
            machine: lease.machine,
            cut_off: true,
        };
        state
            .notify_turn(lease.account, lease.task, (lease.machine, lease.app), push)
            .await;
    }
}

/// Ends the leases that ran out or whose Machine was signed out, telling
/// the others. A failed sweep is logged and tried again at the next one.
pub(crate) async fn sweep(state: &AppState) {
    let now = state.now();
    if let Ok(ended) = state.store(move |store| store.expire_turns(now)).await {
        if !ended.is_empty() {
            tracing::info!(turns = ended.len(), "turns ended without being released");
        }
        announce_cut_off(state, ended).await;
    } else {
        tracing::warn!("couldn't sweep the turns that ran out");
    }
}

/// Sweeps every `every` until the server stops.
pub(crate) async fn sweep_until_stopped(state: AppState, every: Duration) {
    let mut stopping = state.0.hub.stopping();
    // `wait_for`'s guard isn't `Send`; drop it before the loop holds it.
    let stopped = async move {
        let _ = stopping.wait_for(|stopping| *stopping).await;
    };
    tokio::pin!(stopped);
    let mut ticks = tokio::time::interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = ticks.tick() => sweep(&state).await,
            () = &mut stopped => break,
        }
    }
}

/// Ends the turns `machine` was running when it was signed out, so the
/// other Machines hear of them ending at once instead of at the next sweep.
pub(crate) async fn end_turns_of(state: &AppState, machine: MachineId) {
    if let Ok(ended) = state.store(move |store| store.end_turns_of(machine)).await {
        announce_cut_off(state, ended).await;
    } else {
        tracing::warn!(%machine, "couldn't end the turns of a signed-out Machine");
    }
}
