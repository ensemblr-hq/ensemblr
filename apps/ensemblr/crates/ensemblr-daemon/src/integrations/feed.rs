//! Builder B: the Integrations subscription. Its answer is the whole
//! [`IntegrationsInfo`]; then [`IntegrationsUpdate::Changed`] with all of
//! it again whenever a part calls [`changed`] or the keyring opens or
//! stops answering (the latest per frame, ADR 0108), and
//! [`IntegrationsUpdate::Notice`] for every [`notice`].
//!
//! The frozen surface: [`info`], [`changed`] (A after the keyring or a
//! Machine Identity changes, B after a Linear account does) and [`notice`]
//! (A's Infisical fallbacks, B's narrowed reads and close-outs, C's
//! ambiguous team keys). An update never waits for a slow app: one whose
//! queue is full keeps its notices (the latest [`NOTICES_MAX`]) and its
//! dirty mark, and a flush a frame later tries again.
//!
//! [`IntegrationsUpdate::Changed`]: ensemblr_protocol::IntegrationsUpdate::Changed
//! [`IntegrationsUpdate::Notice`]: ensemblr_protocol::IntegrationsUpdate::Notice

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, Weak};

use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::LinearIssueId;
use ensemblr_protocol::{
    FleetSharing, IntegrationsInfo, IntegrationsNotice, IntegrationsResponse, IntegrationsUpdate,
    RequestId, Response, Update,
};
use tokio::sync::{Notify, watch};

use super::{infisical, linear};
use crate::hub::FRAME;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

/// The most notices one slow app's backlog keeps.
const NOTICES_MAX: usize = 64;

/// The subscribers.
#[derive(Debug, Default)]
pub(crate) struct Feed {
    inner: Mutex<Inner>,
    /// Wakes the flush.
    wake: Arc<Notify>,
}

#[derive(Debug, Default)]
struct Inner {
    followers: Vec<Follower>,
    generation: u64,
    /// The flush task runs.
    flushing: bool,
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    /// The info changed since it last heard.
    dirty: bool,
    linear_dirty: bool,
    written: BTreeSet<LinearIssueId>,
    /// The notices it hasn't been sent yet.
    notices: VecDeque<IntegrationsUpdate>,
}

impl Follower {
    /// Sends what waits. Whether the app is still there; `behind` when its
    /// queue is full.
    fn drain(&mut self, info: Option<&IntegrationsInfo>, frame: bool, behind: &mut bool) -> bool {
        while let Some(notice) = self.notices.front() {
            match self.subscriber.send(Update::Integrations(notice.clone())) {
                Delivery::Sent => {
                    self.notices.pop_front();
                }
                Delivery::Full => {
                    *behind = true;
                    return true;
                }
                Delivery::Closed => return false,
            }
        }
        if let (true, Some(info)) = (self.dirty, info) {
            let update = IntegrationsUpdate::Changed { info: info.clone() };
            match self.subscriber.send(Update::Integrations(update)) {
                Delivery::Sent => self.dirty = false,
                Delivery::Full => *behind = true,
                Delivery::Closed => return false,
            }
        }
        if frame && self.linear_dirty {
            let update = IntegrationsUpdate::LinearChanged {
                written: self.written.iter().cloned().collect(),
            };
            match self.subscriber.send(Update::Integrations(update)) {
                Delivery::Sent => {
                    self.linear_dirty = false;
                    self.written.clear();
                }
                Delivery::Full => *behind = true,
                Delivery::Closed => return false,
            }
        }
        true
    }
}

impl Inner {
    /// Marks account info dirty for all followers and advances its generation.
    fn mark_changed(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        for follower in &mut self.followers {
            follower.dirty = true;
        }
    }

    /// Sends updates for this frame, retaining dirty info if the snapshot's
    /// generation was superseded. Reports whether a follower's queue is full.
    fn deliver(&mut self, generation: u64, info: Option<&IntegrationsInfo>) -> bool {
        let info = (self.generation == generation).then_some(info).flatten();
        let mut behind = false;
        self.followers
            .retain_mut(|follower| follower.drain(info, true, &mut behind));
        behind
    }
}

/// The keyring, the Linear accounts and the Machine Identities, now.
pub(crate) fn info(shared: &Shared) -> IntegrationsInfo {
    IntegrationsInfo {
        kaneo: super::kaneo::accounts::all(shared),
        keyring: shared.integrations.keyring.state(),
        linear_client_id: linear::client_id(shared).is_some(),
        linear: linear::accounts(shared),
        infisical: infisical::accounts(shared),
        fleet: crate::fleet::items::me(shared).map(|_| FleetSharing {
            shared_rows: super::secrets::rows::shared_count(shared),
            synced: shared
                .fleet
                .synced
                .load(std::sync::atomic::Ordering::Relaxed),
        }),
    }
}

/// `Overview`'s answer.
pub(super) fn overview(shared: &Shared) -> Response {
    Response::Integrations(IntegrationsResponse::Info { info: info(shared) })
}

/// Subscribes `subscriber` before reading the current info, so any change
/// during the read schedules another update.
pub(super) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let feed = &shared.integrations.feed;
    let start = {
        let mut inner = lock(&feed.inner);
        inner.followers.push(Follower {
            subscriber,
            dirty: false,
            linear_dirty: false,
            written: BTreeSet::new(),
            notices: VecDeque::new(),
        });
        !std::mem::replace(&mut inner.flushing, true)
    };
    if start {
        let keyring = shared.integrations.keyring.changes();
        let task = tokio::spawn(flushes(
            Arc::downgrade(shared),
            Arc::clone(&feed.wake),
            keyring,
        ));
        shared.state.keep_task(task.abort_handle());
    }
    overview(shared)
}

/// Flushes a frame after each wake or change of the keyring, while the
/// daemon lives.
async fn flushes(shared: Weak<Shared>, wake: Arc<Notify>, mut keyring: watch::Receiver<u64>) {
    loop {
        let keyring_changed = tokio::select! {
            () = wake.notified() => false,
            changed = keyring.changed() => {
                if changed.is_err() {
                    return;
                }
                true
            }
        };
        tokio::time::sleep(FRAME).await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        if keyring_changed {
            lock(&shared.integrations.feed.inner).mark_changed();
        }
        flush(&shared);
    }
}

/// Sends every follower of `shared`'s feed what waits for it, waking the flush
/// task again when a follower's queue is full.
pub(super) fn flush(shared: &Shared) {
    let feed = &shared.integrations.feed;
    let (generation, dirty) = {
        let inner = lock(&feed.inner);
        (
            inner.generation,
            inner.followers.iter().any(|follower| follower.dirty),
        )
    };
    let info = dirty.then(|| info(shared));
    if lock(&feed.inner).deliver(generation, info.as_ref()) {
        feed.wake.notify_one();
    }
}

/// Ends `subscription` on `connection`, if it is this feed's.
pub(super) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut inner = lock(&shared.integrations.feed.inner);
    let before = inner.followers.len();
    inner
        .followers
        .retain(|follower| !follower.subscriber.is(connection, subscription));
    inner.followers.len() != before
}

/// Ends `connection`'s subscriptions.
pub(super) fn disconnected(shared: &Shared, connection: ConnectionId) {
    lock(&shared.integrations.feed.inner)
        .followers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// Tells every subscriber the info again, the next frame.
pub(crate) fn changed(shared: &Shared) {
    let feed = &shared.integrations.feed;
    let mut inner = lock(&feed.inner);
    if inner.followers.is_empty() {
        return;
    }
    inner.mark_changed();
    drop(inner);
    feed.wake.notify_one();
}

/// Schedules a Linear cache change for the next frame, with an optional
/// issue id written through Ensemblr.
pub(crate) fn linear_changed(shared: &Shared, written: Option<&LinearIssueId>) {
    let feed = &shared.integrations.feed;
    let mut inner = lock(&feed.inner);
    for follower in &mut inner.followers {
        follower.linear_dirty = true;
        if let Some(id) = written
            && follower.written.len() < WRITTEN_MAX
        {
            follower.written.insert(id.clone());
        }
    }
    drop(inner);
    feed.wake.notify_one();
}

/// Maximum written issue ids queued for any follower.
const WRITTEN_MAX: usize = 64; // shortcut: extra writes only refresh the list, revisit if a frame often exceeds this cap.

/// Tells every subscriber `notice`, about `workspace` if one.
pub(crate) fn notice(shared: &Shared, workspace: Option<WorkspaceId>, notice: IntegrationsNotice) {
    tracing::info!(%notice, "an integrations notice");
    let feed = &shared.integrations.feed;
    let update = IntegrationsUpdate::Notice { workspace, notice };
    let mut behind = false;
    lock(&feed.inner).followers.retain_mut(|follower| {
        if follower.notices.len() >= NOTICES_MAX {
            follower.notices.pop_front();
        }
        follower.notices.push_back(update.clone());
        follower.drain(None, false, &mut behind)
    });
    if behind {
        feed.wake.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::LinearIssueId;
    use ensemblr_protocol::{IntegrationsUpdate, RequestId, ServerFrame, Update};
    use tokio::sync::mpsc;

    use super::{changed, info, linear_changed, subscribe};
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::outbox::{ConnectionId, Outbox, Subscriber};
    use crate::state::lock;

    /// A snapshot taken before a later mark cannot clear that mark.
    #[tokio::test]
    async fn a_flush_preserves_changes_marked_after_its_snapshot() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let (frames, mut received) = mpsc::channel(8);
        let subscriber = Subscriber::new(RequestId(1), Outbox::new(ConnectionId(1), frames));
        subscribe(shared, subscriber);
        changed(shared);

        let generation = lock(&shared.integrations.feed.inner).generation;
        let snapshot = info(shared);
        changed(shared);
        let mut inner = lock(&shared.integrations.feed.inner);
        assert!(!inner.deliver(generation, Some(&snapshot)));
        assert!(received.try_recv().is_err());
        assert!(inner.followers[0].dirty);

        let current = inner.generation;
        assert!(!inner.deliver(current, Some(&snapshot)));
        assert!(received.try_recv().is_ok());
        assert!(!inner.followers[0].dirty);
    }

    /// Cache changes and repeated writes share one bounded frame update.
    #[tokio::test]
    async fn linear_changes_coalesce_with_unique_written_ids() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let (frames, mut received) = mpsc::channel(8);
        let subscriber = Subscriber::new(RequestId(1), Outbox::new(ConnectionId(1), frames));
        subscribe(shared, subscriber);
        let id = LinearIssueId::new("one");
        linear_changed(shared, None);
        linear_changed(shared, Some(&id));
        linear_changed(shared, Some(&id));
        assert!(received.try_recv().is_err());

        super::flush(shared);
        let frame = received.try_recv().unwrap();
        let ServerFrame::Update {
            update: Update::Integrations(IntegrationsUpdate::LinearChanged { written }),
            ..
        } = frame
        else {
            panic!("expected a Linear change, got {frame:?}");
        };
        assert_eq!(written, [id]);
        assert!(received.try_recv().is_err());
    }
}
