//! One sync round (ADR 0073): pull what the Sync server holds that this
//! Machine lacks, then push what it holds that the server lacks.

use std::sync::Arc;
use std::time::Instant;

use concierge_core::{AccountId, MachineId};
use concierge_event::{Event, FilesEvent, Replicated};
use concierge_store::{Ingested, SharedEvent, StoreError};
use ensemblr_sync::client::{ServerAddress, SyncClient, SyncError};
use ensemblr_sync::wire::{
    ErrorKind, EventBatch, Held, MachineToken, PullRequest, SharedEvent as WireShared,
};
use ensemblr_sync::wire::{MAX_BATCH_BLOBS, WireEvent};

use super::envelope::Keyring;
use super::hub::Lane;
use super::inbound;
use super::{ServerSession, account_key, apply, files, fingerprints, removal};
use crate::account::{Account, AccountKeys, LOCKED, explain};
use crate::registry::Registry;
use crate::store::StoreFailure;

/// How many of its own events a round sends in one request.
const PUSH_EVENTS: usize = 1000;

/// How many bytes of payload a round sends in one request.
const PUSH_BYTES: usize = 8 * 1024 * 1024;

/// What the clock being ahead of the server's says.
const CLOCK_AHEAD: &str = "This Machine's clock has been more than a minute ahead of the Sync \
    server's, so the server refuses the changes written then. They keep that time, so setting \
    the clock right doesn't send them. They, and what was written since, go up once the real \
    time has passed it. Changes from the other Machines still arrive.";

/// What the server holding other events under this Machine's numbers says.
const EVENT_CONFLICT: &str = "The Sync server holds other events under the numbers of this \
    Machine's own, which is what a Machine restored from an old backup looks like. This Machine \
    stops sending events. Sign it out and in again as a new Machine to start over.";

/// The meta key, one per Account ([`account_key`]), that says this Machine
/// found the server holding other events under the numbers of the
/// Account's stream. It stays set, and this Machine sends the Account
/// nothing, until the Machine signs out of it or in again: the check that
/// sets it compares counts, and a Machine that goes on writing passes them.
pub(crate) const DIVERGED_KEY: &str = "sync-diverged";

/// The meta key, one per Account, holding how much of the Account's stream
/// its server held at the last answer. Unlike the lane's standing, it
/// outlives the daemon, so a Machine signed out elsewhere can still count
/// what never reached the server.
pub(crate) const HELD_KEY: &str = "sync-held";

/// Why a round stopped short.
#[derive(Debug)]
pub(super) enum Trouble {
    /// The server said this Machine isn't signed in to the Account.
    SignedOut,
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

/// The Account a round is for, and what it needs of it.
struct Round<'a> {
    registry: &'a Arc<Registry>,
    lane: &'a Lane,
    client: SyncClient,
    token: MachineToken,
    server: ServerAddress,
    account: AccountId,
    stream: MachineId,
    /// The Account's keys (ADR 0098).
    keys: Arc<AccountKeys>,
}

/// Runs a round for `account`: pull until nothing is left, then push the
/// Account's stream from where the server stands. What arrives reaches the
/// UIs as it is taken in. A locked Account syncs nothing until its Recovery
/// key opens its key. Once the log is level, Instructions and Memory are
/// compared with it, and merged, in the background, as other Accounts'
/// servers don't delay this round; reading every Project's files isn't done
/// at each round. `registry` is the daemon's and `lane` the Account's.
/// Returns how the round came out.
pub(super) async fn run(registry: &Arc<Registry>, account: &Account, lane: &Lane) -> Outcome {
    let shared = &registry.shared;
    if !account.is_signed_in() {
        return Outcome {
            held: None,
            trouble: None,
        };
    }
    let Some(keys) = account.keys() else {
        return Outcome {
            held: None,
            trouble: Some(Trouble::Problem(LOCKED.to_owned())),
        };
    };
    let session = ServerSession::from(account);
    let round = Round {
        keys,
        registry,
        lane,
        server: session.client.address().clone(),
        client: session.client,
        token: session.token,
        account: session.account,
        stream: session.stream,
    };
    let mut held = None;
    let trouble = match pull_then_push(&round, &mut held).await {
        Ok(()) => {
            if shared.sync.files_pass_due(Instant::now()) {
                files::round(shared);
            }
            None
        }
        Err(trouble) => Some(trouble),
    };
    Outcome { held, trouble }
}

/// The steps of a round: pulls, then pushes, noting in `held` how far the
/// server holds the Account's stream. Events the server holds under the
/// stream's numbers that this Machine doesn't have mean it was restored from
/// an old backup, and what it writes next would reuse them, so nothing is
/// sent.
///
/// # Errors
///
/// The [`Trouble`] that stopped it.
async fn pull_then_push(round: &Round<'_>, held: &mut Option<u64>) -> Result<(), Trouble> {
    let registry = round.registry;
    let yours = pull(round).await?;
    *held = Some(yours);
    let diverged = registry
        .shared
        .store
        .meta(&account_key(DIVERGED_KEY, round.account))
        .await
        .map_err(local_failure)?
        .is_some();
    let stream = round.stream;
    let last = registry
        .shared
        .store
        .read(move |reader| reader.last_sequence(stream))
        .await
        .map_err(local_failure)?;
    if diverged || restored_from_a_backup(yours, last) {
        if !diverged {
            mark_diverged(registry, round.account).await;
        }
        return Err(Trouble::Problem(EVENT_CONFLICT.to_owned()));
    }
    *held = Some(push(round, yours).await?);
    Ok(())
}

/// Remembers that the Account's stream and the server's differ, so no
/// later round sends any.
async fn mark_diverged(registry: &Arc<Registry>, account: AccountId) {
    let marked = registry
        .shared
        .store
        .append_with_meta(
            Vec::new(),
            vec![(account_key(DIVERGED_KEY, account), "1".to_owned())],
        )
        .await;
    if let Err(error) = marked {
        tracing::error!(%error, "couldn't remember that this Machine's events diverged from the server's");
    }
}

/// Forgets that the Account's stream differed from the server's, as the
/// engine does when the Machine signs in.
pub(super) async fn clear_diverged(registry: &Arc<Registry>, account: AccountId) {
    let cleared = registry
        .shared
        .store
        .append_with_meta(
            Vec::new(),
            vec![(account_key(DIVERGED_KEY, account), String::new())],
        )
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

/// Pulls until the server has nothing more for this Machine and returns how
/// far it holds this Machine's own events. Events another Account shares
/// with this one come with the Account's own, and go in after them; each
/// pull tells the server how far the last one's were stored. A server that
/// wouldn't move its cursor on would send the same events round after round,
/// so it stops the pull. Removals are applied after the events, so a Task
/// removed from the server is dropped with whatever of it just arrived, and
/// ones that couldn't be applied are listed again by the next pull, which
/// this round would only repeat.
///
/// # Errors
///
/// The [`Trouble`] that stopped it.
async fn pull(round: &Round<'_>) -> Result<u64, Trouble> {
    let registry = round.registry;
    let shared = &registry.shared;
    let account = round.account;
    loop {
        let request = PullRequest {
            holds: holds(round).await?,
            shared_applied: round.lane.standing().shared_applied,
            removed_after: removal::cursor(&shared.store, account)
                .await
                .map_err(local_failure)?,
        };
        let pulled = round
            .client
            .pull(&round.token, &request)
            .await
            .map_err(|error| failed(&error, &round.server))?;
        let nothing =
            pulled.events.is_empty() && pulled.shared.is_empty() && pulled.removed.is_empty();
        if shared_cursor_stalls(
            pulled.shared.len(),
            request.shared_applied,
            pulled.shared_through,
        ) {
            return Err(Trouble::Problem(NO_SHARED_CURSOR.to_owned()));
        }
        if !pulled.events.is_empty() || !pulled.shared.is_empty() {
            open_and_take_in(round, pulled.events, pulled.shared).await?;
        }
        if let Some(through) = pulled.shared_through {
            round
                .lane
                .set_standing(|standing| standing.shared_applied = Some(through));
        }
        let mut applied = true;
        if !pulled.removed.is_empty() {
            let removals = removal::listed(pulled.removals, &pulled.removed);
            applied = removal::take_in(
                registry,
                account,
                &removals,
                (pulled.removed_through, pulled.yours),
            )
            .await
            .map_err(local_failure)?;
        }
        if nothing || !applied {
            return Ok(pulled.yours);
        }
    }
}

/// Opens a page of events (ADR 0098) and takes in what opened: the Task
/// keys sealed to this Account first, so this Machine writes in those Tasks
/// with them, then the Account's own events and other Accounts'. What
/// doesn't open waits in the store for its key. `round` is the one running,
/// and `own` and `shared` are the page.
///
/// # Errors
///
/// The [`Trouble`] that stopped it.
async fn open_and_take_in(
    round: &Round<'_>,
    own: Vec<WireEvent>,
    shared: Vec<WireShared>,
) -> Result<(), Trouble> {
    let (registry, account) = (round.registry, round.account);
    let store = &registry.shared.store;
    let keys = Arc::clone(&round.keys);
    let senders = fingerprints::sender_keys(
        &registry.shared,
        &round.client,
        &round.token,
        account,
        &shared,
    )
    .await;
    let opened = store
        .read(move |reader| inbound::open_page(reader, account, &keys, senders, own, shared))
        .await
        .map_err(local_failure)?
        .map_err(bad_event)?;
    if !opened.keys.is_empty() {
        let kept = opened.keys;
        store
            .with(move |store| store.keep_task_keys(account, &kept))
            .await
            .map_err(local_failure)?;
    }
    if !opened.own.is_empty() {
        take_in(registry, account, Batch::Own(opened.own)).await?;
    }
    if !opened.shared.is_empty() {
        take_in(registry, account, Batch::Shared(opened.shared)).await?;
    }
    if !opened.waiting.is_empty() || !opened.taken.is_empty() {
        let (waiting, taken) = (opened.waiting, opened.taken);
        store
            .with(move |store| store.update_pending(account, &waiting, &taken))
            .await
            .map_err(local_failure)?;
    }
    Ok(())
}

/// What this Machine holds of the Account's Machines, its own stream
/// among them, and of no others (ADR 0097). Events waiting for their keys
/// count as held, so the server sends what follows them (ADR 0098). `round`
/// is the one running. Returns what is held.
///
/// # Errors
///
/// The [`Trouble`] of a store that can't be read.
async fn holds(round: &Round<'_>) -> Result<Vec<Held>, Trouble> {
    let (account, stream) = (round.account, round.stream);
    round
        .registry
        .shared
        .store
        .read(move |reader| {
            let mut holds = reader.holds_for(account)?;
            for (machine, waiting) in reader.pending_heads(account)? {
                match holds.iter_mut().find(|(held, _)| *held == machine) {
                    Some((_, sequence)) => *sequence = (*sequence).max(waiting),
                    None => holds.push((machine, waiting)),
                }
            }
            let own = reader.last_sequence(stream)?;
            if own > 0 {
                holds.push((stream, own));
            }
            Ok(holds
                .into_iter()
                .map(|(machine, sequence)| Held { machine, sequence })
                .collect())
        })
        .await
        .map_err(local_failure)
}

/// What a server that sends shared events without a cursor, or with the
/// last pull's again, says.
const NO_SHARED_CURSOR: &str = "The Sync server sent another Account's events without a cursor that moves on from the last one.";

/// Whether an answer with `shared` events from other Accounts lacks a
/// cursor for the next pull to start after, or repeats `asked`, where this
/// pull started. A cursor below `asked` is no repeat: the history of a Task
/// shared since the last pull starts before it, and the page may stop there.
const fn shared_cursor_stalls(shared: usize, asked: Option<u64>, through: Option<u64>) -> bool {
    if shared == 0 {
        return false;
    }
    match (asked, through) {
        (_, None) => true,
        (Some(asked), Some(through)) => through == asked,
        (None, Some(_)) => false,
    }
}

/// What the server sent as bad, `error` saying how. Returns the trouble.
fn bad_event(error: impl std::fmt::Display) -> Trouble {
    Trouble::Problem(format!(
        "Couldn't sync one change. Concierge tries again. ({error})"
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
/// events in the store that no UI ever heard of. What the Projects said
/// before is read first, for the Folders whose mode the batch changes (ADR
/// 0093), which only events outside a Task do. `registry` is the daemon's and
/// `account` the one the events came through.
///
/// # Errors
///
/// The [`Trouble`] of a store that fails.
async fn take_in(
    registry: &Arc<Registry>,
    account: AccountId,
    events: Batch,
) -> Result<(), Trouble> {
    let registry = Arc::clone(registry);
    let taken = registry.shared.tasks.clone().spawn(async move {
        let changes_projects =
            matches!(&events, Batch::Own(events) if events.iter().any(|event| event.task.is_none()));
        let before = if changes_projects {
            apply::projects_now(&registry).await
        } else {
            None
        };
        let store = &registry.shared.store;
        let ingested: Ingested = match events {
            Batch::Own(events) => store.ingest_via(account, events).await?,
            Batch::Shared(events) => store.ingest_shared_via(account, events).await?,
        };
        if ingested.refused > 0 {
            tracing::warn!(%account, refused = ingested.refused, "left out events of Machines that came through another Account");
        }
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
        Ok(Some(taken)) => taken.map_err(local_failure),
        ended => {
            let error = ended.err();
            tracing::error!(?error, "taking in events from other Machines failed");
            Err(Trouble::Problem(
                "Taking in the events from the other Machines failed. This Machine tries again \
                 shortly."
                    .to_owned(),
            ))
        }
    }
}

/// Pushes the Account's stream past `held`, a batch at a time, and returns
/// how far the server holds it then. After the server says a batch is too
/// large, fewer events go at once, so a stream is never stuck behind one it
/// can't take. `round` is the one running.
///
/// # Errors
///
/// The [`Trouble`] that stopped it.
async fn push(round: &Round<'_>, mut held: u64) -> Result<u64, Trouble> {
    let shared = &round.registry.shared;
    let (stream, account) = (round.stream, round.account);
    let (client, token, server) = (&round.client, &round.token, &round.server);
    let mut at_most = PUSH_EVENTS;
    loop {
        let after = held;
        let keys = Arc::clone(&round.keys);
        let events = shared
            .store
            .read(move |reader| {
                let keyring = Keyring::new(reader, account, &keys);
                reader
                    .outgoing_after(stream, after, at_most, PUSH_BYTES)?
                    .iter()
                    .map(|event| keyring.seal(event))
                    .collect::<Result<Vec<_>, _>>()
            })
            .await
            .map_err(local_failure)?;
        if events.is_empty() {
            return Ok(held);
        }
        let batch = EventBatch {
            events: within_blob_cap(events),
        };
        let stored = match client.push_events(token, &batch).await {
            Ok(stored) => stored,
            Err(error)
                if error.kind() == Some(ErrorKind::EnvelopeTooLarge) && batch.events.len() > 1 =>
            {
                at_most = (batch.events.len() / 2).max(1);
                continue;
            }
            Err(error) => return Err(failed(&error, server)),
        };
        if stored.held <= held {
            return Err(Trouble::Problem(
                "The Sync server took none of this Machine's events. It tries again shortly."
                    .to_owned(),
            ));
        }
        held = stored.held;
    }
}

/// The start of `events` that names no more blobs than the server takes in
/// one batch, and at least the first event, which the server judges alone.
fn within_blob_cap(mut events: Vec<WireEvent>) -> Vec<WireEvent> {
    let mut blobs = 0;
    let fits = events
        .iter()
        .take_while(|event| {
            blobs += event.blobs.len();
            blobs <= MAX_BATCH_BLOBS
        })
        .count();
    events.truncate(fits.max(1));
    events
}

/// `error`, of the server at `server`, as what stops a round. Returns it.
fn failed(error: &SyncError, server: &ServerAddress) -> Trouble {
    if error.is_signed_out() {
        return Trouble::SignedOut;
    }
    Trouble::Problem(match error.kind() {
        Some(ErrorKind::ClockAhead) => CLOCK_AHEAD.to_owned(),
        Some(ErrorKind::EventConflict) => EVENT_CONFLICT.to_owned(),
        _ => explain(error, server),
    })
}

/// A failure of this Machine's own history store, `error`. Returns the
/// trouble.
fn local_failure(error: StoreFailure) -> Trouble {
    tracing::error!(%error, "the history store failed during a sync round");
    Trouble::Problem(match error {
        StoreFailure::Store(StoreError::ConflictingEvent { id }) => format!(
            "An event from another Machine, number {} of {}, differs from the one this Machine \
             holds under the same number. Syncing stops until that is sorted out.",
            id.sequence, id.machine
        ),
        StoreFailure::Store(StoreError::EventOutOfSequence { .. }) => {
            "The Sync server sent events out of order. This Machine asks again shortly.".to_owned()
        }
        other => format!("Couldn't save the synced changes. ({other})"),
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_sync::client::{ServerAddress, SyncError};
    use ensemblr_sync::wire::{ErrorBody, ErrorKind, MAX_BATCH_BLOBS, WireEvent};

    use super::{Trouble, failed, restored_from_a_backup, shared_cursor_stalls, within_blob_cap};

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

    /// Fixing the clock doesn't change the time the refused changes carry.
    #[test]
    fn a_clock_ahead_says_changes_keep_their_time_until_the_real_time_passes_it() {
        let Trouble::Problem(problem) = failed(&refused(ErrorKind::ClockAhead), &server()) else {
            panic!("a refusal isn't a sign-out");
        };

        assert!(!problem.contains("Fix the clock"), "{problem}");
        assert!(problem.contains("keep that time"), "{problem}");
        assert!(
            problem.contains("once the real time has passed it"),
            "{problem}"
        );
    }

    #[test]
    fn a_conflict_says_to_sign_in_again() {
        let Trouble::Problem(problem) = failed(&refused(ErrorKind::EventConflict), &server())
        else {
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
        assert!(shared_cursor_stalls(2, None, None));
        assert!(!shared_cursor_stalls(2, None, Some(40)));
        assert!(!shared_cursor_stalls(0, None, None));
        assert!(!shared_cursor_stalls(2, Some(40), Some(41)));
        assert!(
            shared_cursor_stalls(2, Some(40), Some(40)),
            "a repeated page"
        );
        assert!(
            !shared_cursor_stalls(2, Some(40), Some(39)),
            "a Task shared since the last pull, its history cut short"
        );
        assert!(!shared_cursor_stalls(0, Some(40), Some(40)));
    }

    fn event_naming(sequence: u64, blobs: usize) -> WireEvent {
        let hashes: Vec<String> = (0..blobs)
            .map(|n| concierge_event::BlobHash::of(&n.to_le_bytes()).to_string())
            .collect();
        serde_json::from_value(serde_json::json!({
            "machine": "0190f0e2-6c1e-7b1a-9f00-000000000001",
            "sequence": sequence,
            "hlc": 1,
            "key": "k",
            "payload": "",
            "blobs": hashes,
        }))
        .unwrap()
    }

    #[test]
    fn a_batch_ends_before_the_event_that_passes_the_servers_blob_cap() {
        let half = MAX_BATCH_BLOBS / 2;
        let events = vec![
            event_naming(1, half),
            event_naming(2, half),
            event_naming(3, 1),
        ];

        let kept = within_blob_cap(events);

        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn an_event_over_the_cap_alone_is_still_sent_for_the_server_to_judge() {
        let kept = within_blob_cap(vec![
            event_naming(1, MAX_BATCH_BLOBS + 1),
            event_naming(2, 1),
        ]);

        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn a_signed_out_answer_signs_this_machine_out() {
        assert!(matches!(
            failed(&refused(ErrorKind::SignedOut), &server()),
            Trouble::SignedOut
        ));
    }

    #[test]
    fn an_unreachable_server_is_named_with_the_reason() {
        let error = SyncError::Unreachable {
            reason: "connection refused".to_owned(),
        };

        let Trouble::Problem(problem) = failed(&error, &server()) else {
            panic!("unreachable isn't a sign-out");
        };

        assert!(problem.contains("connection refused"), "{problem}");
    }
}
