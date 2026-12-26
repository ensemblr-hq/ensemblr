//! Builder C's [`crate::Client`] methods: the Backlog's feed
//! ([`Client::subscribe_trackers`], passing its deltas on), refreshing,
//! dismissing and restoring a Tracker issue, and a Workspace's first
//! message from its issue.

use std::fmt;

use ensemblr_core::attachment::Attachment;
use ensemblr_core::integrations::{
    IssueContainer, LinkChange, LinkTracker, TrackerIssue, TrackerKey,
};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{
    IntegrationsRequest, IntegrationsResponse, IntegrationsUpdate, IssueLinksInfo, Request,
    Response, SourceFreshness, Update,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::Live;
use ensemblr_socket::Step;

/// A Workspace's first message from its issue: the app puts it in the
/// draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueSeed {
    /// The prompt.
    pub prompt: String,
    /// The issue, written out.
    pub attachments: Vec<Attachment>,
}

impl Client {
    /// Follows the Backlog: every Tracker issue now, then each change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_trackers(&self) -> Result<TrackersFeed, ClientError> {
        let (live, (issues, freshness)) = open_trackers(self).await?;
        Ok(TrackersFeed {
            client: self.clone(),
            live,
            issues,
            freshness,
        })
    }

    /// Refreshes every source, `force` asking even a fresh one; once each
    /// has finished, where every one stands.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn refresh_trackers(&self, force: bool) -> Result<Vec<SourceFreshness>, ClientError> {
        match self
            .integrations(IntegrationsRequest::RefreshTrackers { force })
            .await?
        {
            IntegrationsResponse::Freshness { freshness } => Ok(freshness),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Which teams and projects `project` takes issues from, and what else its
    /// accounts offer (ADR 0278).
    ///
    /// # Errors
    ///
    /// `unknown_project`, or a [`ClientError`] when the daemon can't be reached.
    pub async fn issue_links(&self, project: ProjectId) -> Result<IssueLinksInfo, ClientError> {
        match self
            .integrations(IntegrationsRequest::IssueLinks { project })
            .await?
        {
            IntegrationsResponse::IssueLinks { info } => Ok(*info),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes `change` to what `project` takes issues of `tracker` from, for
    /// every clone and every Machine of the Fleet (ADR 0278).
    ///
    /// # Errors
    ///
    /// `issue_links_unreadable` when the daemon can't read the links there,
    /// `unknown_project`, `invalid_request` for a list the tracker can't keep,
    /// or a [`ClientError`] when the daemon can't be reached.
    pub async fn change_issue_links(
        &self,
        project: ProjectId,
        tracker: LinkTracker,
        change: LinkChange,
    ) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::ChangeIssueLinks {
            project,
            tracker,
            change,
        })
        .await
    }

    /// Which of the daemon's Projects take `issue`, which `container` numbers.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn issue_takers(
        &self,
        issue: TrackerKey,
        container: IssueContainer,
    ) -> Result<Vec<ProjectId>, ClientError> {
        match self
            .integrations(IntegrationsRequest::IssueTakers { issue, container })
            .await?
        {
            IntegrationsResponse::IssueTakers { projects } => Ok(projects),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Leaves `key` off this Machine's Backlog; nothing is written to the
    /// tracker.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn dismiss_tracker_issue(&self, key: TrackerKey) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::DismissTrackerIssue { key })
            .await
    }

    /// Puts a dismissed `key` back on the Backlog.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn restore_tracker_issue(&self, key: TrackerKey) -> Result<(), ClientError> {
        self.integrations_done(IntegrationsRequest::RestoreTrackerIssue { key })
            .await
    }

    /// What the first message of `workspace`, made from an issue, starts
    /// with.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `integrations` `no_linked_issue`.
    pub async fn issue_seed(&self, workspace: WorkspaceId) -> Result<IssueSeed, ClientError> {
        match self
            .integrations(IntegrationsRequest::IssueSeed { workspace })
            .await?
        {
            IntegrationsResponse::Seed {
                prompt,
                attachments,
            } => Ok(IssueSeed {
                prompt,
                attachments,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }
}

/// What the Backlog's feed says next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackersEvent {
    /// Issues changed or went, and sources' standing changed.
    Changed {
        /// Issues new or changed.
        upserts: Vec<TrackerIssue>,
        /// Issues gone.
        removed: Vec<TrackerKey>,
        /// Every source, when the set or any standing changed: it replaces
        /// the one held, so a source that went is gone.
        freshness: Option<Vec<SourceFreshness>>,
    },
    /// The connection dropped; the next call subscribes again.
    Disconnected,
    /// The feed is back after a dropped connection, with the whole Backlog.
    Resubscribed {
        /// Every issue.
        issues: Vec<TrackerIssue>,
        /// Every source.
        freshness: Vec<SourceFreshness>,
    },
}

/// Follows the Backlog. Dropping it ends the subscription.
pub struct TrackersFeed {
    client: Client,
    live: Live,
    issues: Vec<TrackerIssue>,
    freshness: Vec<SourceFreshness>,
}

impl fmt::Debug for TrackersFeed {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrackersFeed")
            .field("connected", &self.live.connected())
            .field("issues", &self.issues.len())
            .finish_non_exhaustive()
    }
}

impl TrackersFeed {
    /// The Backlog as the subscription opened.
    #[must_use]
    pub fn issues(&self) -> &[TrackerIssue] {
        &self.issues
    }

    /// Every source as the subscription opened.
    #[must_use]
    pub fn freshness(&self) -> &[SourceFreshness] {
        &self.freshness
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix, such as another protocol
    /// version.
    pub async fn next(&mut self) -> Result<TrackersEvent, ClientError> {
        let client = &self.client;
        loop {
            let update = match self
                .live
                .next(|| open_trackers(client), ClientError::is_transient)
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(TrackersEvent::Disconnected),
                Step::Resubscribed(state) => {
                    let (issues, freshness) = state;
                    return Ok(TrackersEvent::Resubscribed { issues, freshness });
                }
            };
            if let Update::Integrations(IntegrationsUpdate::Trackers {
                upserts,
                removed,
                freshness,
            }) = update
            {
                return Ok(TrackersEvent::Changed {
                    upserts,
                    removed,
                    freshness,
                });
            }
        }
    }
}

/// Opens the Trackers subscription on the current connection.
async fn open_trackers(
    client: &Client,
) -> Result<(Live, (Vec<TrackerIssue>, Vec<SourceFreshness>)), ClientError> {
    client
        .open_subscription(
            Request::Integrations(IntegrationsRequest::SubscribeTrackers),
            |response| match response {
                Response::Integrations(IntegrationsResponse::Trackers { issues, freshness }) => {
                    Some((issues, freshness))
                }
                _ => None,
            },
        )
        .await
}
