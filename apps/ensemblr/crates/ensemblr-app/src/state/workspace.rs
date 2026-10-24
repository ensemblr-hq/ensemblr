//! One open Workspace: its detail subscription and its last detail, kept
//! across a switch (phase 7 §2.7, Builder B).
//!
//! The model outlives its subscription: switching away drops the
//! subscription (the client then sends `Unsubscribe`) and keeps the last
//! detail, which shows at once, marked stale, when the user comes back,
//! until the fresh one arrives. Phase 8 hangs the timeline's list state
//! here, which is what a switch must not rebuild.

use ensemblr_client::{Client, ClientError, WorkspaceDetail, WorkspaceEvent};
use ensemblr_core::WorkspaceId;
use gpui::{Context, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::runtime::Io;

/// What a detail pump hands the model.
#[derive(Debug)]
enum DetailFeed {
    /// The Workspace as it is now.
    Detail(Box<WorkspaceDetail>),
    /// It was deleted.
    Removed,
    /// The subscription ended.
    Failed(ClientError),
}

/// One Workspace's view model.
pub(crate) struct WorkspaceModel {
    workspace: WorkspaceId,
    detail: Option<Box<WorkspaceDetail>>,
    /// The detail came from the subscription now running.
    fresh: bool,
    follow: Option<Task<()>>,
}

impl std::fmt::Debug for WorkspaceModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkspaceModel")
            .field("workspace", &self.workspace)
            .field("fresh", &self.fresh)
            .field("following", &self.follow.is_some())
            .finish_non_exhaustive()
    }
}

impl WorkspaceModel {
    /// The model of `workspace`, following nothing yet.
    pub(crate) const fn new(workspace: WorkspaceId) -> Self {
        Self {
            workspace,
            detail: None,
            fresh: false,
            follow: None,
        }
    }

    /// The last detail, fresh or not.
    #[expect(
        dead_code,
        reason = "phase 8's timeline shows it; phase 7 keeps it warm across a switch"
    )]
    pub(crate) fn detail(&self) -> Option<&WorkspaceDetail> {
        self.detail.as_deref()
    }

    /// The detail shown is the one before the switch: the fresh one is on
    /// its way.
    #[expect(
        dead_code,
        reason = "phase 8's timeline marks a stale detail; phase 7 shows none"
    )]
    pub(crate) const fn is_stale(&self) -> bool {
        self.detail.is_some() && !self.fresh
    }

    /// It follows its Workspace's detail now.
    pub(crate) const fn is_following(&self) -> bool {
        self.follow.is_some()
    }

    /// Follows the detail through `client` on `io`, unless it does.
    pub(crate) fn open(&mut self, client: Client, io: &Io, cx: &mut Context<'_, Self>) {
        if self.follow.is_some() {
            return;
        }
        self.fresh = false;
        let workspace = self.workspace;
        let mut feed = io.forward(move |sender| follow_detail(client, workspace, sender));
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(feed) = feed.recv().await {
                if this
                    .update(cx, |model, cx| model.receive(feed, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
        cx.notify();
    }

    /// Stops following: the subscription ends, the last detail stays.
    pub(crate) fn close(&mut self, cx: &mut Context<'_, Self>) {
        if self.follow.take().is_some() {
            self.fresh = false;
            cx.notify();
        }
    }

    fn receive(&mut self, feed: DetailFeed, cx: &mut Context<'_, Self>) {
        match feed {
            DetailFeed::Detail(detail) => {
                self.detail = Some(detail);
                self.fresh = true;
            }
            DetailFeed::Removed => {
                self.detail = None;
                self.follow = None;
            }
            DetailFeed::Failed(error) => {
                tracing::warn!(%error, workspace = %self.workspace, "the detail stopped");
                self.follow = None;
                self.fresh = false;
            }
        }
        cx.notify();
    }
}

/// Follows `workspace`'s detail until nobody listens; dropping the
/// subscription when that happens ends it at the daemon too.
async fn follow_detail(
    client: Client,
    workspace: WorkspaceId,
    sender: UnboundedSender<DetailFeed>,
) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, workspace, &sender) => {}
    }
}

async fn pump(client: &Client, workspace: WorkspaceId, sender: &UnboundedSender<DetailFeed>) {
    let mut subscription = match client.subscribe_workspace(workspace).await {
        Ok(subscription) => subscription,
        Err(error) => {
            let _gone = sender.send(DetailFeed::Failed(error));
            return;
        }
    };
    let first = Box::new(subscription.detail().clone());
    if sender.send(DetailFeed::Detail(first)).is_err() {
        return;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(WorkspaceEvent::Changed(detail) | WorkspaceEvent::Resubscribed(detail)) => {
                DetailFeed::Detail(detail)
            }
            Ok(WorkspaceEvent::Removed) => {
                let _gone = sender.send(DetailFeed::Removed);
                return;
            }
            Ok(WorkspaceEvent::Disconnected) => continue,
            Err(error) => DetailFeed::Failed(error),
        };
        let failed = matches!(feed, DetailFeed::Failed(_));
        if sender.send(feed).is_err() || failed {
            return;
        }
    }
}
