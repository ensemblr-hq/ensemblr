//! Review's four subscriptions (step 0): a Workspace's change list for one
//! source, its files moving, its comments and todos, and its Checks tab.
//! Each holds the latest value per [`Topic`]; [`Feeds::put`] replaces it
//! and marks its followers, and a flush at most once per [`FRAME`] sends
//! each follower the value as it is then. A follower whose client's queue
//! is full keeps its mark for the next flush, so a slow client gets the
//! latest value, never a backlog (ADR 0108), the hub's rule.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ensemblr_core::review::DiffSource;
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{RequestId, ReviewUpdate, Update};
use tokio::runtime::Handle;

use crate::hub::FRAME;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::state::lock;

/// What a review subscription follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Topic {
    /// A Workspace's change list for one source.
    Changes(WorkspaceId, DiffSource),
    /// A Child worktree's change list for one source (ADR 0205).
    ChildChanges(WorkspaceId, WorktreeId, DiffSource),
    /// A Workspace's files and folders, for All files.
    Files(WorkspaceId),
    /// A Child worktree's files and folders, for All files (ADR 0248).
    ChildFiles(WorkspaceId, WorktreeId),
    /// A Workspace's comments and todos.
    Review(WorkspaceId),
    /// A Workspace's Checks tab.
    Checks(WorkspaceId),
}

impl Topic {
    /// The Workspace it is about.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        match self {
            Self::Changes(workspace, _)
            | Self::ChildChanges(workspace, ..)
            | Self::ChildFiles(workspace, _)
            | Self::Files(workspace)
            | Self::Review(workspace)
            | Self::Checks(workspace) => *workspace,
        }
    }
}

/// The subscriptions and their latest values. Cheap to clone: clones share
/// them.
#[derive(Debug, Clone)]
pub(crate) struct Feeds {
    state: Arc<Mutex<State>>,
    runtime: Option<Handle>,
}

#[derive(Debug, Default)]
struct State {
    followers: Vec<Follower>,
    latest: HashMap<Topic, ReviewUpdate>,
    /// A flush is planned.
    planned: bool,
}

#[derive(Debug)]
struct Follower {
    topic: Topic,
    subscriber: Subscriber,
    dirty: bool,
}

impl Feeds {
    /// No followers. Flushes run on the runtime this is called in; outside
    /// one (a unit test), [`Feeds::flush`] runs only when called.
    pub(crate) fn new() -> Self {
        Self {
            state: Arc::default(),
            runtime: Handle::try_current().ok(),
        }
    }

    /// `subscriber` follows `topic` from now on. It has the value as it is
    /// now from its subscription's answer, so it waits for the next
    /// [`Feeds::put`].
    pub(crate) fn follow(&self, topic: Topic, subscriber: Subscriber) {
        lock(&self.state).followers.push(Follower {
            topic,
            subscriber,
            dirty: false,
        });
    }

    /// Whether anyone follows `topic`: the Checks tab shows, say, or a
    /// source's list is wanted.
    pub(crate) fn followed(&self, topic: &Topic) -> bool {
        lock(&self.state)
            .followers
            .iter()
            .any(|follower| follower.topic == *topic)
    }

    /// The connections that follow `topic`, once each.
    pub(crate) fn followers(&self, topic: &Topic) -> Vec<ConnectionId> {
        let mut connections: Vec<ConnectionId> = Vec::new();
        for follower in &lock(&self.state).followers {
            let connection = follower.subscriber.connection();
            if follower.topic == *topic && !connections.contains(&connection) {
                connections.push(connection);
            }
        }
        connections
    }

    /// The topics of `workspace` someone follows, once each.
    pub(crate) fn topics(&self, workspace: WorkspaceId) -> Vec<Topic> {
        let state = lock(&self.state);
        let mut topics: Vec<Topic> = Vec::new();
        for follower in &state.followers {
            if follower.topic.workspace() == workspace && !topics.contains(&follower.topic) {
                topics.push(follower.topic);
            }
        }
        topics
    }

    /// `topic`'s value is now `update`: its followers get it within a
    /// frame. A topic nobody follows keeps nothing.
    pub(crate) fn put(&self, topic: Topic, update: ReviewUpdate) {
        let plan = {
            let mut state = lock(&self.state);
            let mut followed = false;
            for follower in state
                .followers
                .iter_mut()
                .filter(|follower| follower.topic == topic)
            {
                follower.dirty = true;
                followed = true;
            }
            if !followed {
                return;
            }
            state.latest.insert(topic, update);
            !std::mem::replace(&mut state.planned, true)
        };
        if plan {
            self.plan();
        }
    }

    /// Ends `subscription` on `connection`, if it is a review one. Whether
    /// it was.
    pub(crate) fn unsubscribe(&self, connection: ConnectionId, subscription: RequestId) -> bool {
        let mut state = lock(&self.state);
        let before = state.followers.len();
        state
            .followers
            .retain(|follower| !follower.subscriber.is(connection, subscription));
        let ended = state.followers.len() != before;
        forget_unfollowed(&mut state);
        ended
    }

    /// Ends every subscription of `connection`.
    pub(crate) fn disconnected(&self, connection: ConnectionId) {
        let mut state = lock(&self.state);
        state
            .followers
            .retain(|follower| follower.subscriber.connection() != connection);
        forget_unfollowed(&mut state);
    }

    /// Sends every marked follower its topic's latest value, and plans the
    /// next flush while a client's queue is full.
    pub(crate) fn flush(&self) {
        let again = {
            let mut state = lock(&self.state);
            state.planned = false;
            let State {
                followers, latest, ..
            } = &mut *state;
            let mut again = false;
            followers.retain_mut(|follower| {
                if !follower.dirty {
                    return !follower.subscriber.is_closed();
                }
                let Some(update) = latest.get(&follower.topic) else {
                    follower.dirty = false;
                    return true;
                };
                match follower.subscriber.send(Update::Review(update.clone())) {
                    Delivery::Sent => {
                        follower.dirty = false;
                        true
                    }
                    Delivery::Full => {
                        again = true;
                        true
                    }
                    Delivery::Closed => false,
                }
            });
            forget_unfollowed(&mut state);
            state.planned = again;
            again
        };
        if again {
            self.plan();
        }
    }

    /// Flushes a frame from now.
    fn plan(&self) {
        let Some(runtime) = &self.runtime else {
            return;
        };
        let feeds = self.clone();
        runtime.spawn(async move {
            tokio::time::sleep(FRAME).await;
            feeds.flush();
        });
    }
}

/// Drops the latest value of every topic nobody follows any more.
fn forget_unfollowed(state: &mut State) {
    let State {
        followers, latest, ..
    } = state;
    latest.retain(|topic, _| followers.iter().any(|follower| follower.topic == *topic));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ensemblr_core::review::DiffSource;
    use ensemblr_protocol::{RequestId, ReviewUpdate, ServerFrame, Update};

    use super::{Feeds, Topic};
    use crate::hub::tests::{subscriber, workspace_id};
    use crate::outbox::ConnectionId;

    fn review() -> ReviewUpdate {
        ReviewUpdate::Review {
            view: Box::default(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_burst_of_puts_reaches_a_follower_as_one_update() {
        let feeds = Feeds::new();
        let topic = Topic::Review(workspace_id(1));
        let (follower, mut received) = subscriber(1, 7, 8);
        feeds.follow(topic, follower);

        for _ in 0..5 {
            feeds.put(topic, review());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;

        assert!(matches!(
            received.try_recv(),
            Ok(ServerFrame::Update {
                subscription: RequestId(7),
                update: Update::Review(ReviewUpdate::Review { .. }),
            })
        ));
        assert!(received.try_recv().is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn only_a_topics_followers_hear_of_it() {
        let feeds = Feeds::new();
        let (follower, mut received) = subscriber(1, 7, 8);
        feeds.follow(
            Topic::Changes(workspace_id(1), DiffSource::Uncommitted),
            follower,
        );

        feeds.put(Topic::Review(workspace_id(1)), review());
        feeds.put(
            Topic::Changes(workspace_id(1), DiffSource::AllChanges),
            review(),
        );
        tokio::time::sleep(Duration::from_millis(50)).await;

        assert!(received.try_recv().is_err());
        assert_eq!(
            feeds.topics(workspace_id(1)),
            [Topic::Changes(workspace_id(1), DiffSource::Uncommitted)]
        );
    }

    #[test]
    fn unsubscribing_and_disconnecting_end_a_follow() {
        let feeds = Feeds::new();
        let topic = Topic::Checks(workspace_id(1));
        let (one, _one) = subscriber(1, 7, 8);
        let (two, _two) = subscriber(2, 7, 8);
        feeds.follow(topic, one);
        feeds.follow(topic, two);

        assert!(feeds.unsubscribe(ConnectionId(1), RequestId(7)));
        assert!(!feeds.unsubscribe(ConnectionId(1), RequestId(7)));
        assert!(feeds.followed(&topic));
        feeds.disconnected(ConnectionId(2));
        assert!(!feeds.followed(&topic));
    }

    #[tokio::test(start_paused = true)]
    async fn a_full_queue_gets_the_latest_value_later() {
        let feeds = Feeds::new();
        let topic = Topic::Review(workspace_id(1));
        let (follower, mut received) = subscriber(1, 7, 1);
        feeds.follow(topic, follower);

        feeds.put(topic, review());
        tokio::time::sleep(Duration::from_millis(20)).await;
        feeds.put(topic, review());
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(received.try_recv().is_ok());
        tokio::time::sleep(Duration::from_millis(20)).await;

        assert!(received.try_recv().is_ok());
    }
}
