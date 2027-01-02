//! One open Workspace: its detail subscription and its last detail, kept
//! across a switch (phase 7 §2.7, Builder B).
//!
//! The model outlives its subscription: switching away drops the
//! subscription (the client then sends `Unsubscribe`) and keeps the last
//! detail, which shows at once when the user comes back, until the fresh
//! one arrives. Phase 8 hangs the timeline's list state here, which is what
//! a switch must not rebuild.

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
    /// The detail came from the subscription it follows, not an earlier one.
    /// Whatever ends the subscription clears it.
    current: bool,
    follow: Option<Task<()>>,
}

impl std::fmt::Debug for WorkspaceModel {
    /// Writes the Workspace and whether it is followed to `f`, the detail
    /// left out.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkspaceModel")
            .field("workspace", &self.workspace)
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
            current: false,
            follow: None,
        }
    }

    /// The model holding `detail`, for fixtures, which have no daemon to read
    /// one from.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn holding(detail: WorkspaceDetail) -> Self {
        Self {
            workspace: detail.summary.id,
            detail: Some(Box::new(detail)),
            current: false,
            follow: None,
        }
    }

    /// Takes in `detail` and notifies `cx`, as from a subscription it
    /// follows.
    #[cfg(test)]
    pub(crate) fn hear(&mut self, detail: WorkspaceDetail, cx: &mut Context<'_, Self>) {
        self.follow = Some(Task::ready(()));
        self.receive(DetailFeed::Detail(Box::new(detail)), cx);
    }

    /// The last detail, from this subscription or an earlier one: the dock
    /// folds it (phase 9).
    pub(crate) fn detail(&self) -> Option<&WorkspaceDetail> {
        self.detail.as_deref()
    }

    /// It follows its Workspace's detail now.
    pub(crate) const fn is_following(&self) -> bool {
        self.follow.is_some()
    }

    /// Whether its detail is what the daemon says now, rather than one kept
    /// from an earlier visit.
    pub(crate) const fn is_current(&self) -> bool {
        self.current
    }

    /// Follows the detail through `client` on `io`, unless it does.
    pub(crate) fn open(&mut self, client: Client, io: &Io, cx: &mut Context<'_, Self>) {
        if self.follow.is_some() {
            return;
        }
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
            self.current = false;
            cx.notify();
        }
    }

    /// Takes in `feed`, what the subscription handed over, and notifies `cx`.
    fn receive(&mut self, feed: DetailFeed, cx: &mut Context<'_, Self>) {
        self.current = matches!(feed, DetailFeed::Detail(_));
        match feed {
            DetailFeed::Detail(detail) => self.detail = Some(detail),
            DetailFeed::Removed => {
                self.detail = None;
                self.follow = None;
            }
            DetailFeed::Failed(error) => {
                tracing::warn!(%error, workspace = %self.workspace, "the detail stopped");
                self.follow = None;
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
