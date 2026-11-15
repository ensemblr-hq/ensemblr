//! The shown Workspace's review feeds (ADR 0108: nothing polls): each runs
//! on the I/O runtime and hands every value to the state, the way
//! `WorkspaceModel` follows a detail. Dropping a feed's task drops its
//! channel, the pump stops, and the subscription ends at the daemon.
//! Offline, with no client, nothing follows and fixtures feed the state.

use std::future::Future;

use ensemblr_client::{Client, ClientError, Feed, FeedEvent};
use ensemblr_core::review::DiffSource;
use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::{Context, Task};
use tokio::sync::mpsc::UnboundedSender;

use super::{Follows, ReviewState};
use crate::model::review::files::PAGE;
use crate::runtime::Io;

/// The most commits the source menu lists.
const COMMITS: u32 = 50;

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
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .follows
            .changes
            .as_ref()
            .is_some_and(|(followed, _)| *followed == source)
        {
            return;
        }
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        let task = follow(
            &io,
            client.clone(),
            move |client| async move { client.subscribe_changes(workspace, source).await },
            ReviewState::receive_changes,
            cx,
        );
        self.follows.changes = Some((source, task));
        Self::list_commits(workspace, client, &io, cx);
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

    /// Follows `workspace`'s Checks tab while `shows`, and stops otherwise:
    /// GitHub is asked only while someone looks.
    pub(super) fn follow_checks(
        &mut self,
        workspace: WorkspaceId,
        shows: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.follow_while(
            workspace,
            shows,
            |follows| &mut follows.checks,
            move |client| async move { client.subscribe_checks(workspace).await },
            ReviewState::receive_checks,
            cx,
        );
    }

    /// Follows `workspace`'s files while All files `shows`, and stops
    /// otherwise; its first value and every one after list the tree again.
    pub(super) fn follow_files(
        &mut self,
        workspace: WorkspaceId,
        shows: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.follow_while(
            workspace,
            shows,
            |follows| &mut follows.files,
            move |client| async move { client.subscribe_files(workspace).await },
            ReviewState::files_moved,
            cx,
        );
    }

    /// Runs the feed `open` opens, held in `slot`, while `shows`, handing
    /// each value to `apply`; drops it otherwise, which ends it.
    fn follow_while<T, F>(
        &mut self,
        workspace: WorkspaceId,
        shows: bool,
        slot: fn(&mut Follows) -> &mut Option<Task<()>>,
        open: impl FnOnce(Client) -> F + Send + 'static,
        apply: fn(&mut ReviewState, T, &mut Context<'_, ReviewState>),
        cx: &mut Context<'_, Self>,
    ) where
        T: Clone + Send + 'static,
        F: Future<Output = Result<Feed<T>, ClientError>> + Send + 'static,
    {
        if !shows {
            *slot(&mut self.follows) = None;
            return;
        }
        if slot(&mut self.follows).is_some() {
            return;
        }
        let Some((client, io)) = self.wire(workspace, cx) else {
            return;
        };
        *slot(&mut self.follows) = Some(follow(&io, client, open, apply, cx));
    }

    /// The worktree's entries moved, or All files began to follow them:
    /// lists what shows again.
    fn files_moved(&mut self, (): (), cx: &mut Context<'_, Self>) {
        if let Some(workspace) = self.shown.workspace {
            self.relist(workspace, cx);
        }
    }

    /// The branch's commits, for the source menu.
    fn list_commits(workspace: WorkspaceId, client: Client, io: &Io, cx: &mut Context<'_, Self>) {
        let listed = io.run(async move { client.list_commits(workspace, COMMITS).await });
        cx.spawn(async move |this, cx| match listed.await {
            Some(Ok(commits)) => {
                let _gone = this.update(cx, |state, cx| state.receive_commits(commits, cx));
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
        let listed =
            io.run(async move { client.list_directory(workspace, dir, offset, PAGE).await });
        cx.spawn(async move |this, cx| match listed.await {
            Some(Ok(listing)) => {
                let _gone = this.update(cx, |state, cx| {
                    state.receive_listing(workspace, listing, offset, cx);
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
    open: impl FnOnce(Client) -> F + Send + 'static,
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
            () = pump(open(client), &sender) => {}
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
async fn pump<T: Clone>(
    open: impl Future<Output = Result<Feed<T>, ClientError>>,
    sender: &UnboundedSender<Got<T>>,
) {
    let mut feed = match open.await {
        Ok(feed) => feed,
        Err(error) => {
            let _gone = sender.send(Got::Failed(error));
            return;
        }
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
