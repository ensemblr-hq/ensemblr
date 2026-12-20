//! The Backlog's Tracker issues as GPUI state (phase 14, Builder C): the
//! Trackers subscription, followed once the app has a client and folded
//! into `AppState` (`model::trackers`), and the user's requests: Refresh,
//! which spins until every source answered; a dismissal, with its Undo;
//! opening an issue's page; and a Workspace from an issue, which waits as
//! a pending card, then takes the seed into its first draft before it
//! opens. Nothing is sent without the user (plan Q11). It decides nothing.

use ensemblr_client::integrations::{IssueSeed, TrackersEvent};
use ensemblr_client::{Client, ClientError, NewWorkspace, SourceRequest, WorkspacesEvent};
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, App, Context, Entity, Task};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use tokio::sync::mpsc::UnboundedSender;

use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::trackers::{Backlog, seed_message};
use crate::runtime::Io;
use crate::state::app::{AppState, Feed};
use crate::strings::failures;
use crate::strings::integrations::trackers as words;

/// What `AppState` keeps for the Backlog.
#[derive(Default)]
pub(crate) struct Trackers {
    /// The Backlog, as the feed folded it.
    pub(crate) backlog: Backlog,
    /// The feed's pump, once following.
    follow: Option<Task<()>>,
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
    let mut feed = io.forward(move |sender| follow_trackers(client, sender));
    app.trackers.follow = Some(cx.spawn(async move |this, cx| {
        while let Some(event) = feed.recv().await {
            let folded = this.update(cx, |app, cx| {
                receive(&mut app.trackers.backlog, event);
                cx.notify();
            });
            if folded.is_err() {
                return;
            }
        }
        // The feed ended: free the slot so the next `receive` follows again.
        let _gone = this.update(cx, |app, _| app.trackers.follow = None);
    }));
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
async fn follow_trackers(client: Client, sender: UnboundedSender<TrackersEvent>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, &sender) => {}
    }
}

/// Hands on the Backlog at the start, then each change.
async fn pump(client: &Client, sender: &UnboundedSender<TrackersEvent>) {
    let mut feed = match client.subscribe_trackers().await {
        Ok(feed) => feed,
        Err(error) => {
            tracing::warn!(%error, "the Backlog can't be followed");
            return;
        }
    };
    let first = TrackersEvent::Resubscribed {
        issues: feed.issues().to_vec(),
        freshness: feed.freshness().to_vec(),
    };
    if sender.send(first).is_err() {
        return;
    }
    loop {
        let event = match feed.next().await {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!(%error, "the Backlog's feed stopped");
                return;
            }
        };
        if sender.send(event).is_err() {
            return;
        }
    }
}

/// The client and the runtime, while connected.
fn connected(app: &Entity<AppState>, cx: &App) -> Option<(Client, Io)> {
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

/// Refreshes every source from the network; the toolbar spins until each
/// has answered.
pub(crate) fn refresh(app: &Entity<AppState>, window: Option<AnyWindowHandle>, cx: &mut App) {
    let Some((client, io)) = connected(app, cx) else {
        return;
    };
    if app.read(cx).trackers.backlog.refreshing {
        return;
    }
    app.update(cx, |app, cx| {
        app.trackers.backlog.refreshing = true;
        // A feed whose first subscription failed starts again here.
        follow(app, cx);
        cx.notify();
    });
    let asked = io.run(async move { client.refresh_trackers(true).await });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                app.trackers.backlog.refreshing = false;
                cx.notify();
            });
            if let Err(error) = answer {
                refused(window, &error, cx);
            }
        });
    })
    .detach();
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

/// Returns the immediate source for `issue`, or none without a local account.
/// Kaneo creation resolves its scoped URL asynchronously before constructing the source.
pub(crate) fn source_of(issue: &TrackerIssue) -> Option<SourceRequest> {
    match &issue.key {
        TrackerKey::Github { repo, number } | TrackerKey::Gitlab { repo, iid: number } => {
            Some(SourceRequest::Issue {
                repo: Some(repo.clone()),
                number: *number,
            })
        }
        TrackerKey::Kaneo { .. } => None,
        TrackerKey::Linear { issue: id, .. } => Some(SourceRequest::LinearIssue {
            account: issue.account?.linear()?,
            issue: id.clone(),
        }),
    }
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
    let made = create_issue(app, issue, (project, None), window, cx);
    cx.spawn(async move |cx| {
        if let Err(error) = made.await {
            cx.update(|cx| refused(window, &error, cx));
        }
    })
    .detach();
}

/// [`create`] under the id `picked`, when the caller picked one, answering
/// the new Workspace or why it wasn't made, which the caller says: Create
/// from… on its chosen row. A seed that can't be read is said in a toast
/// of `window`; the Workspace stays.
///
/// # Errors
/// Returns connection, scoped-link resolution or Workspace creation failures.
/// The Project's own Environment makes the Workspace and supplies its feed.
pub(crate) fn create_issue(
    app: &Entity<AppState>,
    issue: &TrackerIssue,
    (project, picked): (ProjectId, Option<WorkspaceId>),
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) -> Task<Result<WorkspaceId, ClientError>> {
    let (client, io, env) = {
        let state = app.read(cx);
        let env = state.project_key(project).env;
        (state.client_for(env).cloned(), state.io().cloned(), env)
    };
    let (Some(client), Some(io)) = (client, io) else {
        return Task::ready(Err(ClientError::Disconnected));
    };
    let issue = issue.clone();
    let key = issue.key.clone();
    app.update(cx, |app, cx| {
        app.trackers.backlog.pending = Some(key.clone());
        cx.notify();
    });
    let asked = io.run(async move {
        let source = if matches!(issue.key, TrackerKey::Kaneo { .. }) {
            let Some(ensemblr_core::integrations::TrackerAccountRef::Kaneo(account)) =
                issue.account
            else {
                return Err(ClientError::Unexpected);
            };
            SourceRequest::KaneoIssue {
                account,
                issue: client.resolve_kaneo_link(account, issue.url).await?,
            }
        } else {
            source_of(&issue).ok_or(ClientError::Unexpected)?
        };
        let new = NewWorkspace {
            id: picked,
            project,
            source,
            base: None,
            name: None,
            prompt: None,
        };
        let created = client.create_workspace(new).await?;
        let seed = client.issue_seed(created.summary.id).await;
        Ok::<_, ClientError>((created, seed))
    });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                if app.trackers.backlog.pending.as_ref() == Some(&key) {
                    app.trackers.backlog.pending = None;
                }
                cx.notify();
            });
            let (created, seed) = answer?;
            let workspace = created.summary.id;
            app.update(cx, |app, cx| {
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
    env: ensemblr_core::EnvironmentId,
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
    use ensemblr_client::SourceRequest;
    use ensemblr_core::integrations::{IssueState, TrackerIssue, TrackerKey};

    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::EnvironmentId;
    use gpui::AppContext as _;

    use super::{fold_created, source_of};

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    use crate::model::workspaces::Everything;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::state::app::{AppState, Feed};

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

    /// Checks that a GitHub row retains its repository; takes no inputs and returns nothing.
    #[test]
    fn a_github_issue_source_keeps_its_repository() {
        let issue = TrackerIssue {
            key: TrackerKey::Github {
                repo: "octocat/upstream".to_owned(),
                number: 7,
            },
            identifier: "#7".to_owned(),
            title: "Fix upstream".to_owned(),
            url: "https://github.com/octocat/upstream/issues/7".to_owned(),
            container: None,
            project_name: None,
            priority: 0,
            state: IssueState::Open,
            state_name: String::new(),
            assignee: None,
            owner: None,
            account: None,
            takers: Vec::new(),
            updated_at: "2026-10-27T00:00:00Z".to_owned(),
        };

        assert_eq!(
            source_of(&issue),
            Some(SourceRequest::Issue {
                repo: Some("octocat/upstream".to_owned()),
                number: 7,
            })
        );
    }
}
