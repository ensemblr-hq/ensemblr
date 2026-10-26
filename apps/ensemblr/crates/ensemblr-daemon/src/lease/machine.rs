//! The Workspace lease's states (the plan's §2.3) and the one task per
//! Workspace that moves between them while it holds, asks or restores.
//!
//! - A change here with no lease claims it ([`guard`]): `Granted` holds
//!   it, after restoring another Machine's newer part first; `Taken` is
//!   Elsewhere, where a message parks and asks and the rest is refused.
//! - Held: renewed every [`RENEW_EVERY`]; a Hand-over another Machine
//!   asked for waits until nothing runs here (stopping the work first
//!   when it asked to), then Releasing: the last part, a round so its
//!   events reach the server, then the release (Concierge ADR 0077).
//!   `Lost` stops the work and keeps it as an Orphaned ref. A server out
//!   of reach for [`UNREACHABLE`] shows the Workspace unsynced while work
//!   goes on here.
//! - Asking: the claim again every [`HELD_RETRY`], or when woken;
//!   `Granted` is Moving: a round, the holder's release taken in, the
//!   newest parts applied, then Held and the parked messages sent.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::followup::Disposition;
use ensemblr_core::sync::{HandOver, SyncEvent};
use ensemblr_core::{EmailAddress, MachineId, WorkspaceId};
use ensemblr_event::EventId;
use ensemblr_protocol::{Failure, MachineApp, MachineView, Response, SyncFailure};
use tokio::sync::Notify;
use tokio::time::Instant;

use super::fold::Folded;
use super::guard::{Change, Kind};
use super::host::Host;
use crate::handover::PartReason;
use crate::sync::port::{Claim, Holder, LEASE, RENEW_EVERY, SyncPort as _, SyncProblem};

/// How often a Machine that waits for a lease claims again, in case it
/// missed the push that it was let go.
pub(crate) const HELD_RETRY: Duration = Duration::from_secs(30);

/// How long the server is out of reach before a held Workspace shows
/// unsynced.
pub(crate) const UNREACHABLE: Duration = Duration::from_secs(20);

/// How soon a renewal or a release the server didn't answer is tried
/// again.
const OFFLINE_RETRY: Duration = Duration::from_secs(10);

/// How long the last part's events have to reach the server.
const PUSH_WITHIN: Duration = Duration::from_secs(10);

/// How long a claimer waits for the holder's release to arrive.
const INGEST_WITHIN: Duration = Duration::from_secs(20);

/// The pause between two rounds while a claimer waits for it.
const INGEST_PAUSE: Duration = Duration::from_secs(1);

/// How soon a Hand-over that waits on a busy holder looks again: a run
/// script's end tells no feed.
const WAIT_RECHECK: Duration = Duration::from_secs(2);

/// Where a Workspace's lease stands on this Machine. A Workspace with no
/// phase has no lease here; its events say who has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Phase {
    /// This Machine holds it, under lease number `lease`.
    Held {
        /// The lease's number.
        lease: u64,
    },
    /// This Machine gives it up to the Machine that asked.
    Releasing {
        /// The lease's number.
        lease: u64,
        /// The Hand-over it answers.
        to: HandOver,
        /// Whether the last part and the release are recorded.
        written: bool,
    },
    /// This Machine has it and brings the Workspace here.
    Moving {
        /// The lease's number.
        lease: u64,
        /// The Machine it comes from, if one is known.
        from: Option<MachineId>,
        /// Whether that Machine's lease timed out, so no release comes.
        cut_off: bool,
    },
    /// This Machine asked for it and waits.
    Asking {
        /// The Machine that holds it, once known.
        holder: Option<Holder>,
        /// Whether the holder stops its work first.
        stop: bool,
    },
    /// Another Machine holds it.
    Elsewhere {
        /// It.
        holder: Holder,
    },
    /// The server was out of reach when this Machine claimed it: work
    /// runs here, and the next change claims again.
    Unleased,
}

impl Phase {
    /// Whether a task runs for it.
    const fn moves(&self) -> bool {
        matches!(
            self,
            Self::Held { .. } | Self::Releasing { .. } | Self::Moving { .. } | Self::Asking { .. }
        )
    }
}

/// One Workspace's lease on this Machine.
#[derive(Debug, Default)]
struct Entry {
    phase: Option<Phase>,
    wake: Arc<Notify>,
    actor: bool,
    /// The server has been out of reach for [`UNREACHABLE`].
    unreachable: bool,
    /// The Hand-over whose release failed: it isn't tried again.
    failed_for: Option<EventId>,
    /// The Hand-over whose "stop" this Machine did.
    stopped_for: Option<EventId>,
}

/// Every Workspace's lease on this Machine, and the Machines' names.
#[derive(Debug, Default)]
pub(crate) struct Table {
    entries: Mutex<HashMap<WorkspaceId, Entry>>,
    names: Mutex<HashMap<MachineId, (String, Option<EmailAddress>)>>,
    /// Held while a change claims a lease, so two don't.
    claims: tokio::sync::Mutex<()>,
}

/// A Workspace's lease, as the views read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    /// Its phase.
    pub(crate) phase: Phase,
    /// The server has been out of reach for a while.
    pub(crate) unreachable: bool,
}

impl Table {
    fn with<T>(&self, workspace: WorkspaceId, work: impl FnOnce(&mut Entry) -> T) -> T {
        let mut entries = crate::state::lock(&self.entries);
        work(entries.entry(workspace).or_default())
    }

    /// `workspace`'s phase.
    pub(crate) fn phase(&self, workspace: WorkspaceId) -> Option<Phase> {
        crate::state::lock(&self.entries)
            .get(&workspace)
            .and_then(|entry| entry.phase.clone())
    }

    /// Every Workspace with a phase.
    pub(crate) fn snapshots(&self) -> HashMap<WorkspaceId, Snapshot> {
        crate::state::lock(&self.entries)
            .iter()
            .filter_map(|(id, entry)| {
                let phase = entry.phase.clone()?;
                Some((
                    *id,
                    Snapshot {
                        phase,
                        unreachable: entry.unreachable,
                    },
                ))
            })
            .collect()
    }

    fn set(&self, workspace: WorkspaceId, phase: Phase) {
        self.with(workspace, |entry| {
            if !matches!(phase, Phase::Held { .. }) {
                entry.unreachable = false;
            }
            entry.phase = Some(phase);
        });
    }

    fn forget(&self, workspace: WorkspaceId) {
        self.with(workspace, |entry| {
            entry.phase = None;
            entry.unreachable = false;
        });
    }

    /// Wakes `workspace`'s task, if it has one.
    pub(crate) fn wake(&self, workspace: WorkspaceId) {
        if let Some(entry) = crate::state::lock(&self.entries).get(&workspace) {
            entry.wake.notify_one();
        }
    }

    /// Whether a task should start for `workspace`: none runs yet.
    fn start_actor(&self, workspace: WorkspaceId) -> bool {
        self.with(workspace, |entry| {
            !std::mem::replace(&mut entry.actor, true)
        })
    }

    /// Whether `workspace`'s task ends: its phase needs none now.
    fn actor_done(&self, workspace: WorkspaceId) -> bool {
        self.with(workspace, |entry| {
            let done = !entry.phase.as_ref().is_some_and(Phase::moves);
            if done {
                entry.actor = false;
            }
            done
        })
    }

    /// Notes whether the server is out of reach: whether that changed.
    fn set_unreachable(&self, workspace: WorkspaceId, unreachable: bool) -> bool {
        self.with(workspace, |entry| {
            std::mem::replace(&mut entry.unreachable, unreachable) != unreachable
        })
    }

    pub(crate) fn remember(&self, holder: &Holder) {
        let mut names = crate::state::lock(&self.names);
        // A Hand-over names no address: keep what the server said of it.
        let email = holder.email.clone().or_else(|| {
            names
                .get(&holder.machine)
                .and_then(|(_, email)| email.clone())
        });
        names.insert(holder.machine, (holder.name.clone(), email));
    }

    /// `machine` as the views show it, by the name the server or a
    /// Hand-over gave it.
    pub(crate) fn machine(&self, machine: MachineId, folded: &Folded) -> MachineView {
        let known = crate::state::lock(&self.names).get(&machine).cloned();
        let (name, email) = known.unwrap_or_else(|| {
            let name = folded.names.get(&machine).cloned().unwrap_or_default();
            (name, None)
        });
        MachineView {
            id: machine,
            name,
            app: MachineApp::Ensemblr,
            email,
        }
    }
}

/// What a task does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Look again now.
    Again,
    /// Look again at this moment, or sooner when woken.
    Until(Instant),
    /// Nothing to do.
    Done,
}

/// What `kind` gets on a Workspace whose lease is in `phase`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    Through,
    Park { ask: bool },
    Refuse(Failure),
}

/// The answer to `change` the lease decides, claiming the lease first when
/// this Machine has none; `None` lets it through.
pub(crate) async fn guard<H: Host>(host: &H, change: Change) -> Option<Result<Response, Failure>> {
    let workspace = change.workspace;
    let phase = match host.table().phase(workspace) {
        Some(Phase::Unleased) | None => claim(host, workspace).await?,
        Some(phase) => phase,
    };
    match verdict(host, workspace, &phase, &change.kind) {
        Verdict::Through => None,
        Verdict::Refuse(failure) => Some(Err(failure)),
        Verdict::Park { ask: then_ask } => {
            let Kind::Message { session, message } = change.kind else {
                return None;
            };
            if let Err(failure) = host.park(workspace, session, &message) {
                return Some(Err(failure));
            }
            if then_ask && let Err(failure) = ask(host, workspace, false) {
                return Some(Err(failure));
            }
            host.changed();
            Some(Ok(Response::Sent {
                disposition: Disposition::Queue,
            }))
        }
    }
}

/// What `kind` gets in `phase`.
fn verdict<H: Host>(host: &H, workspace: WorkspaceId, phase: &Phase, kind: &Kind) -> Verdict {
    let message = matches!(kind, Kind::Message { .. });
    let elsewhere = |machine: MachineView| {
        Verdict::Refuse(Failure::Sync(SyncFailure::WorkspaceElsewhere { machine }))
    };
    match phase {
        Phase::Held { .. } | Phase::Unleased => Verdict::Through,
        Phase::Moving { .. } | Phase::Asking { .. } if message => Verdict::Park { ask: false },
        Phase::Moving { .. } | Phase::Asking { holder: None, .. } => {
            Verdict::Refuse(Failure::WorkspaceBusy { workspace })
        }
        Phase::Releasing { to, .. } => elsewhere(MachineView {
            id: to.machine,
            name: to.name.clone(),
            app: MachineApp::Ensemblr,
            email: None,
        }),
        Phase::Asking {
            holder: Some(holder),
            ..
        }
        | Phase::Elsewhere { holder } => {
            if message && matches!(phase, Phase::Elsewhere { .. }) {
                Verdict::Park { ask: true }
            } else {
                elsewhere(
                    host.table()
                        .machine(holder.machine, &host.folded(workspace)),
                )
            }
        }
    }
}

/// Claims `workspace`'s lease for a change: the phase it is in after, or
/// `None` when the server can't lease it, so the change runs here.
async fn claim<H: Host>(host: &H, workspace: WorkspaceId) -> Option<Phase> {
    let _claiming = host.table().claims.lock().await;
    if let Some(phase) = host.table().phase(workspace)
        && phase != Phase::Unleased
    {
        return Some(phase);
    }
    match host.port().claim(workspace).await {
        Ok(Claim::Granted { lease, cut_off }) => Some(granted(host, workspace, lease, cut_off)),
        Ok(Claim::Taken { holder }) => {
            host.table().remember(&holder);
            let phase = Phase::Elsewhere { holder };
            host.table().set(workspace, phase.clone());
            host.changed();
            Some(phase)
        }
        Ok(Claim::Lost) => None,
        Err(problem) => {
            tracing::info!(%problem, %workspace, "the lease can't be claimed; the work runs here");
            if matches!(problem, SyncProblem::Offline | SyncProblem::Timeout) {
                host.table().set(workspace, Phase::Unleased);
            }
            None
        }
    }
}

/// `workspace`'s phase once its claim was granted: Held, or Moving when
/// another Machine's part is newer than anything this Machine has.
fn granted<H: Host>(
    host: &H,
    workspace: WorkspaceId,
    lease: u64,
    cut_off: Option<MachineId>,
) -> Phase {
    let folded = host.folded(workspace);
    let me = host.me();
    let phase = if needs_restore(&folded, host.stream(), me) {
        Phase::Moving {
            lease,
            from: cut_off.or(folded.sync.holder),
            cut_off: cut_off.is_some(),
        }
    } else {
        if let Some(me) = me
            && folded.sync.holder != Some(me)
        {
            host.record(
                workspace,
                SyncEvent::LeaseTaken {
                    machine: me,
                    cut_off,
                },
            );
        }
        host.set_held(workspace, Some(lease));
        Phase::Held { lease }
    };
    host.table().set(workspace, phase.clone());
    ensure_actor(host, workspace);
    host.changed();
    phase
}

/// Whether the newest part is another Machine's, and this Machine hasn't
/// taken the lease since: what it holds is behind.
pub(crate) fn needs_restore(
    folded: &Folded,
    stream: Option<MachineId>,
    me: Option<MachineId>,
) -> bool {
    let Some(latest) = &folded.sync.latest else {
        return false;
    };
    let mine = Some(latest.event.machine) == stream;
    let taken_here = me.is_some() && folded.taken_after_latest == me;
    !mine && !taken_here
}

/// Asks for `workspace`'s lease (Move here): a Hand-over event, then a task
/// that claims until it is granted.
pub(crate) fn ask<H: Host>(host: &H, workspace: WorkspaceId, stop: bool) -> Result<(), Failure> {
    let Some(me) = host.me() else {
        return Err(Failure::Sync(SyncFailure::NotSignedIn));
    };
    let holder = match host.table().phase(workspace) {
        Some(Phase::Held { .. } | Phase::Moving { .. } | Phase::Releasing { .. }) => {
            return Ok(());
        }
        Some(Phase::Asking {
            holder,
            stop: asked,
        }) => {
            if stop && !asked {
                host.record(workspace, hand_over(host, me, true));
                host.table().set(workspace, Phase::Asking { holder, stop });
                host.changed();
            }
            host.table().wake(workspace);
            return Ok(());
        }
        Some(Phase::Elsewhere { holder }) => Some(holder),
        Some(Phase::Unleased) | None => {
            let folded = host.folded(workspace);
            folded
                .sync
                .holder
                .filter(|holder| *holder != me)
                .map(|machine| {
                    let view = host.table().machine(machine, &folded);
                    Holder {
                        machine,
                        name: view.name,
                        email: view.email,
                    }
                })
        }
    };
    host.record(workspace, hand_over(host, me, stop));
    host.table().set(workspace, Phase::Asking { holder, stop });
    ensure_actor(host, workspace);
    host.changed();
    Ok(())
}

/// This Machine's Hand-over event.
fn hand_over<H: Host>(host: &H, me: MachineId, stop: bool) -> SyncEvent {
    SyncEvent::HandOverAsked {
        machine: me,
        name: host.name(),
        stop,
    }
}

/// Stops asking for `workspace`'s lease, and drops what was parked for it.
pub(crate) fn keep_it_there<H: Host>(host: &H, workspace: WorkspaceId) {
    let Some(Phase::Asking { holder, .. }) = host.table().phase(workspace) else {
        return;
    };
    match holder {
        Some(holder) => host.table().set(workspace, Phase::Elsewhere { holder }),
        None => host.table().forget(workspace),
    }
    let dropped = host.drop_parked(workspace);
    tracing::info!(%workspace, dropped, "kept the Workspace where it is");
    host.changed();
}

/// Claims again each lease this Machine held when the daemon stopped,
/// until the server answers or would have let it go anyway.
pub(crate) fn started<H: Host>(host: &H) {
    let held = host.held();
    if held.is_empty() {
        return;
    }
    let task = host.clone();
    host.spawn(async move {
        let deadline = Instant::now() + LEASE;
        let mut waiting = held;
        loop {
            let mut again = Vec::new();
            for (workspace, lease) in waiting {
                if !reclaim(&task, workspace).await {
                    again.push((workspace, lease));
                }
            }
            waiting = again;
            if waiting.is_empty() || Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep(OFFLINE_RETRY).await;
        }
    });
}

/// Claims `workspace` again after a restart: whether the server answered.
async fn reclaim<H: Host>(host: &H, workspace: WorkspaceId) -> bool {
    match host.port().claim(workspace).await {
        Ok(Claim::Granted { lease, .. }) => {
            host.set_held(workspace, Some(lease));
            host.table().set(workspace, Phase::Held { lease });
            ensure_actor(host, workspace);
            host.changed();
            true
        }
        Ok(Claim::Taken { holder }) => {
            lost(host, workspace, Some(holder)).await;
            true
        }
        Ok(Claim::Lost) => {
            lost(host, workspace, None).await;
            true
        }
        Err(_) => false,
    }
}

/// Starts `workspace`'s task unless it runs.
fn ensure_actor<H: Host>(host: &H, workspace: WorkspaceId) {
    if host.table().start_actor(workspace) {
        let task = host.clone();
        host.spawn(async move { actor(task, workspace).await });
    } else {
        host.table().wake(workspace);
    }
}

/// When the held lease is renewed next, and since when the server hasn't
/// answered.
#[derive(Debug, Clone, Copy)]
struct Renewal {
    at: Instant,
    offline_since: Option<Instant>,
}

/// `workspace`'s task: it runs while the lease is held, asked for, given
/// up or brought here.
async fn actor<H: Host>(host: H, workspace: WorkspaceId) {
    let wake = host
        .table()
        .with(workspace, |entry| Arc::clone(&entry.wake));
    let mut renewal = Renewal {
        at: Instant::now() + RENEW_EVERY,
        offline_since: None,
    };
    loop {
        let step = match host.table().phase(workspace) {
            Some(Phase::Held { lease }) => held(&host, workspace, lease, &mut renewal).await,
            Some(Phase::Releasing { lease, to, written }) => {
                releasing(&host, workspace, lease, to, written).await
            }
            Some(Phase::Asking { holder, stop }) => asking(&host, workspace, holder, stop).await,
            Some(Phase::Moving {
                lease,
                from,
                cut_off,
            }) => moving(&host, workspace, lease, from, cut_off).await,
            Some(Phase::Elsewhere { .. } | Phase::Unleased) | None => Step::Done,
        };
        match step {
            Step::Again => {}
            Step::Until(at) => {
                tokio::select! {
                    () = tokio::time::sleep_until(at) => {}
                    () = wake.notified() => {}
                }
            }
            Step::Done => {
                if host.table().actor_done(workspace) {
                    return;
                }
            }
        }
    }
}

/// The Hand-over another Machine asked `workspace`'s holder for, if one
/// waits.
fn asked<H: Host>(host: &H, workspace: WorkspaceId) -> Option<HandOver> {
    let me = host.me();
    host.folded(workspace)
        .sync
        .wanted_by
        .filter(|ask| Some(ask.machine) != me)
}

/// Held: a Hand-over that waits releases once nothing runs; the lease is
/// renewed when due.
async fn held<H: Host>(
    host: &H,
    workspace: WorkspaceId,
    lease: u64,
    renewal: &mut Renewal,
) -> Step {
    let mut look_again = None;
    if let Some(ask) = asked(host, workspace) {
        let (stopped, failed) = host
            .table()
            .with(workspace, |entry| (entry.stopped_for, entry.failed_for));
        if failed != Some(ask.event) {
            if ask.stop && stopped != Some(ask.event) {
                host.table()
                    .with(workspace, |entry| entry.stopped_for = Some(ask.event));
                host.stop_work(workspace).await;
            }
            if host.busy(workspace).await.is_empty() {
                host.table().set(
                    workspace,
                    Phase::Releasing {
                        lease,
                        to: ask,
                        written: false,
                    },
                );
                host.changed();
                return Step::Again;
            }
            look_again = Some(Instant::now() + WAIT_RECHECK);
        }
    }
    if Instant::now() >= renewal.at
        && let Some(step) = renew(host, workspace, lease, renewal).await
    {
        return step;
    }
    Step::Until(look_again.map_or(renewal.at, |at| at.min(renewal.at)))
}

/// Renews the lease: a step when that ends holding it.
async fn renew<H: Host>(
    host: &H,
    workspace: WorkspaceId,
    lease: u64,
    renewal: &mut Renewal,
) -> Option<Step> {
    let now = Instant::now();
    match host.port().renew(workspace, lease).await {
        Ok(Claim::Granted { .. }) => {
            *renewal = Renewal {
                at: now + RENEW_EVERY,
                offline_since: None,
            };
            if host.table().set_unreachable(workspace, false) {
                host.changed();
            }
            None
        }
        Ok(Claim::Lost) => Some(lost(host, workspace, None).await),
        Ok(Claim::Taken { holder }) => Some(lost(host, workspace, Some(holder)).await),
        Err(SyncProblem::NotSignedIn | SyncProblem::ServerTooOld) => {
            host.set_held(workspace, None);
            host.table().forget(workspace);
            host.changed();
            Some(Step::Done)
        }
        Err(problem) => {
            let since = *renewal.offline_since.get_or_insert(now);
            renewal.at = now + OFFLINE_RETRY;
            tracing::debug!(%problem, %workspace, "the lease wasn't renewed");
            if now.duration_since(since) >= UNREACHABLE
                && host.table().set_unreachable(workspace, true)
            {
                host.changed();
            }
            None
        }
    }
}

/// The lease ended here: the work stops, and what it changed since is
/// kept as an Orphaned ref.
async fn lost<H: Host>(host: &H, workspace: WorkspaceId, holder: Option<Holder>) -> Step {
    host.set_held(workspace, None);
    host.stop_work(workspace).await;
    if let Err(error) = host.keep_orphan(workspace).await {
        tracing::warn!(%error, %workspace, "couldn't keep this Machine's changes as an Orphaned ref");
    }
    match holder {
        Some(holder) => {
            host.table().remember(&holder);
            host.table().set(workspace, Phase::Elsewhere { holder });
        }
        None => host.table().forget(workspace),
    }
    host.changed();
    Step::Done
}

/// Releasing, in ADR 0077's order: the last part and its event, a round so
/// they reach the server, then the release.
async fn releasing<H: Host>(
    host: &H,
    workspace: WorkspaceId,
    lease: u64,
    to: HandOver,
    written: bool,
) -> Step {
    if !written {
        if let Err(error) = last_part(host, workspace, &to).await {
            tracing::warn!(%error, %workspace, "the Workspace can't move; it stays here");
            host.table()
                .with(workspace, |entry| entry.failed_for = Some(to.event));
            host.table().set(workspace, Phase::Held { lease });
            host.changed();
            return Step::Again;
        }
        host.table().set(
            workspace,
            Phase::Releasing {
                lease,
                to: to.clone(),
                written: true,
            },
        );
    }
    if let Err(problem) = host.port().round(PUSH_WITHIN).await {
        tracing::info!(%problem, %workspace, "the release waits for the server");
        return Step::Until(Instant::now() + OFFLINE_RETRY);
    }
    if let Err(problem) = host.port().release(workspace, lease).await {
        tracing::info!(%problem, %workspace, "the server lets the lease go when it ends");
    }
    host.set_held(workspace, None);
    let holder = Holder {
        machine: to.machine,
        name: to.name,
        email: None,
    };
    host.table().remember(&holder);
    host.table().set(workspace, Phase::Elsewhere { holder });
    host.changed();
    Step::Done
}

/// Writes the last part and `WorkspaceReleased`: the hand-over writes both
/// when the Workspace changed since its last part, and this the release
/// alone, naming that part, when it didn't.
async fn last_part<H: Host>(host: &H, workspace: WorkspaceId, to: &HandOver) -> Result<(), String> {
    match host.store_part(workspace, PartReason::Release).await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => {
            let latest = host
                .folded(workspace)
                .sync
                .latest
                .ok_or_else(|| "no part to name".to_owned())?;
            host.record(
                workspace,
                SyncEvent::WorkspaceReleased {
                    to: Some(to.machine),
                    bundle: latest.record,
                },
            );
            Ok(())
        }
        Err(error) => Err(error.to_string()),
    }
}

/// Asking: claims, and on `Granted` brings the Workspace here.
async fn asking<H: Host>(
    host: &H,
    workspace: WorkspaceId,
    holder: Option<Holder>,
    stop: bool,
) -> Step {
    let retry = Step::Until(Instant::now() + HELD_RETRY);
    match host.port().claim(workspace).await {
        Ok(Claim::Granted { lease, cut_off }) => {
            let from = cut_off.or_else(|| holder.map(|holder| holder.machine));
            host.table().set(
                workspace,
                Phase::Moving {
                    lease,
                    from,
                    cut_off: cut_off.is_some(),
                },
            );
            host.changed();
            Step::Again
        }
        Ok(Claim::Taken { holder: now }) => {
            host.table().remember(&now);
            let moved = holder
                .as_ref()
                .is_some_and(|was| was.machine != now.machine);
            if moved && let Some(me) = host.me() {
                // Another asker took it first: ask the new holder.
                host.record(workspace, hand_over(host, me, stop));
            }
            if holder.as_ref() != Some(&now) {
                host.table().set(
                    workspace,
                    Phase::Asking {
                        holder: Some(now),
                        stop,
                    },
                );
                host.changed();
            }
            retry
        }
        Ok(Claim::Lost) => retry,
        Err(SyncProblem::NotSignedIn | SyncProblem::ServerTooOld) => {
            host.table().forget(workspace);
            host.changed();
            Step::Done
        }
        Err(problem) => {
            tracing::debug!(%problem, %workspace, "the claim waits for the server");
            retry
        }
    }
}

/// Moving: the holder's release taken in (unless its lease timed out),
/// the newest parts applied, then Held and the parked messages sent. A
/// Workspace that can't come here gives the lease back.
async fn moving<H: Host>(
    host: &H,
    workspace: WorkspaceId,
    lease: u64,
    from: Option<MachineId>,
    cut_off: bool,
) -> Step {
    let deadline = Instant::now() + INGEST_WITHIN;
    loop {
        if let Err(problem) = host.port().round(INGEST_WITHIN).await {
            tracing::debug!(%problem, %workspace, "a round before the restore failed");
        }
        let released = cut_off || from.is_none() || host.folded(workspace).sync.holder != from;
        if released || Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(INGEST_PAUSE).await;
    }
    match host.apply_latest(workspace).await {
        Ok(applied) => {
            tracing::info!(
                %workspace,
                part = ?applied.bundle.map(|bundle| bundle.part),
                orphaned = ?applied.orphaned,
                "the Workspace is here"
            );
            host.set_held(workspace, Some(lease));
            host.table().set(workspace, Phase::Held { lease });
            host.replay(workspace).await;
            host.changed();
            Step::Again
        }
        Err(error) => {
            tracing::warn!(%error, %workspace, "the Workspace couldn't come here; giving the lease back");
            if let Err(problem) = host.port().release(workspace, lease).await {
                tracing::info!(%problem, %workspace, "the server lets the lease go when it ends");
            }
            host.table().forget(workspace);
            host.changed();
            Step::Done
        }
    }
}

#[cfg(test)]
mod tests;
