//! The Trackers subscription's followers. Each keeps what it hasn't been
//! sent yet, folded: the latest of each issue, each removal, the latest
//! standing of each source. A flush, at most once a frame, sends each
//! follower its fold as one update; one whose client's queue is full keeps
//! it for the next flush, so a slow client gets the latest Backlog, never
//! a backlog of deltas (ADR 0108).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_protocol::{IntegrationsUpdate, RequestId, SourceFreshness, Update};

use super::backlog::Delta;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::state::lock;

/// The followers.
#[derive(Debug, Default)]
pub(super) struct Feed {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    followers: Vec<Follower>,
    /// A flush is planned.
    planned: bool,
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    unsent: Unsent,
}

/// What a follower hasn't been sent yet.
#[derive(Debug, Default)]
struct Unsent {
    upserts: HashMap<TrackerKey, TrackerIssue>,
    removed: HashSet<TrackerKey>,
    freshness: Option<Vec<SourceFreshness>>,
}

impl Unsent {
    /// Folds `delta` into what is unsent: the latest of each issue, each
    /// removal, and the latest complete list of sources.
    fn add(&mut self, delta: &Delta) {
        for issue in &delta.upserts {
            self.removed.remove(&issue.key);
            self.upserts.insert(issue.key.clone(), issue.clone());
        }
        for key in &delta.removed {
            self.upserts.remove(key);
            self.removed.insert(key.clone());
        }
        if let Some(freshness) = &delta.freshness {
            self.freshness = Some(freshness.clone());
        }
    }

    /// Whether nothing is waiting to be sent.
    fn is_empty(&self) -> bool {
        self.upserts.is_empty() && self.removed.is_empty() && self.freshness.is_none()
    }

    /// The one update that carries everything unsent.
    fn update(&self) -> Update {
        Update::Integrations(IntegrationsUpdate::Trackers {
            upserts: self.upserts.values().cloned().collect(),
            removed: self.removed.iter().cloned().collect(),
            freshness: self.freshness.clone(),
        })
    }
}

impl Feed {
    /// `subscriber` follows from now on; its answer had the Backlog as it
    /// is now.
    pub(super) fn follow(&self, subscriber: Subscriber) {
        lock(&self.inner).followers.push(Follower {
            subscriber,
            unsent: Unsent::default(),
        });
    }

    /// Every follower gets `delta` within a frame. Whether the caller must
    /// plan the flush.
    pub(super) fn put(&self, delta: &Delta) -> bool {
        let mut inner = lock(&self.inner);
        if inner.followers.is_empty() {
            return false;
        }
        for follower in &mut inner.followers {
            follower.unsent.add(delta);
        }
        !std::mem::replace(&mut inner.planned, true)
    }

    /// Sends each follower what it hasn't had. Whether a client's queue
    /// was full, so another flush must be planned.
    pub(super) fn flush(&self) -> bool {
        let mut inner = lock(&self.inner);
        let mut again = false;
        inner.followers.retain_mut(|follower| {
            if follower.unsent.is_empty() {
                return !follower.subscriber.is_closed();
            }
            match follower.subscriber.send(follower.unsent.update()) {
                Delivery::Sent => {
                    follower.unsent = Unsent::default();
                    true
                }
                Delivery::Full => {
                    again = true;
                    true
                }
                Delivery::Closed => false,
            }
        });
        inner.planned = again;
        again
    }

    /// Ends `subscription` on `connection`, if it is this feed's. Whether
    /// it was.
    pub(super) fn unsubscribe(&self, connection: ConnectionId, subscription: RequestId) -> bool {
        let mut inner = lock(&self.inner);
        let mut ended = false;
        inner.followers.retain(|follower| {
            let keep = !follower.subscriber.is(connection, subscription);
            ended |= !keep;
            keep
        });
        ended
    }

    /// Ends every subscription of `connection`.
    pub(super) fn disconnected(&self, connection: ConnectionId) {
        lock(&self.inner)
            .followers
            .retain(|follower| follower.subscriber.connection() != connection);
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::ProjectId;
    use ensemblr_core::integrations::{IssueState, TrackerIssue, TrackerKey};
    use ensemblr_protocol::{
        IntegrationsUpdate, RequestId, ServerFrame, SourceFreshness, TrackerSource, Update,
    };

    use super::Feed;
    use crate::hub::tests::subscriber;
    use crate::integrations::trackers::backlog::Delta;
    use crate::outbox::ConnectionId;

    /// Returns a GitHub issue `number` of `o/r` titled `title`.
    fn issue(number: u64, title: &str) -> TrackerIssue {
        TrackerIssue {
            key: TrackerKey::Github {
                repo: "o/r".to_owned(),
                number,
            },
            identifier: format!("#{number}"),
            title: title.to_owned(),
            url: format!("https://github.com/o/r/issues/{number}"),
            container: None,
            project_name: None,
            priority: 0,
            state: IssueState::Open,
            state_name: String::new(),
            assignee: None,
            viewer: None,
            owner: None,
            account: None,
            takers: Vec::new(),
            updated_at: String::new(),
        }
    }

    fn trackers(frame: ServerFrame) -> (Vec<TrackerIssue>, Vec<TrackerKey>) {
        match frame {
            ServerFrame::Update {
                update:
                    Update::Integrations(IntegrationsUpdate::Trackers {
                        upserts, removed, ..
                    }),
                ..
            } => (upserts, removed),
            other => panic!("{other:?}"),
        }
    }

    /// The sources an update carries, if it carries any.
    fn sources(frame: ServerFrame) -> Option<Vec<SourceFreshness>> {
        match frame {
            ServerFrame::Update {
                update: Update::Integrations(IntegrationsUpdate::Trackers { freshness, .. }),
                ..
            } => freshness,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn deltas_before_a_flush_fold_into_one_update_with_the_latest_of_each() {
        let feed = Feed::default();
        let (follower, mut received) = subscriber(1, 7, 8);
        feed.follow(follower);

        assert!(feed.put(&Delta {
            upserts: vec![issue(1, "one"), issue(2, "two")],
            ..Delta::default()
        }));
        assert!(!feed.put(&Delta {
            upserts: vec![issue(1, "one again")],
            removed: vec![issue(2, "").key],
            ..Delta::default()
        }));
        assert!(!feed.flush());

        let (upserts, removed) = trackers(received.try_recv().unwrap());
        assert_eq!(upserts, [issue(1, "one again")]);
        assert_eq!(removed, [issue(2, "").key]);
        assert!(received.try_recv().is_err());
    }

    #[test]
    fn the_latest_complete_sources_are_sent_even_when_they_are_none() {
        let feed = Feed::default();
        let (follower, mut received) = subscriber(1, 7, 8);
        feed.follow(follower);
        let source = SourceFreshness {
            source: TrackerSource::Github {
                project: ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
                repo: None,
            },
            fetched_at: Some(5),
            refreshing: false,
            failure: None,
            failure_since: None,
        };

        feed.put(&Delta {
            freshness: Some(vec![source]),
            ..Delta::default()
        });
        feed.put(&Delta {
            freshness: Some(Vec::new()),
            ..Delta::default()
        });
        assert!(!feed.flush());
        assert_eq!(sources(received.try_recv().unwrap()), Some(Vec::new()));

        feed.put(&Delta {
            upserts: vec![issue(1, "one")],
            ..Delta::default()
        });
        assert!(!feed.flush());
        assert_eq!(sources(received.try_recv().unwrap()), None);
    }

    #[test]
    fn a_full_queue_keeps_the_fold_for_the_next_flush() {
        let feed = Feed::default();
        let (follower, mut received) = subscriber(1, 7, 1);
        feed.follow(follower);
        feed.put(&Delta {
            upserts: vec![issue(1, "one")],
            ..Delta::default()
        });
        assert!(!feed.flush());
        feed.put(&Delta {
            upserts: vec![issue(2, "two")],
            ..Delta::default()
        });
        assert!(feed.flush());
        assert!(received.try_recv().is_ok());
        assert!(!feed.flush());
        let (upserts, _) = trackers(received.try_recv().unwrap());
        assert_eq!(upserts, [issue(2, "two")]);
    }

    #[test]
    fn unsubscribing_ends_a_follow() {
        let feed = Feed::default();
        let (follower, _received) = subscriber(1, 7, 8);
        feed.follow(follower);
        assert!(feed.unsubscribe(ConnectionId(1), RequestId(7)));
        assert!(!feed.unsubscribe(ConnectionId(1), RequestId(7)));
        assert!(!feed.put(&Delta {
            upserts: vec![issue(1, "one")],
            ..Delta::default()
        }));
    }
}
