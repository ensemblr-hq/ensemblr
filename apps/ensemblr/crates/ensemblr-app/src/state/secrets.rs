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
use crate::state::ask::{ask, ask_with, said};
use crate::strings::integrations::secrets as words;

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
    /// Whether the Environment is in a Fleet, which its accounts are shared
    /// with.
    pub(crate) fleet: bool,
    pub(crate) busy: bool,
    /// The identity whose Check again is under way: its icon turns.
    pub(crate) checking: Option<InfisicalAccountId>,
    pub(crate) failure: Option<SharedString>,
}

impl SecretsAccounts {
    /// Returns the state of the panel over `app`, asking through `cx`. It
    /// takes what `app`'s integrations feed says from then on, so an account
    /// another Machine of the Fleet added shows without reopening the pane.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        cx.observe(&app, |state, app, cx| {
            let Some(info) = app.read(cx).issues().info.as_ref() else {
                return;
            };
            if state.accounts != info.infisical || state.fleet != info.fleet.is_some() {
                state.receive(info.clone());
                cx.notify();
            }
        })
        .detach();
        let mut state = Self {
            app,
            keyring: None,
            accounts: Vec::new(),
            fleet: false,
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

    /// Keeps what `info` says of the keyring, the identities and the Fleet.
    fn receive(&mut self, info: IntegrationsInfo) {
        self.fleet = info.fleet.is_some();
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
    link: Option<InfisicalLinkStatus>,
    rows: BTreeMap<RowScope, Vec<SecretRow>>,
}

impl RepoSecrets {
    /// Opens the pane for `project` over `app` and follows its integrations feed through `cx`.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut revision = app.read(cx).issues().feed_revision;
        cx.observe(&app, move |state, app, cx| {
            let current = app.read(cx).issues().feed_revision;
            if current != revision {
                revision = current;
                state.load(cx);
            }
        })
        .detach();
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

    /// Reads `workspace`'s link instead. The last one's link and rows go at
    /// once: until its own answer, nothing of it can be saved into this one.
    pub(crate) fn set_workspace(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        self.workspace = Some(workspace);
        self.link = None;
        self.rows.remove(&RowScope::Workspace);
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

    /// Whether an answer about `scope`'s rows, asked while `asked` was the
    /// picked Workspace, still belongs to the pane.
    fn answers_for(&self, scope: RowScope, asked: Option<WorkspaceId>) -> bool {
        scope != RowScope::Workspace || self.workspace == asked
    }

    fn selected_scope(&self) -> Option<SecretScope> {
        self.scope.resolve(self.project, self.workspace)
    }

    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let workspace = self.workspace;
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        let asked = ask_with(
            &self.app,
            move |app| pane_client(app, Some(project)),
            move |client| async move {
                let info = client.integrations_info().await?;
                let (projects, narrowed) = client.infisical_projects().await?;
                let mut rows = BTreeMap::from([
                    (RowScope::App, client.secret_rows(SecretScope::App).await?),
                    (
                        RowScope::Repository,
                        client.secret_rows(SecretScope::Repository(project)).await?,
                    ),
                ]);
                let mut link = None;
                if let Some(workspace) = workspace {
                    link = Some(client.infisical_link(workspace).await?);
                    rows.insert(
                        RowScope::Workspace,
                        client
                            .secret_rows(SecretScope::Workspace(workspace))
                            .await?,
                    );
                }
                Ok(RepoAnswer {
                    accounts: info.infisical,
                    projects,
                    narrowed,
                    link,
                    rows,
                })
            },
            cx,
            move |answer, cx| {
                let _gone = state.update(cx, |state, cx| {
                    // Another Workspace was picked meanwhile: its own read answers.
                    if state.workspace != workspace {
                        return;
                    }
                    state.busy = false;
                    match answer {
                        Ok(answer) => {
                            state.accounts = answer.accounts;
                            state.projects = answer.projects;
                            state.narrowed = answer.narrowed;
                            state.link = answer.link;
                            state.rows = answer.rows;
                        }
                        Err(error) => state.failure = Some(said(&error)),
                    }
                    cx.notify();
                });
            },
        );
        if !asked {
            self.unasked();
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
                    .set_secret_row(scope, name, SecretValue::new(value), None)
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

    /// Shares the row `name` of the shown scope with the Fleet, or with
    /// `only_here` marks it "Only on this Machine", then shows the rows the
    /// daemon answers with. `cx` sends the request.
    pub(crate) fn share_row(&mut self, name: String, only_here: bool, cx: &mut Context<'_, Self>) {
        let Some(scope) = self.selected_scope() else {
            return;
        };
        let row_scope = self.scope;
        self.rows_request(
            move |client| async move { client.share_secret_row(scope, name, only_here).await },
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
        let (project, workspace) = (self.project, self.workspace);
        let asked = ask_with(
            &self.app,
            move |app| pane_client(app, project),
            work,
            cx,
            move |answer, cx| {
                let _gone = state.update(cx, |state, cx| {
                    // An answer about a Workspace no longer picked is nothing of this one's,
                    // and the newly picked Workspace's own read still keeps the pane busy.
                    if !state.answers_for(scope, workspace) {
                        return;
                    }
                    state.busy = false;
                    match answer {
                        Ok(rows) => {
                            state.rows.insert(scope, rows);
                        }
                        Err(error) => state.failure = Some(said(&error)),
                    }
                    cx.notify();
                });
            },
        );
        if !asked {
            self.unasked();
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
        let project = self.project;
        let asked = ask_with(
            &self.app,
            move |app| pane_client(app, project),
            work,
            cx,
            move |answer, cx| {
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
            },
        );
        if !asked {
            self.unasked();
        }
        cx.notify();
    }

    /// No client to ask: say so, instead of an empty pane that saves nothing.
    fn unasked(&mut self) {
        self.busy = false;
        self.failure = Some(words::NOT_CONNECTED.into());
    }
}

/// The client a pane's requests go through: the Environment that holds
/// `project`, never this Machine's daemon as a stand-in (ADR 0189), else
/// the own when the pane has no Project.
fn pane_client(app: &AppState, project: Option<ProjectId>) -> Option<&ensemblr_client::Client> {
    match project {
        Some(project) => app.client_of_project(project),
        None => app.client(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ensemblr_client::integrations::{AccountMatch, InfisicalLinkStatus};
    use ensemblr_core::{ProjectId, WorkspaceId};
    use gpui::{AppContext as _, TestAppContext};
    use uuid::Uuid;

    use super::RepoSecrets;
    use crate::model::secrets::RowScope;
    use crate::state::app::AppState;

    #[gpui::test]
    fn picking_another_workspace_drops_the_last_ones_link_and_rows(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let (a, b) = (
            WorkspaceId::from_uuid(Uuid::from_u128(1)),
            WorkspaceId::from_uuid(Uuid::from_u128(2)),
        );
        let state = cx.new(|_| RepoSecrets {
            app,
            project: Some(ProjectId::from_uuid(Uuid::from_u128(9))),
            workspace: Some(a),
            projects: Vec::new(),
            accounts: Vec::new(),
            narrowed: Vec::new(),
            link: Some(InfisicalLinkStatus {
                link: None,
                origin: None,
                account: AccountMatch::None,
                names: Vec::new(),
            }),
            rows: BTreeMap::from([(RowScope::Workspace, Vec::new())]),
            scope: RowScope::Repository,
            busy: false,
            failure: None,
        });

        state.update(cx, |state, cx| state.set_workspace(b, cx));

        state.read_with(cx, |state, _| {
            assert_eq!(state.workspace, Some(b));
            assert!(state.link.is_none(), "A's link can't be saved into B");
            assert!(!state.rows.contains_key(&RowScope::Workspace));
            // A row saved in A answers late: A's rows aren't shown as B's.
            assert!(!state.answers_for(RowScope::Workspace, Some(a)));
            assert!(state.answers_for(RowScope::Workspace, Some(b)));
            assert!(state.answers_for(RowScope::Repository, Some(a)));
        });
    }

    #[gpui::test]
    fn a_pane_with_no_client_to_ask_says_its_computer_is_not_connected(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let project = Some(ProjectId::from_uuid(Uuid::from_u128(9)));
        let state = cx.new(|cx| RepoSecrets::new(app, project, cx));

        state.read_with(cx, |state, _| {
            assert!(!state.busy);
            assert_eq!(
                state.failure.as_deref(),
                Some(crate::strings::integrations::secrets::NOT_CONNECTED.get())
            );
        });
    }
    /// Verifies that a feed notification reloads an open pane through `cx`.
    #[gpui::test]
    fn an_open_pane_reloads_when_the_integrations_feed_changes(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let project = Some(ProjectId::from_uuid(Uuid::from_u128(9)));
        let state = cx.new(|cx| RepoSecrets::new(app.clone(), project, cx));
        state.update(cx, |state, _| state.failure = None);
        app.update(cx, |app, cx| {
            app.issues.feed_revision += 1;
            cx.notify();
        });
        cx.run_until_parked();
        state.read_with(cx, |state, _| {
            assert_eq!(
                state.failure.as_deref(),
                Some(crate::strings::integrations::secrets::NOT_CONNECTED.get())
            );
        });
    }
}
