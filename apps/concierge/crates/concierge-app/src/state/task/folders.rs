//! Where the Task's Folders are on this Machine, on [`TaskModel`]: which
//! ones have no path here, and mapping or forgetting one (ADR 0076).

use std::path::PathBuf;

use concierge_client::FolderTarget;
use gpui::{App, Context};

use super::TaskModel;
use crate::model::folders::{Unmapped, unmapped};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::folder_chooser::choose_folder;
use crate::words::tr;

impl TaskModel {
    /// The Folders the Task reaches that have no path on this Machine: its
    /// Project's first, then its own.
    pub(crate) fn unmapped_folders(&self, cx: &App) -> Vec<Unmapped> {
        let Some(info) = &self.info else {
            return Vec::new();
        };
        let project = info
            .project
            .and_then(|id| self.app.read(cx).projects().get(id));
        let mut sources = Vec::new();
        if let Some(project) = project {
            sources.push((
                FolderTarget::Project { id: project.id },
                project.places.as_slice(),
            ));
        }
        sources.push((FolderTarget::Task { id: info.id }, info.places.as_slice()));
        unmapped(&sources)
    }

    /// What the daemon said when it last refused a message for Folders this
    /// Machine hasn't mapped, while that stands.
    pub(crate) fn unmapped_refusal(&self) -> Option<&str> {
        self.unmapped_refusal.as_deref()
    }

    /// Asks for a directory, then says it is where `folder` of `target` is
    /// on this Machine. Not while a Computer use session runs: a Folder
    /// widens what the Task reaches.
    pub(crate) fn map_folder(
        &mut self,
        target: FolderTarget,
        folder: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        if self.refuse_held_back(self.held_back(cx), cx) {
            return;
        }
        if self.app.read(cx).client().is_none() {
            self.error = Some(NOT_CONNECTED.to_string());
            cx.notify();
            return;
        }
        self.error = None;
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                // A session may have started while the chooser was open.
                Ok(Some(_)) if this.refuse_held_back(this.held_back(cx), cx) => {}
                Ok(Some(path)) => this.send_mapping(target, folder, Some(path), cx),
                Ok(None) => {}
                Err(error) => {
                    this.error = Some(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Forgets where `folder` of `target` is on this Machine.
    pub(crate) fn forget_mapping(
        &mut self,
        target: FolderTarget,
        folder: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        self.send_mapping(target, folder, None, cx);
    }

    /// Sends the mapping. The daemon reports the Task again with its new
    /// places; a Project's places come with the Projects, which are read
    /// again.
    fn send_mapping(
        &mut self,
        target: FolderTarget,
        folder: PathBuf,
        path: Option<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        let failure = if path.is_some() {
            tr("app-couldnt-map-the-folder")
        } else {
            tr("app-couldnt-forget-where-the-folder-is")
        };
        self.request_failing_with(
            cx,
            failure,
            move |client| async move { client.map_folder(target, folder, path).await },
            move |this, accepted, cx| {
                if !accepted {
                    return;
                }
                this.unmapped_refusal = None;
                // The daemon translates the Outputs' paths with the mapping.
                this.refresh_files(true, cx);
                if matches!(target, FolderTarget::Project { .. }) {
                    this.app.update(cx, AppState::load_projects);
                }
            },
        );
    }
}
