//! One sync round (ADR 0073, 0098): pull what the Account's other
//! Ensemblr Machines and its Collaborators wrote, open it and take it into
//! the log, apply what was removed for good, fold the Subjects it touched
//! again; then push what this Machine wrote, sealed. A server that says
//! this Machine's clock is ahead gets nothing more, but the round still
//! receives; one that holds more of this Machine's events than its log
//! does means the log was restored from a backup, and nothing is sent.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::sync::{SyncEvent, WorkspaceSync, fold};
use ensemblr_core::{AccountId, MachineId, WorkspaceId};
use ensemblr_crypto::{EventKey, PublicKey, seal_task_key};
use ensemblr_event::{Recorded, Subject};
use ensemblr_protocol::SyncStatus;
use ensemblr_sync::client::SyncError;
use ensemblr_sync::wire::{
    App, ErrorKind, EventBatch, Held, MAX_PULL_EVENTS, PullRequest, Pulled, SealedKeyFor, WireEvent,
};
use uuid::Uuid;

use super::meta::{self, REMOVED_AFTER, SHARED_APPLIED, meta_get, meta_number, meta_set};
use super::{Session, now_ms, remote, set_status_if_current, signed_out_if_current};
use crate::shared::Shared;
use crate::store::{Store, StoreError};
use crate::sync::envelope::{Keyring, id_of, parse_key};
use crate::sync::port::SyncProblem;

/// The most events one push sends.
const PUSH_EVENTS: usize = MAX_PULL_EVENTS;

/// About the most bytes of payload one push sends: sealed and in base64,
/// with their envelopes, well under the server's limit on a batch.
const PUSH_BYTES: usize = 16 * 1024 * 1024;

/// The `sync_meta` key prefix of the keys other Accounts sealed to this
/// one: `key/<subject>/<epoch>`.
const HELD_KEY: &str = "key/";

/// The `sync_meta` key prefix of a Subject's newest epoch here.
const EPOCH: &str = "epoch/";

/// The `sync_meta` key prefix of the keys one of this Machine's events
/// seals to Collaborators: `sealed/<sequence>`.
const SEALED: &str = "sealed/";

/// How far a round's push got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sent {
    /// Everything went up.
    All,
    /// The server says this Machine's clock is ahead of its own.
    ClockAhead,
    /// The server holds more of this Machine's events than the log.
    Restored,
}

/// Runs a round now, or waits for the one that runs and then runs one.
///
/// # Errors
///
/// The [`SyncProblem`] that stopped it; the status says it too.
pub(crate) async fn round(shared: &Arc<Shared>) -> Result<(), SyncProblem> {
    let engine = &shared.sync.engine;
    let _one = engine.rounds.lock().await;
    let session = engine.session().ok_or(SyncProblem::NotSignedIn)?;
    let before = engine.status();
    if !set_status_if_current(shared, &session, SyncStatus::Syncing) {
        return Err(SyncProblem::NotSignedIn);
    }
    let result = run(shared, &session).await;
    let status = match &result {
        Ok(Sent::All) => SyncStatus::Synced { at: now_ms() },
        Ok(Sent::ClockAhead) => SyncStatus::ClockAhead,
        Ok(Sent::Restored) => SyncStatus::RestoredFromBackup,
        Err(SyncProblem::NotSignedIn) => {
            if signed_out_if_current(shared, &session, SyncStatus::SignedOutElsewhere) {
                tracing::warn!("another Machine signed this one out");
            }
            return Err(SyncProblem::NotSignedIn);
        }
        Err(SyncProblem::Offline | SyncProblem::Timeout) => match before {
            SyncStatus::Offline { since } => SyncStatus::Offline { since },
            _ => SyncStatus::Offline { since: now_ms() },
        },
        Err(SyncProblem::ServerTooOld) => SyncStatus::ServerTooOld,
        Err(problem) => {
            tracing::warn!(%problem, "a sync round failed");
            match before {
                SyncStatus::Syncing => SyncStatus::Offline { since: now_ms() },
                other => other,
            }
        }
    };
    let _ = set_status_if_current(shared, &session, status);
    result.map(drop)
}

async fn run(shared: &Arc<Shared>, session: &Session) -> Result<Sent, SyncProblem> {
    if !session.checked.load(Ordering::Acquire) {
        let info = session.client.server_info().await.map_err(problem)?;
        if !info.apps.contains(&App::Ensemblr) {
            return Err(SyncProblem::ServerTooOld);
        }
        if let Some(max_file) = info.max_file {
            session.max_file.store(max_file, Ordering::Release);
        }
        session.checked.store(true, Ordering::Release);
    }
    let yours = pull(shared, session).await?;
    let machines = session
        .client
        .account(&session.token)
        .await
        .map_err(problem)?;
    super::set_machines(shared, machines.machines);
    push(shared, session, yours).await
}

/// What a request to the server that failed is to the parts.
pub(super) fn problem(error: SyncError) -> SyncProblem {
    match error {
        SyncError::Unreachable { .. } => SyncProblem::Offline,
        SyncError::Local { reason } => SyncProblem::Io(reason),
        SyncError::Refused(body) => match body.kind {
            ErrorKind::SignedOut => SyncProblem::NotSignedIn,
            ErrorKind::AccountFull => SyncProblem::AccountFull,
            _ => SyncProblem::Refused(body.message),
        },
        SyncError::NotSyncServer { .. } | SyncError::UnsupportedApi { .. } => {
            SyncProblem::ServerTooOld
        }
    }
}

/// Runs `work` on the store off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    shared: &Arc<Shared>,
    work: impl FnOnce(&mut Store) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, SyncProblem> {
    let shared = Arc::clone(shared);
    tokio::task::spawn_blocking(move || work(&mut shared.state.store()))
        .await
        .map_err(|error| SyncProblem::Io(error.to_string()))?
        .map_err(|error| SyncProblem::Io(error.to_string()))
}

/// What a page of a pull came to once opened.
struct Opened {
    events: Vec<Recorded<String>>,
    /// The ids of `events`' envelopes.
    ids: Vec<(MachineId, u64)>,
    waiting: Vec<Incoming>,
    keys: Vec<(Uuid, u32, EventKey)>,
    /// The newest epoch of each Subject this Account's own Machines sealed
    /// in.
    epochs: HashMap<Uuid, u32>,
}

/// Pulls every page the server has: the server's count of this Machine's
/// own events.
async fn pull(shared: &Arc<Shared>, session: &Session) -> Result<u64, SyncProblem> {
    let mut seen: HashMap<MachineId, u64> = HashMap::new();
    let mut touched: Vec<Subject> = Vec::new();
    let yours = loop {
        let request = pull_request(shared, session.file.machine, &seen).await?;
        let answer = session
            .client
            .pull(&session.token, &request)
            .await
            .map_err(problem)?;
        for wire in every_event(&answer) {
            let held = seen.entry(wire.machine).or_default();
            *held = (*held).max(wire.sequence);
        }
        let opened = open_page(shared, session, &answer).await?;
        let (more, yours) = (answer.more, answer.yours);
        if answer.shared_through.is_some() {
            shared.sync.engine.with(|inner| inner.shares = true);
        }
        let page = blocking(shared, move |store| take_in(store, &answer, &opened)).await?;
        add_touched(&mut touched, page);
        if !more {
            break yours;
        }
    };
    let retried = retry_waiting(shared, session).await?;
    add_touched(&mut touched, retried);
    let workspaces: Vec<WorkspaceId> = touched
        .iter()
        .filter(|subject| subject.kind == events::WORKSPACE)
        .map(|subject| WorkspaceId::from_uuid(subject.id))
        .collect();
    let refolded = Arc::clone(shared);
    tokio::task::spawn_blocking(move || remote::refold(&refolded, &touched))
        .await
        .map_err(|error| SyncProblem::Io(error.to_string()))?
        .map_err(|error| SyncProblem::Io(error.to_string()))?;
    // A Hand-over asked for, or a lease released, reaches the lease now
    // rather than at its next renewal; what the server removed for good,
    // the hand-over forgets.
    for workspace in workspaces {
        let id = workspace.to_string();
        let removed = shared
            .state
            .store()
            .read(|connection| meta::is_removed(connection, &id));
        if removed.unwrap_or(false) {
            crate::handover::forget(shared, workspace).await;
        } else {
            crate::lease::nudge(shared, workspace);
        }
    }
    shared.sync.engine.with(|inner| inner.yours = Some(yours));
    Ok(yours)
}

fn add_touched(touched: &mut Vec<Subject>, more: Vec<Subject>) {
    for subject in more {
        if !touched.contains(&subject) {
            touched.push(subject);
        }
    }
}

/// What this Machine asks for next: how far it holds each other Machine's
/// events (the log's, the envelopes that wait and what this round `seen`
/// already, tombstones included), and the shared page and the removal it
/// applied last.
async fn pull_request(
    shared: &Arc<Shared>,
    own: MachineId,
    seen: &HashMap<MachineId, u64>,
) -> Result<PullRequest, SyncProblem> {
    let (mut holds, shared_applied, removed_after) = blocking(shared, |store| {
        let mut holds: HashMap<MachineId, u64> = store.holds()?.into_iter().collect();
        store.read(|connection| {
            raise(&mut holds, meta::waiting_heads(connection)?);
            Ok((
                holds,
                meta_number(connection, SHARED_APPLIED)?,
                meta_number(connection, REMOVED_AFTER)?,
            ))
        })
    })
    .await?;
    raise(
        &mut holds,
        seen.iter().map(|(machine, sequence)| (*machine, *sequence)),
    );
    holds.remove(&own);
    Ok(PullRequest {
        holds: holds
            .into_iter()
            .map(|(machine, sequence)| Held { machine, sequence })
            .collect(),
        shared_applied,
        removed_after,
    })
}

/// `holds`, each at least what `more` says.
fn raise(holds: &mut HashMap<MachineId, u64>, more: impl IntoIterator<Item = (MachineId, u64)>) {
    for (machine, sequence) in more {
        let held = holds.entry(machine).or_default();
        *held = (*held).max(sequence);
    }
}

fn every_event(answer: &Pulled) -> impl Iterator<Item = &WireEvent> {
    answer
        .events
        .iter()
        .chain(answer.shared.iter().map(|shared| &shared.event))
}

/// The keys other Accounts sealed to this one, as the store keeps them.
fn held_keys(store: &Store) -> Result<HashMap<(Uuid, u32), EventKey>, StoreError> {
    store.read(|connection| {
        let mut statement =
            connection.prepare_cached("SELECT key, value FROM sync_meta WHERE key LIKE 'key/%'")?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(name, value)| {
                let (subject, epoch) = name.strip_prefix(HELD_KEY)?.split_once('/')?;
                let key = EventKey::from_base64(&value).ok()?;
                Some(((subject.parse().ok()?, epoch.parse().ok()?), key))
            })
            .collect())
    })
}

/// The public key of `account`, as the server gives it: `None` for an
/// Account the server doesn't know or that has none.
async fn public_key(
    session: &Session,
    account: AccountId,
) -> Result<Option<PublicKey>, SyncProblem> {
    match session.client.account_by_id(&session.token, account).await {
        Ok(info) => Ok(info
            .public_key
            .and_then(|text| PublicKey::from_base64(&text).ok())),
        Err(error) if error.kind() == Some(ErrorKind::NotFound) => {
            tracing::warn!(%account, "the server knows no such Account");
            Ok(None)
        }
        Err(error) => Err(problem(error)),
    }
}

/// Opens a page: its events, with the Account that wrote each for those
/// another Account shares with this one.
async fn open_page(
    shared: &Arc<Shared>,
    session: &Session,
    answer: &Pulled,
) -> Result<Opened, SyncProblem> {
    let incoming: Vec<Incoming> = answer
        .events
        .iter()
        .map(|wire| (wire.clone(), None))
        .chain(
            answer
                .shared
                .iter()
                .map(|shared_event| (shared_event.event.clone(), Some(shared_event.account))),
        )
        .collect();
    open_all(shared, session, incoming).await
}

/// An event a pull brought, and the Account that wrote it when it is
/// another's.
type Incoming = (WireEvent, Option<AccountId>);

/// Opens `incoming`: first the keys the owners of Workspaces shared with
/// this Account sealed to it, then every event. What doesn't open waits.
async fn open_all(
    shared: &Arc<Shared>,
    session: &Session,
    incoming: Vec<Incoming>,
) -> Result<Opened, SyncProblem> {
    let held = blocking(shared, |store| held_keys(store)).await?;
    let account = session.file.account;
    let mut keyring = Keyring::new((account, &session.key, &session.pair), held);
    let mut opened = Opened {
        events: Vec::new(),
        ids: Vec::new(),
        waiting: Vec::new(),
        keys: Vec::new(),
        epochs: HashMap::new(),
    };
    let mut publics: HashMap<AccountId, Option<PublicKey>> = HashMap::new();
    for (wire, sender) in &incoming {
        let Some(sender) = *sender else {
            if let (Some(id), Some((_, epoch))) = (wire.task, parse_key(&wire.key)) {
                let newest = opened.epochs.entry(id).or_default();
                *newest = (*newest).max(epoch);
            }
            continue;
        };
        let mine = wire.sealed.iter().any(|sealed| sealed.account == account);
        if !mine || (wire.invites.is_none() && wire.removes.is_none()) {
            continue;
        }
        let public = if let Some(public) = publics.get(&sender) {
            *public
        } else {
            let public = public_key(session, sender).await?;
            publics.insert(sender, public);
            public
        };
        let (Some(public), Some(id)) = (public, wire.task) else {
            continue;
        };
        for (epoch, key) in keyring.unseal(wire, &public, false) {
            opened.keys.push((id, epoch, key));
        }
    }
    for (wire, sender) in incoming {
        if wire.tombstone {
            continue;
        }
        match keyring.open(&wire) {
            Some(event) => {
                opened.ids.push(id_of(&wire));
                opened.events.push(event);
            }
            None => opened.waiting.push((wire, sender)),
        }
    }
    Ok(opened)
}

/// Takes a page into the store in one write each for the log and the
/// local tables: the Subjects it touched.
fn take_in(
    store: &mut Store,
    answer: &Pulled,
    opened: &Opened,
) -> Result<Vec<Subject>, StoreError> {
    let mut touched = store.ingest(&opened.events)?;
    let removed: Vec<(Subject, String)> = answer
        .removed
        .iter()
        .filter_map(|id| {
            let kind = events::KINDS.into_iter().find(|kind| {
                store
                    .subject_events(Subject {
                        kind: *kind,
                        id: *id,
                    })
                    .is_ok_and(|events| !events.is_empty())
            })?;
            Some((Subject { kind, id: *id }, id.to_string()))
        })
        .collect();
    store.local(|transaction| {
        keep(transaction, opened)?;
        // The Workspace each blob of another Account's event is in, so a
        // download asks for that Account's copy, after a restart too.
        for wire in answer.shared.iter().map(|shared_event| &shared_event.event) {
            if let Some(task) = wire.task {
                for blob in &wire.blobs {
                    meta_set(transaction, &meta::blob_key(blob), &task.to_string())?;
                }
            }
        }
        // Another app's ids are no Subject here, and change nothing.
        let now = now_ms();
        for (subject, id) in &removed {
            meta::remove(transaction, subject.kind.as_str(), id, now)?;
        }
        if let Some(through) = answer.shared_through.filter(|_| !answer.shared.is_empty()) {
            meta_set(transaction, SHARED_APPLIED, &through.to_string())?;
        }
        if let Some(through) = answer.removed_through {
            meta_set(transaction, REMOVED_AFTER, &through.to_string())?;
        }
        Ok(())
    })?;
    for (subject, _) in removed {
        if !touched.contains(&subject) {
            touched.push(subject);
        }
    }
    Ok(touched)
}

/// The newest epoch of `id` here, at least `epoch`.
fn raise_epoch(
    transaction: &rusqlite::Transaction<'_>,
    id: Uuid,
    epoch: u32,
) -> Result<(), StoreError> {
    let name = format!("{EPOCH}{id}");
    let current = meta_get(transaction, &name)?
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    if epoch > current {
        meta_set(transaction, &name, &epoch.to_string())?;
    }
    Ok(())
}

/// Keeps what opening a page or the waiting envelopes found beyond its
/// events: the envelopes that still wait, the keys sealed to this Account,
/// and the epochs this Account's other Machines sealed in.
fn keep(transaction: &rusqlite::Transaction<'_>, opened: &Opened) -> Result<(), StoreError> {
    for (wire, sender) in &opened.waiting {
        meta::wait(transaction, wire, *sender)?;
    }
    for (id, epoch, key) in &opened.keys {
        meta_set(
            transaction,
            &format!("{HELD_KEY}{id}/{epoch}"),
            &key.to_base64(),
        )?;
    }
    for (id, epoch) in &opened.epochs {
        raise_epoch(transaction, *id, *epoch)?;
    }
    Ok(())
}

/// Opens the envelopes that waited, with the keys held now and those they
/// carry: the Subjects those that opened touched.
async fn retry_waiting(
    shared: &Arc<Shared>,
    session: &Session,
) -> Result<Vec<Subject>, SyncProblem> {
    let waiting = blocking(shared, |store| store.read(meta::waiting)).await?;
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let opened = open_all(shared, session, waiting).await?;
    if opened.ids.is_empty() {
        return Ok(Vec::new());
    }
    blocking(shared, move |store| {
        let touched = store.ingest(&opened.events)?;
        store.local(|transaction| {
            keep(transaction, &opened)?;
            for id in &opened.ids {
                meta::unwait(transaction, *id)?;
            }
            Ok(())
        })?;
        Ok(touched)
    })
    .await
}

/// What sealing one of this Machine's events takes beyond the event: its
/// epoch, and the keys it hands to Collaborators.
struct Plan {
    epoch: u32,
    sealed: Vec<SealedKeyFor>,
}

/// Pushes this Machine's events past `yours`, what the server holds.
async fn push(shared: &Arc<Shared>, session: &Session, yours: u64) -> Result<Sent, SyncProblem> {
    let last = blocking(shared, |store| store.last_own()).await?;
    if yours > last {
        tracing::error!(
            yours,
            last,
            "the server holds more of this Machine's events than its log: restored from a backup?"
        );
        return Ok(Sent::Restored);
    }
    let mut sent = yours;
    let held = blocking(shared, |store| held_keys(store)).await?;
    let keyring = Keyring::new((session.file.account, &session.key, &session.pair), held);
    loop {
        let batch = blocking(shared, move |store| {
            store.own_after(sent, PUSH_EVENTS, PUSH_BYTES)
        })
        .await?;
        if batch.is_empty() {
            return Ok(Sent::All);
        }
        let plans = plans(shared, session, &keyring, &batch).await?;
        let wires = batch
            .iter()
            .zip(plans)
            .map(|(event, plan)| keyring.seal(event, plan.epoch, plan.sealed))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| SyncProblem::Io(error.to_string()))?;
        match session
            .client
            .push_events(&session.token, &EventBatch { events: wires })
            .await
        {
            Ok(stored) => {
                sent = stored.held;
                shared.sync.engine.with(|inner| inner.yours = Some(sent));
            }
            Err(error) if error.kind() == Some(ErrorKind::ClockAhead) => {
                tracing::warn!(
                    "the server's clock is behind this Machine's; sending nothing until it isn't"
                );
                return Ok(Sent::ClockAhead);
            }
            Err(error) => return Err(problem(error)),
        }
    }
}

/// The epoch each of `batch` is sealed in and the keys it seals, kept the
/// first time, in one write, so a retry seals the same bytes. A removal
/// starts a new epoch of its Workspace.
async fn plans(
    shared: &Arc<Shared>,
    session: &Session,
    keyring: &Keyring<'_>,
    batch: &[Recorded<String>],
) -> Result<Vec<Plan>, SyncProblem> {
    let wanted: Vec<(u64, Option<Subject>, bool, u32)> = batch
        .iter()
        .map(|event| {
            let removal = matches!(
                membership(event),
                Some(SyncEvent::CollaboratorRemoved { .. })
            );
            let held = event
                .subject
                .and_then(|subject| keyring.held_epoch(subject.id))
                .unwrap_or(0);
            (event.id.sequence, event.subject, removal, held)
        })
        .collect();
    let known = blocking(shared, move |store| epochs(store, &wanted)).await?;
    let mut plans = Vec::with_capacity(batch.len());
    for (event, (epoch, sealed)) in batch.iter().zip(known) {
        let sealed = match (sealed, event.subject, membership(event)) {
            (Some(text), _, _) => {
                serde_json::from_str(&text).map_err(|error| SyncProblem::Io(error.to_string()))?
            }
            (None, Some(subject), Some(sync)) => {
                seal_keys(shared, session, keyring, (event, subject, epoch), sync).await?
            }
            (None, _, _) => Vec::new(),
        };
        plans.push(Plan { epoch, sealed });
    }
    Ok(plans)
}

/// Each event's epoch, from `event_epochs` or, the first time, from its
/// Subject's newest (one more for a removal), kept; and the keys it sealed
/// already, if it did.
fn epochs(
    store: &mut Store,
    wanted: &[(u64, Option<Subject>, bool, u32)],
) -> Result<Vec<(u32, Option<String>)>, StoreError> {
    let mut found = Vec::with_capacity(wanted.len());
    store.local(|transaction| {
        for (sequence, subject, removal, held) in wanted {
            let sealed = meta_get(transaction, &format!("{SEALED}{sequence}"))?;
            if let Some(epoch) = meta::epoch_of(transaction, *sequence)? {
                found.push((epoch, sealed));
                continue;
            }
            let Some(subject) = subject else {
                meta::set_epoch(transaction, *sequence, 0)?;
                found.push((0, sealed));
                continue;
            };
            let current = meta_get(transaction, &format!("{EPOCH}{}", subject.id))?
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0)
                .max(*held);
            let epoch = if *removal { current + 1 } else { current };
            meta::set_epoch(transaction, *sequence, epoch)?;
            raise_epoch(transaction, subject.id, epoch)?;
            found.push((epoch, sealed));
        }
        Ok(())
    })?;
    Ok(found)
}

/// The keys an invitation or a removal seals, kept: to the invited
/// Account, every epoch so far; at a removal, the new epoch to each
/// Collaborator who stays.
async fn seal_keys(
    shared: &Arc<Shared>,
    session: &Session,
    keyring: &Keyring<'_>,
    (event, subject, epoch): (&Recorded<String>, Subject, u32),
    sync: SyncEvent,
) -> Result<Vec<SealedKeyFor>, SyncProblem> {
    let recipients: Vec<(AccountId, Vec<u32>)> = match sync {
        SyncEvent::CollaboratorInvited { account, .. } => vec![(account, (0..=epoch).collect())],
        SyncEvent::CollaboratorRemoved { account } => {
            staying(shared, subject, event.id.sequence, account)
                .await?
                .into_iter()
                .map(|staying| (staying, vec![epoch]))
                .collect()
        }
        _ => Vec::new(),
    };
    let mut sealed = Vec::new();
    for (account, epochs) in recipients {
        let Some(public) = public_key(session, account).await? else {
            continue;
        };
        for epoch in epochs {
            let key = keyring.key(Some(subject.kind), subject.id, epoch);
            match seal_task_key(&session.pair, &public, subject.id, epoch, &key) {
                Ok(key) => sealed.push(SealedKeyFor {
                    account,
                    epoch,
                    key: key.to_base64(),
                }),
                Err(error) => tracing::warn!(%account, %error, "couldn't seal a Workspace key"),
            }
        }
    }
    let text =
        serde_json::to_string(&sealed).map_err(|error| SyncProblem::Io(error.to_string()))?;
    let sequence = event.id.sequence;
    blocking(shared, move |store| {
        store.local(|transaction| meta_set(transaction, &format!("{SEALED}{sequence}"), &text))
    })
    .await?;
    Ok(sealed)
}

/// The invitation or removal `event` is, if it is one.
fn membership(event: &Recorded<String>) -> Option<SyncEvent> {
    if event.subject?.kind != events::WORKSPACE {
        return None;
    }
    match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload).ok()? {
        WorkspaceEvent::Sync(
            sync @ (SyncEvent::CollaboratorInvited { .. } | SyncEvent::CollaboratorRemoved { .. }),
        ) => Some(sync),
        _ => None,
    }
}

/// The Collaborators of `subject` who stay when `removed` goes, as its
/// events before this Machine's event `sequence` say.
async fn staying(
    shared: &Arc<Shared>,
    subject: Subject,
    sequence: u64,
    removed: AccountId,
) -> Result<Vec<AccountId>, SyncProblem> {
    let own = shared.state.store().machine();
    blocking(shared, move |store| {
        let mut state = WorkspaceSync::default();
        for event in store.subject_events(subject)? {
            if event.id.machine == own && event.id.sequence >= sequence {
                break;
            }
            if let Ok(WorkspaceEvent::Sync(sync)) =
                ensemblr_event::from_json::<WorkspaceEvent>(&event.payload)
            {
                state = fold(state, event.id, &sync);
            }
        }
        Ok(state
            .collaborators
            .into_iter()
            .filter(|(account, collaborator)| *account != removed && !collaborator.removed)
            .map(|(account, _)| account)
            .collect())
    })
    .await
}

#[cfg(test)]
mod tests;
