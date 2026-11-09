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

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{
    IntegrationsInfo, IntegrationsNotice, IntegrationsResponse, IntegrationsUpdate, RequestId,
    Response, Update,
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
    /// The flush task runs.
    flushing: bool,
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    /// The info changed since it last heard.
    dirty: bool,
    /// The notices it hasn't been sent yet.
    notices: VecDeque<IntegrationsUpdate>,
}

impl Follower {
    /// Sends what waits. Whether the app is still there; `behind` when its
    /// queue is full.
    fn drain(&mut self, info: Option<&IntegrationsInfo>, behind: &mut bool) -> bool {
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
        true
    }
}

/// The keyring, the Linear accounts and the Machine Identities, now.
pub(crate) fn info(shared: &Shared) -> IntegrationsInfo {
    IntegrationsInfo {
        keyring: shared.integrations.keyring.state(),
        linear_client_id: linear::client_id(shared).is_some(),
        linear: linear::accounts(shared),
        infisical: infisical::accounts(shared),
    }
}

/// `Overview`'s answer.
pub(super) fn overview(shared: &Shared) -> Response {
    Response::Integrations(IntegrationsResponse::Info { info: info(shared) })
}

/// Opens a subscription for `subscriber`: the info now.
pub(super) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let feed = &shared.integrations.feed;
    let start = {
        let mut inner = lock(&feed.inner);
        inner.followers.push(Follower {
            subscriber,
            dirty: false,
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
    // Read after joining, so a change from now on marks it dirty.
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
            for follower in &mut lock(&shared.integrations.feed.inner).followers {
                follower.dirty = true;
            }
        }
        flush(&shared);
    }
}

/// Sends every follower what waits for it.
fn flush(shared: &Shared) {
    let feed = &shared.integrations.feed;
    let dirty = lock(&feed.inner)
        .followers
        .iter()
        .any(|follower| follower.dirty);
    // Read outside the feed's lock: it reads the store and the keyring.
    let info = dirty.then(|| info(shared));
    let mut behind = false;
    lock(&feed.inner)
        .followers
        .retain_mut(|follower| follower.drain(info.as_ref(), &mut behind));
    if behind {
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
    for follower in &mut inner.followers {
        follower.dirty = true;
    }
    drop(inner);
    feed.wake.notify_one();
}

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
        follower.drain(None, &mut behind)
    });
    if behind {
        feed.wake.notify_one();
    }
}
