//! One sync round (ADR 0073): pull what the Sync server holds that this
//! Machine lacks, then push what it holds that the server lacks.

use std::sync::Arc;
use std::time::Instant;

use concierge_event::{Event, FilesEvent, Replicated};
use concierge_store::{Ingested, Reader, SharedEvent, StoreError};
use concierge_sync::client::{ServerAddress, SyncClient, SyncError};
use concierge_sync::wire::{
    ErrorKind, EventBatch, Held, MachineToken, PullRequest, SharedEvent as WireShared, WireEvent,
};

use super::{apply, files, removal};
use crate::account::explain;
use crate::registry::Registry;
use crate::store::StoreFailure;

/// How many of its own events a round sends in one request.
const PUSH_EVENTS: usize = 1000;

/// How many bytes of payload a round sends in one request.
const PUSH_BYTES: usize = 8 * 1024 * 1024;

/// What the clock being ahead of the server's says.
const CLOCK_AHEAD: &str = "This Machine's clock is more than a minute ahead of the Sync \
    server's, so the server refuses the events it wrote. Fix the clock and they go up; events \
    from the other Machines still arrive.";

/// What the server holding other events under this Machine's numbers says.
const EVENT_CONFLICT: &str = "The Sync server holds other events under the numbers of this \
    Machine's own, which is what a Machine restored from an old backup looks like. This Machine \
    stops sending events. Sign it out and in again as a new Machine to start over.";

/// The meta key that says this Machine found the server holding other events
/// under its own numbers. It stays set, and this Machine sends nothing, until
/// the Account forgets the Machine: the check that sets it compares counts,
/// and a Machine that goes on writing passes them.
pub(super) const DIVERGED_KEY: &str = "sync-diverged";

/// Why a round stopped short.
#[derive(Debug)]
pub(super) enum Trouble {
    /// The server said this Machine, with `token`, isn't signed in.
    SignedOut(MachineToken),
    /// Something went wrong, in words a person can act on.
    Problem(String),
}

/// How a round ended.
#[derive(Debug)]
pub(super) struct Outcome {
    /// How far the server holds this Machine's own events, if the round got
    /// as far as learning it.
    pub(super) held: Option<u64>,
    /// What stopped it, if anything did.
    pub(super) trouble: Option<Trouble>,
}

/// Runs a round: pull until nothing is left, then push from where the
/// server stands. What arrives reaches the UIs as it is taken in.
pub(super) async fn run(registry: &Arc<Registry>) -> Outcome {
    let shared = &registry.shared;
    let Some((client, token)) = shared.account.session().await else {
        return Outcome {
            held: None,
            trouble: None,
        };
    };
    let server = client.address().clone();
    let mut held = None;
    let trouble = match pull_then_push(registry, &client, &token, &server, &mut held).await {
        Ok(()) => {
            // Once the log is level: Instructions and Memory are compared
            // with it, and merged. Reading every Project's files isn't done
            // at each round.
            if shared.sync.files_pass_due(Instant::now()) {
                files::round(shared).await;
            }
            None
        }
        Err(trouble) => Some(trouble.with(&token)),
    };
    Outcome { held, trouble }
}

async fn pull_then_push(
    registry: &Arc<Registry>,
    client: &SyncClient,
    token: &MachineToken,
    server: &ServerAddress,
    held: &mut Option<u64>,
) -> Result<(), Failed> {
    let yours = pull(registry, client, token, server).await?;
    *held = Some(yours);
    // Events the server holds under this Machine's numbers that it doesn't
    // have: it was restored from an old backup, and what it writes next
    // would reuse them.
    let diverged = registry
        .shared
        .store
        .meta(DIVERGED_KEY)
        .await
        .map_err(local_failure)?
        .is_some();
    let last = registry
        .shared
        .store
        .read(Reader::last_own_sequence)
        .await
        .map_err(local_failure)?;
    if diverged || restored_from_a_backup(yours, last) {
        if !diverged {
            mark_diverged(registry).await;
        }
        return Err(Failed::Problem(EVENT_CONFLICT.to_owned()));
    }
    *held = Some(push(registry, client, token, server, yours).await?);
    Ok(())
}

/// Remembers that this Machine's events and the server's differ, so no
/// later round sends any.
async fn mark_diverged(registry: &Arc<Registry>) {
    let marked = registry
        .shared
        .store
        .append_with_meta(Vec::new(), vec![(DIVERGED_KEY.to_owned(), "1".to_owned())])
        .await;
    if let Err(error) = marked {
        tracing::error!(%error, "couldn't remember that this Machine's events diverged from the server's");
    }
}

/// Forgets that this Machine's events differed from the server's, as the
/// Account does when the Machine signs out or in.
pub(super) async fn clear_diverged(registry: &Arc<Registry>) {
    let cleared = registry
        .shared
        .store
        .append_with_meta(Vec::new(), vec![(DIVERGED_KEY.to_owned(), String::new())])
        .await;
    if let Err(error) = cleared {
        tracing::error!(%error, "couldn't forget that this Machine's events diverged from the server's");
    }
}

/// Whether the server holds more of this Machine's own events than it has
/// written, which only a Machine restored from an older backup can see.
const fn restored_from_a_backup(yours: u64, last: u64) -> bool {
    yours > last
}

/// What went wrong before it is known which token it was for.
enum Failed {
    SignedOut,
    Problem(String),
}

impl Failed {
    fn with(self, token: &MachineToken) -> Trouble {
        match self {
            Self::SignedOut => Trouble::SignedOut(token.clone()),
            Self::Problem(problem) => Trouble::Problem(problem),
        }
    }
}

/// Pulls until the server has nothing more for this Machine and returns how
/// far it holds this Machine's own events. Events another Account shares
/// with this one come with the Account's own, and go in after them; each
/// pull tells the server how far the last one's were stored.
async fn pull(
    registry: &Arc<Registry>,
    client: &SyncClient,
    token: &MachineToken,
    server: &ServerAddress,
) -> Result<u64, Failed> {
    let shared = &registry.shared;
    loop {
        let holds = shared
            .store
            .read(Reader::holds)
            .await
            .map_err(local_failure)?;
        let request = PullRequest {
            holds: holds
                .into_iter()
                .map(|(machine, sequence)| Held { machine, sequence })
                .collect(),
            shared_applied: shared.sync.standing().shared_applied,
            removed_after: removal::cursor(&shared.store)
                .await
                .map_err(local_failure)?,
        };
        let pulled = client
            .pull(token, &request)
            .await
            .map_err(|error| failed(&error, server))?;
        let nothing =
            pulled.events.is_empty() && pulled.shared.is_empty() && pulled.removed.is_empty();
        if no_shared_cursor(pulled.shared.len(), pulled.shared_through) {
            // Without one, the next pull would bring the same events again.
            return Err(Failed::Problem(NO_SHARED_CURSOR.to_owned()));
        }
        if !pulled.events.is_empty() {
            let events = pulled
                .events
                .into_iter()
                .map(Replicated::try_from)
                .collect::<Result<Vec<_>, _>>()
                .map_err(bad_event)?;
            take_in(registry, Batch::Own(events)).await?;
        }
        if !pulled.shared.is_empty() {
            let events = pulled
                .shared
                .into_iter()
                .map(shared_event)
                .collect::<Result<Vec<_>, _>>()
                .map_err(bad_event)?;
            take_in(registry, Batch::Shared(events)).await?;
        }
        if let Some(through) = pulled.shared_through {
            shared
                .sync
                .set_standing(|standing| standing.shared_applied = Some(through));
        }
        // After the events: a Task removed from the server is dropped with
        // whatever of it just arrived.
        let mut applied = true;
        if !pulled.removed.is_empty() {
            applied = removal::take_in(registry, &pulled.removed, pulled.removed_through)
                .await
                .map_err(local_failure)?;
        }
        // Removals that couldn't be applied are listed again by the next
        // pull, which this round would only repeat.
        if nothing || !applied {
            return Ok(pulled.yours);
        }
    }
}

/// What a server that sends shared events without saying how far they go
/// says.
const NO_SHARED_CURSOR: &str =
    "The Sync server sent another Account's events without saying how far they go.";

/// Whether an answer with `shared` events from other Accounts lacks the
/// cursor that the next pull starts after.
const fn no_shared_cursor(shared: usize, through: Option<u64>) -> bool {
    shared > 0 && through.is_none()
}

/// What the server sent as bad.
fn bad_event(error: impl std::fmt::Display) -> Failed {
    Failed::Problem(format!("The Sync server sent a bad event: {error}."))
}

/// A shared event as the store takes it in.
fn shared_event(shared: WireShared) -> Result<SharedEvent, concierge_sync::wire::NegativeHlc> {
    Ok(SharedEvent::new(
        Replicated::try_from(shared.event)?,
        shared.account,
        shared.email,
    ))
}

/// Events a pull brought.
enum Batch {
    /// From the Account's other Machines.
    Own(Vec<Replicated>),
    /// From other Accounts' Machines, in Tasks they share with this one.
    Shared(Vec<SharedEvent>),
}

/// Has the store take in `events` from other Machines and tells the UIs what
/// they changed. Once the store has them, nothing cuts it short: a round
/// that is abandoned, as when this Machine signs out, would otherwise leave
/// events in the store that no UI ever heard of.
async fn take_in(registry: &Arc<Registry>, events: Batch) -> Result<(), Failed> {
    let registry = Arc::clone(registry);
    let taken = tokio::spawn(async move {
        // What the Projects said before, for the Folders whose mode the
        // batch changes (ADR 0093). Only events outside a Task change one.
        let changes_projects =
            matches!(&events, Batch::Own(events) if events.iter().any(|event| event.task.is_none()));
        let before = if changes_projects {
            apply::projects_now(&registry).await
        } else {
            None
        };
        let store = &registry.shared.store;
        let ingested: Ingested = match events {
            Batch::Own(events) => store.ingest(events).await?,
            Batch::Shared(events) => store.ingest_shared(events).await?,
        };
        let project_files = ingested.recorded.iter().any(|recorded| {
            matches!(
                recorded.event,
                Event::Files(FilesEvent::ProjectFileStored { .. })
            )
        });
        if project_files {
            registry.shared.sync.project_file_arrived();
        }
        apply::ingested(&registry, ingested, before).await;
        Ok::<(), StoreFailure>(())
    })
    .await;
    match taken {
        Ok(taken) => taken.map_err(local_failure),
        Err(error) => {
            tracing::error!(%error, "taking in events from other Machines failed");
            Err(Failed::Problem(
                "Taking in the events from the other Machines failed. This Machine tries again \
                 shortly."
                    .to_owned(),
            ))
        }
    }
}

/// Pushes this Machine's own events past `held`, a batch at a time, and
/// returns how far the server holds them then.
async fn push(
    registry: &Arc<Registry>,
    client: &SyncClient,
    token: &MachineToken,
    server: &ServerAddress,
    mut held: u64,
) -> Result<u64, Failed> {
    let shared = &registry.shared;
    loop {
        let after = held;
        let events = shared
            .store
            .read(move |reader| reader.own_events_after(after, PUSH_EVENTS, PUSH_BYTES))
            .await
            .map_err(local_failure)?;
        if events.is_empty() {
            return Ok(held);
        }
        let batch = EventBatch {
            events: events.iter().map(WireEvent::from).collect(),
        };
        let stored = client
            .push_events(token, &batch)
            .await
            .map_err(|error| failed(&error, server))?;
        if stored.held <= held {
            return Err(Failed::Problem(
                "The Sync server took none of this Machine's events. It tries again shortly."
                    .to_owned(),
            ));
        }
        held = stored.held;
    }
}

/// `error` as what stops a round.
fn failed(error: &SyncError, server: &ServerAddress) -> Failed {
    if error.is_signed_out() {
        return Failed::SignedOut;
    }
    Failed::Problem(match error.kind() {
        Some(ErrorKind::ClockAhead) => CLOCK_AHEAD.to_owned(),
        Some(ErrorKind::EventConflict) => EVENT_CONFLICT.to_owned(),
        _ => explain(error, server),
    })
}

/// A failure of this Machine's own history store.
fn local_failure(error: StoreFailure) -> Failed {
    tracing::error!(%error, "the history store failed during a sync round");
    Failed::Problem(match error {
        StoreFailure::Store(StoreError::ConflictingEvent { id }) => format!(
            "An event from another Machine, number {} of {}, differs from the one this Machine \
             holds under the same number. Syncing stops until that is sorted out.",
            id.sequence, id.machine
        ),
        StoreFailure::Store(StoreError::EventOutOfSequence { .. }) => {
            "The Sync server sent events out of order. This Machine asks again shortly.".to_owned()
        }
        other => format!("The history store failed: {other}."),
    })
}

#[cfg(test)]
mod tests {
    use concierge_sync::client::{ServerAddress, SyncError};
    use concierge_sync::wire::{ErrorBody, ErrorKind};

    use super::{Failed, failed, no_shared_cursor, restored_from_a_backup};

    fn refused(kind: ErrorKind) -> SyncError {
        SyncError::Refused(ErrorBody {
            kind,
            message: "no".to_owned(),
            retry_after_seconds: None,
        })
    }

    fn server() -> ServerAddress {
        ServerAddress::parse("https://sync.example.com").unwrap()
    }

    #[test]
    fn a_clock_ahead_says_to_fix_the_clock() {
        let Failed::Problem(problem) = failed(&refused(ErrorKind::ClockAhead), &server()) else {
            panic!("a refusal isn't a sign-out");
        };

        assert!(problem.contains("Fix the clock"), "{problem}");
    }

    #[test]
    fn a_conflict_says_to_sign_in_again() {
        let Failed::Problem(problem) = failed(&refused(ErrorKind::EventConflict), &server()) else {
            panic!("a refusal isn't a sign-out");
        };

        assert!(problem.contains("Sign it out and in again"), "{problem}");
    }

    #[test]
    fn a_server_that_holds_more_of_this_machines_events_than_it_wrote_is_a_restored_backup() {
        assert!(restored_from_a_backup(12, 7));
        assert!(!restored_from_a_backup(7, 7));
        assert!(!restored_from_a_backup(3, 7));
    }

    #[test]
    fn shared_events_without_a_cursor_are_refused_rather_than_pulled_again() {
        assert!(no_shared_cursor(2, None));
        assert!(!no_shared_cursor(2, Some(40)));
        assert!(!no_shared_cursor(0, None));
    }

    #[test]
    fn a_signed_out_answer_signs_this_machine_out() {
        assert!(matches!(
            failed(&refused(ErrorKind::SignedOut), &server()),
            Failed::SignedOut
        ));
    }

    #[test]
    fn an_unreachable_server_is_named_with_the_reason() {
        let error = SyncError::Unreachable {
            reason: "connection refused".to_owned(),
        };

        let Failed::Problem(problem) = failed(&error, &server()) else {
            panic!("unreachable isn't a sign-out");
        };

        assert!(problem.contains("connection refused"), "{problem}");
    }
}
