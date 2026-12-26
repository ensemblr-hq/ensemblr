//! What the review views ask the daemon to do, for the shown Workspace:
//! each runs on the I/O runtime; a refusal is said in a toast in the
//! window that asked, in the strings module's words (ADR 0115), and what
//! went well is said once, quietly. Nothing runs while disconnected.

use std::future::Future;

use ensemblr_client::{
    Client, ClientError, DiscardPreview, DiscardScope, DiscardToken, DocumentSelection, NewComment,
    SessionState,
};
use ensemblr_core::followup::Disposition;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::merge::{MergeMethod, MergeOutcome, MergePreview};
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::review::{CommentId, CommitId, TodoId};
use ensemblr_core::{RepoPath, SessionId, WorkspaceId};
use gpui::{AnyWindowHandle, App, Context, Task};
use gpui_component::notification::Notification;

use super::{ReviewState, ToChat};
use crate::model::review::checks::forge_of;
use crate::runtime::Io;
use crate::state::toast::push as toast;
use crate::strings::review::said;

/// A draft tab an action claimed for its new Session: the Workspace, the
/// draft tab's number and the Session's id.
type Claimed = (WorkspaceId, u32, SessionId);

impl ReviewState {
    /// The forge `workspace` is on, which words a refusal about it: its
    /// Project's, else what the shown checks say while they are its own.
    ///
    /// `workspace` is the one a request is about, `None` for a fixture's,
    /// which takes the shown checks; `cx` reads the app's state. Returns
    /// `None` while neither says.
    pub(crate) fn forge_on(&self, workspace: Option<WorkspaceId>, cx: &App) -> Option<Forge> {
        let app = self.app.read(cx);
        workspace
            .and_then(|workspace| {
                let project = app.store().workspace(workspace)?.project;
                let info = app.retained_project(project)?.forge.as_ref()?;
                Some(info.forge)
            })
            .or_else(|| {
                (workspace.is_none() || workspace == self.shown.workspace)
                    .then(|| forge_of(self.shown.checks.as_deref()))
                    .flatten()
            })
    }

    /// Runs `work` on the client for the shown Workspace and hands back its
    /// answer; `Err(Disconnected)` with no client or no Workspace.
    pub(crate) fn call<T, F>(
        &self,
        work: impl FnOnce(Client, WorkspaceId) -> F,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<T, ClientError>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        self.call_in(self.shown.workspace, work, cx)
    }

    /// Runs `work` on the client for `workspace`, as [`Self::call`] does.
    pub(crate) fn call_in<T, F>(
        &self,
        workspace: Option<WorkspaceId>,
        work: impl FnOnce(Client, WorkspaceId) -> F,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<T, ClientError>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let app = self.app.read(cx);
        let (Some(workspace), Some(io)) = (workspace, app.io()) else {
            return Task::ready(Err(ClientError::Disconnected));
        };
        let Some(client) = app.client_of_workspace(workspace) else {
            return Task::ready(Err(ClientError::Disconnected));
        };
        let running = io.run(work(client.clone(), workspace));
        cx.background_executor()
            .spawn(async move { running.await.unwrap_or(Err(ClientError::Disconnected)) })
    }

    /// Runs `work` for the shown Workspace, then `done` with its answer
    /// while that Workspace still shows; a refusal is said in `window`.
    /// Unlike [`Self::run`], the panel isn't busy meanwhile.
    ///
    /// `work` makes the request with the client and the Workspace it is
    /// given; `cx` is the review's context.
    pub(crate) fn run_while_shown<T, F>(
        &self,
        work: impl FnOnce(Client, WorkspaceId) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
        done: impl FnOnce(&mut Self, T, Option<AnyWindowHandle>, &mut Context<'_, Self>) + 'static,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let asked = self.shown.workspace;
        let forge = self.forge_on(asked, cx);
        let answer = self.call(work, cx);
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _gone = this.update(cx, |state, cx| match answer {
                Ok(value) if state.shown.workspace == asked => done(state, value, window, cx),
                Ok(_) => {}
                Err(error) => refused(&error, forge, window, cx),
            });
        })
        .detach();
    }

    /// Runs `work` as [`Self::call`] does, then `done` with its answer; a
    /// refusal is said in `window`.
    ///
    /// `work` makes the request with the client and the shown Workspace;
    /// `cx` is the review's context.
    pub(crate) fn run<T, F>(
        &mut self,
        work: impl FnOnce(Client, WorkspaceId) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
        done: impl FnOnce(&mut Self, T, Option<AnyWindowHandle>, &mut Context<'_, Self>) + 'static,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let forge = self.forge_on(self.shown.workspace, cx);
        self.run_settled(
            work,
            window,
            cx,
            move |state, answer, window, cx| match answer {
                Ok(value) => done(state, value, window, cx),
                Err(error) => refused(&error, forge, window, cx),
            },
        );
    }

    /// Runs `work` as [`Self::call`] does, then `settled` with its answer,
    /// a refusal included.
    fn run_settled<T, F>(
        &mut self,
        work: impl FnOnce(Client, WorkspaceId) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
        settled: impl FnOnce(
            &mut Self,
            Result<T, ClientError>,
            Option<AnyWindowHandle>,
            &mut Context<'_, Self>,
        ) + 'static,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let answer = self.call(work, cx);
        self.in_flight += 1;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _gone = this.update(cx, |state, cx| {
                state.in_flight = state.in_flight.saturating_sub(1);
                cx.notify();
                settled(state, answer, window, cx);
            });
        })
        .detach();
    }

    /// Marks `path` viewed as it is now, or takes the mark off.
    pub(crate) fn set_viewed(
        &mut self,
        path: RepoPath,
        viewed: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        // A child worktree's changes are read-only (phase 21).
        if self.read_only() {
            return;
        }
        self.run(
            move |client, workspace| async move { client.set_viewed(workspace, path, viewed).await },
            window,
            cx,
            |_, (), _, _| {},
        );
    }

    /// What discarding `scope` would do.
    pub(crate) fn preview_discard(
        &self,
        workspace: Option<WorkspaceId>,
        scope: DiscardScope,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<DiscardPreview, ClientError>> {
        self.call_in(
            workspace,
            move |client, workspace| async move { client.preview_discard(workspace, scope).await },
            cx,
        )
    }

    /// Discards `scope`, if nothing changed since the preview `token` came
    /// from.
    pub(crate) fn discard(
        &self,
        workspace: Option<WorkspaceId>,
        scope: DiscardScope,
        token: DiscardToken,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<ensemblr_client::Discarded, ClientError>> {
        self.call_in(
            workspace,
            move |client, workspace| async move { client.discard(workspace, scope, token).await },
            cx,
        )
    }

    /// Pushes the branch.
    pub(crate) fn push(&mut self, window: Option<AnyWindowHandle>, cx: &mut Context<'_, Self>) {
        self.run(
            |client, workspace| async move { client.push(workspace).await },
            window,
            cx,
            |_, set_upstream, window, cx| {
                if let Some(window) = window {
                    toast(window, Notification::info(said::pushed(set_upstream)), cx);
                }
            },
        );
    }

    /// Sends the chat in front `action`'s prompt, else the Workspace's last
    /// visited while it is open, else a new Session, which the draft tab in
    /// front becomes as its first message would make it.
    ///
    /// A claimed draft is settled as not opened whatever the answer, which
    /// may beat the Session's summary that the draft tab waits for. `action`
    /// is what to ask for, `window` hears how it went and `cx` is the
    /// review's context.
    pub(crate) fn send_action(
        &mut self,
        action: PromptAction,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        let (session, claimed) = self.action_target(cx);
        let new_id = claimed.map(|(_, _, id)| id);
        let forge = self.forge_on(self.shown.workspace, cx);
        let asked = said::asked(&action, forge);
        self.run_settled(
            move |client, workspace| async move {
                client.send_action(workspace, session, new_id, action).await
            },
            window,
            cx,
            move |state, answer, window, cx| {
                if let Some((workspace, draft, _)) = claimed {
                    state.app.update(cx, |app, _| {
                        app.chat_mut().settle(workspace, draft, false);
                    });
                }
                match answer {
                    Ok(sent) => {
                        let Some(window) = window else { return };
                        let note = if sent.disposition == Disposition::Refuse {
                            Notification::error(said::REFUSED_WHILE_BUSY)
                        } else {
                            Notification::info(asked)
                        };
                        toast(window, note, cx);
                    }
                    Err(error) => refused(&error, forge, window, cx),
                }
            },
        );
    }

    /// The chat an action goes to: the shown Workspace's while its Session
    /// is open. With none, the draft tab in front, when it is free and the
    /// daemon is reachable, is claimed for the new Session under an id
    /// named here, so the tab knows the Session's summary on arrival.
    fn action_target(&self, cx: &mut Context<'_, Self>) -> (Option<SessionId>, Option<Claimed>) {
        let Some(workspace) = self.shown.workspace else {
            return (None, None);
        };
        let session = {
            let sessions = &self.app.read(cx).store().sessions;
            self.chats.get(&workspace).copied().filter(|session| {
                sessions
                    .get(session)
                    .is_some_and(|summary| !matches!(summary.state, SessionState::Closed))
            })
        };
        if session.is_some() {
            return (session, None);
        }
        let claimed = self.app.update(cx, |app, cx| {
            let reachable = app.client_of_workspace(workspace).is_some() && app.io().is_some();
            let draft = app
                .chat()
                .free_front_draft(workspace)
                .filter(|_| reachable)?;
            let id = SessionId::from_uuid(uuid::Uuid::now_v7());
            app.chat_mut().opening(workspace, draft, id);
            cx.notify();
            Some((workspace, draft, id))
        });
        (None, claimed)
    }

    /// Opens GitHub's compare page for the branch.
    pub(crate) fn compare(&mut self, window: Option<AnyWindowHandle>, cx: &mut Context<'_, Self>) {
        self.run(
            |client, workspace| async move { client.compare_url(workspace).await },
            window,
            cx,
            |_, url, _, cx| cx.open_url(&url),
        );
    }

    /// Takes the pull request out of draft.
    pub(crate) fn mark_ready(
        &mut self,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            |client, workspace| async move { client.mark_ready(workspace).await },
            window,
            cx,
            |_, (), _, _| {},
        );
    }

    /// Asks GitHub about the pull request now. Refresh spins until the
    /// daemon answers, and asking again meanwhile sends nothing.
    ///
    /// `window` hears a refusal; `cx` is the review's context.
    pub(crate) fn refresh(&mut self, window: Option<AnyWindowHandle>, cx: &mut Context<'_, Self>) {
        let Some(shown) = self.shown.workspace else {
            return;
        };
        if !self.refreshing.insert(shown) {
            return;
        }
        let forge = self.forge_on(Some(shown), cx);
        self.run_settled(
            |client, workspace| async move { client.refresh_pull_request(workspace).await },
            window,
            cx,
            move |state, answer, window, cx| {
                state.refreshing.remove(&shown);
                if let Err(error) = answer {
                    refused(&error, forge, window, cx);
                }
            },
        );
    }

    /// The merge dialog's summary.
    pub(crate) fn preview_merge(
        &self,
        workspace: Option<WorkspaceId>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Box<MergePreview>, ClientError>> {
        self.call_in(
            workspace,
            |client, workspace| async move { client.preview_merge(workspace).await },
            cx,
        )
    }

    /// Merges the pull request against the head the summary showed.
    pub(crate) fn merge(
        &self,
        workspace: Option<WorkspaceId>,
        method: MergeMethod,
        override_checks: bool,
        head: CommitId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<MergeOutcome, ClientError>> {
        self.call_in(
            workspace,
            move |client, workspace| async move {
                client
                    .merge_pull_request(workspace, method, override_checks, head)
                    .await
            },
            cx,
        )
    }
}

impl ReviewState {
    /// Writes one comment, as the user.
    pub(crate) fn add_comment(
        &self,
        comment: NewComment,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Vec<CommentId>, ClientError>> {
        self.call(
            move |client, workspace| async move {
                client.add_comments(workspace, vec![comment]).await
            },
            cx,
        )
    }

    /// Replies to `comment`.
    pub(crate) fn reply(
        &self,
        comment: CommentId,
        body: String,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<ensemblr_core::review::ReplyId, ClientError>> {
        self.call(
            move |client, workspace| async move {
                client.reply_to_comment(workspace, comment, body).await
            },
            cx,
        )
    }

    /// Resolves `comment`, or reopens it.
    pub(crate) fn set_resolved(
        &mut self,
        comment: CommentId,
        resolved: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            move |client, workspace| async move {
                client
                    .set_resolved(workspace, vec![comment], resolved)
                    .await
            },
            window,
            cx,
            |_, _, _, _| {},
        );
    }

    /// Deletes `comment` with its thread.
    pub(crate) fn delete_comment(
        &mut self,
        comment: CommentId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            move |client, workspace| async move { client.delete_comment(workspace, comment).await },
            window,
            cx,
            |_, (), _, _| {},
        );
    }

    /// Writes `selection` out as documents and hands them to the chat in
    /// front; says when Add all to chat capped at ten.
    #[expect(
        clippy::wrong_self_convention,
        reason = "it sends to the chat, and counts the request in flight"
    )]
    pub(crate) fn to_chat(
        &mut self,
        selection: DocumentSelection,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            move |client, workspace| async move {
                let documents = client.render_documents(workspace, selection).await?;
                Ok((workspace, documents))
            },
            window,
            cx,
            |_, (workspace, rendered), window, cx| {
                if let (Some(window), Some(of)) = (window, rendered.capped) {
                    toast(window, Notification::info(said::capped(of)), cx);
                }
                if rendered.documents.is_empty() {
                    if let Some(window) = window {
                        toast(window, Notification::info(said::NOTHING_TO_ATTACH), cx);
                    }
                    return;
                }
                cx.emit(ToChat::Documents {
                    workspace,
                    documents: rendered.documents,
                });
            },
        );
    }

    /// Hands `paths` to the chat in front.
    pub(crate) fn paths_to_chat(&self, paths: Vec<RepoPath>, cx: &mut Context<'_, Self>) {
        if let Some(workspace) = self.shown.workspace
            && !paths.is_empty()
        {
            cx.emit(ToChat::Paths { workspace, paths });
        }
    }

    /// Adds a todo.
    pub(crate) fn add_todo(
        &mut self,
        text: String,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            move |client, workspace| async move { client.add_todo(workspace, text).await },
            window,
            cx,
            |_, _, _, _| {},
        );
    }

    /// Ticks or unticks a todo.
    pub(crate) fn set_todo_done(
        &mut self,
        todo: TodoId,
        done: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            move |client, workspace| async move { client.set_todo_done(workspace, todo, done).await },
            window,
            cx,
            |_, (), _, _| {},
        );
    }

    /// Removes a todo.
    pub(crate) fn remove_todo(
        &mut self,
        todo: TodoId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run(
            move |client, workspace| async move { client.remove_todo(workspace, todo).await },
            window,
            cx,
            |_, (), _, _| {},
        );
    }

    /// Tells the daemon which Workspace the window shows and whether the
    /// window is active, unless it was told that already.
    ///
    /// The Environment told before is told it shows none once another holds
    /// what shows, even under the same Workspace id and while the new holder
    /// has no client; the report is then forgotten, so that coming back sends
    /// it again. `cx` reads the app's state.
    pub(crate) fn report_visibility(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let workspace = self.shown.workspace;
        let active = app.window_active;
        let env = workspace.map_or_else(|| app.environments.own_key(), |at| app.key(at).env);
        if self.visibility_sent == Some((workspace, active, env)) {
            return;
        }
        let Some(io) = app.io() else {
            return;
        };
        let left = self
            .visibility_sent
            .filter(|(shown, _, told)| shown.is_some() && *told != env)
            .and_then(|(.., told)| app.client_for(told).cloned());
        if let Some(left) = left {
            self.visibility_sent = None;
            tell_visibility(io, left, None, active);
        }
        let client = workspace.map_or_else(|| app.client(), |at| app.client_of_workspace(at));
        if let Some(client) = client.cloned() {
            self.visibility_sent = Some((workspace, active, env));
            tell_visibility(io, client, workspace, active);
        }
    }
}

/// Tells the daemon behind `client` that this app shows `workspace`, or none,
/// and whether its window is `active`. Runs on `io` and only logs a refusal;
/// the handle can be dropped, since `run` spawns at once and a dropped tokio
/// handle doesn't cancel.
fn tell_visibility(io: &Io, client: Client, workspace: Option<WorkspaceId>, active: bool) {
    drop(io.run(async move {
        if let Err(error) = client.app_visibility(workspace, active).await {
            tracing::debug!(%error, "the daemon didn't take the visibility hint");
        }
    }));
}

/// Logs the refusal `error` and says it in `window`, if there is one, with
/// `cx`, in the words of `forge`, the forge of the Workspace it was about.
fn refused(
    error: &ClientError,
    forge: Option<Forge>,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    tracing::warn!(%error, "the daemon refused a review request");
    if let Some(window) = window {
        toast(window, crate::state::toast::refusal_on(error, forge), cx);
    }
}
