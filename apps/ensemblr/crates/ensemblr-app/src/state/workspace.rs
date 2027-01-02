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
use crate::state::retry::{RETRY_FIRST, retried, route_failed};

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
    /// A follow its route ended is kept: it opens again by itself.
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
                if !route_failed(&error) {
                    self.follow = None;
                }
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

/// Sends the Workspace's detail from `client` for `workspace` to `sender`.
/// Returns when the receiver closes, the Workspace is gone or the daemon
/// refused for good. A feed its route ended opens again once `client` connects
/// anew.
async fn pump(client: &Client, workspace: WorkspaceId, sender: &UnboundedSender<DetailFeed>) {
    let mut connections = client.connections();
    loop {
        connections.mark_unchanged();
        let Some(error) = followed(client, workspace, sender).await else {
            return;
        };
        let lost = route_failed(&error);
        if sender.send(DetailFeed::Failed(error)).is_err()
            || !lost
            || connections.changed().await.is_err()
        {
            return;
        }
    }
}

/// Runs one subscription of `client` to `workspace`'s detail, sending the
/// first and each change to `sender`. Returns the error that ended it, or
/// `None` once the Workspace is gone or nobody listens.
async fn followed(
    client: &Client,
    workspace: WorkspaceId,
    sender: &UnboundedSender<DetailFeed>,
) -> Option<ClientError> {
    let mut subscription = match retried(
        || client.subscribe_workspace(workspace),
        RETRY_FIRST,
        |error| {
            tracing::debug!(%error, "the Workspace detail will try again");
        },
    )
    .await
    {
        Ok(subscription) => subscription,
        Err(error) => return Some(error),
    };
    let first = Box::new(subscription.detail().clone());
    if sender.send(DetailFeed::Detail(first)).is_err() {
        return None;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(WorkspaceEvent::Changed(detail) | WorkspaceEvent::Resubscribed(detail)) => {
                DetailFeed::Detail(detail)
            }
            Ok(WorkspaceEvent::Removed) => {
                let _gone = sender.send(DetailFeed::Removed);
                return None;
            }
            Ok(WorkspaceEvent::Disconnected) => continue,
            Err(error) => return Some(error),
        };
        if sender.send(feed).is_err() {
            return None;
        }
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use crate::model::workspaces::testing::{workspace, workspace_id};
    use crate::state::fake_daemon::{FakeDaemon, PATIENCE, Unadmitted, gate, wait_until};
    use gpui::{AppContext as _, TestAppContext};
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[gpui::test]
    fn a_detail_turned_away_at_the_route_is_followed_again_once_the_client_connects_again(
        cx: &mut TestAppContext,
    ) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let fake = FakeDaemon::concurrent(|_| subscribed_detail());
        FakeDaemon::allow(cx);
        let route = Unadmitted::new(fake.socket());
        let client = runtime
            .block_on(Client::dial(route.clone(), "detail lost"))
            .unwrap();
        let model = cx.new(|_| WorkspaceModel::new(workspace_id(2)));
        route.turn_away_once();
        fake.drop_connections();
        model.update(cx, |model, cx| {
            model.open(client.clone(), &Io::new(runtime.handle().clone()), cx);
        });
        wait_until(cx, |_| route.turned_away());

        let _answer = runtime.block_on(client.status());

        wait_until(cx, |cx| model.read_with(cx, |model, _| model.is_current()));
    }

    /// A fake daemon's answer to a detail subscription.
    fn subscribed_detail() -> serde_json::Value {
        json!({"ok": {"type": "workspace_subscribed", "detail": WorkspaceDetail {
            summary: workspace(2, 1, "Remote"), path: "/remote".into(), port: 0,
            source: ensemblr_core::Source::DefaultBranch,
            settings: ensemblr_core::settings::RepoSettings::default(),
            settings_diagnostics: Vec::new(), files: Vec::new(),
            watch: ensemblr_client::WatchState::default(), dock: ensemblr_client::Dock::default(),
        }}})
    }

    /// Checks that one dropped first detail read returns its snapshot without updates.
    #[tokio::test]
    async fn a_dropped_first_workspace_open_recovers_without_an_update() {
        let (release, hold) = gate();
        let (entered, waiting) = std::sync::mpsc::channel();
        let tries = AtomicUsize::new(0);
        let fake = FakeDaemon::concurrent(move |_| {
            if tries.fetch_add(1, Ordering::SeqCst) == 0 {
                entered.send(()).unwrap();
                hold();
            }
            subscribed_detail()
        });
        let client = Client::connect(fake.socket(), "workspace retry")
            .await
            .unwrap();
        let (sender, mut details) = tokio::sync::mpsc::unbounded_channel();
        let task = tokio::spawn(follow_detail(client, workspace_id(2), sender));
        tokio::task::spawn_blocking(move || waiting.recv_timeout(PATIENCE).unwrap())
            .await
            .unwrap();
        fake.drop_connections();
        release.send(()).unwrap();
        let detail = tokio::time::timeout(PATIENCE, details.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(detail, DetailFeed::Detail(_)),
            "a detail, not a final failure"
        );
        assert_eq!(fake.requests("subscribe_workspace").len(), 2);
        drop(details);
        tokio::time::timeout(PATIENCE, task).await.unwrap().unwrap();
    }
}
