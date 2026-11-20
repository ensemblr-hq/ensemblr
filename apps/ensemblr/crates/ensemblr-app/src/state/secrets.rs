//! The keyring, Machine Identities and one repository's secrets, kept from
//! daemon answers. Values only travel in a write request and are never kept.

use std::collections::BTreeMap;

use ensemblr_client::integrations::{
    InfisicalAccountInfo, InfisicalLinkStatus, InfisicalNarrowed, InfisicalProject,
    IntegrationsInfo, KeyringState, SecretRow, SecretValue,
};
use ensemblr_core::integrations::{InfisicalAccountId, SecretScope};
use ensemblr_core::settings::Infisical;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use gpui::{Context, Entity, SharedString};

use crate::model::secrets::RowScope;
use crate::state::app::AppState;
use crate::state::ask::{ask, said};

/// Snapshot-only answers, so scenes never start a daemon or touch a keyring.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone)]
pub(crate) struct Fixture {
    pub(crate) info: IntegrationsInfo,
    pub(crate) projects: Vec<InfisicalProject>,
    pub(crate) narrowed: Vec<InfisicalNarrowed>,
    pub(crate) link: InfisicalLinkStatus,
    pub(crate) rows: BTreeMap<RowScope, Vec<SecretRow>>,
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// Settings → Integrations' keyring and Machine Identities.
#[derive(Debug)]
pub(crate) struct SecretsAccounts {
    app: Entity<AppState>,
    pub(crate) keyring: Option<KeyringState>,
    pub(crate) accounts: Vec<InfisicalAccountInfo>,
    pub(crate) busy: bool,
    /// The identity whose Check again is under way: its icon turns.
    pub(crate) checking: Option<InfisicalAccountId>,
    pub(crate) failure: Option<SharedString>,
}

impl SecretsAccounts {
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let mut state = Self {
            app,
            keyring: None,
            accounts: Vec::new(),
            busy: false,
            checking: None,
            failure: None,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            state.receive(fixture.info.clone());
            return state;
        }
        state.load(cx);
        state
    }

    fn receive(&mut self, info: IntegrationsInfo) {
        self.keyring = Some(info.keyring);
        self.accounts = info.infisical;
    }

    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.run(|client| async move { client.integrations_info().await }, cx);
    }

    /// Keeps secrets in the encrypted file, once the user said yes.
    pub(crate) fn accept_weak(&mut self, cx: &mut Context<'_, Self>) {
        self.run(
            |client| async move { client.accept_weak_secret_store().await },
            cx,
        );
    }

    pub(crate) fn check(&mut self, account: InfisicalAccountId, cx: &mut Context<'_, Self>) {
        self.checking = Some(account);
        self.run(
            move |client| async move { client.check_infisical_account(account).await },
            cx,
        );
    }

    /// Adds a Machine Identity, which the daemon keeps only once it logged
    /// in. How that went goes to `done`, not to the panel: the Add form
    /// says a failure itself and stays open with what was typed. False when
    /// there is no daemon to ask, and `done` is never called.
    pub(crate) fn add(
        &mut self,
        label: Option<String>,
        site_url: String,
        client_id: String,
        client_secret: String,
        done: impl FnOnce(Result<(), SharedString>, &mut gpui::App) + 'static,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let state = cx.entity().downgrade();
        self.busy = true;
        let asked = ask(
            &self.app,
            move |client| async move {
                client
                    .add_infisical_account(
                        label,
                        site_url,
                        client_id,
                        SecretValue::new(client_secret),
                    )
                    .await
            },
            cx,
            move |answer, cx| {
                let (info, outcome) = match answer {
                    Ok(info) => (Some(info), Ok(())),
                    Err(error) => (None, Err(said(&error))),
                };
                let _gone = state.update(cx, |state, cx| {
                    state.busy = false;
                    if let Some(info) = info {
                        state.receive(info);
                    }
                    cx.notify();
                });
                done(outcome, cx);
            },
        );
        if !asked {
            self.busy = false;
        }
        cx.notify();
        asked
    }

    /// Removes `account`, once the user said yes.
    pub(crate) fn remove(&mut self, account: InfisicalAccountId, cx: &mut Context<'_, Self>) {
        self.run(
            move |client| async move { client.remove_infisical_account(account).await },
            cx,
        );
    }

    fn run<F>(
        &mut self,
        work: impl FnOnce(ensemblr_client::Client) -> F,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<IntegrationsInfo, ensemblr_client::ClientError>> + Send + 'static,
    {
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        let asked = ask(&self.app, work, cx, move |answer, cx| {
            let _gone = state.update(cx, |state, cx| {
                state.busy = false;
                state.checking = None;
                match answer {
                    Ok(info) => state.receive(info),
                    Err(error) => state.failure = Some(said(&error)),
                }
                cx.notify();
            });
        });
        if !asked {
            self.busy = false;
            self.checking = None;
        }
        cx.notify();
    }
}

/// Repository → Secrets' answers and write-only add fields.
#[derive(Debug)]
pub(crate) struct RepoSecrets {
    app: Entity<AppState>,
    pub(crate) project: Option<ProjectId>,
    pub(crate) workspace: Option<WorkspaceId>,
    pub(crate) projects: Vec<InfisicalProject>,
    pub(crate) accounts: Vec<InfisicalAccountInfo>,
    pub(crate) narrowed: Vec<InfisicalNarrowed>,
    pub(crate) link: Option<InfisicalLinkStatus>,
    pub(crate) rows: BTreeMap<RowScope, Vec<SecretRow>>,
    pub(crate) scope: RowScope,
    pub(crate) busy: bool,
    pub(crate) failure: Option<SharedString>,
}

struct RepoAnswer {
    accounts: Vec<InfisicalAccountInfo>,
    projects: Vec<InfisicalProject>,
    narrowed: Vec<InfisicalNarrowed>,
    link: InfisicalLinkStatus,
    rows: BTreeMap<RowScope, Vec<SecretRow>>,
}

impl RepoSecrets {
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let workspace = project.and_then(|project| {
            app.read(cx)
                .store()
                .workspaces()
                .find(|workspace| {
                    workspace.project == project && workspace.lifecycle == Lifecycle::Live
                })
                .map(|workspace| workspace.id)
        });
        let mut state = Self {
            app,
            project,
            workspace,
            projects: Vec::new(),
            accounts: Vec::new(),
            narrowed: Vec::new(),
            link: None,
            rows: BTreeMap::new(),
            scope: RowScope::Repository,
            busy: false,
            failure: None,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            state.projects = fixture.projects.clone();
            state.accounts = fixture.info.infisical.clone();
            state.narrowed = fixture.narrowed.clone();
            state.link = Some(fixture.link.clone());
            state.rows = fixture.rows.clone();
            return state;
        }
        state.load(cx);
        state
    }

    pub(crate) fn set_workspace(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        self.workspace = Some(workspace);
        self.load(cx);
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    pub(crate) fn set_scope(&mut self, scope: RowScope, cx: &mut Context<'_, Self>) {
        self.scope = scope;
        cx.notify();
    }

    pub(crate) fn shown_rows(&self) -> &[SecretRow] {
        self.rows.get(&self.scope).map_or(&[], Vec::as_slice)
    }

    fn selected_scope(&self) -> Option<SecretScope> {
        self.scope.resolve(self.project, self.workspace)
    }

    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(project), Some(workspace)) = (self.project, self.workspace) else {
            return;
        };
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        let asked = ask_in_project(
            &self.app,
            self.project,
            move |client| async move {
                let info = client.integrations_info().await?;
                let (projects, narrowed) = client.infisical_projects().await?;
                let link = client.infisical_link(workspace).await?;
                let app_rows = client.secret_rows(SecretScope::App).await?;
                let repository_rows = client.secret_rows(SecretScope::Repository(project)).await?;
                let workspace_rows = client
                    .secret_rows(SecretScope::Workspace(workspace))
                    .await?;
                Ok(RepoAnswer {
                    accounts: info.infisical,
                    projects,
                    narrowed,
                    link,
                    rows: BTreeMap::from([
                        (RowScope::App, app_rows),
                        (RowScope::Repository, repository_rows),
                        (RowScope::Workspace, workspace_rows),
                    ]),
                })
            },
            cx,
            move |answer, cx| {
                let _gone = state.update(cx, |state, cx| {
                    state.busy = false;
                    match answer {
                        Ok(answer) => {
                            state.accounts = answer.accounts;
                            state.projects = answer.projects;
                            state.narrowed = answer.narrowed;
                            state.link = Some(answer.link);
                            state.rows = answer.rows;
                        }
                        Err(error) => state.failure = Some(said(&error)),
                    }
                    cx.notify();
                });
            },
        );
        if !asked {
            self.busy = false;
        }
        cx.notify();
    }

    pub(crate) fn set_row(&mut self, name: String, value: String, cx: &mut Context<'_, Self>) {
        let Some(scope) = self.selected_scope() else {
            return;
        };
        let row_scope = self.scope;
        self.rows_request(
            move |client| async move {
                client
                    .set_secret_row(scope, name, SecretValue::new(value))
                    .await
            },
            row_scope,
            cx,
        );
    }

    pub(crate) fn delete_row(&mut self, name: String, cx: &mut Context<'_, Self>) {
        let Some(scope) = self.selected_scope() else {
            return;
        };
        let row_scope = self.scope;
        self.rows_request(
            move |client| async move { client.delete_secret_row(scope, name).await },
            row_scope,
            cx,
        );
    }

    pub(crate) fn save_link(&mut self, link: Infisical, cx: &mut Context<'_, Self>) {
        let Some(workspace) = self.workspace else {
            return;
        };
        self.request(
            move |client| async move { client.write_infisical(workspace, Some(link)).await },
            |_, _| {},
            true,
            cx,
        );
    }

    pub(crate) fn choose_account(
        &mut self,
        account: InfisicalAccountId,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = self.project else {
            return;
        };
        self.request(
            move |client| async move { client.choose_infisical_account(project, account).await },
            |_, ()| {},
            true,
            cx,
        );
    }

    pub(crate) fn dismiss_detected(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.request(
            move |client| async move { client.dismiss_detected_infisical(project).await },
            |_, ()| {},
            true,
            cx,
        );
    }

    fn rows_request<F>(
        &mut self,
        work: impl FnOnce(ensemblr_client::Client) -> F,
        scope: RowScope,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<Vec<SecretRow>, ensemblr_client::ClientError>> + Send + 'static,
    {
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        let asked = ask_in_project(&self.app, self.project, work, cx, move |answer, cx| {
            let _gone = state.update(cx, |state, cx| {
                state.busy = false;
                match answer {
                    Ok(rows) => {
                        state.rows.insert(scope, rows);
                    }
                    Err(error) => state.failure = Some(said(&error)),
                }
                cx.notify();
            });
        });
        if !asked {
            self.busy = false;
        }
        cx.notify();
    }

    fn request<T, F>(
        &mut self,
        work: impl FnOnce(ensemblr_client::Client) -> F,
        done: impl FnOnce(&mut Self, T) + 'static,
        reread: bool,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ensemblr_client::ClientError>> + Send + 'static,
    {
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        let asked = ask_in_project(&self.app, self.project, work, cx, move |answer, cx| {
            let _gone = state.update(cx, |state, cx| {
                state.busy = false;
                match answer {
                    Ok(answer) => {
                        done(state, answer);
                        if reread {
                            state.load(cx);
                        }
                    }
                    Err(error) => state.failure = Some(said(&error)),
                }
                cx.notify();
            });
        });
        if !asked {
            self.busy = false;
        }
        cx.notify();
    }
}

/// `ask`, through the Environment that holds `project`, else the own.
fn ask_in_project<T, F>(
    app: &Entity<AppState>,
    project: Option<ProjectId>,
    work: impl FnOnce(ensemblr_client::Client) -> F,
    cx: &mut gpui::App,
    done: impl FnOnce(Result<T, ensemblr_client::ClientError>, &mut gpui::App) + 'static,
) -> bool
where
    T: Send + 'static,
    F: Future<Output = Result<T, ensemblr_client::ClientError>> + Send + 'static,
{
    let (client, io) = {
        let app = app.read(cx);
        let client = project
            .and_then(|project| app.client_of_project(project))
            .or_else(|| app.client());
        match (client, app.io()) {
            (Some(client), Some(io)) => (client.clone(), io.clone()),
            _ => return false,
        }
    };
    let running = io.run(work(client));
    cx.spawn(async move |cx| {
        let outcome = running
            .await
            .unwrap_or(Err(ensemblr_client::ClientError::Disconnected));
        cx.update(|cx| done(outcome, cx));
    })
    .detach();
    true
}
