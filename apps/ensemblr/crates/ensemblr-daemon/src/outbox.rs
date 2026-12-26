//! The daemon protocol and scheduled update retries.
use ensemblr_protocol::{Failure, Outcome, RequestId, ServerFrame, Update};
use std::sync::Arc;

pub(crate) use ensemblr_socket::server::{ConnectionId, Delivery};
use ensemblr_socket::server::{Kind, Overflow, ServerWire};
pub(crate) type Outbox = ensemblr_socket::server::Outbox<Wire>;
pub(crate) type Subscriber = ensemblr_socket::server::Subscriber<Wire>;
/// The daemon's protocol adapter for the shared connection pump.
#[derive(Debug)]
pub(crate) struct Wire;
impl ServerWire for Wire {
    type Id = RequestId;
    type Frame = ServerFrame;
    type Outcome = Outcome;
    type Update = Update;
    const OVERFLOW: Overflow = Overflow::Coalesce { bytes: 8 << 20 };
    /// Frames `outcome` as the response to `id`.
    fn answer(id: RequestId, outcome: Outcome) -> ServerFrame {
        ServerFrame::Response { id, outcome }
    }
    /// Frames `value` for subscription `id`.
    fn update(id: RequestId, value: Update) -> ServerFrame {
        ServerFrame::Update {
            subscription: id,
            update: value,
        }
    }
    /// Classifies `frame` for accounting and fallback.
    fn kind(frame: &ServerFrame) -> Kind<RequestId> {
        match frame {
            ServerFrame::Response { id, .. } => Kind::Answer(*id),
            ServerFrame::Update {
                update:
                    Update::Settings(ensemblr_protocol::settings::SettingsUpdate::CloneProgress {
                        ..
                    }),
                ..
            } => Kind::Progress,
            ServerFrame::Update { subscription, .. } => Kind::Update(*subscription),
            ServerFrame::SubscriptionEnded { subscription } => Kind::Answer(*subscription),
        }
    }
    /// Returns a small failure for response `id`.
    fn failed(id: RequestId) -> ServerFrame {
        Self::answer(id, Outcome::Err(Failure::Internal))
    }
    /// Returns the terminal frame for subscription `id`.
    fn ended(id: RequestId) -> ServerFrame {
        ServerFrame::SubscriptionEnded { subscription: id }
    }
}
/// A subscription that hears snapshots, and whether it still has the latest
/// one to hear.
#[derive(Debug)]
pub(crate) struct Follower {
    pub(crate) subscriber: Subscriber,
    pub(crate) dirty: bool,
}

impl Follower {
    /// Sends the update `snapshot` makes, if this follower has one to hear;
    /// `snapshot` isn't called otherwise. A full queue keeps the mark, so a
    /// later call tries again. Returns whether to keep the follower: `false`
    /// once its client is gone.
    pub(crate) fn retell(&mut self, snapshot: impl FnOnce() -> Update) -> bool {
        if !self.dirty {
            return true;
        }
        match self.subscriber.send(snapshot()) {
            Delivery::Sent => {
                self.dirty = false;
                true
            }
            Delivery::Full => true,
            Delivery::Closed => false,
        }
    }
}

/// Ends the subscription `subscription` on `connection` among `followers`.
/// Returns whether there was one.
pub(crate) fn unfollow(
    followers: &mut Vec<Follower>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let followed = followers.len();
    followers.retain(|follower| !follower.subscriber.is(connection, subscription));
    followers.len() != followed
}

/// Plans one `run` `delay` from now, unless one is planned already (`planned`)
/// or no follower waits for one (`waiting`). Needs a tokio runtime; without
/// one it plans nothing.
pub(crate) fn plan_once(
    shared: std::sync::Weak<crate::shared::Shared>,
    delay: std::time::Duration,
    (planned, waiting): (&mut bool, bool),
    run: fn(&Arc<crate::shared::Shared>),
) {
    if *planned || !waiting {
        return;
    }
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    *planned = true;
    runtime.spawn(async move {
        tokio::time::sleep(delay).await;
        if let Some(shared) = shared.upgrade() {
            run(&shared);
        }
    });
}
