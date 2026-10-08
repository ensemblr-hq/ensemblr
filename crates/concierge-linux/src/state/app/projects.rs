//! What [`AppState`] does with Projects: reading them from the daemon,
//! creating one, attaching a Folder and opening its Instructions.

use std::path::PathBuf;

use concierge_client::{ProjectInfo, TaskInfo};
use concierge_core::{Name, ProjectId};
use gpui::Context;

use super::AppState;
use crate::state::folder_chooser::choose_folder;

impl AppState {
    /// Reads the Projects from the daemon again, dropping a read still on
    /// its way. There is no subscription to them, so this runs on every
    /// connect, when the Main window comes back to the front, after this UI
    /// changes a Project, and when a Task names a Project the list doesn't
    /// know.
    pub(crate) fn load_projects(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let loaded = self.io.run(async move { client.list_projects().await });
        self.loading_projects = Some(cx.spawn(async move |this, cx| {
            let loaded = loaded.await;
            let _gone = this.update(cx, |this, cx| {
                this.loading_projects = None;
                match loaded {
                    Some(Ok(projects)) => this.projects_loaded(projects, cx),
                    // Nothing the user asked for failed, so no notice; the
                    // next load tries again.
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't read the Projects");
                    }
                    None => {}
                }
            });
        }));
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
        cx.notify();
    }

    /// Creates a Project called `name`, with no Folders yet.
    pub(crate) fn create_project(&mut self, name: Name, cx: &mut Context<'_, Self>) {
        self.request(
            "Couldn't create the Project",
            move |client| async move { client.create_project(name.as_str(), Vec::new()).await },
            |this, _created, cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// Asks for a Folder, then attaches it to `project`.
    pub(crate) fn attach_project_folder(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        if self.client.is_none() {
            return;
        }
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                Ok(Some(folder)) => this.attach_chosen_folder(project, folder, cx),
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
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            "Couldn't attach the Folder",
            move |client| async move { client.attach_project_folder(project, folder).await },
            |this, _attached, cx| this.load_projects(cx),
            |_| {},
            cx,
        );
    }

    /// Opens `project`'s Instructions in the user's editor. The daemon
    /// creates the file the first time.
    pub(crate) fn open_instructions(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.request(
            "Couldn't open the Instructions",
            move |client| async move { client.open_instructions(project).await },
            |_, path, cx| cx.open_with_system(&path),
            |_| {},
            cx,
        );
    }
}
