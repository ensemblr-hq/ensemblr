//! The control subscription (Builder B): the confirmations waiting and
//! the focus requests `open_tab` and the focus ops broadcast, to every
//! connected app, and the user's answers.
//!
//! Every app that subscribes gets the confirmations waiting in its answer,
//! then each change. An update never waits for a slow app (ADR 0108): one
//! that finds its queue full waits in that app's own backlog, where a
//! confirmation answered before it went out cancels its own notice, and
//! the backlog is tried again a frame later. A confirmation waits with no
//! timeout, until the user answers it or the call that raised it goes.
//! The Bridge's poll carries the Concierge Tasks with a card waiting, so a
//! change of that set wakes it (ADR 0304).

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::control::ConfirmationId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    ControlFailure, ControlResponse, ControlUpdate, Failure, FocusTarget, PendingConfirmation,
    RequestId, Response, Update, WorkOnIssue,
};
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

/// The most updates one slow app's backlog keeps; past it the oldest focus
/// request goes first, then the oldest of anything.
const BACKLOG_MAX: usize = 256;

/// How long the next app can collect a Linear update.
const WORK_ON_ISSUE_TTL: Duration = Duration::from_secs(60);

/// The confirmations waiting and the apps following them.
#[derive(Debug, Default)]
pub(crate) struct Feed {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Oldest first.
    waiting: Vec<Waiting>,
    followers: Vec<Follower>,
    /// A retry of the backlogs is planned.
    planned: bool,
    /// The latest Linear update an app has yet to collect, with its deadline.
    work_on_issue: Option<(Instant, WorkOnIssue)>,
    /// An expiry task is watching the Linear update slot.
    work_on_issue_expiry_planned: bool,
}

#[derive(Debug)]
struct Waiting {
    confirmation: PendingConfirmation,
    /// The Concierge Task whose own call asks.
    task: Option<String>,
    answer: oneshot::Sender<bool>,
}

impl Inner {
    /// Whether a card waits for one of `task`'s calls.
    fn asks_for(&self, task: &str) -> bool {
        self.waiting
            .iter()
            .any(|waiting| waiting.task.as_deref() == Some(task))
    }
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    local: bool,
    /// What found its queue full, in order.
    backlog: VecDeque<ControlUpdate>,
}

impl Follower {
    /// Sends `update` after whatever waits before it. Whether the app is
    /// still there. Pending notification snapshots coalesce to preserve the newest unread state.
    fn push(&mut self, update: ControlUpdate) -> bool {
        if matches!(&update, ControlUpdate::Notifications { .. }) {
            self.backlog
                .retain(|held| !matches!(held, ControlUpdate::Notifications { .. }));
        }
        if let ControlUpdate::ConfirmationResolved { confirmation } = &update
            && let Some(at) = self.backlog.iter().position(|held| {
                matches!(held, ControlUpdate::ConfirmationPending { confirmation: pending }
                    if pending.id == *confirmation)
            })
        {
            self.backlog.remove(at);
            return self.drain();
        }
        if self.backlog.len() >= BACKLOG_MAX {
            let oldest = self
                .backlog
                .iter()
                .position(|held| matches!(held, ControlUpdate::Focus { .. }))
                .or_else(|| {
                    self.backlog
                        .iter()
                        .position(|held| !matches!(held, ControlUpdate::Notifications { .. }))
                })
                .unwrap_or(0);
            self.backlog.remove(oldest);
        }
        self.backlog.push_back(update);
        self.drain()
    }

    /// Sends the backlog until the queue is full. Whether the app is still
    /// there.
    fn drain(&mut self) -> bool {
        while let Some(update) = self.backlog.front() {
            match self.subscriber.send(Update::Control(update.clone())) {
                Delivery::Sent => {
                    self.backlog.pop_front();
                }
                Delivery::Full => return true,
                Delivery::Closed => return false,
            }
        }
        true
    }
}

/// Registers `subscriber` with `shared` and returns the pending confirmations.
/// Only a `local` subscriber receives a held Linear update. The result includes every
/// unread notification; returns an internal failure when the local store cannot be read.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    subscriber: Subscriber,
    local: bool,
) -> Result<Response, Failure> {
    let _serial = lock(&shared.control.notifications);
    let notifications = super::notifications::unread(shared)
        .map_err(|error| super::notifications::failed(&error))?;
    let mut inner = lock(&shared.control.policy.feed.inner);
    let pending = inner
        .waiting
        .iter()
        .map(|waiting| waiting.confirmation.clone())
        .collect();
    inner.followers.push(Follower {
        subscriber,
        local,
        backlog: VecDeque::new(),
    });
    let work_on_issue = if local {
        inner
            .work_on_issue
            .take()
            .filter(|(deadline, _)| Instant::now() < *deadline)
            .map(|(_, update)| update)
    } else {
        None
    };
    Ok(Response::Control(ControlResponse::Subscribed {
        pending,
        notifications,
        work_on_issue,
    }))
}

/// Ends a control subscription. Whether `subscription` was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut inner = lock(&shared.control.policy.feed.inner);
    let before = inner.followers.len();
    inner
        .followers
        .retain(|follower| !follower.subscriber.is(connection, subscription));
    inner.followers.len() != before
}

/// `connection` has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    lock(&shared.control.policy.feed.inner)
        .followers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// `ControlRequest::AnswerConfirmation` → `Done`: the call waiting on
/// `confirmation` in `shared` runs when `approve`, or is declined. A call that
/// went in the meantime waits for neither.
///
/// # Errors
///
/// `unknown_confirmation` when none such waits: answered, withdrawn, or
/// never raised.
pub(crate) fn answer(
    shared: &Arc<Shared>,
    confirmation: ConfirmationId,
    approve: bool,
) -> Result<Response, Failure> {
    let Some(waiting) = take(shared, confirmation) else {
        return Err(Failure::Control(ControlFailure::UnknownConfirmation {
            confirmation,
        }));
    };
    let _gone = waiting.answer.send(approve);
    restate(shared, waiting.confirmation.session);
    broadcast(
        shared,
        &ControlUpdate::ConfirmationResolved { confirmation },
    );
    Ok(Response::Done)
}

/// Puts `confirmation` in front of every app, asked by the Concierge Task
/// `task`'s own call when there is one: the receiver gets the user's answer.
/// Withdraw it with [`withdraw`] when the call goes first.
pub(crate) fn raise(
    shared: &Arc<Shared>,
    confirmation: PendingConfirmation,
    task: Option<String>,
) -> oneshot::Receiver<bool> {
    let (answer, answered) = oneshot::channel();
    let first = {
        let mut inner = lock(&shared.control.policy.feed.inner);
        let first = task.as_deref().is_some_and(|task| !inner.asks_for(task));
        inner.waiting.push(Waiting {
            confirmation: confirmation.clone(),
            task,
            answer,
        });
        first
    };
    if first {
        shared.control.bridge.mailbox.confirming_changed();
    }
    restate(shared, confirmation.session);
    broadcast(shared, &ControlUpdate::ConfirmationPending { confirmation });
    answered
}

/// The Concierge Tasks with a card waiting in `shared`, sorted, each once.
pub(crate) fn confirming_tasks(shared: &Shared) -> Vec<String> {
    let inner = lock(&shared.control.policy.feed.inner);
    let tasks: BTreeSet<&String> = inner
        .waiting
        .iter()
        .filter_map(|waiting| waiting.task.as_ref())
        .collect();
    tasks.into_iter().cloned().collect()
}

/// Removes the confirmation `confirmation` from those waiting in `shared` →
/// it, or `None` once answered or withdrawn. The queue is unlocked again on
/// return.
fn take(shared: &Shared, confirmation: ConfirmationId) -> Option<Waiting> {
    let (taken, last) = {
        let mut inner = lock(&shared.control.policy.feed.inner);
        let at = inner
            .waiting
            .iter()
            .position(|waiting| waiting.confirmation.id == confirmation)?;
        let taken = inner.waiting.remove(at);
        let last = taken
            .task
            .as_deref()
            .is_some_and(|task| !inner.asks_for(task));
        (taken, last)
    };
    if last {
        shared.control.bridge.mailbox.confirming_changed();
    }
    Some(taken)
}

/// Takes `confirmation` away from the apps of `shared`, if it still waits: its
/// call went before the user answered.
pub(crate) fn withdraw(shared: &Arc<Shared>, confirmation: ConfirmationId) {
    if let Some(removed) = take(shared, confirmation) {
        restate(shared, removed.confirmation.session);
        broadcast(
            shared,
            &ControlUpdate::ConfirmationResolved { confirmation },
        );
    }
}

/// Whether a confirmation waits for one of `session`'s calls.
pub(crate) fn waits_for(shared: &Shared, session: SessionId) -> bool {
    lock(&shared.control.policy.feed.inner)
        .waiting
        .iter()
        .any(|waiting| waiting.confirmation.session == Some(session))
}

/// Has the asking Session show again whether it waits for the user (its
/// Needs you mark); a terminal's confirmation has no Session to mark.
fn restate(shared: &Shared, session: Option<SessionId>) {
    if let Some(session) = session {
        crate::sessions::confirming(shared, session);
    }
}

/// Asks every app to bring `target` of `workspace` forward. Whether an app
/// was there to be asked.
pub(crate) fn focus(shared: &Arc<Shared>, workspace: WorkspaceId, target: FocusTarget) -> bool {
    broadcast(shared, &ControlUpdate::Focus { workspace, target })
}

/// The confirmations waiting, oldest first.
#[cfg(test)]
pub(crate) fn pending(shared: &Shared) -> Vec<PendingConfirmation> {
    lock(&shared.control.policy.feed.inner)
        .waiting
        .iter()
        .map(|waiting| waiting.confirmation.clone())
        .collect()
}

/// Sends `update` to eligible followers of `shared` and returns whether any
/// accepted it. Linear updates go only to local followers and are held if
/// no local follower accepts them.
pub(super) fn broadcast(shared: &Arc<Shared>, update: &ControlUpdate) -> bool {
    let mut inner = lock(&shared.control.policy.feed.inner);
    let linear = matches!(update, ControlUpdate::WorkOnIssue { .. });
    let mut followed = false;
    inner.followers.retain_mut(|follower| {
        if linear && !follower.local {
            return true;
        }
        let accepted = follower.push(update.clone());
        followed |= accepted;
        accepted
    });
    let behind = inner
        .followers
        .iter()
        .any(|follower| !follower.backlog.is_empty());
    let expire = if !followed && let ControlUpdate::WorkOnIssue { update } = update {
        hold_work_on_issue(&mut inner, update)
    } else {
        false
    };
    let retry_backlog = behind && !std::mem::replace(&mut inner.planned, true);
    drop(inner);
    if retry_backlog {
        retry(shared);
    }
    if expire {
        expire_work_on_issue(shared);
    }
    followed
}

/// Sends the Linear `update` through `shared` and returns whether an app accepted it.
pub(crate) fn work_on_issue(shared: &Arc<Shared>, update: WorkOnIssue) -> bool {
    broadcast(shared, &ControlUpdate::WorkOnIssue { update })
}

/// Stores `update` in the one-slot hold of `inner` and returns whether an
/// expiry task is needed. A reopen keeps a still-pending seed for the same Workspace.
fn hold_work_on_issue(inner: &mut Inner, update: &WorkOnIssue) -> bool {
    let now = Instant::now();
    let update = match (update, &inner.work_on_issue) {
        (
            WorkOnIssue::Opened {
                workspace,
                seed: false,
            },
            Some((
                deadline,
                WorkOnIssue::Opened {
                    workspace: held,
                    seed: true,
                },
            )),
        ) if workspace == held && now < *deadline => WorkOnIssue::Opened {
            workspace: *workspace,
            seed: true,
        },
        _ => update.clone(),
    };
    inner.work_on_issue = Some((now + WORK_ON_ISSUE_TTL, update));
    !std::mem::replace(&mut inner.work_on_issue_expiry_planned, true)
}

/// Schedules a single task to drop `shared`'s held Linear update at its deadline.
/// A replacement extends that deadline.
fn expire_work_on_issue(shared: &Arc<Shared>) {
    let shared = Arc::downgrade(shared);
    tokio::spawn(async move {
        loop {
            let deadline = {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let mut inner = lock(&shared.control.policy.feed.inner);
                match &inner.work_on_issue {
                    Some((deadline, _)) if Instant::now() < *deadline => *deadline,
                    _ => {
                        inner.work_on_issue = None;
                        inner.work_on_issue_expiry_planned = false;
                        return;
                    }
                }
            };
            tokio::time::sleep_until(deadline).await;
        }
    });
}

/// Tries every backlog again a frame from now, and again after that while
/// one is still behind.
fn retry(shared: &Arc<Shared>) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        // No runtime (the daemon is stopping): the backlog goes with it.
        lock(&shared.control.policy.feed.inner).planned = false;
        return;
    };
    let shared = Arc::downgrade(shared);
    runtime.spawn(async move {
        loop {
            tokio::time::sleep(crate::hub::FRAME).await;
            let Some(shared) = shared.upgrade() else {
                return;
            };
            let mut inner = lock(&shared.control.policy.feed.inner);
            inner.followers.retain_mut(Follower::drain);
            if inner
                .followers
                .iter()
                .all(|follower| follower.backlog.is_empty())
            {
                inner.planned = false;
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ensemblr_core::WorkspaceId;
    use ensemblr_core::control::ConfirmationId;
    use ensemblr_core::paths::Places;
    use ensemblr_protocol::{
        ConfirmationKind, ControlFailure, ControlResponse, ControlUpdate, Failure, FocusPanel,
        FocusTarget, PendingConfirmation, RequestId, Response,
    };
    use tokio::sync::mpsc;

    use super::{answer, focus, raise, subscribe, unsubscribe, withdraw};
    use crate::config::Config;
    use crate::control::ops::workspace::tests::fixture::updates;
    use crate::outbox::{ConnectionId, Outbox, Subscriber};
    use crate::shared::Shared;

    /// Confirmation `n`, for a control write in the Workspace numbered 7.
    fn pending(n: u128) -> PendingConfirmation {
        PendingConfirmation {
            id: ConfirmationId::from_uuid(uuid::Uuid::from_u128(n)),
            workspace: Some(WorkspaceId::from_uuid(uuid::Uuid::from_u128(7))),
            session: None,
            kind: ConfirmationKind::ControlWrite {
                op: "setWorkspaceStatus".to_owned(),
            },
        }
    }

    /// Checks that a Fleet app still receives focus and confirmation updates.
    /// Verifies a Fleet subscriber gets pending confirmations and can answer them.
    #[tokio::test]
    async fn a_fleet_app_sees_what_waits_and_the_answer_reaches_the_call() {
        let temp = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(&temp.path().join("dirs"))).without_file_watching()
        })
        .unwrap();
        let (frames, mut received) = mpsc::channel(64);
        let outbox = Outbox::new(ConnectionId(1), frames);

        let first = raise(&shared, pending(1), None);
        let Response::Control(ControlResponse::Subscribed {
            pending: before, ..
        }) = subscribe(&shared, Subscriber::new(RequestId(3), outbox), false).unwrap()
        else {
            panic!("subscribed");
        };
        assert_eq!(before, [pending(1)]);
        let _second = raise(&shared, pending(2), None);
        assert!(focus(
            &shared,
            WorkspaceId::from_uuid(uuid::Uuid::from_u128(7)),
            FocusTarget::Panel {
                panel: FocusPanel::Checks
            }
        ));

        answer(&shared, pending(1).id, true).unwrap();
        assert_eq!(
            tokio::time::timeout(crate::PATIENCE, first).await,
            Ok(Ok(true))
        );
        withdraw(&shared, pending(2).id);
        assert_eq!(
            answer(&shared, pending(2).id, true),
            Err(Failure::Control(ControlFailure::UnknownConfirmation {
                confirmation: pending(2).id
            }))
        );
        let seen = updates(&mut received);
        assert_eq!(seen.len(), 4, "{seen:#?}");
        assert!(
            matches!(&seen[0], ControlUpdate::ConfirmationPending { confirmation } if *confirmation == pending(2))
        );
        assert!(matches!(&seen[1], ControlUpdate::Focus { .. }));
        assert_eq!(
            seen[2],
            ControlUpdate::ConfirmationResolved {
                confirmation: pending(1).id
            }
        );
        assert_eq!(
            seen[3],
            ControlUpdate::ConfirmationResolved {
                confirmation: pending(2).id
            }
        );

        assert!(unsubscribe(&shared, ConnectionId(1), RequestId(3)));
        assert!(!focus(
            &shared,
            WorkspaceId::from_uuid(uuid::Uuid::from_u128(7)),
            FocusTarget::Workspace
        ));
        shared.close();
    }

    /// Checks that a slow app receives its backlog except for confirmations already resolved.
    /// The one-slot channel leaves the second update waiting in the backlog.
    #[tokio::test]
    async fn a_slow_app_gets_its_backlog_later_without_what_was_answered_meanwhile() {
        let temp = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(&temp.path().join("dirs"))).without_file_watching()
        })
        .unwrap();
        let (frames, mut received) = mpsc::channel(1);
        let outbox = Outbox::new(ConnectionId(1), frames);
        let _subscribed = subscribe(&shared, Subscriber::new(RequestId(3), outbox), true);

        let _first = raise(&shared, pending(1), None);
        let _second = raise(&shared, pending(2), None);
        let _third = raise(&shared, pending(3), None);
        withdraw(&shared, pending(2).id);
        assert_eq!(updates(&mut received).len(), 1, "the queue held one");

        let mut later = Vec::new();
        let deadline = tokio::time::Instant::now() + crate::PATIENCE;
        while later.is_empty() && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
            later.extend(updates(&mut received));
        }
        assert!(
            matches!(later.as_slice(), [ControlUpdate::ConfirmationPending { confirmation }] if *confirmation == pending(3)),
            "{later:#?}"
        );
        shared.close();
    }
}
