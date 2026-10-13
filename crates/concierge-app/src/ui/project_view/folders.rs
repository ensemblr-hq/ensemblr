//! The Folders tab: the Folders every Task in the Project gets, each with
//! its path and Detach, and Attach Folder under them. Detaching asks first:
//! it says how many Tasks lose the Folder, that a Task on a turn keeps it
//! until its next message, and that nothing on disk changes.

use std::path::{Path, PathBuf};

use gpui::{AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::{Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::ProjectView;
use crate::model::grants::HELD_BACK;
use crate::model::projects::screen::{detaching, project_tasks};
use crate::ui::main_window::confirm::{Question, confirm};
use crate::ui::parts::muted;
use crate::ui::settings::parts::{group, row, section};

impl ProjectView {
    pub(super) fn folders_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let folders = self
            .info(cx)
            .map(|info| info.folders.clone())
            .unwrap_or_default();
        let list = if folders.is_empty() {
            muted(
                "No Folders yet. Attach one to let every Task in this Project read and write \
                 the files in it.",
                cx,
            )
            .into_any_element()
        } else {
            group(
                folders
                    .iter()
                    .enumerate()
                    .map(|(index, folder)| self.folder_row(index, folder, cx))
                    .collect(),
                cx,
            )
            .into_any_element()
        };
        let body = v_flex()
            .gap_3()
            .child(list)
            .child(h_flex().child(self.attach_button(cx)));
        section(
            "Folders",
            Some("Every Task in this Project gets these Folders, on top of any of its own."),
            body,
            cx,
        )
        .into_any_element()
    }

    /// One Folder: its name, its path under it, and Detach.
    fn folder_row(&self, index: usize, folder: &Path, cx: &Context<'_, Self>) -> AnyElement {
        let name = folder.file_name().map_or_else(
            || folder.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let path = SharedString::from(folder.display().to_string());
        let view = cx.entity().downgrade();
        let detached = folder.to_path_buf();
        let detach = Button::new(("detach-project-folder", index))
            .small()
            .ghost()
            .label("Detach")
            .tooltip("Takes this Folder away from the Project's Tasks")
            .disabled(self.app.read(cx).client().is_none())
            .on_click(move |_, window, cx| {
                let detached = detached.clone();
                // The view is gone only when its window closed.
                let _gone = view.update(cx, |this, cx| this.ask_to_detach(detached, window, cx));
            });
        row(name, Some(path), detach.into_any_element(), None, cx)
    }

    /// Asks before detaching `folder` from the Project, then detaches it.
    fn ask_to_detach(&self, folder: PathBuf, window: &mut gpui::Window, cx: &mut App) {
        let Some(info) = self.info(cx) else {
            return;
        };
        let project = info.id;
        let tasks = project_tasks(self.app.read(cx).tasks(), project, true);
        let words = detaching(&info.name, &folder, &tasks);
        let app = self.app.clone();
        confirm(
            Question {
                title: words.title.into(),
                description: words.description.into(),
                ok: "Detach",
                variant: ButtonVariant::Primary,
            },
            move |cx| {
                let folder = folder.clone();
                app.update(cx, |app, cx| app.detach_project_folder(project, folder, cx));
            },
            window,
            cx,
        );
    }

    /// Attach Folder: asks for a Folder, then gives it to every Task in
    /// the Project.
    fn attach_button(&self, cx: &Context<'_, Self>) -> Button {
        let app = self.app.read(cx);
        let held_back = app.new_work_held_back();
        let connected = app.client().is_some();
        let project = self.project(cx);
        let attach = self.app.clone();
        Button::new("attach-project-folder")
            .small()
            .outline()
            .icon(IconName::FolderOpen)
            .label("Attach Folder")
            .tooltip(if held_back {
                HELD_BACK
            } else {
                "Gives a Folder to every Task in this Project"
            })
            .disabled(!connected || held_back)
            .on_click(move |_, _, cx| {
                attach.update(cx, |app, cx| app.attach_project_folder(project, cx));
            })
    }
}
