//! What [`AppState`] does with Projects: reading them from the daemon,
//! creating, renaming, ordering and deleting one, attaching and detaching
//! a Folder, opening its Instructions, and the tab its screen shows.

use std::future::Future;
use std::path::PathBuf;

use concierge_client::{Client, ClientError, FolderTarget, ProjectInfo, TaskInfo};
use concierge_core::{AccountChoice, FolderMode, Name, ProjectId};
use gpui::Context;

use super::AppState;
use crate::model::folder_mode::switch_failure;
use crate::model::projects::screen::ProjectTab;
use crate::model::projects::{DropPlace, drop_place};
use crate::model::selection::Selection;
use crate::state::folder_chooser::choose_folder;
use crate::words::tr;

/// A row dropped on another row of its list, and that list in order.
pub(super) struct Dropped<Id> {
    pub(super) order: Vec<Id>,
    pub(super) dragged: Id,
    pub(super) target: Id,
}

impl AppState {
    /// Reads the Projects from the daemon again, dropping a read still on
    /// its way. There is no subscription to them, so this runs on every
    /// connect, when the Main window comes back to the front, after this UI
    /// changes a Project, and when a Task names a Project the list doesn't
    /// know.
    pub(crate) fn load_projects(&mut self, cx: &mut Context<'_, Self>) {
        self.loading_projects = self.read(
            "Projects",
            |client| async move { client.list_projects().await },
            |this| this.loading_projects = None,
            |this, projects, cx| {
                if let Some(projects) = projects {
                    this.projects_loaded(projects, cx);
                }
            },
            cx,
        );
    }

    /// Whether a Task that just changed names a Project the list doesn't
    /// know and no read is already on its way, so a burst of updates starts
    /// one read, not one each.
    pub(super) fn needs_project_load(&self, task: &TaskInfo) -> bool {
        self.loading_projects.is_none()
            && task.project.is_some_and(|id| !self.projects.contains(id))
    }

    /// Takes in the Projects the daemon listed.
    pub(crate) fn projects_loaded(
        &mut self,
        projects: Vec<ProjectInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.projects.reset(projects);
        // A Project deleted elsewhere takes its screen with it.
        if let Some(Selection::Project(open)) = self.selection
            && !self.projects.contains(open)
        {
            self.open(None, cx);
        }
        cx.notify();
    }

    /// Creates a Project called `name`, with no Folders yet.
    ///
    /// `account` is where it goes, the Default Account with `None`. It is
    /// left out while the Machine has no Account to choose.
    pub(crate) fn create_project(
        &mut self,
        name: Name,
        account: Option<AccountChoice>,
        cx: &mut Context<'_, Self>,
    ) {
        let account = account.filter(|_| self.accounts.offers_choice());
        self.request(
            tr("app-couldnt-create-the-project"),
            move |client| async move {
                client
                    .create_project_in(name.as_str(), Vec::new(), Vec::new(), account)
                    .await
            },
            |this, _created, cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// Gives `project` the name the user typed. The list takes the new name
    /// as soon as the daemon answers, without waiting for another read.
    pub(crate) fn rename_project(
        &mut self,
        project: ProjectId,
        name: Name,
        cx: &mut Context<'_, Self>,
    ) {
        self.renaming_projects.insert(project);
        self.request(
            tr("app-couldnt-rename-the-project"),
            move |client| async move { client.rename_project(project, name.as_str()).await },
            |this, renamed, cx| {
                this.projects.changed(renamed);
                this.load_projects(cx);
            },
            move |this| {
                this.renaming_projects.remove(&project);
            },
            cx,
        );
    }

    /// Whether a rename of `project` is on its way to the daemon, so a
    /// screen holding the name the user typed keeps it until it is
    /// answered.
    pub(crate) fn is_renaming_project(&self, project: ProjectId) -> bool {
        self.renaming_projects.contains(&project)
    }

    /// Deletes `project`. Its Tasks leave it and show among the Tasks that
    /// stand alone, as the Task list reports them moving.
    pub(crate) fn delete_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.request(
            tr("app-couldnt-delete-the-project"),
            move |client| async move { client.delete_project(project).await },
            move |this, (), cx| {
                // A deleted Project has nothing left to fold, or to show.
                if this.layout.project_collapsed(project) {
                    this.toggle_project(project, cx);
                }
                this.project_tabs.remove(&project);
                if this.selection == Some(Selection::Project(project)) {
                    this.open(None, cx);
                }
                this.load_projects(cx);
            },
            |_| {},
            cx,
        );
    }

    /// The Project `project` was dropped on the Project `target`: it takes
    /// that place among the Projects (see [`drop_place`]).
    pub(crate) fn drop_project(
        &mut self,
        project: ProjectId,
        target: ProjectId,
        cx: &mut Context<'_, Self>,
    ) {
        let order = self.projects.iter().map(|shown| shown.id).collect();
        self.place_dropped(
            &Dropped {
                order,
                dragged: project,
                target,
            },
            tr("app-couldnt-move-the-project"),
            move |client, before| async move { client.place_project(project, before).await },
            Self::load_projects,
            cx,
        );
    }

    /// Puts the row `dropped` names where the drop puts it among its list
    /// (see [`drop_place`]): `place` asks the daemon to put it just above
    /// the row it is given, or last for `None`, and `reload` reads the list
    /// again. A drop that changes nothing asks nothing.
    pub(super) fn place_dropped<Id, F>(
        &mut self,
        dropped: &Dropped<Id>,
        failure: &'static str,
        place: impl FnOnce(Client, Option<Id>) -> F,
        reload: fn(&mut Self, &mut Context<'_, Self>),
        cx: &mut Context<'_, Self>,
    ) where
        Id: Copy + PartialEq,
        F: Future<Output = Result<(), ClientError>> + Send + 'static,
    {
        let before = match drop_place(&dropped.order, dropped.dragged, dropped.target) {
            Some(DropPlace::Above(before)) => Some(before),
            Some(DropPlace::Last) => None,
            None => return,
        };
        self.request(
            failure,
            move |client| place(client, before),
            move |this, (), cx| reload(this, cx),
            |_| {},
            cx,
        );
    }

    /// Asks for a Folder, then attaches it to `project` as `mode` says.
    pub(crate) fn attach_project_folder(
        &mut self,
        project: ProjectId,
        mode: FolderMode,
        cx: &mut Context<'_, Self>,
    ) {
        if self.client.is_none() || self.refuse_new_work(cx) {
            return;
        }
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                Ok(Some(folder)) => this.attach_chosen_folder(project, folder, mode, cx),
                Ok(None) => {}
                Err(error) => this.report(error, cx),
            });
        })
        .detach();
    }

    /// Attaches the Folder the user chose to `project`.
    fn attach_chosen_folder(
        &mut self,
        project: ProjectId,
        folder: PathBuf,
        mode: FolderMode,
        cx: &mut Context<'_, Self>,
    ) {
        // A session may have started while the chooser was open.
        if self.refuse_new_work(cx) {
            return;
        }
        self.request(
            tr("app-couldnt-attach-the-folder"),
            move |client| async move {
                client
                    .attach_project_folder_as(project, folder, mode)
                    .await
            },
            |this, _attached, cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// Makes `folder` of `project` read only or read and write for every
    /// Task in it. Not to Read and write while a Computer use session runs:
    /// that widens what the Tasks can do.
    pub(crate) fn set_project_folder_mode(
        &mut self,
        project: ProjectId,
        folder: PathBuf,
        mode: FolderMode,
        cx: &mut Context<'_, Self>,
    ) {
        if !mode.is_read_only() && self.refuse_new_work(cx) {
            return;
        }
        let target = FolderTarget::Project { id: project };
        self.request(
            switch_failure(mode),
            move |client| async move { client.set_folder_mode(target, folder, mode).await },
            |this, (), cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// Detaches the Folder at `path` from `project`, and so from every
    /// Task in it. The files stay where they are.
    pub(crate) fn detach_project_folder(
        &mut self,
        project: ProjectId,
        path: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            tr("app-couldnt-detach-the-folder"),
            move |client| async move { client.detach_project_folder(project, path).await },
            |this, _detached, cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// Asks for a directory, then says it is where `folder` of `project` is
    /// on this Machine (ADR 0076). Not while a Computer use session runs: a
    /// Folder widens what the Project's Tasks reach.
    pub(crate) fn map_project_folder(
        &mut self,
        project: ProjectId,
        folder: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        if self.client.is_none() || self.refuse_new_work(cx) {
            return;
        }
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                // A session may have started while the chooser was open.
                Ok(Some(_)) if this.refuse_new_work(cx) => {}
                Ok(Some(path)) => this.send_project_mapping(project, folder, Some(path), cx),
                Ok(None) => {}
                Err(error) => this.report(error, cx),
            });
        })
        .detach();
    }

    /// Forgets where `folder` of `project` is on this Machine.
    pub(crate) fn forget_project_mapping(
        &mut self,
        project: ProjectId,
        folder: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        self.send_project_mapping(project, folder, None, cx);
    }

    /// Sends the mapping, then reads the Projects again: the daemon's
    /// answer to them carries the Folders' places.
    fn send_project_mapping(
        &mut self,
        project: ProjectId,
        folder: PathBuf,
        path: Option<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        let failure = if path.is_some() {
            tr("app-couldnt-map-the-folder")
        } else {
            tr("app-couldnt-forget-where-the-folder-is")
        };
        let target = FolderTarget::Project { id: project };
        self.request(
            failure,
            move |client| async move { client.map_folder(target, folder, path).await },
            |this, (), cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// The tab `project`'s screen shows when it opens: the one it last
    /// showed in this run, else its Tasks.
    pub(crate) fn project_tab(&self, project: ProjectId) -> ProjectTab {
        self.project_tabs.get(&project).copied().unwrap_or_default()
    }

    /// Keeps `tab` as the one `project`'s screen opens on next.
    pub(crate) fn show_project_tab(&mut self, project: ProjectId, tab: ProjectTab) {
        self.project_tabs.insert(project, tab);
    }

    /// Opens `project`'s Instructions in the user's editor. The daemon
    /// creates the file the first time.
    pub(crate) fn open_instructions(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.request(
            tr("app-couldnt-open-the-instructions"),
            move |client| async move { client.open_instructions(project).await },
            |_, path, cx| cx.open_with_system(&path),
            |_| {},
            cx,
        );
    }
}
