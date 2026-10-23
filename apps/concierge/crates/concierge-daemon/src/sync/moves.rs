//! Moving a thing to another Account, or to This Machine only (ADR 0097).
//!
//! The store moves it at once: in one transaction it copies the thing's
//! events into the stream of the Account it goes to, turns the originals
//! into tombstones and notes what is left to do on the servers, under the
//! meta key `pending-moves:<from>` (`this-machine` or the first Account's
//! id). A worker does the rest in the background, and again after a
//! failure until it is done:
//!
//! 1. The files the moved events name reach the new Account's server. Their
//!    blobs are copied from the first server as the bytes it holds; what
//!    lived on This Machine only is sent up from disk, as a turn's end
//!    would send it.
//! 2. Once the new Account's server holds the moved events, the first
//!    server removes the thing for good (ADR 0079). Until then the first
//!    server's copy is the only one off this Machine.

mod servers;

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::{AccountChoice, AutomationId, ProjectId, RunMachines, SkillName, TaskId};
use concierge_event::{AutomationEvent, Event};
use concierge_protocol::{
    AccountMove, AccountThing, Failure, FailureKind, account_choice_word, parse_account_choice,
};
use concierge_store::{Moved, Store, StoreError, Thing};
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, OwnedMutexGuard};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::registry::{Registry, internal};
use crate::remembered::account::require_signed_in;
use crate::store::StoreFailure;
use crate::sync::ServerSession;

use servers::remove_things;

/// The meta key, one per Account a move left ([`pending_key`]), that holds
/// the moves whose work on the servers isn't done.
const PENDING_KEY: &str = "pending-moves";

/// How long the worker waits before it tries a move's server work again.
const RETRY_EVERY: Duration = Duration::from_secs(30);

/// Why a move into a locked Account is refused: its server would get
/// nothing, and the first server would keep the only copy (ADR 0098).
const TARGET_LOCKED: &str = "That Account is locked on this Machine: enter its Recovery key in \
    Settings first, then move things into it.";

/// What wakes the worker when a move is noted.
#[derive(Debug, Default)]
pub(crate) struct Moves {
    wake: Notify,
}

impl Moves {
    /// Has the worker look at the moves again: a server may hold more of
    /// a stream now, which a move waits for.
    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }
}

/// What is left to do on the servers for one move, as meta keeps it. Ids
/// are kept as text, as everywhere in meta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    /// Tells this move from the others noted under the same key.
    id: String,
    /// Where the things went, as `this-machine` or the Account's id.
    to: String,
    tasks: Vec<String>,
    projects: Vec<String>,
    automations: Vec<String>,
    skills: Vec<String>,
    /// Whether the files reached the new Account's server.
    #[serde(default)]
    files_sent: bool,
    /// How far the new Account's stream went once the move was in it: its
    /// server holds the moved events once it holds this far. `None` for a
    /// move noted before this was, which waits for all the stream holds now.
    #[serde(default)]
    through: Option<u64>,
}

impl Pending {
    fn of(moved: &Moved) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            to: account_choice_word(moved.to),
            tasks: moved.tasks.iter().map(ToString::to_string).collect(),
            projects: moved.projects.iter().map(ToString::to_string).collect(),
            automations: moved.automations.iter().map(ToString::to_string).collect(),
            skills: moved.skills.iter().map(ToString::to_string).collect(),
            files_sent: false,
            through: None,
        }
    }

    fn tasks(&self) -> Vec<TaskId> {
        parsed(&self.tasks)
    }

    fn projects(&self) -> Vec<ProjectId> {
        parsed(&self.projects)
    }

    /// Every thing the move carried, as the first server knows them.
    fn things(&self) -> Vec<Thing> {
        let skills = self
            .skills
            .iter()
            .filter_map(|name| SkillName::new(name).ok())
            .map(Thing::Skill);
        self.tasks()
            .into_iter()
            .map(Thing::Task)
            .chain(self.projects().into_iter().map(Thing::Project))
            .chain(
                parsed::<AutomationId>(&self.automations)
                    .into_iter()
                    .map(Thing::Automation),
            )
            .chain(skills)
            .collect()
    }
}

/// The ids among `words` that read as ids.
fn parsed<T: std::str::FromStr>(words: &[String]) -> Vec<T> {
    words.iter().filter_map(|word| word.parse().ok()).collect()
}

/// The meta key of the moves that left `from`.
fn pending_key(from: AccountChoice) -> String {
    format!("{PENDING_KEY}:{}", account_choice_word(from))
}

/// Moves what `request` names to its Account (ADR 0097): at once in the
/// store, then on the servers in the background. A moved Automation runs on
/// this Machine until the user picks its Run machines again.
///
/// # Errors
///
/// A [`Failure`] with the store's sentence when the move is refused: the
/// thing is in a Project, a Task in it is shared, it lives there already,
/// or that Account removed it for good before. Also for an Account this
/// Machine isn't signed in to.
pub(crate) async fn move_thing(registry: &Registry, request: AccountMove) -> Result<(), Failure> {
    let shared = &registry.shared;
    let lives_in = match &request.thing {
        AccountThing::Skill { from, .. } => Some(*from),
        _ => None,
    };
    let thing = thing_of(request.thing)?;
    let to = request.account;
    // Neither server could do its part: the move would be dropped.
    refuse_parked(shared, shared.store.home_now(&thing))?;
    refuse_parked(shared, to)?;
    require_signed_in(shared, to)?;
    if let Some(target) = shared.accounts.of(to)
        && target.keys().is_none()
    {
        return Err(Failure::new(FailureKind::InvalidRequest, TARGET_LOCKED));
    }
    let (moved, mut noted) = {
        // A pass over the files that read the first Account finishes, and
        // records what it sent, before the move copies the events.
        let _files = hold_files(registry, &thing).await;
        // A Project's deletion can't slip in between.
        let _alive = shared.project_deletions.read().await;
        shared
            .store
            .with(move |store| move_noting(store, &thing, lives_in, to))
            .await
            .map_err(refusal)?
    };
    tracing::info!(from = %moved.from, to = %moved.to, tasks = moved.tasks.len(), "moved a thing to another Account");
    // Read after the move's transaction; later writes only make it wait
    // for a little more.
    noted.through = target_last(registry, to).await;
    // The files go first, so the new Account's other Machines find them
    // when the moved events reach them; what fails now, the worker does.
    let mut sent = noted.clone();
    let files = send_files(registry, moved.from, &mut sent).await;
    let kept = match files {
        Err(Halt::Moot) => Some(None),
        _ => Some(Some(sent)),
    };
    if let Some(kept) = kept
        && let Err(error) = finish(registry, pending_key(moved.from), noted.id, kept).await
    {
        tracing::warn!(%error, "couldn't note how far a move got");
    }
    shared.store.tell_engines();
    run_here(registry, &moved).await;
    things_moved(registry, &moved).await;
    shared.moves.wake.notify_one();
    Ok(())
}

/// Refuses a move out of or into `side` while another Machine or the
/// server's operator has this Machine signed out of it (ADR 0097).
fn refuse_parked(shared: &crate::registry::Shared, side: AccountChoice) -> Result<(), Failure> {
    let AccountChoice::Account(account) = side else {
        return Ok(());
    };
    match shared.accounts.away_email(account) {
        Some(email) => Err(Failure::new(
            FailureKind::InvalidRequest,
            format!("Sign in to {email} again first, or remove it from this Machine."),
        )),
        None => Ok(()),
    }
}

/// Whether this Machine was signed out of `side` elsewhere, and keeps it.
fn is_parked(registry: &Registry, side: AccountChoice) -> bool {
    matches!(side, AccountChoice::Account(account) if registry.shared.accounts.is_away(account))
}

/// Holds the files of `thing` still: a Task's, or a Project's and those
/// of its Tasks.
async fn hold_files(registry: &Registry, thing: &Thing) -> Vec<OwnedMutexGuard<()>> {
    let files = &registry.shared.files;
    match thing {
        Thing::Task(task) => vec![files.lock_task(*task).await],
        Thing::Project(project) => {
            let project = *project;
            let tasks = registry
                .shared
                .store
                .read(move |reader| {
                    Ok(reader
                        .tasks()?
                        .into_iter()
                        .filter(|summary| summary.task.project() == Some(project))
                        .map(|summary| summary.task.id())
                        .collect::<Vec<_>>())
                })
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "couldn't read a moving Project's Tasks");
                    Vec::new()
                });
            let mut held = vec![files.lock_project(project).await];
            for task in tasks {
                held.push(files.lock_task(task).await);
            }
            held
        }
        Thing::Automation(_) | Thing::Skill(_) => Vec::new(),
    }
}

/// The store's thing for `thing`.
fn thing_of(thing: AccountThing) -> Result<Thing, Failure> {
    Ok(match thing {
        AccountThing::Task { id } => Thing::Task(id),
        AccountThing::Project { id } => Thing::Project(id),
        AccountThing::Automation { id } => Thing::Automation(id),
        AccountThing::Skill { id, .. } => Thing::Skill(
            SkillName::new(&id)
                .map_err(|error| Failure::new(FailureKind::InvalidRequest, error.to_string()))?,
        ),
    })
}

/// Moves `thing` to `to` and, in the same transaction, notes the move
/// among those that left where it lived. Returns what moved and the note.
fn move_noting(
    store: &mut Store,
    thing: &Thing,
    lives_in: Option<AccountChoice>,
    to: AccountChoice,
) -> Result<(Moved, Pending), StoreError> {
    let from = store.home(thing)?.unwrap_or(AccountChoice::ThisMachineOnly);
    check_lives_in(lives_in, from)?;
    let key = pending_key(from);
    let before = store.meta(&key)?;
    let mut noted = None;
    let moved = store.move_to_noting(thing, to, |moved| {
        let pending = Pending::of(moved);
        noted = Some(pending.clone());
        let mut list = read_list(before.as_deref());
        list.push(pending);
        match serde_json::to_string(&list) {
            Ok(value) => vec![(key, value)],
            Err(error) => {
                tracing::error!(%error, "couldn't note a move's work on the servers");
                Vec::new()
            }
        }
    })?;
    let noted = noted.ok_or_else(|| StoreError::Corrupt {
        reason: "a move went without its note".to_owned(),
    })?;
    Ok((moved, noted))
}

/// Refuses a Skill the request placed in another Account than the one the
/// store holds it in. Skills of one name share a scope, and the one saved
/// last is the one the store moves, so another Account's must not be moved
/// in its place.
fn check_lives_in(asked: Option<AccountChoice>, home: AccountChoice) -> Result<(), StoreError> {
    match asked {
        Some(asked) if asked != home => Err(StoreError::Unwritable {
            reason: format!(
                "the Skill in {asked} is not the one that loads: the one in {home} was changed \
                 last, so it is the one that moves"
            ),
        }),
        _ => Ok(()),
    }
}

/// The moves a meta value lists. One that can't be read lists none, which
/// is logged.
fn read_list(value: Option<&str>) -> Vec<Pending> {
    let Some(value) = value else {
        return Vec::new();
    };
    serde_json::from_str(value).unwrap_or_else(|error| {
        tracing::error!(%error, "couldn't read the moves left to finish on the servers");
        Vec::new()
    })
}

/// The refusal of a move, in the store's words.
fn refusal(failure: StoreFailure) -> Failure {
    match failure {
        StoreFailure::Store(StoreError::Unwritable { reason }) => Failure::new(
            FailureKind::InvalidRequest,
            format!("This can't move: {reason}."),
        ),
        other => internal(&other),
    }
}

/// Has every Automation `moved` carried run on this Machine, by the stream
/// of the Account it went to (ADR 0092, 0097).
async fn run_here(registry: &Registry, moved: &Moved) {
    let shared = &registry.shared;
    let here = shared
        .store
        .stream_for(moved.to)
        .unwrap_or_else(|| shared.store.machine());
    for &id in &moved.automations {
        let automation = shared.store.read(move |reader| reader.automation(id)).await;
        let automation = match automation {
            Ok(Some(automation)) => automation,
            Ok(None) => continue,
            Err(error) => {
                tracing::warn!(automation = %id, %error, "couldn't read a moved Automation");
                continue;
            }
        };
        let event: Event =
            AutomationEvent::Saved(automation.with_machines(RunMachines::one(here))).into();
        if let Err(error) = shared.store.append(vec![event]).await {
            tracing::warn!(automation = %id, %error, "couldn't have a moved Automation run here");
        }
    }
}

/// Tells the Tasks' actors and every subscriber what moved, as a batch
/// from another Machine does.
async fn things_moved(registry: &Registry, moved: &Moved) {
    let shared = &registry.shared;
    for &task in &moved.tasks {
        registry.remote_events(task, Vec::new(), true).await;
    }
    shared.publish_projects();
    shared.triggers.reload(None).await;
    shared.publish_automations();
    // Logged there; the next write or start tries again.
    let _ = crate::skills::write_out(shared).await;
}

/// Starts the worker that finishes moves on the servers: the ones noted
/// before the daemon started, each new one, and after a failure every
/// [`RETRY_EVERY`]. It runs until the daemon begins to stop.
pub(crate) fn spawn(registry: Arc<Registry>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut stopping = registry.shared.sync.stopping();
        loop {
            let left = settle(&registry).await;
            let retry = async {
                if left {
                    tokio::time::sleep(RETRY_EVERY).await;
                } else {
                    pending::<()>().await;
                }
            };
            tokio::select! {
                _ = stopping.changed() => break,
                () = registry.shared.moves.wake.notified() => {}
                () = retry => {}
            }
        }
    })
}

/// Does what can be done now of every move noted. Returns whether any is
/// left for later.
async fn settle(registry: &Registry) -> bool {
    let store = &registry.shared.store;
    let prefix = format!("{PENDING_KEY}:");
    let noted = match store
        .with(move |store| store.meta_with_prefix(&prefix))
        .await
    {
        Ok(noted) => noted,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the moves left to finish on the servers");
            return true;
        }
    };
    let mut left = false;
    for (key, value) in noted {
        let from = key
            .strip_prefix(PENDING_KEY)
            .and_then(|rest| rest.strip_prefix(':'))
            .and_then(parse_account_choice);
        let Some(from) = from else {
            tracing::warn!(%key, "ignored a note of moves this version can't read");
            continue;
        };
        for pending in read_list(Some(&value)) {
            let id = pending.id.clone();
            let (done, now) = advance(registry, from, pending.clone()).await;
            left |= !done;
            if done || now != pending {
                let kept = (!done).then_some(now);
                if let Err(error) = finish(registry, key.clone(), id, kept).await {
                    tracing::warn!(%error, "couldn't note how far a move got");
                    left = true;
                }
            }
        }
    }
    left
}

/// Replaces the move `id` noted under `key` with `kept`, or drops it with
/// `None`, leaving the moves noted since as they are.
async fn finish(
    registry: &Registry,
    key: String,
    id: String,
    kept: Option<Pending>,
) -> Result<(), StoreFailure> {
    registry
        .shared
        .store
        .with(move |store| {
            let mut list = read_list(store.meta(&key)?.as_deref());
            match kept {
                Some(kept) => {
                    for pending in &mut list {
                        if pending.id == id {
                            *pending = kept.clone();
                        }
                    }
                }
                None => list.retain(|pending| pending.id != id),
            }
            let value = if list.is_empty() {
                String::new()
            } else {
                serde_json::to_string(&list).map_err(|error| StoreError::Unwritable {
                    reason: error.to_string(),
                })?
            };
            store.append_with_meta(Vec::new(), &[(key.as_str(), value.as_str())])?;
            Ok(())
        })
        .await
}

/// Why a move's work on the servers stops for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Halt {
    /// There is nothing left to do: this Machine left an Account the move
    /// needs, and the first server keeps its copy.
    Moot,
    /// A server couldn't be used; the worker tries again.
    Later,
}

/// Takes `pending`, a move that left `from`, as far as it goes now.
/// Returns whether it is done, and what is left of it.
async fn advance(
    registry: &Registry,
    from: AccountChoice,
    mut pending: Pending,
) -> (bool, Pending) {
    match send_files(registry, from, &mut pending).await {
        Err(Halt::Moot) => return (true, pending),
        Err(Halt::Later) => return (false, pending),
        Ok(()) => {}
    }
    let source = match source_of(registry, from) {
        Ok(Some(source)) => source,
        Err(Halt::Later) => return (false, pending),
        Ok(None) | Err(Halt::Moot) => return (true, pending),
    };
    if !target_holds(registry, &pending).await {
        tracing::debug!("the first server keeps what moved until the new one holds it");
        return (false, pending);
    }
    match remove_things(&source, &pending.things()).await {
        Ok(()) => {
            tracing::info!(account = %source.account, "the first server removed what moved for good");
            (true, pending)
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't have the first server remove what moved yet");
            (false, pending)
        }
    }
}

/// How far the stream of `to` goes now; `None` for This Machine only, or
/// when it can't be read.
async fn target_last(registry: &Registry, to: AccountChoice) -> Option<u64> {
    let stream = registry.shared.store.stream_for(to)?;
    let AccountChoice::Account(_) = to else {
        return None;
    };
    match registry
        .shared
        .store
        .read(move |reader| reader.last_sequence(stream))
        .await
    {
        Ok(last) => Some(last),
        Err(error) => {
            tracing::warn!(%error, "couldn't read how far a move's new stream goes");
            None
        }
    }
}

/// Whether the server of the Account `pending` went to holds the moved
/// events, as its engine last heard. A move to This Machine only needs no
/// server.
async fn target_holds(registry: &Registry, pending: &Pending) -> bool {
    let Some(to) = parse_account_choice(&pending.to) else {
        return false;
    };
    let AccountChoice::Account(account) = to else {
        return true;
    };
    let through = match pending.through {
        Some(through) => Some(through),
        None => target_last(registry, to).await,
    };
    let Some(through) = through else {
        return false;
    };
    let held = registry
        .shared
        .sync
        .lane(account)
        .map_or(0, |lane| lane.standing().held);
    held >= through
}

/// The session of the Account a move left, `None` for This Machine only.
fn source_of(registry: &Registry, from: AccountChoice) -> Result<Option<ServerSession>, Halt> {
    let AccountChoice::Account(account) = from else {
        return Ok(None);
    };
    let Some(source) = crate::sync::session(&registry.shared, account) else {
        if registry.shared.accounts.is_away(account) {
            // Signed out elsewhere: the move goes on once it signs in again.
            return Err(Halt::Later);
        }
        tracing::info!(%account, "this Machine left the Account a move came from; its server keeps its copy");
        return Err(Halt::Moot);
    };
    Ok(Some(source))
}

/// Brings the files of `pending`, a move that left `from`, to its new
/// Account's server, unless they are there already, and marks them sent.
async fn send_files(
    registry: &Registry,
    from: AccountChoice,
    pending: &mut Pending,
) -> Result<(), Halt> {
    let Some(to) = parse_account_choice(&pending.to) else {
        tracing::warn!(to = %pending.to, "dropped a move to an Account this version can't read");
        return Err(Halt::Moot);
    };
    let source = source_of(registry, from)?;
    let target = crate::sync::session_in(&registry.shared, to);
    if target.is_none() && is_parked(registry, to) {
        return Err(Halt::Later);
    }
    if matches!(to, AccountChoice::Account(_)) && target.is_none() {
        // What moved went with that Account's sign-out; the first server
        // keeps the only copy left.
        tracing::info!(%to, "this Machine left the Account a move went to; the first server keeps its copy");
        return Err(Halt::Moot);
    }
    if pending.files_sent {
        return Ok(());
    }
    let sent = match (&source, &target) {
        (Some(source), Some(target)) => {
            servers::copy_blobs(&registry.shared, source, target, pending).await
        }
        (None, Some(_)) => servers::send_up(registry, pending).await,
        _ => Ok(()),
    };
    if let Err(error) = sent {
        tracing::warn!(%error, "couldn't bring a move's files to its new Account's server yet");
        return Err(Halt::Later);
    }
    pending.files_sent = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccountChoice, AccountId};

    use super::check_lives_in;

    fn account(n: u8) -> AccountChoice {
        let id: AccountId = format!("0190f0e2-6c1e-7b1a-9f00-0000000000a{n}")
            .parse()
            .unwrap();
        AccountChoice::Account(id)
    }

    #[test]
    fn a_skill_moves_only_from_the_account_the_store_holds_it_in() {
        // Two Accounts have a Skill of one name; the store holds the one saved last.
        assert!(check_lives_in(Some(account(1)), account(1)).is_ok());
        let refused = check_lives_in(Some(account(2)), account(1)).unwrap_err();
        assert!(refused.to_string().contains("not the one that loads"));
        // Things other than Skills name no Account.
        assert!(check_lives_in(None, account(1)).is_ok());
    }
}
