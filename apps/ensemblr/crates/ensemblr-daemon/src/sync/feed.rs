//! Builder A: `SyncRequest::Subscribe`'s subscribers. Its answer is the
//! whole overview; then `SyncUpdate::StatusChanged` when the engine's
//! status or the Account changes, and `SyncUpdate::WorkspacesChanged`
//! with every Workspace's view ([`crate::lease::views`]) when a part calls
//! [`workspaces_changed`], the latest per frame (ADR 0108). A subscriber
//! whose client is slow keeps its mark for the next frame.

use std::sync::{Arc, Mutex, Weak};

use ensemblr_protocol::{
    LeaseView, RequestId, Response, SyncResponse, SyncStatus, SyncUpdate, Update, WorkspaceSyncView,
};

use super::engine::{self, remote};
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

/// The subscribers.
#[derive(Debug, Default)]
pub(crate) struct Feed {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    followers: Vec<Follower>,
    /// Whether a flush waits for the end of the frame.
    planned: bool,
    /// The daemon, for the flush at the end of the frame.
    shared: Weak<Shared>,
    /// How many changes were marked: a flush clears a mark only if no
    /// change came while it read what to send.
    generation: u64,
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    status: bool,
    workspaces: bool,
}

/// Opens a subscription for `subscriber`: the overview now.
pub(super) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let before = lock(&shared.sync.feed.inner).generation;
    let overview = engine::overview_now(shared);
    let mut inner = lock(&shared.sync.feed.inner);
    inner.shared = Arc::downgrade(shared);
    // A change while the overview was read goes out after it.
    let missed = inner.generation != before;
    inner.followers.push(Follower {
        subscriber,
        status: missed,
        workspaces: missed,
    });
    if missed {
        plan(inner);
    }
    Response::Sync(SyncResponse::Overview { overview })
}

/// Ends `subscription` on `connection`, if it is this feed's.
pub(super) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut inner = lock(&shared.sync.feed.inner);
    let Some(at) = inner
        .followers
        .iter()
        .position(|follower| follower.subscriber.is(connection, subscription))
    else {
        return false;
    };
    inner.followers.remove(at);
    true
}

/// Ends `connection`'s subscriptions.
pub(super) fn disconnected(shared: &Shared, connection: ConnectionId) {
    lock(&shared.sync.feed.inner)
        .followers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// Tells every subscriber where sync stands again.
pub(crate) fn status_changed(shared: &Shared) {
    mark(shared, |follower| follower.status = true);
}

/// Tells every subscriber the Workspaces' views again. B and C call it when
/// a lease, an Orphaned ref or a Collaborator changes.
pub(crate) fn workspaces_changed(shared: &Shared) {
    mark(shared, |follower| follower.workspaces = true);
}

fn mark(shared: &Shared, how: impl Fn(&mut Follower)) {
    let mut inner = lock(&shared.sync.feed.inner);
    inner.generation = inner.generation.wrapping_add(1);
    if inner.followers.is_empty() {
        return;
    }
    inner.followers.iter_mut().for_each(how);
    plan(inner);
}

/// Flushes at the end of the frame, unless a flush waits already.
fn plan(mut inner: std::sync::MutexGuard<'_, Inner>) {
    if std::mem::replace(&mut inner.planned, true) {
        return;
    }
    let weak = inner.shared.clone();
    drop(inner);
    // Inside the runtime, as everything that changes sync runs.
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            tokio::time::sleep(crate::hub::FRAME).await;
            if let Some(shared) = weak.upgrade() {
                flush(&shared);
            }
        });
    }
}

/// Sends every marked subscriber what changed, as it is now.
fn flush(shared: &Shared) {
    let (wants, generation) = {
        let mut inner = lock(&shared.sync.feed.inner);
        inner.planned = false;
        let status = inner.followers.iter().any(|follower| follower.status);
        let workspaces = inner.followers.iter().any(|follower| follower.workspaces);
        ((status, workspaces), inner.generation)
    };
    let status = wants.0.then(|| SyncUpdate::StatusChanged {
        status: shared.sync.engine.status(),
        account: engine::account_view(&shared.sync.engine),
    });
    let workspaces = wants.1.then(|| SyncUpdate::WorkspacesChanged {
        workspaces: views(shared),
    });
    let mut inner = lock(&shared.sync.feed.inner);
    // Marks a change set since stay for the flush it planned.
    let current = inner.generation == generation;
    inner.followers.retain_mut(|follower| {
        let sends = [
            (follower.status, &status, 0),
            (follower.workspaces, &workspaces, 1),
        ];
        for (marked, update, which) in sends {
            let Some(update) = update.as_ref().filter(|_| marked) else {
                continue;
            };
            match follower.subscriber.send(Update::Sync(update.clone())) {
                Delivery::Sent if current => {
                    if which == 0 {
                        follower.status = false;
                    } else {
                        follower.workspaces = false;
                    }
                }
                Delivery::Sent | Delivery::Full => {}
                Delivery::Closed => return false,
            }
        }
        true
    });
    // A follower whose client was slow is tried again the next frame, so it
    // hears the last change even if no other follows.
    if inner
        .followers
        .iter()
        .any(|follower| follower.status || follower.workspaces)
    {
        plan(inner);
    }
}

/// Every Workspace's view: the lease's, with the record of each that has
/// no worktree here, which appears only through it.
pub(crate) fn views(shared: &Shared) -> Vec<WorkspaceSyncView> {
    let mut views = crate::lease::views(shared);
    let lease = match shared.sync.engine.status() {
        SyncStatus::SignedOut | SyncStatus::SignedOutElsewhere => LeaseView::Unsynced,
        _ => LeaseView::Free,
    };
    for (workspace, record) in remote::workspaces(shared) {
        if let Some(view) = views.iter_mut().find(|view| view.workspace == workspace) {
            view.remote = Some(record);
        } else {
            views.push(WorkspaceSyncView {
                workspace,
                lease: lease.clone(),
                orphaned: Vec::new(),
                collaborators: Vec::new(),
                remote: Some(record),
            });
        }
    }
    views
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ensemblr_core::paths::Places;
    use ensemblr_protocol::{RequestId, ServerFrame, SyncUpdate, Update};
    use tokio::sync::mpsc;
    use tokio::time::timeout;

    use crate::config::Config;
    use crate::outbox::{ConnectionId, Outbox, Subscriber};
    use crate::shared::Shared;

    #[tokio::test]
    async fn a_follower_whose_client_was_behind_hears_the_last_change_once_it_catches_up() {
        let top = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(&top.path().join("dirs")))
        })
        .unwrap();
        let (frames, mut sent) = mpsc::channel(1);
        let blocking = ServerFrame::Update {
            subscription: RequestId(9),
            update: Update::HarnessesChanged {
                harnesses: Vec::new(),
            },
        };
        frames.try_send(blocking).unwrap();
        let subscriber = Subscriber::new(RequestId(4), Outbox::new(ConnectionId(1), frames));
        let _opened = super::subscribe(&shared, subscriber);

        super::status_changed(&shared);
        tokio::time::sleep(crate::hub::FRAME * 3).await;
        assert!(
            sent.try_recv().is_ok(),
            "the frame that filled the queue is read"
        );

        let frame = timeout(Duration::from_secs(5), sent.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(
                frame,
                ServerFrame::Update {
                    update: Update::Sync(SyncUpdate::StatusChanged { .. }),
                    ..
                }
            ),
            "{frame:?}"
        );
        shared.close();
    }
}
