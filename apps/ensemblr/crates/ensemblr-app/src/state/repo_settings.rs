//! A Project's settings in the app (phase 15, Builder A): read with
//! `ReadRepoSettings` when a Repository pane opens, written through
//! `SetPersonalSetting`, `WriteScripts` and the merge's preview, publish
//! and restore, and read again after every write; with the Project's
//! branches, for Branch from's picker. It decides nothing: the
//! daemon layers the values and refuses what it won't do.

use std::future::Future;
use std::path::PathBuf;

use ensemblr_client::integrations::IntegrationsFailure;
use ensemblr_client::settings::{MergePreview, MergeToken, RepoSettingsView};
use ensemblr_client::{BranchInfo, Client, ClientError, Failure};
use ensemblr_core::integrations::{IssueLink, LinkTracker};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::settings::Scripts;
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{Context, Entity};

use crate::state::app::AppState;
use crate::strings::failures;

/// Where the settings file merge stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Merge {
    /// Nothing asked yet.
    #[default]
    Idle,
    /// A preview of publishing onto `workspace`.
    Previewed {
        /// The Workspace it would publish onto.
        workspace: WorkspaceId,
        /// What publishing would do.
        preview: MergePreview,
    },
    /// Published onto `workspace`; its old file is at `snapshot`.
    Published {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The copy of its file from before.
        snapshot: PathBuf,
    },
    /// The checkout's file was restored; its edited copy is at `snapshot`.
    Restored {
        /// The copy of the checkout's file from before.
        snapshot: PathBuf,
    },
}

/// What every Repository pane shows in a snapshot or a view test, which
/// run no daemon: the settings read, and where the merge stands.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone)]
pub(crate) struct Fixture {
    /// The settings.
    pub(crate) view: RepoSettingsView,
    /// The merge.
    pub(crate) merge: Merge,
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// One Project's settings, while a Repository pane shows them.
#[derive(Debug)]
pub(crate) struct RepoSettings {
    app: Entity<AppState>,
    project: Option<ProjectId>,
    /// The live Workspace whose file is read; `None` for the checkout's.
    workspace: Option<WorkspaceId>,
    view: Option<Box<RepoSettingsView>>,
    /// Requests on their way.
    pending: u32,
    /// The last read's number, so an older answer is dropped.
    reads: u64,
    /// What the last request was refused for, in words.
    failure: Option<String>,
    /// Whether that was a read, which the next one that works out clears; a
    /// refused write stays said until the next write.
    read_failed: bool,
    merge: Merge,
    /// The Project's branches, for Branch from's picker; empty until the
    /// daemon answers, or when it couldn't.
    branches: Vec<BranchInfo>,
}

impl RepoSettings {
    /// `project`'s settings, read from its checkout at once; in snapshots
    /// and view tests, the [`Fixture`] instead.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            let mut shown = Self::shown(app, project, Some(fixture.view.clone()));
            shown.merge = fixture.merge.clone();
            return shown;
        }
        let mut settings = Self::shown(app, project, None);
        settings.load(cx);
        settings.load_branches(cx);
        settings
    }

    /// Settings showing `view`, asking nothing yet.
    fn shown(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        view: Option<RepoSettingsView>,
    ) -> Self {
        Self {
            app,
            project,
            workspace: view.as_ref().and_then(|view| view.workspace),
            view: view.map(Box::new),
            pending: 0,
            reads: 0,
            failure: None,
            read_failed: false,
            merge: Merge::Idle,
            branches: Vec::new(),
        }
    }

    /// The client of the Environment that holds the Project's clone, the
    /// one Settings edits; the own before a Project is picked.
    fn client(&self, app: &AppState) -> Option<Client> {
        match self.project {
            Some(project) => app.client_of_project(project),
            None => app.client(),
        }
        .cloned()
    }

    /// The Project.
    pub(crate) const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// The settings as last read.
    pub(crate) fn view(&self) -> Option<&RepoSettingsView> {
        self.view.as_deref()
    }

    /// The Workspace whose file is read.
    pub(crate) const fn workspace(&self) -> Option<WorkspaceId> {
        self.workspace
    }

    /// A request is on its way.
    pub(crate) const fn pending(&self) -> bool {
        self.pending > 0
    }

    /// Why the last request was refused.
    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Where the merge stands.
    pub(crate) const fn merge(&self) -> &Merge {
        &self.merge
    }

    /// The app, for the panes' Workspace pickers.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// Reads the settings again, from the same file.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.reads += 1;
        let (read, workspace) = (self.reads, self.workspace);
        self.run(
            move |client| async move { client.read_repo_settings(project, workspace).await },
            move |this, view| {
                if this.reads == read {
                    this.view = Some(view);
                }
            },
            false,
            cx,
        );
    }

    /// The Project's branches, as last listed.
    pub(crate) fn branches(&self) -> &[BranchInfo] {
        &self.branches
    }

    /// Lists the Project's branches for Branch from's picker. A failure
    /// leaves the picker with the default and the user's own value, and is
    /// logged: the settings themselves still read.
    fn load_branches(&self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (self.client(app), app.io().cloned()) else {
            return;
        };
        let listed = io.run(async move { client.list_branches(project).await });
        cx.spawn(async move |this, cx| {
            match listed.await.unwrap_or(Err(ClientError::Disconnected)) {
                Ok(branches) => {
                    let _gone = this.update(cx, |this, cx| {
                        this.branches = branches;
                        cx.notify();
                    });
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't list the Project's branches for Branch from");
                }
            }
        })
        .detach();
    }

    /// Reads `workspace`'s file instead, or the checkout's with `None`.
    pub(crate) fn read_from(&mut self, workspace: Option<WorkspaceId>, cx: &mut Context<'_, Self>) {
        if self.workspace != workspace {
            self.workspace = workspace;
            self.failure = None;
            self.load(cx);
        }
    }

    /// Keeps `setting` as the user's own for the Project, then reads again.
    pub(crate) fn set_personal(&mut self, setting: PersonalSetting, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.run(
            move |client| async move { client.set_personal_setting(project, setting).await },
            |_, ()| {},
            true,
            cx,
        );
    }

    /// Makes `links` what the Project takes issues of `tracker` from, or with
    /// `None` goes back to its settings file, then reads again. `links` has to
    /// be made from the settings as last read: when the daemon has others by
    /// now it writes nothing, and the pane says so over what it reads.
    pub(crate) fn set_issue_links(
        &mut self,
        tracker: LinkTracker,
        links: Option<Vec<IssueLink>>,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(project), Some(seen)) = (
            self.project,
            self.view().map(|view| view.issue_links.seen(tracker)),
        ) else {
            return;
        };
        self.run(
            move |client| async move {
                match client.set_issue_links(project, tracker, seen, links).await {
                    Err(ClientError::Daemon(
                        refused @ Failure::Integrations(IntegrationsFailure::IssueLinksChanged),
                    )) => Ok(Some(refused)),
                    answer => answer.map(|()| None),
                }
            },
            |this, refused| {
                if let Some(refused) = refused {
                    this.failure = Some(failures::refused(&refused));
                }
            },
            true,
            cx,
        );
    }

    /// Writes `scripts`, an edit of `base`, onto the Workspace read from,
    /// then reads again. The daemon replaces the whole `[scripts]`: when the
    /// file's no longer `base` (an agent added a script meanwhile), nothing
    /// is written, the read shows the file's and the pane says so.
    pub(crate) fn write_scripts(
        &mut self,
        base: Scripts,
        scripts: Scripts,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(project), Some(workspace)) = (self.project, self.workspace) else {
            return;
        };
        self.run(
            move |client| async move {
                let now = client.read_repo_settings(project, Some(workspace)).await?;
                let unchanged = now.scripts == base;
                if unchanged {
                    client.write_scripts(workspace, scripts).await?;
                }
                Ok(unchanged)
            },
            |this, written| {
                if !written {
                    this.failure = Some(
                        crate::strings::repo_settings::SCRIPTS_CHANGED
                            .get()
                            .to_owned(),
                    );
                }
            },
            true,
            cx,
        );
    }

    /// Previews publishing the checkout's stranded edits onto `workspace`.
    pub(crate) fn preview(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.run(
            move |client| async move { client.preview_settings_merge(project, workspace).await },
            move |this, preview| this.merge = Merge::Previewed { workspace, preview },
            true,
            cx,
        );
    }

    /// Publishes the merge last previewed, when it was clean.
    pub(crate) fn publish(&mut self, cx: &mut Context<'_, Self>) {
        let Merge::Previewed {
            workspace,
            preview: MergePreview::Clean { token, .. },
        } = &self.merge
        else {
            return;
        };
        let (workspace, token): (WorkspaceId, MergeToken) = (*workspace, token.clone());
        self.run(
            move |client| async move { client.publish_settings_merge(token).await },
            move |this, snapshot| {
                this.merge = Merge::Published {
                    workspace,
                    snapshot,
                };
            },
            true,
            cx,
        );
    }

    /// Restores the checkout's file to its last commit.
    pub(crate) fn restore(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.run(
            move |client| async move { client.restore_root_settings(project).await },
            |this, snapshot| this.merge = Merge::Restored { snapshot },
            true,
            cx,
        );
    }

    /// Runs `work` on the client on the I/O runtime; on its answer, `done`,
    /// then, with `write`, a fresh read. A refusal is kept, in words, for
    /// the pane to say. Nothing runs while disconnected, and the pane says so.
    fn run<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T) + 'static,
        write: bool,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (self.client(app), app.io().cloned()) else {
            let gone = crate::strings::repo_settings::NOT_CONNECTED.get();
            self.failed(gone.to_owned(), write);
            cx.notify();
            return;
        };
        let running = io.run(work(client));
        self.pending += 1;
        if write || self.read_failed {
            self.failure = None;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.pending = this.pending.saturating_sub(1);
                match outcome {
                    Ok(answer) => {
                        this.read_failed = false;
                        done(this, answer);
                        if write {
                            this.load(cx);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the daemon refused a repository settings request");
                        this.failed(failures::of(&error), write);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Keeps `why` a request, a `write` or a read, came to nothing.
    fn failed(&mut self, why: String, write: bool) {
        self.failure = Some(why);
        self.read_failed = !write;
    }
}

#[cfg(test)]
mod tests;
