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
use gpui::{Context, Entity, EventEmitter, SharedString, Task};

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

    /// Asks for the keyring and the accounts, and holds what comes back,
    /// through `cx`.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.run(
            |client| async move { client.integrations_overview().await },
            cx,
        );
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

    /// Adds a Machine Identity with `label`, `site_url` and credentials on
    /// the I/O runtime. Returns the daemon refusal or a disconnected error;
    /// `cx` refreshes successful accounts and resets busy for every answer.
    pub(crate) fn add(
        &mut self,
        label: Option<String>,
        site_url: String,
        client_id: String,
        client_secret: String,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<(), SharedString>> {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io()) else {
            return Task::ready(Err(said(&ensemblr_client::ClientError::Disconnected)));
        };
        let asked = io.run(async move {
            client
                .add_infisical_account(label, site_url, client_id, SecretValue::new(client_secret))
                .await
        });
        self.busy = true;
        cx.notify();
        cx.spawn(async move |state, cx| {
            let answer = asked
                .await
                .unwrap_or(Err(ensemblr_client::ClientError::Disconnected));
            let outcome = answer.as_ref().map(|_| ()).map_err(said);
            let _gone = state.update(cx, |state, cx| {
                state.busy = false;
                if let Ok(info) = answer {
                    state.receive(info);
                }
                cx.notify();
            });
            outcome
        })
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

/// The daemon wrote the row [`RepoSecrets::set_row`] sent.
#[derive(Debug)]
pub(crate) struct RowWritten;

impl EventEmitter<RowWritten> for RepoSecrets {}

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
    /// Why the last read of the rows failed. The next one that works takes
    /// it down, unlike `failure`, which answers the user's own request.
    read_failure: Option<SharedString>,
    /// Which full load was asked last: an older one's answer is dropped.
    loads: u64,
    /// Which request about the rows was asked last, a change to one too: only
    /// that one's read shows, so none from before a newer answer replaces it.
    reads: u64,
}

struct RepoAnswer {
    accounts: Vec<InfisicalAccountInfo>,
    projects: Vec<InfisicalProject>,
    narrowed: Vec<InfisicalNarrowed>,
    link: Option<InfisicalLinkStatus>,
    rows: BTreeMap<RowScope, Vec<SecretRow>>,
}

/// Asks `client` for the rows of the app, `project` and `workspace`, by scope.
///
/// # Errors
///
/// Why the daemon refused or couldn't be reached.
async fn read_rows(
    client: &ensemblr_client::Client,
    project: ProjectId,
    workspace: Option<WorkspaceId>,
) -> Result<BTreeMap<RowScope, Vec<SecretRow>>, ensemblr_client::ClientError> {
    let mut scopes = vec![
        (RowScope::App, SecretScope::App),
        (RowScope::Repository, SecretScope::Repository(project)),
    ];
    scopes.extend(
        workspace.map(|workspace| (RowScope::Workspace, SecretScope::Workspace(workspace))),
    );
    let mut rows = BTreeMap::new();
    for (shown, scope) in scopes {
        rows.insert(shown, client.secret_rows(scope).await?);
    }
    Ok(rows)
}

impl RepoSecrets {
    /// Opens the pane for `project` over `app` and reads its rows again
    /// whenever the integrations feed says something, through `cx`.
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
                state.load_rows(cx);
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
            read_failure: None,
            loads: 0,
            reads: 0,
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

    /// Returns the daemon scope the shown rows are written into; `None` when
    /// the pane has no id for it, so nothing can be written.
    pub(crate) fn selected_scope(&self) -> Option<SecretScope> {
        self.scope.resolve(self.project, self.workspace)
    }

    /// Starts a request about the rows → its number for [`Self::take_rows`].
    const fn next_read(&mut self) -> u64 {
        self.reads += 1;
        self.reads
    }

    /// Shows the `rows` that `read` answered, unless a newer request about the
    /// rows was asked since.
    fn take_rows(&mut self, read: u64, rows: BTreeMap<RowScope, Vec<SecretRow>>) {
        if self.reads == read {
            self.rows = rows;
            self.read_failure = None;
        }
    }

    /// Notes that `read` failed with `message`, unless a newer request about
    /// the rows was asked since.
    fn read_failed(&mut self, read: u64, message: SharedString) {
        if self.reads == read {
            self.read_failure = Some(message);
        }
    }

    /// The failure the pane shows: the user's own request's, else the last
    /// read's.
    pub(crate) fn shown_failure(&self) -> Option<&SharedString> {
        self.failure.as_ref().or(self.read_failure.as_ref())
    }

    /// Reads only the rows again, through `cx`. The pane isn't busy meanwhile,
    /// and a failure it already shows stays.
    fn load_rows(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let workspace = self.workspace;
        let read = self.next_read();
        let state = cx.entity().downgrade();
        let asked = ask_with(
            &self.app,
            move |app| pane_client(app, Some(project)),
            move |client| async move { read_rows(&client, project, workspace).await },
            cx,
            move |answer, cx| {
                let _gone = state.update(cx, |state, cx| {
                    match answer {
                        Ok(rows) => state.take_rows(read, rows),
                        Err(error) => state.read_failed(read, said(&error)),
                    }
                    cx.notify();
                });
            },
        );
        if !asked {
            self.read_failed(read, words::NOT_CONNECTED.into());
            cx.notify();
        }
    }

    /// Reads everything the pane shows, through `cx`. The answer to the last
    /// load asked is the one shown, so one about a Workspace no longer picked
    /// is dropped.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let workspace = self.workspace;
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        self.loads += 1;
        let (load, read) = (self.loads, self.next_read());
        let asked = ask_with(
            &self.app,
            move |app| pane_client(app, Some(project)),
            move |client| async move {
                let info = client.integrations_overview().await?;
                let (projects, narrowed) = client.infisical_projects().await?;
                let link = match workspace {
                    Some(workspace) => Some(client.infisical_link(workspace).await?),
                    None => None,
                };
                let rows = read_rows(&client, project, workspace).await?;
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
                    if state.loads != load {
                        return;
                    }
                    state.busy = false;
                    match answer {
                        Ok(answer) => {
                            state.accounts = answer.accounts;
                            state.projects = answer.projects;
                            state.narrowed = answer.narrowed;
                            state.link = answer.link;
                            state.take_rows(read, answer.rows);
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

    /// Writes `value` as the row `name` of the shown scope through `cx`, says
    /// [`RowWritten`] once it is written, and shows the rows the daemon answers
    /// with.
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
            |cx| cx.emit(RowWritten),
            cx,
        );
    }

    /// Deletes the row `name` of the shown scope through `cx`, then shows the
    /// rows the daemon answers with.
    pub(crate) fn delete_row(&mut self, name: String, cx: &mut Context<'_, Self>) {
        let Some(scope) = self.selected_scope() else {
            return;
        };
        let row_scope = self.scope;
        self.rows_request(
            move |client| async move { client.delete_secret_row(scope, name).await },
            row_scope,
            |_| {},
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
            |_| {},
            cx,
        );
    }

    /// Writes `link` as the picked Workspace's Infisical link, through `cx`.
    pub(crate) fn save_link(&mut self, link: Infisical, cx: &mut Context<'_, Self>) {
        let Some(workspace) = self.workspace else {
            return;
        };
        self.request(
            move |client| async move { client.write_infisical(workspace, Some(link)).await },
            cx,
        );
    }

    /// Makes `account` the picked Project's Infisical account, through `cx`.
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
            cx,
        );
    }

    /// Dismisses the Infisical link found for the picked Project, through
    /// `cx`.
    pub(crate) fn dismiss_detected(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.request(
            move |client| async move { client.dismiss_detected_infisical(project).await },
            cx,
        );
    }

    /// Runs `work`, a change to a row of `scope`, and shows the rows it answers
    /// with, then reads them all again through `cx`: a read that ran beside the
    /// change may have come from before it. An answer about a Workspace no
    /// longer picked is dropped, and the pane stays busy with that one's load.
    /// `written` runs once the change is made, whichever is picked by then.
    fn rows_request<F>(
        &mut self,
        work: impl FnOnce(ensemblr_client::Client) -> F,
        scope: RowScope,
        written: impl FnOnce(&mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<Vec<SecretRow>, ensemblr_client::ClientError>> + Send + 'static,
    {
        let state = cx.entity().downgrade();
        self.busy = true;
        self.failure = None;
        self.next_read();
        let (project, workspace) = (self.project, self.workspace);
        let asked = ask_with(
            &self.app,
            move |app| pane_client(app, project),
            work,
            cx,
            move |answer, cx| {
                let _gone = state.update(cx, |state, cx| {
                    if answer.is_ok() {
                        written(cx);
                    }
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
                    state.load_rows(cx);
                    cx.notify();
                });
            },
        );
        if !asked {
            self.unasked();
        }
        cx.notify();
    }

    /// Runs `work`, a change to the picked Project's secrets, then loads
    /// the pane again through `cx`; a failure is kept to be said instead.
    fn request<T, F>(
        &mut self,
        work: impl FnOnce(ensemblr_client::Client) -> F,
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
                        Ok(_) => state.load(cx),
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

    /// Says there is no client to ask, instead of an empty pane that saves
    /// nothing.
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

    use ensemblr_client::integrations::{
        AccountMatch, InfisicalLinkStatus, SecretRow, SecretRowReach,
    };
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
            read_failure: None,
            loads: 0,
            reads: 0,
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
                state.shown_failure().map(AsRef::as_ref),
                Some(crate::strings::integrations::secrets::NOT_CONNECTED.get())
            );
        });
    }

    /// An older read that ends last never replaces a newer one's rows.
    #[gpui::test]
    fn an_older_read_never_replaces_a_newer_answer(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let state = cx.new(|cx| RepoSecrets::new(app, None, cx));
        let rows = |covers_shared| {
            BTreeMap::from([(
                RowScope::App,
                vec![SecretRow {
                    name: "TOKEN".to_owned(),
                    length: 1,
                    updated_at: String::new(),
                    reach: SecretRowReach::OnlyHere { covers_shared },
                }],
            )])
        };
        state.update(cx, |state, _| {
            let (older, newer) = (state.next_read(), state.next_read());
            state.take_rows(newer, rows(true));
            state.take_rows(older, rows(false));
            assert_eq!(state.rows, rows(true));
            let read = state.next_read();
            state.next_read();
            state.take_rows(read, rows(false));
            assert_eq!(state.rows, rows(true), "a change was asked since");
        });
    }

    /// A background read's failure goes with the next read that works, and a
    /// superseded read's says nothing.
    #[gpui::test]
    fn a_read_failure_lasts_until_a_read_works(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let state = cx.new(|cx| RepoSecrets::new(app, None, cx));
        state.update(cx, |state, _| {
            let (older, newer) = (state.next_read(), state.next_read());
            state.read_failed(older, "away".into());
            assert_eq!(state.shown_failure(), None);
            state.read_failed(newer, "away".into());
            assert_eq!(state.shown_failure().map(AsRef::as_ref), Some("away"));
            state.failure = Some("refused".into());
            assert_eq!(state.shown_failure().map(AsRef::as_ref), Some("refused"));
            let next = state.next_read();
            state.take_rows(next, BTreeMap::new());
            state.failure = None;
            assert_eq!(state.shown_failure(), None);
        });
    }

    /// A feed change says nothing over a failure the user is reading.
    #[gpui::test]
    fn a_feed_change_leaves_a_shown_failure_alone(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let project = Some(ProjectId::from_uuid(Uuid::from_u128(9)));
        let state = cx.new(|cx| RepoSecrets::new(app.clone(), project, cx));
        state.update(cx, |state, _| state.failure = Some("refused".into()));
        app.update(cx, |app, cx| {
            app.issues.feed_revision += 1;
            cx.notify();
        });
        cx.run_until_parked();
        state.read_with(cx, |state, _| {
            assert_eq!(state.failure.as_deref(), Some("refused"));
            assert!(!state.busy);
        });
    }
}
