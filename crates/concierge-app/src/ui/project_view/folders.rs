//! The Folders tab: the Folders every Task in the Project gets, each with
//! its path on this Machine, or that it isn't here and Map…, and Detach, and
//! Attach Folder under them (ADR 0076). Detaching asks first:
//! it says how many Tasks lose the Folder, that a Task on a turn keeps it
//! until its next message, and that nothing on disk changes.

use std::path::{Path, PathBuf};

use concierge_client::FolderPlace;
use gpui::{AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::{Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::ProjectView;
use crate::model::folders::{Mapping, can_forget, mapping, missing_note, place_of};
use crate::model::grants::HELD_BACK;
use crate::model::projects::screen::{detaching, project_tasks};
use crate::ui::main_window::confirm::{Question, confirm};
use crate::ui::parts::muted;
use crate::ui::settings::parts::{group, row, section};

impl ProjectView {
    pub(super) fn folders_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let (folders, places) = self
            .info(cx)
            .map(|info| (info.folders.clone(), info.places.clone()))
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
                    .map(|(index, folder)| {
                        self.folder_row(index, folder, place_of(&places, folder), cx)
                    })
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

    /// One Folder: its name, where it is on this Machine under it, or that
    /// it isn't here, and the buttons that map, forget and detach it.
    fn folder_row(
        &self,
        index: usize,
        folder: &Path,
        place: Option<&FolderPlace>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let name = folder.file_name().map_or_else(
            || folder.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let description = match place.map(mapping) {
            Some(Mapping::Here(here)) => here.display().to_string(),
            Some(Mapping::Missing { attached_on }) => missing_note(attached_on),
            None => folder.display().to_string(),
        };
        let connected = self.app.read(cx).client().is_some();
        let project = self.project(cx);
        let mut buttons = h_flex().gap_1();
        if place.is_some_and(|place| place.here.is_none()) {
            let (app, folder) = (self.app.clone(), folder.to_path_buf());
            buttons = buttons.child(
                Button::new(("map-project-folder", index))
                    .small()
                    .outline()
                    .label("Map…")
                    .tooltip("Choose where this Folder is on this Machine")
                    .disabled(!connected)
                    .on_click(move |_, _, cx| {
                        let folder = folder.clone();
                        app.update(cx, |app, cx| app.map_project_folder(project, folder, cx));
                    }),
            );
        }
        if place.is_some_and(can_forget) {
            let (app, folder) = (self.app.clone(), folder.to_path_buf());
            buttons = buttons.child(
                Button::new(("forget-project-folder", index))
                    .small()
                    .ghost()
                    .label("Forget mapping")
                    .tooltip("This Machine stops using the path you chose for it")
                    .disabled(!connected)
                    .on_click(move |_, _, cx| {
                        let folder = folder.clone();
                        app.update(cx, |app, cx| {
                            app.forget_project_mapping(project, folder, cx);
                        });
                    }),
            );
        }
        let view = cx.entity().downgrade();
        let detached = folder.to_path_buf();
        let detach = Button::new(("detach-project-folder", index))
            .small()
            .ghost()
            .label("Detach")
            .tooltip("Takes this Folder away from the Project's Tasks")
            .disabled(!connected)
            .on_click(move |_, window, cx| {
                let detached = detached.clone();
                // The view is gone only when its window closed.
                let _gone = view.update(cx, |this, cx| this.ask_to_detach(detached, window, cx));
            });
        row(
            name,
            Some(SharedString::from(description)),
            buttons.child(detach).into_any_element(),
            None,
            cx,
        )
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
