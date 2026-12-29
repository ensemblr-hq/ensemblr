//! A Project's settings in the app (phase 15, Builder A): read with
//! `ReadRepoSettings` when a Repository pane opens, written through
//! `SetPersonalSetting`, `WriteScripts` and the merge's preview, publish
//! and restore, and read again after every write; with the Project's
//! branches, for Branch from's picker. It decides nothing: the
//! daemon layers the values and refuses what it won't do.

use std::future::Future;
use std::path::PathBuf;

use ensemblr_client::settings::{MergePreview, MergeToken, RepoFile, RepoSettingsView};
use ensemblr_client::{BranchInfo, Client, ClientError, Failure};
use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::settings::Scripts;
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, AppContext as _, Context, Entity, SharedString, Task};

use crate::model::automations::draft::Change;
use crate::state::app::AppState;
use crate::strings::failures;
use crate::strings::pickup::FILE_CHANGED;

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

/// Which Workspace a change is written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveIn {
    Workspace(WorkspaceId),
    /// A Workspace made for it first.
    New,
}

/// Why nothing was saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SaveFailed {
    pub(crate) why: SharedString,
    /// The Workspace made before the write was refused.
    pub(crate) made: Option<WorkspaceId>,
    /// The file holds another block than the change was made on.
    pub(crate) changed: bool,
    /// That other block; `None` when the file declares none.
    pub(crate) held: Option<Automation>,
}

impl SaveFailed {
    /// A refusal for `why`, which `made` a Workspace.
    fn new(why: impl Into<SharedString>, made: Option<WorkspaceId>) -> Self {
        Self {
            why: why.into(),
            made,
            changed: false,
            held: None,
        }
    }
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
    /// What the file held when the user made an edit that wasn't written,
    /// because the file had changed since.
    stale: Option<Scripts>,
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
            stale: None,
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

    /// The `[scripts]` the last edit was made on, when it wasn't written
    /// because the file had changed since; `None` the next time it is asked.
    pub(crate) const fn take_stale(&mut self) -> Option<Scripts> {
        self.stale.take()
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

    /// Writes `scripts`, an edit of `base`, onto the Workspace read from,
    /// then reads again. The daemon replaces the whole `[scripts]`: when the
    /// file's no longer `base` (an agent added a script meanwhile), nothing
    /// is written, the read shows the file's, the pane says so and
    /// [`Self::take_stale`] has `base`.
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
                if now.scripts != base {
                    return Ok(Some(base));
                }
                client.write_scripts(workspace, scripts).await?;
                Ok(None)
            },
            |this, stale| {
                if stale.is_some() {
                    this.stale = stale;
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

    /// Applies `change` to the automations of one Workspace's `settings.toml`
    /// and writes the file, creating the Workspace first for [`SaveIn::New`].
    /// The file is read just before, so the change is made against what is
    /// there now. The pane then reads that Workspace. The write goes through
    /// when the pane is gone by then.
    ///
    /// # Arguments
    ///
    /// * `into` - The Workspace written to.
    /// * `change` - The block added, replaced or removed.
    /// * `window` - Where a refusal to make a Workspace is told.
    ///
    /// # Returns
    ///
    /// The Workspace written.
    ///
    /// # Errors
    ///
    /// What the daemon refused, with the Workspace when one was made for this
    /// call, so a retry can write into it instead of making a second.
    pub(crate) fn save_automation(
        &mut self,
        into: SaveIn,
        change: Change,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<WorkspaceId, SaveFailed>> {
        let disconnected = || {
            Task::ready(Err(SaveFailed::new(
                crate::strings::repo_settings::NOT_CONNECTED.get(),
                None,
            )))
        };
        let Some(project) = self.project else {
            return disconnected();
        };
        let made = match into {
            SaveIn::Workspace(workspace) => Task::ready(Ok(Some(workspace))),
            SaveIn::New => self
                .app
                .update(cx, |app, cx| app.create_workspace_here(project, window, cx)),
        };
        let created = matches!(into, SaveIn::New);
        self.pending += 1;
        self.failure = None;
        cx.notify();
        let this = cx.entity();
        cx.spawn(async move |_, cx| {
            let outcome = match made.await {
                Ok(Some(workspace)) => {
                    let written = this.update(cx, |this, cx| this.apply_to(workspace, change, cx));
                    written
                        .await
                        .map(|()| workspace)
                        .map_err(|failed| SaveFailed {
                            made: created.then_some(workspace),
                            ..failed
                        })
                }
                Ok(None) => Err(SaveFailed::new(
                    crate::strings::automations_page::BUSY.get(),
                    None,
                )),
                Err(why) => Err(SaveFailed::new(why, None)),
            };
            this.update(cx, |this, cx| {
                this.pending = this.pending.saturating_sub(1);
                let kept = match &outcome {
                    Ok(workspace) => Some(*workspace),
                    Err(failed) => failed.made,
                };
                if let Some(workspace) = kept {
                    this.workspace = Some(workspace);
                }
                this.load(cx);
                cx.notify();
            });
            outcome
        })
    }

    /// Reads `workspace`'s file, applies `change` to it and writes the result.
    fn apply_to(
        &self,
        workspace: WorkspaceId,
        change: Change,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<(), SaveFailed>> {
        let app = self.app.read(cx);
        let (Some(project), Some(client), Some(io)) =
            (self.project, self.client(app), app.io().cloned())
        else {
            let failure = crate::strings::repo_settings::NOT_CONNECTED.get();
            return Task::ready(Err(SaveFailed::new(failure, None)));
        };
        let running = io.run(async move {
            let view = client.read_repo_settings(project, Some(workspace)).await?;
            if let RepoFile::Unparseable { line, column } = view.file {
                let why = crate::strings::repo_settings::unparseable(line, column);
                return Ok(Some(SaveFailed::new(why, None)));
            }
            let Some(next) = change.applied(&view.automations) else {
                return Ok(Some(SaveFailed {
                    changed: true,
                    held: view.automations.get(&change.name).cloned(),
                    ..SaveFailed::new(FILE_CHANGED.get(), None)
                }));
            };
            client
                .write_automations(workspace, view.automations, next)
                .await?;
            Ok(None)
        });
        cx.background_spawn(async move {
            match running.await.unwrap_or(Err(ClientError::Disconnected)) {
                Ok(None) => Ok(()),
                Ok(Some(refused)) => Err(refused),
                Err(error) => {
                    tracing::warn!(%error, "the daemon refused a pickup settings write");
                    Err(match error {
                        ClientError::Daemon(Failure::SettingsChanged) => {
                            SaveFailed::new(FILE_CHANGED.get(), None)
                        }
                        ClientError::Daemon(Failure::InvalidRequest { field })
                            if field == "next" =>
                        {
                            SaveFailed::new(crate::strings::pickup::FILE_UNWRITABLE.get(), None)
                        }
                        error => SaveFailed::new(failures::of(&error), None),
                    })
                }
            }
        })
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

    /// Runs `work` on the client on the I/O runtime; on its answer, with
    /// `reread`, starts a fresh read, then calls `done`: the read comes first
    /// because starting one clears the failure and `done` may set one. A
    /// refusal is kept, in words, for the pane to say. Nothing runs while
    /// disconnected, and the pane says so.
    ///
    /// # Arguments
    ///
    /// * `work` - Builds the request from the client.
    /// * `done` - Folds the answer into the entity.
    /// * `reread` - Whether an answer is followed by a fresh read.
    /// * `cx` - The entity's context.
    fn run<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T) + 'static,
        reread: bool,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (self.client(app), app.io().cloned()) else {
            self.failure = Some(
                crate::strings::repo_settings::NOT_CONNECTED
                    .get()
                    .to_owned(),
            );
            cx.notify();
            return;
        };
        let running = io.run(work(client));
        self.pending += 1;
        self.failure = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.pending = this.pending.saturating_sub(1);
                match outcome {
                    Ok(answer) => {
                        if reread {
                            this.load(cx);
                        }
                        done(this, answer);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the daemon refused a repository settings request");
                        this.failure = Some(failures::of(&error));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
