//! Linear's Work on issue in the app (phase 26, ADR 0229): showing the
//! Workspace the daemon opened for an issue, with the issue in a draft when
//! the Workspace is new, and saying why a request was refused.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::integrations::{ForgeIssueRow, IntegrationsFailure};
use ensemblr_client::{ClientError, Failure, WorkspaceSummary};
use ensemblr_core::forge::ForgeIssue;
use ensemblr_core::integrations::{IssueAccountId, LinearAccountId, TrackerIssue, TrackerKey};
use ensemblr_core::{ProjectId, Source, Tracker, WorkspaceId};
use gpui::{AnyWindowHandle, App, Context, Entity, Subscription};

use super::app::{AppState, Ask};
use super::trackers::seed_draft;
use crate::model::board::holds_issues;
use crate::model::trackers::seed_message;
use crate::strings::failures;
use crate::strings::integrations::linear_script as words;

/// How long an opened Workspace is waited for: the daemon tells the app
/// about a new Workspace on its own feed, which may arrive after the
/// update that names it.
const LIVE_WAIT: Duration = Duration::from_secs(30);

impl AppState {
    /// The live Workspace made from the Kaneo `issue`, on any connected
    /// Environment. `cx` reads the details already loaded, which must name the
    /// same organization and key; a Workspace with none matches by its page.
    pub(crate) fn live_kaneo_workspace(
        &self,
        issue: &TrackerIssue,
        cx: &App,
    ) -> Option<(WorkspaceId, ProjectId)> {
        let TrackerKey::Kaneo { organization, key } = &issue.key else {
            return None;
        };
        self.store()
            .live()
            .filter(|workspace| holds_issues(workspace))
            .find(|workspace| {
                workspace
                    .issue_page
                    .as_ref()
                    .is_some_and(|page| page.url == issue.url)
                    && self
                        .models
                        .get(&self.key(workspace.id))
                        .and_then(|model| model.read(cx).detail())
                        .is_none_or(|detail| {
                            matches!(&detail.source, Source::Issue { tracker: Tracker::Kaneo(linked), .. } if *organization == linked.organization && *key == linked.key)
                        })
            })
            .map(|workspace| (workspace.id, workspace.project))
    }

    /// The live Workspace made from the GitHub or GitLab issue of `row`, on any
    /// connected Environment: the same forge id when both have one, so a renamed
    /// repository still matches, else the same page.
    pub(crate) fn live_forge_workspace(
        &self,
        row: &ForgeIssueRow,
    ) -> Option<(WorkspaceId, ProjectId)> {
        let asked = ForgeIssue::new(&row.issue.url, row.id.clone())?;
        self.store()
            .live()
            .filter(|workspace| holds_issues(workspace))
            .find(|workspace| {
                workspace
                    .issue_page
                    .as_ref()
                    .and_then(|page| ForgeIssue::new(&page.url, page.id.clone()))
                    .is_some_and(|made| made.is(&asked))
            })
            .map(|workspace| (workspace.id, workspace.project))
    }

    /// Selects the live Workspace of the Kaneo `issue`, returning whether there
    /// was one; `cx` redraws it.
    pub(crate) fn show_live_kaneo_issue(
        &mut self,
        issue: &TrackerIssue,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let found = self.live_kaneo_workspace(issue, cx);
        self.show_found(found, cx)
    }

    /// [`Self::show_live_kaneo_issue`] for the GitHub or GitLab issue of `row`.
    pub(crate) fn show_live_forge_issue(
        &mut self,
        row: &ForgeIssueRow,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let found = self.live_forge_workspace(row);
        self.show_found(found, cx)
    }

    /// The live Workspace whose pickup batch holds `issue`, a forge's with its
    /// own `id` when known, on any Environment as it last said: an issue stays
    /// held while its Machine is away. One that answers is preferred.
    pub(crate) fn issue_holder(
        &self,
        issue: &TrackerIssue,
        id: Option<&str>,
    ) -> Option<&WorkspaceSummary> {
        let live = |ready: bool| {
            self.environments
                .all()
                .filter(move |(_, conn)| conn.duplicate_of.is_none() && conn.is_ready() == ready)
                .flat_map(|(_, conn)| conn.store.live())
        };
        crate::model::board::holder(live(true), issue, id)
            .or_else(|| crate::model::board::holder(live(false), issue, id))
    }

    /// Shows the Workspace whose batch holds `issue`, a forge's with its own
    /// `id` when known, or names it in a toast of `window` while its Machine is
    /// away. Returns whether one holds it; `cx` redraws it.
    pub(crate) fn show_issue_holder(
        &mut self,
        issue: &TrackerIssue,
        id: Option<&str>,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(holder) = self.issue_holder(issue, id) else {
            return false;
        };
        let (found, name) = ((holder.id, holder.project), holder.name.to_string());
        if self.store().workspace(found.0).is_some() {
            return self.show_found(Some(found), cx);
        }
        crate::state::toast::info(window, crate::strings::board::issue_held(&name), cx);
        true
    }

    /// Selects `found`, a Workspace and its Project, returning whether there was
    /// one.
    fn show_found(
        &mut self,
        found: Option<(WorkspaceId, ProjectId)>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some((workspace, project)) = found else {
            return false;
        };
        cx.emit(Ask::Reveal(project));
        self.select(workspace, cx);
        true
    }

    /// Opens a Workspace for the Linear `issue` through its account, or shows
    /// the live Workspace the app already lists for it, or whose batch holds
    /// it, with no request. Otherwise the daemon picks the Project by the issue's team; only when several
    /// Projects take it and the selected Workspace's Project is one of them
    /// does the app ask again by itself, as
    /// [`Self::work_on_linear_issue_in`] that Project. When several
    /// take it and the selected Workspace's Project isn't among them, the
    /// repository chooser asks which, then the request goes again with that
    /// Project's checkout. Shows the Workspace or a refusal in `window` once
    /// the request in `cx` answers.
    pub(crate) fn work_on_linear_issue(
        &mut self,
        issue: &TrackerIssue,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(account) = issue.account.and_then(IssueAccountId::linear) else {
            return;
        };
        let live = self.live_linear_workspace(account.into(), &issue.identifier);
        if self.show_found(live, cx) || self.show_issue_holder(issue, None, window, cx) {
            return;
        }
        let checkout = self.selected_checkout();
        self.ask_for_linear_issue(issue, account, (checkout, false), window, cx);
    }

    /// Ends the opening mark of `identifier` in `account`: the repository
    /// chooser closed without a Create, or the request answered. `cx`
    /// redraws what shows the mark.
    pub(crate) fn finish_opening_linear_issue(
        &mut self,
        account: LinearAccountId,
        identifier: &str,
        cx: &mut Context<'_, Self>,
    ) {
        self.issues
            .opening
            .remove(&(account.into(), identifier.to_owned()));
        cx.notify();
    }

    /// The live Workspace made from `identifier` in `account`'s
    /// organization, and its Project, from the Workspaces the app already
    /// lists; the first one when several hold the issue.
    pub(crate) fn live_linear_workspace(
        &self,
        account: ensemblr_core::integrations::TrackerAccountRef,
        identifier: &str,
    ) -> Option<(WorkspaceId, ProjectId)> {
        let account = account.linear()?;
        let organization = &self
            .issues
            .info
            .as_ref()?
            .linear
            .iter()
            .find(|held| held.id == account)?
            .organization;
        self.store()
            .live()
            .filter(|workspace| holds_issues(workspace))
            .find(|workspace| {
                workspace.linear_issue.as_ref().is_some_and(|issue| {
                    issue.identifier == identifier && issue.organization == *organization
                })
            })
            .map(|workspace| (workspace.id, workspace.project))
    }

    /// Opens a Workspace for the Linear `issue` in `project`, the Project the
    /// repository chooser returned, using its checkout, unless a batch took the
    /// issue meanwhile: then it shows that Workspace.
    pub(crate) fn work_on_linear_issue_in(
        &mut self,
        issue: &TrackerIssue,
        project: ProjectId,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(account) = issue.account.and_then(IssueAccountId::linear) else {
            return;
        };
        if self.show_issue_holder(issue, None, window, cx) {
            self.finish_opening_linear_issue(account, &issue.identifier, cx);
            return;
        }
        let checkout = self
            .own_store()
            .project(project)
            .map(|found| (project, found.path.clone()));
        self.ask_for_linear_issue(issue, account, (checkout, true), window, cx);
    }

    /// Sends Work on issue for `issue` in `account`, marking it as
    /// opening until the answer, or, when the repository chooser opens, until
    /// it closes. `checkout` is a Project and its checkout.
    /// With `chosen` the user already picked it in the chooser, so the first
    /// and only request carries that checkout and a refusal is a toast; the
    /// chooser doesn't open again. Otherwise the request leaves the Project to
    /// the daemon and, only when several Projects take the issue and
    /// `checkout`'s is one of them, goes on through
    /// [`Self::work_on_linear_issue_in`], which asks who holds it first.
    fn ask_for_linear_issue(
        &mut self,
        issue: &TrackerIssue,
        account: LinearAccountId,
        (checkout, chosen): (Option<(ProjectId, PathBuf)>, bool),
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (self.client().cloned(), self.io().cloned()) else {
            crate::state::toast::error(window, failures::of(&ClientError::Disconnected), cx);
            return;
        };
        let (issue, identifier) = (issue.clone(), issue.identifier.clone());
        self.issues
            .opening
            .insert((account.into(), identifier.clone()));
        cx.notify();
        let wanted = identifier.clone();
        let selected = checkout
            .as_ref()
            .filter(|_| !chosen)
            .map(|(project, _)| *project);
        let path = checkout.filter(|_| chosen).map(|(_, path)| path);
        let asked = io.run(async move {
            client
                .open_linear_issue_in_account(wanted, path, Some(account))
                .await
        });
        cx.spawn(async move |app, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            cx.update(|cx| {
                let Some(app) = app.upgrade() else { return };
                let finished = |cx: &mut App| {
                    app.update(cx, |app, cx| {
                        app.finish_opening_linear_issue(account, &identifier, cx);
                    });
                };
                match answer {
                    Ok(result) => {
                        finished(cx);
                        opened(&app, result.workspace, result.created, Some(window), cx);
                    }
                    Err(ClientError::Daemon(failure)) => {
                        if !chosen
                            && let Failure::Integrations(
                                IntegrationsFailure::SeveralProjectsForIssue { projects, .. },
                            ) = &failure
                        {
                            if let Some(project) = selected.filter(|id| projects.contains(id)) {
                                app.update(cx, |app, cx| {
                                    app.work_on_linear_issue_in(&issue, project, window, cx);
                                });
                                return;
                            }
                            if crate::ui::integrations::trackers::choose_linear_repository(
                                &app, &issue, projects, window, cx,
                            ) {
                                return;
                            }
                        }
                        finished(cx);
                        let text = refusal_text(&app, &failure, Some(&identifier), cx);
                        crate::state::toast::error(window, text, cx);
                    }
                    Err(error) => {
                        finished(cx);
                        crate::state::toast::error(window, failures::of(&error), cx);
                    }
                }
            });
        })
        .detach();
    }
}

impl AppState {
    /// The selected Workspace's Project and its checkout, if a Workspace is
    /// selected and its Project is in the Store.
    fn selected_checkout(&self) -> Option<(ProjectId, PathBuf)> {
        let store = self.own_store();
        let workspace = store.workspaces.get(&self.selected()?)?;
        let project = store.project(workspace.project)?;
        Some((workspace.project, project.path.clone()))
    }
}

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
                seed_draft(
                    app,
                    workspace,
                    seed_message(&seed.prompt, &seed.attachments),
                );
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
    let text = refusal_text(app, failure, None, cx);
    crate::state::toast::error(window, text, cx);
}

/// Returns `failure` in the UI language from `cx`, naming Projects in `app`.
/// `view_issue` is the identifier for a request from the Issues view.
fn refusal_text(
    app: &Entity<AppState>,
    failure: &Failure,
    view_issue: Option<&str>,
    cx: &App,
) -> String {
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
        let names = (!names.is_empty()).then(|| names.join(", "));
        if let Some(identifier) = view_issue {
            return crate::strings::integrations::linear::workspace_project_refusal(
                identifier,
                names.as_deref(),
            );
        }
        if let Some(names) = names {
            return words::refusal(integrations, Some(&names));
        }
    }
    if let Some(identifier) = view_issue
        && matches!(
            failure,
            Failure::Integrations(
                IntegrationsFailure::NoProjectForIssue { .. }
                    | IntegrationsFailure::IssueNotTaken { .. }
            )
        )
    {
        return crate::strings::integrations::linear::workspace_project_refusal(identifier, None);
    }
    failures::refused(failure)
}

#[cfg(test)]
mod tests;
