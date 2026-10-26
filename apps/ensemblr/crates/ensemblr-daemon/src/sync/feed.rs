//! Builder A: `SyncRequest::Subscribe`'s subscribers. Its answer is the
//! whole overview; then `SyncUpdate::StatusChanged` when the engine's
//! status or the Account changes, and `SyncUpdate::WorkspacesChanged`
//! with every Workspace's view ([`crate::lease::views`]) when a part calls
//! [`workspaces_changed`], the latest per frame (ADR 0108).

use std::sync::Arc;

use ensemblr_protocol::{RequestId, Response, SyncOverview, SyncResponse, SyncStatus};

use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// The subscribers.
#[derive(Debug, Default)]
pub(crate) struct Feed {}

/// Opens a subscription for `subscriber`: the overview now.
pub(super) fn subscribe(_shared: &Arc<Shared>, _subscriber: Subscriber) -> Response {
    Response::Sync(SyncResponse::Overview {
        overview: SyncOverview {
            status: SyncStatus::SignedOut,
            account: None,
            workspaces: Vec::new(),
        },
    })
}

/// Ends `subscription` on `connection`, if it is this feed's.
pub(super) fn unsubscribe(
    _shared: &Shared,
    _connection: ConnectionId,
    _subscription: RequestId,
) -> bool {
    false
}

/// Ends `connection`'s subscriptions.
pub(super) fn disconnected(_shared: &Shared, _connection: ConnectionId) {}

/// Tells every subscriber the Workspaces' views again. B and C call it when
/// a lease, an Orphaned ref or a Collaborator changes.
#[expect(dead_code, reason = "B and C call it")]
pub(crate) fn workspaces_changed(_shared: &Shared) {}
