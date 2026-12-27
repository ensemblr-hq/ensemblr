//! The shown Workspace's review feeds (ADR 0108: nothing polls): each runs
//! on the I/O runtime and hands every value to the state, the way
//! `WorkspaceModel` follows a detail. Dropping a feed's task drops its
//! channel, the pump stops, and the subscription ends at the daemon.
//! Offline, with no client, nothing follows and fixtures feed the state.

use std::future::Future;
use std::time::Duration;

use ensemblr_client::{ChecksWant, Client, ClientError, Feed, FeedEvent};
use ensemblr_core::review::DiffSource;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use gpui::{Context, Task};
use tokio::sync::mpsc::UnboundedSender;

use super::{ChecksFollow, PanelTab, PanelView, ReviewState, current_want};
use crate::model::review::files::PAGE;
use crate::runtime::Io;

/// The most commits the source menu lists.
const COMMITS: u32 = 50;

/// The pause before a feed that failed to open, in a way waiting can fix,
/// is opened again; it doubles up to [`RETRY_MOST`].
pub(crate) const RETRY_FIRST: Duration = Duration::from_secs(1);

/// The longest pause between two tries.
const RETRY_MOST: Duration = Duration::from_secs(30);

/// What a pump hands the state.
enum Got<T> {
    /// The value, as it is now.
    Value(T),
    /// The feed ended; why.
    Failed(ClientError),
}

impl ReviewState {
    /// The client of the Environment that holds `workspace` and the
    /// runtime, when connected.
    fn wire(&self, workspace: WorkspaceId, cx: &Context<'_, Self>) -> Option<(Client, Io)> {
        let app = self.app.read(cx);
        Some((
            app.client_of_workspace(workspace)?.clone(),
            app.io()?.clone(),
        ))
    }

    /// Follows `workspace`'s change list for `source`, unless it does.
    pub(super) fn follow_changes(
        &mut self,
        workspace: WorkspaceId,
        source: DiffSource,
        worktree: Option<WorktreeId>,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .follows
            .changes
            .as_ref()
            .is_some_and(|(followed, _)| *followed == (source, worktree))
        {
            return;
        }
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        let task = follow(
            &io,
            client.clone(),
            move |client| async move {
                client
                    .subscribe_changes_in(workspace, worktree, source)
                    .await
            },
            ReviewState::receive_changes,
            cx,
        );
        // The last source's rows would open its paths under the new one.
        if self
            .follows
            .changes
            .replace(((source, worktree), task))
            .is_some()
        {
            self.shown.changes = None;
            self.shown.revision += 1;
            cx.notify();
        }
        Self::list_commits(workspace, worktree, client, &io, cx);
    }

    /// Lists `workspace`'s commits again, for the source menu.
    pub(super) fn relist_commits(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if let Some((client, io)) = self.wire(workspace, cx) {
            let worktree = self.views.get(&workspace).and_then(|view| view.worktree);
            Self::list_commits(workspace, worktree, client, &io, cx);
        }
    }

    /// Follows `workspace`'s comments and todos, unless it does.
    pub(super) fn follow_review(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if self.follows.review.is_some() {
            return;
        }
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        self.follows.review = Some(follow(
            &io,
            client,
            move |client| async move { client.subscribe_review(workspace).await },
            ReviewState::receive_review,
            cx,
        ));
    }

    /// Follows `workspace`'s Checks feed, carrying `want`. A feed followed
    /// already is told of a changed want instead of being opened again.
    pub(super) fn follow_checks(
        &mut self,
        workspace: WorkspaceId,
        want: ChecksWant,
        cx: &mut Context<'_, Self>,
    ) {
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        if let Some(follow) = &self.follows.checks {
            if follow.current() == want {
                return;
            }
            if let Ok(mut shared) = follow.want.lock() {
                *shared = want;
            }
            drop(io.run(async move {
                if let Err(error) = client.set_checks_want(workspace, want).await {
                    tracing::debug!(%error, "the daemon didn't take the Checks want");
                }
            }));
            return;
        }
        let shared = std::sync::Arc::new(std::sync::Mutex::new(want));
        let opening = shared.clone();
        let task = follow(
            &io,
            client,
            move |client| {
                let want = current_want(&opening);
                async move { client.subscribe_checks(workspace, want).await }
            },
            ReviewState::receive_checks,
            cx,
        );
        self.follows.checks = Some(ChecksFollow {
            want: shared,
            _task: task,
        });
    }

    /// Follows the files of `workspace`'s `worktree` (`None`: the root)
    /// while All files `shows`, and stops otherwise; its first value and
    /// every one after list the tree again. A feed of another worktree ends
    /// as this one opens.
    pub(super) fn follow_files(
        &mut self,
        workspace: WorkspaceId,
        shows: bool,
        worktree: Option<WorktreeId>,
        cx: &mut Context<'_, Self>,
    ) {
        if !shows {
            self.follows.files = None;
            return;
        }
        if self
            .follows
            .files
            .as_ref()
            .is_some_and(|(followed, _)| *followed == worktree)
        {
            return;
        }
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        let task = follow(
            &io,
            client,
            move |client| async move { client.subscribe_files_in(workspace, worktree).await },
            ReviewState::files_moved,
            cx,
        );
        self.follows.files = Some((worktree, task));
    }

    /// Whether the files feed followed isn't the one `view` wants: none
    /// while All files shows, one while it doesn't, or one of another
    /// worktree.
    pub(super) fn files_follow_differs(&self, view: &PanelView) -> bool {
        let shows = view.tab == PanelTab::AllFiles;
        match &self.follows.files {
            None => shows,
            Some((followed, _)) => !shows || *followed != view.worktree,
        }
    }

    /// The worktree's entries moved, or All files began to follow them:
    /// lists what shows again.
    fn files_moved(&mut self, (): (), cx: &mut Context<'_, Self>) {
        if let Some(workspace) = self.shown.workspace {
            self.relist(workspace, cx);
        }
    }

    /// The branch's commits, for the source menu.
    fn list_commits(
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        client: Client,
        io: &Io,
        cx: &mut Context<'_, Self>,
    ) {
        let listed =
            io.run(async move { client.list_commits_in(workspace, worktree, COMMITS).await });
        cx.spawn(async move |this, cx| match listed.await {
            Some(Ok(commits)) => {
                let _gone = this.update(cx, |state, cx| {
                    // A list for a Workspace no longer shown isn't this one's.
                    if state.shown.workspace == Some(workspace) {
                        state.receive_commits(commits, cx);
                    }
                });
            }
            Some(Err(error)) => tracing::debug!(%error, "no commits for the source menu"),
            None => {}
        })
        .detach();
    }

    /// Lists a page of `dir`, `offset` entries in.
    pub(crate) fn list_directory(
        &self,
        workspace: WorkspaceId,
        dir: Option<RepoPath>,
        offset: u32,
        cx: &mut Context<'_, Self>,
    ) {
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        let asked = self
            .views
            .get(&workspace)
            .map_or(0, |view| view.tree.generation(dir.as_ref()));
        let worktree = self.views.get(&workspace).and_then(|view| view.worktree);
        let listed = io.run(async move {
            client
                .list_directory_in(workspace, worktree, dir, offset, PAGE)
                .await
        });
        cx.spawn(async move |this, cx| match listed.await {
            Some(Ok(listing)) => {
                let _gone = this.update(cx, |state, cx| {
                    let follows = state.views.get(&workspace).is_none_or(|view| {
                        view.worktree == worktree
                            && view.tree.follows(listing.dir.as_ref(), offset, asked)
                    });
                    if follows {
                        state.receive_listing(workspace, listing, offset, cx);
                    }
                });
            }
            Some(Err(error)) => tracing::warn!(%error, "couldn't list a directory"),
            None => {}
        })
        .detach();
    }

    /// Lists the root and every open folder again: the worktree's entries
    /// moved.
    fn relist(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let open: Vec<RepoPath> = self
            .views
            .get(&workspace)
            .map(|view| view.tree.open_dirs().cloned().collect())
            .unwrap_or_default();
        self.list_directory(workspace, None, 0, cx);
        for dir in open {
            self.list_directory(workspace, Some(dir), 0, cx);
        }
    }
}

/// Follows the feed `open` opens through `client` on `io`, handing each
/// value to `apply`, until the task is dropped.
fn follow<T, F>(
    io: &Io,
    client: Client,
    open: impl Fn(Client) -> F + Send + Sync + 'static,
    apply: fn(&mut ReviewState, T, &mut Context<'_, ReviewState>),
    cx: &mut Context<'_, ReviewState>,
) -> Task<()>
where
    T: Clone + Send + 'static,
    F: Future<Output = Result<Feed<T>, ClientError>> + Send + 'static,
{
    let mut feed = io.forward(move |sender| async move {
        tokio::select! {
            () = sender.closed() => {}
            () = pump(|| open(client.clone()), &sender) => {}
        }
    });
    cx.spawn(async move |this, cx| {
        while let Some(got) = feed.recv().await {
            let applied = this.update(cx, |state, cx| match got {
                Got::Value(value) => apply(state, value, cx),
                Got::Failed(error) => tracing::warn!(%error, "a review feed stopped"),
            });
            if applied.is_err() {
                return;
            }
        }
    })
}

/// Sends the feed's first value, then each change, until it fails or
/// nobody listens.
async fn pump<T: Clone, F>(open: impl Fn() -> F, sender: &UnboundedSender<Got<T>>)
where
    F: Future<Output = Result<Feed<T>, ClientError>>,
{
    let Some(mut feed) = opened(open, sender, RETRY_FIRST).await else {
        return;
    };
    if sender.send(Got::Value(feed.start().clone())).is_err() {
        return;
    }
    loop {
        let got = match feed.next().await {
            Ok(FeedEvent::Changed(value) | FeedEvent::Resubscribed(value)) => Got::Value(value),
            Ok(FeedEvent::Disconnected) => continue,
            Err(error) => Got::Failed(error),
        };
        let failed = matches!(got, Got::Failed(_));
        if sender.send(got).is_err() || failed {
            return;
        }
    }
}

/// Returns what `open` opens, or `None` once it fails in a way waiting can't
/// fix, that failure sent to `sender`. Other failures are tried again by
/// [`retried`], starting at `pause`, so a feed doesn't stay closed while its
/// Workspace shows. A feed open already reconnects by itself.
async fn opened<V, T, F>(
    open: impl Fn() -> F,
    sender: &UnboundedSender<Got<T>>,
    pause: Duration,
) -> Option<V>
where
    F: Future<Output = Result<V, ClientError>>,
{
    retried(open, pause, |error, _| {
        tracing::debug!(%error, "a review feed didn't open; trying again");
    })
    .await
    .map_err(|error| {
        let _gone = sender.send(Got::Failed(error));
    })
    .ok()
}

/// Calls `open` until it succeeds, trying again while it fails in a way
/// waiting can fix (a route or a connection that dropped), after a pause that
/// starts at `pause` and doubles up to [`RETRY_MOST`]. `retrying` hears each
/// such failure and the pause that follows it.
///
/// # Errors
///
/// The first failure waiting won't fix.
pub(crate) async fn retried<V, F>(
    open: impl Fn() -> F,
    mut pause: Duration,
    retrying: impl Fn(&ClientError, Duration),
) -> Result<V, ClientError>
where
    F: Future<Output = Result<V, ClientError>>,
{
    loop {
        match open().await {
            Err(error) if error.is_transient() => {
                retrying(&error, pause);
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(RETRY_MOST);
            }
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use ensemblr_client::ClientError;

    use super::{Got, opened};

    #[test]
    fn a_feed_opens_again_while_waiting_can_fix_it_and_stops_when_not() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let tries = Cell::new(0);
        let (sender, mut got) = tokio::sync::mpsc::unbounded_channel::<Got<()>>();
        let open = || {
            tries.set(tries.get() + 1);
            let error = if tries.get() < 3 {
                ClientError::Disconnected
            } else {
                ClientError::Unexpected
            };
            async move { Err::<(), _>(error) }
        };
        let feed = runtime.block_on(opened(open, &sender, Duration::from_millis(1)));
        assert!(feed.is_none());
        assert_eq!(tries.get(), 3);
        assert!(matches!(
            got.try_recv(),
            Ok(Got::Failed(ClientError::Unexpected))
        ));
        assert!(got.try_recv().is_err(), "one failure sent");
    }
}
