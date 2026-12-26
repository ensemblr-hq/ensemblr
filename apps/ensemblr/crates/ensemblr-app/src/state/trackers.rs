//! The Backlog's Tracker issues as GPUI state (phase 14, Builder C): the
//! Trackers subscription, followed once the app has a client and folded
//! into `AppState` (`model::trackers`), and the user's requests: Refresh,
//! which spins until every source answered; a dismissal, with its Undo;
//! opening an issue's page; and a Workspace from an issue, which waits as
//! a pending card, then takes the seed into its first draft before it
//! opens. Nothing is sent without the user (plan Q11). It decides nothing.

use std::collections::BTreeMap;

use ensemblr_client::across;
use ensemblr_client::integrations::{IssueSeed, TrackersEvent};
use ensemblr_client::{Client, ClientError, NewWorkspace, SourceRequest, WorkspacesEvent};
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, App, Context, Entity, Task};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use tokio::sync::mpsc::UnboundedSender;

use crate::model::Connection;
use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::environment::ProjectAt;
use crate::model::environment_picker::environment_name;
use crate::model::trackers::{Backlog, Standing, seed_message};
use crate::runtime::Io;
use crate::state::app::{AppState, Feed};
use crate::state::environments::EnvironmentConn;
use crate::strings::failures;
use crate::strings::integrations::trackers as words;

/// What `AppState` keeps for the Backlog.
#[derive(Default)]
pub(crate) struct Trackers {
    /// This Machine's Backlog, as its feed folded it: the Board's.
    pub(crate) backlog: Backlog,
    /// The own feed's pump, once following.
    follow: Option<Task<()>>,
    /// The Backlogs of other Environments, each followed once something
    /// asked for it and kept while that Environment stays connected.
    elsewhere: BTreeMap<EnvironmentId, Elsewhere>,
}

/// One other Environment's Backlog and the pump that follows it.
#[derive(Default)]
struct Elsewhere {
    /// Its Backlog, as its daemon's feed folded it.
    backlog: Backlog,
    /// Its pump, while following.
    follow: Option<Task<()>>,
    /// The Refresh under way, dropped with the Backlog so its answer never
    /// lands on a later connection's.
    refresh: Option<Task<()>>,
}

/// What a Backlog's pump hands on.
#[derive(Debug, PartialEq)]
pub(crate) enum Fed {
    /// The feed said something.
    Event(TrackersEvent),
    /// The feed couldn't be followed.
    Failed,
    /// The feed ended; the next ask follows again.
    Ended,
}

impl Trackers {
    /// Whether this Machine's feed is being followed, for the tests.
    #[cfg(test)]
    pub(crate) const fn following(&self) -> bool {
        self.follow.is_some()
    }

    /// Folds `fed` into the Backlog of Environment `env`, and nothing when
    /// none is followed. Dropping an entry drops its pump, so what arrives
    /// is always the current connection's.
    pub(crate) fn fold_elsewhere(&mut self, env: EnvironmentId, fed: Fed) {
        let Some(held) = self.elsewhere.get_mut(&env) else {
            return;
        };
        match fed {
            Fed::Event(event) => receive(&mut held.backlog, event),
            Fed::Failed => held.backlog.feed_failed(),
            Fed::Ended => held.follow = None,
        }
    }
}

impl AppState {
    /// The Backlog of Environment `env`: this Machine's own, or the one
    /// followed for another Environment. `None` while nothing followed it.
    pub(crate) fn backlog_in(&self, env: EnvironmentId) -> Option<&Backlog> {
        if env == self.environments.own_key() {
            Some(&self.trackers.backlog)
        } else {
            self.trackers.elsewhere.get(&env).map(|held| &held.backlog)
        }
    }

    /// The Backlog of the Environment that holds `project`: the one whose
    /// issues name it among their takers.
    pub(crate) fn backlog_for(&self, project: ProjectId) -> Option<&Backlog> {
        self.backlog_in(self.project_key(project).env)
    }

    /// The issues of `project`'s Environment, none while nothing followed it.
    pub(crate) fn backlog_issues_for(&self, project: ProjectId) -> &[TrackerIssue] {
        self.backlog_for(project).map_or(&[][..], Backlog::issues)
    }

    /// Whether the Backlog of Environment `env` can't be read now: this
    /// Machine's while its daemon is unreachable or incompatible, another's
    /// unless it follows its daemon.
    pub(crate) fn backlog_offline(&self, env: EnvironmentId) -> bool {
        let connection = self.environments.get(env).map(|conn| conn.connection);
        if env == self.environments.own_key() {
            matches!(
                connection,
                Some(Connection::Unreachable | Connection::Incompatible)
            )
        } else {
            connection != Some(Connection::Ready)
        }
    }

    /// Why `project`'s Backlog gives an empty list, or [`Standing::Ready`]
    /// when the list is what there is. A refresh under way reads as loading,
    /// then a failed feed as failed, and a loaded Backlog by what its
    /// sources say. An Environment never read is offline until it is
    /// reached; the own one is loading while its daemon starts, another only
    /// while it follows its daemon.
    pub(crate) fn backlog_standing(&self, project: ProjectId) -> Standing {
        let env = self.project_key(project).env;
        let offline = self.backlog_offline(env);
        match self.backlog_in(env) {
            Some(backlog) if backlog.refreshing && !offline => Standing::Loading,
            Some(backlog) if backlog.failed && !offline => Standing::Failed,
            Some(backlog) if backlog.loaded && !offline => backlog.sources_standing(project),
            _ if offline => Standing::Offline,
            _ => Standing::Loading,
        }
    }

    /// Whether nothing has followed the Backlog of Environment `env` yet and
    /// it can be: another Environment that follows its daemon. One whose feed
    /// couldn't be followed isn't, so a failure isn't retried until someone
    /// asks ([`retry_backlog_of`]).
    pub(crate) fn backlog_unfollowed(&self, env: EnvironmentId) -> bool {
        env != self.environments.own_key()
            && !self.trackers.elsewhere.contains_key(&env)
            && self
                .environments
                .get(env)
                .is_some_and(EnvironmentConn::is_ready)
    }

    /// The state with `issues` as Environment `env`'s Backlog, read as its
    /// followed feed would have, for the tests and the scenes: no client, no
    /// follower.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_backlog_in(mut self, env: EnvironmentId, issues: Vec<TrackerIssue>) -> Self {
        if env == self.environments.own_key() {
            self.trackers.backlog.reset(issues, Vec::new());
        } else {
            self.trackers
                .elsewhere
                .entry(env)
                .or_default()
                .backlog
                .reset(issues, Vec::new());
        }
        self
    }

    /// The Backlog of `env`, to change.
    fn backlog_mut(&mut self, env: EnvironmentId) -> Option<&mut Backlog> {
        if env == self.environments.own_key() {
            Some(&mut self.trackers.backlog)
        } else {
            self.trackers
                .elsewhere
                .get_mut(&env)
                .map(|held| &mut held.backlog)
        }
    }
}

/// Follows the Trackers subscription once `app` has a client; the client's
/// feed reconnects by itself after that. `AppState::receive` calls it.
pub(crate) fn follow(app: &mut AppState, cx: &mut Context<'_, AppState>) {
    if app.trackers.follow.is_some() {
        return;
    }
    let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
        return;
    };
    app.trackers.follow = Some(pump_task(&io, client, cx, |app, fed| match fed {
        Fed::Event(event) => receive(&mut app.trackers.backlog, event),
        Fed::Failed => app.trackers.backlog.feed_failed(),
        Fed::Ended => app.trackers.follow = None,
    }));
}

/// Follows the Backlog of Environment `env` through its own client, once,
/// the first time something asks. The Backlog is kept while `env` stays
/// connected and dropped as it disconnects ([`settle`]); asking again after
/// that follows it again. The own Environment's is [`follow`]'s.
pub(crate) fn follow_environment(
    app: &mut AppState,
    env: EnvironmentId,
    cx: &mut Context<'_, AppState>,
) {
    if env == app.environments.own_key() {
        return;
    }
    let ready = app
        .environments
        .get(env)
        .is_some_and(EnvironmentConn::is_ready);
    let (true, Some(client), Some(io)) = (ready, app.client_for(env).cloned(), app.io().cloned())
    else {
        return;
    };
    if app
        .trackers
        .elsewhere
        .get(&env)
        .is_some_and(|held| held.follow.is_some())
    {
        return;
    }
    let task = pump_task(&io, client, cx, move |app, fed| {
        app.trackers.fold_elsewhere(env, fed);
    });
    let held = app.trackers.elsewhere.entry(env).or_default();
    if held.backlog.failed {
        held.backlog.restarted();
    }
    held.follow = Some(task);
    cx.notify();
}

/// Follows the Backlog of the Environment that holds `project` when nothing
/// has yet and it can be: what a dialog on that repository asks for as it
/// opens, and again as its Environment reconnects.
pub(crate) fn follow_backlog_of(app: &Entity<AppState>, project: ProjectId, cx: &mut App) {
    let wanted = {
        let state = app.read(cx);
        let env = state.project_key(project).env;
        state.backlog_unfollowed(env).then_some(env)
    };
    if let Some(env) = wanted {
        app.update(cx, |app, cx| follow_environment(app, env, cx));
    }
}

/// [`follow_backlog_of`] for an explicit ask, a list opened or a repository
/// picked: a feed that couldn't be followed starts over too, this
/// Machine's included.
pub(crate) fn retry_backlog_of(app: &Entity<AppState>, project: ProjectId, cx: &mut App) {
    app.update(cx, |app, cx| {
        let env = app.project_key(project).env;
        if env == app.environments.own_key() {
            retry_own(app, cx);
        } else {
            follow_environment(app, env, cx);
        }
    });
}

/// Follows this Machine's Backlog again when its feed failed and ended.
fn retry_own(app: &mut AppState, cx: &mut Context<'_, AppState>) {
    let ended = app.trackers.follow.is_none() && app.trackers.backlog.failed;
    follow(app, cx);
    if ended && app.trackers.follow.is_some() {
        app.trackers.backlog.restarted();
        cx.notify();
    }
}

/// Drops the followers of Environments that no longer follow their daemons,
/// with their Backlogs, and that of `reconnected`, whose client is another:
/// what its old feed was told isn't the new connection's. Returns whether
/// any was dropped.
pub(crate) fn settle(app: &mut AppState, reconnected: Option<EnvironmentId>) -> bool {
    let environments = &app.environments;
    let before = app.trackers.elsewhere.len();
    app.trackers.elsewhere.retain(|env, _| {
        Some(*env) != reconnected
            && environments
                .get(*env)
                .is_some_and(EnvironmentConn::is_ready)
    });
    app.trackers.elsewhere.len() != before
}

/// Runs a Backlog's pump over `client`, handing each thing it says to
/// `fold` in `app`, notifying the views after each. Dropping the task ends
/// the pump. This is the part both the own Backlog and another
/// Environment's follow share: which client, and where it folds.
fn pump_task(
    io: &Io,
    client: Client,
    cx: &mut Context<'_, AppState>,
    mut fold: impl FnMut(&mut AppState, Fed) + 'static,
) -> Task<()> {
    let mut feed = io.forward(move |sender| follow_trackers(client, sender));
    cx.spawn(async move |this, cx| {
        while let Some(fed) = feed.recv().await {
            let folded = this.update(cx, |app, cx| {
                fold(app, fed);
                cx.notify();
            });
            if folded.is_err() {
                return;
            }
        }
        let _gone = this.update(cx, |app, cx| {
            fold(app, Fed::Ended);
            cx.notify();
        });
    })
}

/// Folds one of the feed's events into `backlog`.
pub(crate) fn receive(backlog: &mut Backlog, event: TrackersEvent) {
    match event {
        TrackersEvent::Changed {
            upserts,
            removed,
            freshness,
        } => backlog.apply(upserts, &removed, freshness),
        TrackersEvent::Resubscribed { issues, freshness } => backlog.reset(issues, freshness),
        TrackersEvent::Disconnected => backlog.disconnected(),
    }
}

/// Follows the Backlog until nobody listens.
async fn follow_trackers(client: Client, sender: UnboundedSender<Fed>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, &sender) => {}
    }
}

/// Hands on the Backlog at the start, then each change; a feed that can't
/// be followed says so.
async fn pump(client: &Client, sender: &UnboundedSender<Fed>) {
    let mut feed = match client.subscribe_trackers().await {
        Ok(feed) => feed,
        Err(error) => {
            tracing::warn!(%error, "the Backlog can't be followed");
            let _gone = sender.send(Fed::Failed);
            return;
        }
    };
    let first = TrackersEvent::Resubscribed {
        issues: feed.issues().to_vec(),
        freshness: feed.freshness().to_vec(),
    };
    if sender.send(Fed::Event(first)).is_err() {
        return;
    }
    loop {
        let event = match feed.next().await {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!(%error, "the Backlog's feed stopped");
                let _gone = sender.send(Fed::Failed);
                return;
            }
        };
        if sender.send(Fed::Event(event)).is_err() {
            return;
        }
    }
}

/// The client and the runtime of `env`, while connected.
fn connected_in(app: &Entity<AppState>, env: EnvironmentId, cx: &App) -> Option<(Client, Io)> {
    let app = app.read(cx);
    Some((app.client_for(env)?.clone(), app.io()?.clone()))
}

/// Returns the own Environment's client and the runtime of `app`, read in
/// `cx`, while connected.
pub(crate) fn connected(app: &Entity<AppState>, cx: &App) -> Option<(Client, Io)> {
    let app = app.read(cx);
    Some((app.client()?.clone(), app.io()?.clone()))
}

/// Says `error` in `window`.
fn refused(window: Option<AnyWindowHandle>, error: &ClientError, cx: &mut App) {
    tracing::warn!(%error, "the daemon refused");
    let Some(window) = window else {
        return;
    };
    crate::state::toast::error(window, failures::of(error), cx);
}

/// Refreshes every source of this Machine's Backlog from the network; the
/// toolbar spins until each has answered.
pub(crate) fn refresh(app: &Entity<AppState>, window: Option<AnyWindowHandle>, cx: &mut App) {
    let own = app.read(cx).environments.own_key();
    refresh_in(app, own, window, cx);
}

/// [`refresh`] for the Backlog of Environment `env`: asks its daemon, and
/// follows its feed again first, so a feed that couldn't be followed starts
/// over. A disconnected Environment has nothing to ask, whatever client it
/// still holds.
pub(crate) fn refresh_in(
    app: &Entity<AppState>,
    env: EnvironmentId,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let Some((client, io)) = connected_in(app, env, cx) else {
        return;
    };
    if app.read(cx).backlog_offline(env) {
        return;
    }
    if app
        .read(cx)
        .backlog_in(env)
        .is_some_and(|backlog| backlog.refreshing)
    {
        return;
    }
    app.update(cx, |app, cx| {
        if env == app.environments.own_key() {
            follow(app, cx);
        } else {
            follow_environment(app, env, cx);
        }
        if let Some(backlog) = app.backlog_mut(env) {
            backlog.refreshing = true;
        }
        cx.notify();
    });
    let asked = io.run(async move { client.refresh_trackers(true).await });
    let weak = app.downgrade();
    let answered = cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| {
            let _gone = weak.update(cx, |app, cx| {
                if let Some(backlog) = app.backlog_mut(env) {
                    backlog.refreshing = false;
                }
                cx.notify();
            });
            if let Err(error) = answer {
                refused(window, &error, cx);
            }
        });
    });
    app.update(cx, |app, _| match app.trackers.elsewhere.get_mut(&env) {
        Some(held) => held.refresh = Some(answered),
        None => answered.detach(),
    });
}

/// Leaves `key` off this Machine's Backlog, with an Undo in the toast.
pub(crate) fn dismiss(
    app: &Entity<AppState>,
    key: TrackerKey,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let Some((client, io)) = connected(app, cx) else {
        return;
    };
    let undo_key = key.clone();
    let asked = io.run(async move { client.dismiss_tracker_issue(key).await });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| match answer {
            Ok(()) => undo_toast(&app, undo_key, window, cx),
            Err(error) => refused(window, &error, cx),
        });
    })
    .detach();
}

/// The toast that says an issue left the Backlog, with its Undo.
fn undo_toast(
    app: &Entity<AppState>,
    key: TrackerKey,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let Some(window) = window else {
        return;
    };
    let app = app.clone();
    crate::state::toast::push(
        window,
        Notification::info(words::DISMISSED).action(move |_, _, _| {
            let (app, key) = (app.clone(), key.clone());
            Button::new("undo-dismiss")
                .ghost()
                .xsmall()
                .label(crate::strings::commands::UNDO)
                .on_click(move |_, window, cx| {
                    restore(&app, key.clone(), Some(window.window_handle()), cx);
                })
        }),
        cx,
    );
}

/// Puts a dismissed `key` back.
pub(crate) fn restore(
    app: &Entity<AppState>,
    key: TrackerKey,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let Some((client, io)) = connected(app, cx) else {
        return;
    };
    let asked = io.run(async move { client.restore_tracker_issue(key).await });
    cx.spawn(async move |cx| {
        if let Err(error) = asked.await.unwrap_or(Err(ClientError::Disconnected)) {
            cx.update(|cx| refused(window, &error, cx));
        }
    })
    .detach();
}

/// Opens `issue`'s page in the browser.
pub(crate) fn open(issue: &TrackerIssue, cx: &App) {
    cx.open_url(&issue.url);
}

/// Creates a Workspace of `project` from `issue`: the card waits as a
/// pending one; once made, its first draft holds the seed and it opens.
/// A refusal is said in a toast of `window`.
pub(crate) fn create(
    app: &Entity<AppState>,
    issue: &TrackerIssue,
    project: ProjectId,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let at = app.read(cx).project_key(project);
    let made = create_issue(app, issue, (at, None, None), window, cx);
    cx.spawn(async move |cx| {
        if let Err(why) = made.await {
            cx.update(|cx| {
                tracing::warn!(?why, "no Workspace was made from the issue");
                if let Some(window) = window {
                    crate::state::toast::error(window, why.words(), cx);
                }
            });
        }
    })
    .detach();
}

/// Why [`create_issue`] made no Workspace.
#[derive(Debug)]
pub(crate) enum NotMade {
    /// The daemon, or the connection to it, refused.
    Failed(ClientError),
    /// The destination Machine, named here, isn't signed in to the issue's
    /// account.
    NotSignedIn(String),
}

impl NotMade {
    /// What the app says about it.
    pub(crate) fn words(&self) -> String {
        match self {
            Self::Failed(error) => failures::of(error),
            Self::NotSignedIn(machine) => words::issue_not_signed_in(machine),
        }
    }
}

impl From<ClientError> for NotMade {
    /// Wraps `error`.
    fn from(error: ClientError) -> Self {
        Self::Failed(error)
    }
}

/// [`create`] under the id `picked`, when the caller picked one, answering
/// the new Workspace or why it wasn't made, which the caller says: Create
/// from… on its chosen row. A seed that can't be read is said in a toast
/// of `window`; the Workspace stays.
///
/// The clone's own Environment, which `at` names, makes the Workspace,
/// through the account it holds for the issue ([`across::issue_source`]),
/// which `resolved` already carries when the caller asked.
///
/// # Errors
/// Returns connection, scoped-link resolution or Workspace creation
/// failures, or that the destination isn't signed in to the issue's account.
pub(crate) fn create_issue(
    app: &Entity<AppState>,
    issue: &TrackerIssue,
    (at, picked, resolved): (ProjectAt, Option<WorkspaceId>, Option<SourceRequest>),
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) -> Task<Result<WorkspaceId, NotMade>> {
    let (project, env) = (at.id, at.env);
    let (client, io) = {
        let state = app.read(cx);
        (state.client_for(env).cloned(), state.io().cloned())
    };
    let (Some(client), Some(io)) = (client, io) else {
        return Task::ready(Err(ClientError::Disconnected.into()));
    };
    let machine = environment_name(&app.read(cx).environments, env);
    let issue = issue.clone();
    let key = issue.key.clone();
    app.update(cx, |app, cx| {
        if let Some(backlog) = app.backlog_mut(env) {
            backlog.pending = Some(key.clone());
        }
        cx.notify();
    });
    let asked = io.run(async move {
        let source = match resolved {
            Some(source) => source,
            None => match across::issue_source(&client, &issue).await? {
                Some(source) => source,
                None => return Ok(None),
            },
        };
        let new = NewWorkspace {
            id: picked,
            project,
            source,
            base: None,
            name: None,
            prompt: None,
        };
        let created = client.create_workspace(new.clone()).await?;
        let seed = client.issue_seed(created.summary.id).await;
        Ok::<_, ClientError>(Some((created, seed, new, issue)))
    });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                if let Some(backlog) = app
                    .backlog_mut(env)
                    .filter(|backlog| backlog.pending.as_ref() == Some(&key))
                {
                    backlog.pending = None;
                }
                cx.notify();
            });
            let Some((created, seed, new, issue)) = answer? else {
                return Err(NotMade::NotSignedIn(machine));
            };
            let workspace = created.summary.id;
            app.update(cx, |app, cx| {
                app.remember_made(workspace, (env, new), Some(issue), cx);
                fold_created(app, env, created.summary, cx);
                if let Ok(seed) = &seed {
                    seed_draft(app, workspace, seed);
                }
                cx.emit(crate::state::app::Ask::Reveal(project));
                app.select(workspace, cx);
            });
            if let Err(error) = seed {
                refused(window, &error, cx);
            }
            Ok(workspace)
        })
    })
}

/// Folds the Workspace an answer made into the Store of the Environment
/// that made it, as its feed would, so `select` keys it there even when
/// the answer lands before the feed does.
fn fold_created(
    app: &mut AppState,
    env: EnvironmentId,
    summary: ensemblr_client::WorkspaceSummary,
    cx: &mut Context<'_, AppState>,
) {
    if let Some(slot) = app.environments.slot_of(env) {
        let event = WorkspacesEvent::WorkspaceChanged(summary);
        app.receive_from(slot, Feed::Event(event), cx);
    }
}

/// Puts `seed` in a new draft tab of `workspace`, the one it opens on, in
/// place of the blank draft the tab strip may have opened already: the
/// daemon tells every client of a new Workspace before it answers, and the
/// Workspace opens on an empty tab by then.
pub(crate) fn seed_draft(app: &mut AppState, workspace: WorkspaceId, seed: &IssueSeed) {
    let message = seed_message(&seed.prompt, &seed.attachments);
    let key = crate::state::chat::tabs::next_draft();
    let chat = app.chat_mut();
    let tabs = chat.workspaces.entry(workspace).or_default();
    let (opening, branching) = (&tabs.opening, &tabs.branching);
    let blank = |number: &u32| {
        !opening.iter().any(|opening| opening.draft == *number)
            && !branching.contains(number)
            && chat
                .drafts
                .get(&TabKey::Draft(*number))
                .is_none_or(|draft| draft.message.is_blank())
    };
    let replaced: Vec<u32> = tabs.drafts.iter().copied().filter(blank).collect();
    tabs.drafts.retain(|number| !replaced.contains(number));
    for number in replaced {
        chat.drafts.remove(&TabKey::Draft(number));
        chat.echoes.remove(&TabKey::Draft(number));
    }
    tabs.drafts.push(key);
    tabs.active = Some(TabKey::Draft(key));
    chat.drafts.insert(
        TabKey::Draft(key),
        Draft {
            cursor: message.text.len(),
            message,
            ..Draft::default()
        },
    );
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::EnvironmentId;
    use gpui::AppContext as _;

    use super::fold_created;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    use crate::model::environment::ProjectAt;
    use crate::model::workspaces::Everything;
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::state::app::{AppState, Ask, Feed};

    #[gpui::test]
    fn a_created_workspace_of_another_environment_is_selected_under_that_environment(
        cx: &mut gpui::TestAppContext,
    ) {
        let (mine, theirs) = (env(1), env(2));
        let mut state = AppState::offline();
        state.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![project(1, "mine")],
            workspaces: Vec::new(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        let state = state.with_own_environment(mine).with_ready_environment(
            theirs,
            "Studio",
            Everything {
                projects: vec![project(101, "remote")],
                ..Everything::default()
            },
        );
        let app = cx.new(|_| state);
        app.update(cx, |app, cx| {
            // The answer lands before the remote Environment's feed.
            fold_created(app, theirs, workspace(201, 101, "made"), cx);
            app.select(workspace_id(201), cx);
            assert_eq!(app.key(workspace_id(201)).env, theirs);
            assert!(
                app.store_for(mine)
                    .is_some_and(|s| s.workspace(workspace_id(201)).is_none())
            );
        });
    }

    /// What [`create_on_studio`] leaves behind.
    struct Asked {
        fake: crate::state::fake_daemon::FakeDaemon,
        app: gpui::Entity<AppState>,
        /// The Environments the app was told were last used.
        remembered: std::rc::Rc<std::cell::RefCell<Vec<ProjectAt>>>,
        answer: Result<ensemblr_core::WorkspaceId, String>,
    }

    /// Asks, on Studio's clone, for a Workspace of the Kaneo issue this
    /// Machine read through account 2, while Studio holds the Kaneo accounts
    /// `held`, lists nothing and makes Workspace 201 when asked. Returns what
    /// the daemon was asked, the app, what it remembered and the answer.
    fn create_on_studio(held: serde_json::Value, cx: &mut gpui::TestAppContext) -> Asked {
        use crate::state::fake_daemon::{FakeDaemon, done};
        use crate::ui::create_from::testing::kaneo_issue;
        use serde_json::json;

        FakeDaemon::allow(cx);
        let fake = FakeDaemon::start(move |request| match request["integrations"].as_str() {
            Some("overview") => json!({"ok": {"type": "integrations", "integrations": "info",
                "info": {"keyring": {"keyring": "memory"}, "linear_client_id": true,
                    "linear": [], "kaneo": held, "infisical": []}}}),
            Some("resolve_kaneo_link") => {
                json!({"ok":{"type":"integrations","integrations":"kaneo_issue_resolved","issue":"issue-4"}})
            }
            _ if request["type"] == "create_workspace" => {
                json!({"ok": {"type": "workspace", "summary": workspace(201, 101, "made"),
                    "notices": []}})
            }
            _ => done(),
        });
        let runtime = crate::runtime::start().expect("the runtime starts");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let client = runtime
            .block_on(ensemblr_client::Client::connect(
                fake.socket(),
                "account tests",
            ))
            .expect("the fake answers");
        let app = cx.new(|_| {
            AppState::two_environments()
                .with_io(&io)
                .with_environment_client(env(2), client)
        });
        let mine = kaneo_issue(
            4,
            ("kan-beta", "Beta"),
            ("p-board", "Board"),
            (project_id(1), 2),
        );
        let remembered = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let heard = std::rc::Rc::clone(&remembered);
        cx.update(|cx| {
            cx.subscribe(&app, move |_, ask: &Ask, _| {
                if let Ask::LastEnvironment(at) = ask {
                    heard.borrow_mut().push(*at);
                }
            })
            .detach();
        });
        let made = cx.update(|cx| {
            let at = ProjectAt::new(env(2), project_id(101));
            super::create_issue(&app, &mine, (at, None, None), None, cx)
        });
        let answer = std::rc::Rc::new(std::cell::RefCell::new(None));
        let kept = std::rc::Rc::clone(&answer);
        cx.spawn(async move |_| {
            *kept.borrow_mut() = Some(made.await.map_err(|why| why.words()));
        })
        .detach();
        crate::state::fake_daemon::wait_until(cx, |_| answer.borrow().is_some());
        let answer = answer.borrow_mut().take().expect("the answer arrived");
        cx.run_until_parked();
        Asked {
            fake,
            app,
            remembered,
            answer,
        }
    }

    #[gpui::test]
    fn a_workspace_on_another_machine_names_that_machines_account(cx: &mut gpui::TestAppContext) {
        let held = serde_json::json!([{"id": "00000000-0000-0000-0000-000000000008",
            "user": {"id": "u", "name": "U"}, "state": {"state": "connected"},
            "organizations": [{"id": "kan-beta"}]}]);
        let asked = create_on_studio(held, cx)
            .fake
            .requests("integrations")
            .into_iter()
            .find(|request| request["integrations"] == "resolve_kaneo_link")
            .expect("Studio resolves the link");
        assert_eq!(asked["account"], "00000000-0000-0000-0000-000000000008");
    }

    #[gpui::test]
    fn an_issue_the_destination_isnt_signed_in_for_is_refused_with_no_request(
        cx: &mut gpui::TestAppContext,
    ) {
        let asked = create_on_studio(serde_json::json!([]), cx);
        assert_eq!(
            asked.answer,
            Err(crate::strings::integrations::trackers::issue_not_signed_in(
                "Studio"
            ))
        );
        assert_eq!(
            asked.fake.requests("create_workspace"),
            Vec::<serde_json::Value>::new()
        );
    }

    #[gpui::test]
    fn an_issue_workspace_records_its_source_and_its_environment(cx: &mut gpui::TestAppContext) {
        let held = serde_json::json!([{"id": "00000000-0000-0000-0000-000000000008",
            "user": {"id": "u", "name": "U"}, "state": {"state": "connected"},
            "organizations": [{"id": "kan-beta"}]}]);
        let asked = create_on_studio(held, cx);
        assert_eq!(asked.answer, Ok(workspace_id(201)));
        asked.app.read_with(cx, |app, _| {
            assert!(app.remembers_source(workspace_id(201)));
        });
        assert_eq!(
            *asked.remembered.borrow(),
            [ProjectAt::new(env(2), project_id(101))]
        );
    }
}
