//! `POST /v1/events` and `POST /v1/events/pull`: the replicated log
//! (ADR 0073).

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Request, State};
use ensemblr_base::{AccountId, MachineId};
use ensemblr_event::Hlc;
use ensemblr_sync::wire::{
    App, ErrorKind, EventBatch, EventsStored, MAX_BATCH_BLOBS, MAX_CLOCK_AHEAD, MAX_EVENT_BLOBS,
    MAX_KEY_BYTES, MAX_PULL_EVENTS, MAX_SEALED_KEY_BYTES, MAX_SEALED_KEYS, PullRequest, Pulled,
    Push, WireEvent,
};
use uuid::Uuid;

use super::extract::{Authenticated, JsonBody, read_json_body};
use super::{ApiError, AppState};
use crate::clock::millis;
use crate::store::{Stored, is_payload};

/// About how many bytes of payload one pull answers with. The answer holds
/// at least one event, however large.
const PULL_BYTES: usize = 8 * 1024 * 1024;

/// `POST /v1/events`: stores a batch of the asking Machine's own events.
/// The body is read only once the Account has room among its batches and,
/// unless it is small, the server among its large bodies; within
/// `BODY_DEADLINE`, and only while it keeps arriving, so many at once can't
/// hold many batches in memory (see `read_json_body`).
pub(super) async fn store_events(
    State(state): State<AppState>,
    signed_in: Authenticated,
    request: Request,
) -> Result<Json<EventsStored>, ApiError> {
    let machine = signed_in.owner.machine;
    let account = signed_in.owner.account.id;
    let app = signed_in.owner.app;
    let (batch, _permits) = read_json_body::<EventBatch>(&state, account, request).await?;
    check_events(&batch.events, &signed_in, state.now())?;
    let events = batch.events;
    let count = events.len();
    let now = state.now();
    let limit = state.0.config.limits.account.as_u64();
    let token_hash = signed_in.token_hash;
    let stored = state
        .store(move |store| {
            store.store_events((account, machine, app), &token_hash, &events, (now, limit))
        })
        .await?;
    match stored {
        Stored::Held {
            held,
            added,
            tasks,
            changed,
            freed,
        } => {
            tracing::debug!(%machine, count, added, held, "events stored");
            if !freed.is_empty() {
                let files = state.0.blobs.clone();
                state
                    .store(move |store| {
                        store.remove_freed_files(&files, &freed);
                        Ok(())
                    })
                    .await?;
            }
            if added > 0 {
                notify_recipients(&state, (account, machine, app), tasks, changed).await;
            }
            Ok(Json(EventsStored { held }))
        }
        Stored::Conflict { sequence } => {
            tracing::warn!(%machine, sequence, "an event came again with other contents");
            Err(ApiError::new(
                ErrorKind::EventConflict,
                format!(
                    "the server holds event {sequence} of this Machine with other contents: \
                     this Machine's log isn't the one it sent before"
                ),
            ))
        }
        Stored::Full { used } => {
            tracing::info!(%machine, used, limit, "an Account's events reached its limit");
            Err(ApiError::new(
                ErrorKind::AccountFull,
                format!(
                    "storing these events would take this Account over its limit of {limit} bytes"
                ),
            ))
        }
        Stored::SignedOut => Err(ApiError::new(
            ErrorKind::SignedOut,
            "this Machine signed out while its batch was on the way",
        )),
        Stored::Gap { expected, got } => Err(ApiError::new(
            ErrorKind::EventGap,
            format!(
                "the server expected event {expected} of this Machine next, but the batch has \
                 {got}: send from {expected}"
            ),
        )),
    }
}

/// Tells every Machine that should hear of newly stored events: the
/// Account's other Machines of `app`, those sharing one of `tasks`, and
/// those of each Account in `changed`.
async fn notify_recipients(
    state: &AppState,
    (account, machine, app): (AccountId, MachineId, App),
    tasks: Vec<Uuid>,
    changed: Vec<AccountId>,
) {
    let recipients = state
        .store(move |store| {
            let mut machines: std::collections::HashSet<_> = store
                .other_machines(account, machine, app)?
                .into_iter()
                .collect();
            for task in tasks {
                machines.extend(store.task_machines(task, machine, app)?);
            }
            for target in changed {
                if target != account {
                    machines.extend(
                        store
                            .machines_of(target)?
                            .into_iter()
                            .filter(|machine| machine.app == app)
                            .map(|machine| machine.id),
                    );
                }
            }
            Ok(machines.into_iter().collect::<Vec<_>>())
        })
        .await;
    match recipients {
        Ok(machines) => state.0.hub.push(&machines, &Push::Events),
        Err(error) => {
            tracing::warn!(?error, "couldn't notify shared Task Accounts");
        }
    }
}

/// Refuses events that aren't the asking Machine's, aren't numbered or
/// stamped as a Machine writes them, carry a payload that isn't base64,
/// or are stamped too far ahead of `now`.
fn check_events(events: &[WireEvent], signed_in: &Authenticated, now: i64) -> Result<(), ApiError> {
    let latest = now.saturating_add(millis(MAX_CLOCK_AHEAD));
    let mut ahead_by: Option<i64> = None;
    let mut previous = 0;
    let mut batch_blobs = 0_usize;
    for event in events {
        if event.machine != signed_in.owner.machine {
            return Err(ApiError::invalid(format!(
                "an event is from Machine {}: a Machine sends only its own events",
                event.machine
            )));
        }
        if event.sequence == 0 || i64::try_from(event.sequence).is_err() {
            return Err(ApiError::invalid(format!(
                "{} isn't an event's sequence number: they start at 1",
                event.sequence
            )));
        }
        if event.sequence <= previous {
            let message = if event.sequence == previous {
                format!("event {} is in the batch twice", event.sequence)
            } else {
                format!(
                    "event {} comes after event {previous}: send a Machine's events in \
                     sequence order",
                    event.sequence
                )
            };
            return Err(ApiError::invalid(message));
        }
        previous = event.sequence;
        if event.key.is_empty() {
            return Err(ApiError::invalid(format!(
                "event {} names no key",
                event.sequence
            )));
        }
        check_envelope(event)?;
        batch_blobs += event.blobs.len();
        if batch_blobs > MAX_BATCH_BLOBS {
            return Err(too_large(format!(
                "the batch names more than {MAX_BATCH_BLOBS} blobs: send fewer events at once"
            )));
        }
        if !is_payload(&event.payload) {
            return Err(ApiError::invalid(format!(
                "the payload of event {} isn't base64",
                event.sequence
            )));
        }
        let Some(at) = Hlc::from_packed(event.hlc) else {
            return Err(ApiError::invalid(format!(
                "event {} has a negative clock reading",
                event.sequence
            )));
        };
        let wall = i64::try_from(at.wall_millis()).unwrap_or(i64::MAX);
        if wall > latest {
            ahead_by = ahead_by.max(Some(wall - now));
        }
    }
    match ahead_by {
        Some(ahead) => Err(ApiError::new(
            ErrorKind::ClockAhead,
            format!(
                "an event is stamped {} seconds ahead of the server's clock, and the server \
                 takes at most {}: check this Machine's clock",
                ahead / 1000,
                MAX_CLOCK_AHEAD.as_secs()
            ),
        )),
        None => Ok(()),
    }
}

fn too_large(message: String) -> ApiError {
    ApiError::new(ErrorKind::EnvelopeTooLarge, message)
}

/// Refuses an envelope over the limits that keep a Machine from filling the
/// database with it: the key's length, the sealed keys' number and size, and
/// the blobs it names. The server hands `sealed` on as it is, so each one is
/// base64 it can count.
fn check_envelope(event: &WireEvent) -> Result<(), ApiError> {
    let number = event.sequence;
    if event.key.len() > MAX_KEY_BYTES {
        return Err(too_large(format!(
            "the key of event {number} is over {MAX_KEY_BYTES} bytes"
        )));
    }
    if event.sealed.len() > MAX_SEALED_KEYS {
        return Err(too_large(format!(
            "event {number} seals more than {MAX_SEALED_KEYS} keys"
        )));
    }
    for sealed in &event.sealed {
        if sealed.key.len() > MAX_SEALED_KEY_BYTES {
            return Err(too_large(format!(
                "a sealed key of event {number} is over {MAX_SEALED_KEY_BYTES} bytes"
            )));
        }
        if !super::account::is_key_text(&sealed.key) {
            return Err(ApiError::invalid(format!(
                "a sealed key of event {number} isn't base64"
            )));
        }
    }
    if event.blobs.len() > MAX_EVENT_BLOBS {
        return Err(too_large(format!(
            "event {number} names more than {MAX_EVENT_BLOBS} blobs"
        )));
    }
    Ok(())
}

/// `POST /v1/events/pull`: the events of the Account's other Machines
/// that the asking Machine lacks.
pub(super) async fn pull_events(
    State(state): State<AppState>,
    signed_in: Authenticated,
    JsonBody(request): JsonBody<PullRequest>,
) -> Result<Json<Pulled>, ApiError> {
    let machine = signed_in.owner.machine;
    let account = signed_in.owner.account.id;
    let app = signed_in.owner.app;
    let mut holds: HashMap<_, u64> = HashMap::new();
    for held in request.holds {
        let entry = holds.entry(held.machine).or_default();
        *entry = (*entry).max(held.sequence);
    }
    let applied = request.shared_applied;
    let removed_after = request.removed_after.unwrap_or(0);
    let token_hash = signed_in.token_hash;
    let pulled = state
        .store(move |store| {
            store.pull_events(
                (account, machine, app),
                &token_hash,
                &holds,
                applied,
                (MAX_PULL_EVENTS, PULL_BYTES),
            )
        })
        .await?
        .ok_or_else(|| {
            ApiError::new(
                ErrorKind::SignedOut,
                "this Machine signed out while its pull was on the way",
            )
        })?;
    let (removals, removed_through) = state
        .store(move |store| store.removals_after(account, removed_after))
        .await?;
    let removed = removals.iter().map(|removed| removed.scope).collect();
    tracing::debug!(
        %machine,
        events = pulled.events.len(),
        more = pulled.more,
        "events pulled"
    );
    Ok(Json(Pulled {
        events: pulled.events,
        more: pulled.more,
        yours: pulled.yours,
        shared: pulled.shared,
        shared_through: pulled.shared_through,
        removed,
        removals,
        removed_through,
    }))
}
