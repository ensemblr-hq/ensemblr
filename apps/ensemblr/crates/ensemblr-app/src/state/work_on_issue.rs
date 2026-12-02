//! Linear's Work on issue in the app (phase 26, ADR 0229): showing the
//! Workspace the daemon opened for an issue, with the issue in a draft when
//! the Workspace is new, and saying why a request was refused.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::integrations::IntegrationsFailure;
use ensemblr_client::{ClientError, Failure};
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, App, Entity, Subscription};

use super::app::{AppState, Ask};
use super::trackers::seed_draft;
use crate::strings::failures;
use crate::strings::integrations::linear_script as words;

/// How long an opened Workspace is waited for: the daemon tells the app
/// about a new Workspace on its own feed, which may arrive after the
/// update that names it.
const LIVE_WAIT: Duration = Duration::from_secs(30);

/// Shows `workspace`, which Linear's Work on issue opened: selects it once
/// it is live in the store, unfolds its Project and, when `seed` is set,
/// puts the issue in a new draft, as dragging the issue out of the Backlog
/// does. A seed that can't be read is said in a toast of `window`; the
/// Workspace stays.
///
/// `app` is the app's state, `workspace` the Workspace to show, `seed`
/// whether the Workspace is new, `window` where a toast goes, `cx` the app.
pub(crate) fn opened(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    seed: bool,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    if project_of(app, workspace, cx).is_some() {
        show(app, workspace, seed, window, cx);
        return;
    }
    let watch: Rc<RefCell<Option<Subscription>>> = Rc::default();
    let waiting = app.clone();
    let release = Rc::clone(&watch);
    let subscription = cx.observe(app, move |_, cx| {
        if project_of(&waiting, workspace, cx).is_none() {
            return;
        }
        release.borrow_mut().take();
        let (app, window) = (waiting.clone(), window);
        cx.defer(move |cx| show(&app, workspace, seed, window, cx));
    });
    *watch.borrow_mut() = Some(subscription);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(LIVE_WAIT).await;
        watch.borrow_mut().take();
    })
    .detach();
}

/// The Project of `workspace` while it is live in the store.
fn project_of(app: &Entity<AppState>, workspace: WorkspaceId, cx: &App) -> Option<ProjectId> {
    app.read(cx)
        .store()
        .live()
        .find(|summary| summary.id == workspace)
        .map(|summary| summary.project)
}

/// Selects the live `workspace` and, with `seed`, drafts its issue.
fn show(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    seed: bool,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let Some(project) = project_of(app, workspace, cx) else {
        return;
    };
    app.update(cx, |app, cx| {
        cx.emit(Ask::Reveal(project));
        app.select(workspace, cx);
    });
    if seed {
        draft_issue(app, workspace, project, window, cx);
    }
}

/// Reads the issue's seed from the daemon of the Workspace's Project and
/// puts it in a new draft there.
fn draft_issue(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let (client, io) = {
        let state = app.read(cx);
        let env = state.project_key(project).env;
        (state.client_for(env).cloned(), state.io().cloned())
    };
    let (Some(client), Some(io)) = (client, io) else {
        return;
    };
    let asked = io.run(async move { client.issue_seed(workspace).await });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| match answer {
            Ok(seed) => app.update(cx, |app, cx| {
                seed_draft(app, workspace, &seed);
                cx.notify();
            }),
            Err(error) => {
                tracing::warn!(%error, "the issue's seed couldn't be read");
                if let Some(window) = window {
                    crate::state::toast::error(window, failures::of(&error), cx);
                }
            }
        });
    })
    .detach();
}

/// Says in `window`, in a toast, why Linear's Work on issue refused
/// `identifier`: the reason `failure` names, with the Projects of a
/// several-Projects refusal called by their names.
pub(crate) fn refused(
    app: &Entity<AppState>,
    identifier: &str,
    failure: &Failure,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    tracing::warn!(identifier, ?failure, "Linear's Work on issue was refused");
    let Some(window) = window else {
        return;
    };
    let text = refusal_text(app, failure, cx);
    crate::state::toast::error(window, text, cx);
}

/// The words of `failure`, naming the Projects it lists.
fn refusal_text(app: &Entity<AppState>, failure: &Failure, cx: &App) -> String {
    if let Failure::Integrations(
        integrations @ IntegrationsFailure::SeveralProjectsForIssue { projects, .. },
    ) = failure
    {
        let state = app.read(cx);
        let names: Vec<String> = projects
            .iter()
            .filter_map(|project| state.store().project(*project))
            .map(|project| project.name.to_string())
            .collect();
        if !names.is_empty() {
            return words::refusal(integrations, Some(&names.join(", ")));
        }
    }
    failures::refused(failure)
}
