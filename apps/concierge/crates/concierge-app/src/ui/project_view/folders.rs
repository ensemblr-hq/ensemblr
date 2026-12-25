//! The Folders tab: the Folders every Task in the Project gets, each with
//! its path on this Machine, or that it isn't here and Map…, whether Claude
//! reads and writes it or only reads it (ADR 0093), and Detach, and Attach
//! Folder under them (ADR 0076). Detaching asks first:
//! it says how many Tasks lose the Folder, that a Task on a turn keeps it
//! until its next message, and that nothing on disk changes.

use ensemblr_ui::tooltip::Tipped as _;
use std::path::{Path, PathBuf};

use concierge_client::FolderPlace;
use concierge_core::FolderMode;
use ensemblr_ui::parts::Dense as _;
use gpui::{
    Anchor, AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::{Disableable as _, IconName, h_flex, v_flex};

use super::ProjectView;
use crate::model::folder_mode::{FolderModes, mode_in};
use crate::model::folders::{Mapping, can_forget, mapping, missing_note, place_of};
use crate::model::grants::HELD_BACK;
use crate::model::projects::screen::{detaching, project_tasks};
use crate::ui::folder_mode::attach_menu_button;
use crate::ui::main_window::confirm::{Question, confirm};
use crate::ui::parts::muted;
use crate::ui::settings::choices::{Pick, PickRow, wide_pick_button};
use crate::ui::settings::parts::{group, row, section};
use crate::words::tr;

impl ProjectView {
    pub(super) fn folders_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let (folders, places, read_only) = self
            .info(cx)
            .map(|info| {
                (
                    info.folders.clone(),
                    info.places.clone(),
                    info.read_only.clone(),
                )
            })
            .unwrap_or_default();
        let list = if folders.is_empty() {
            muted(tr("projects-folders-empty"), cx).into_any_element()
        } else {
            group(
                folders
                    .iter()
                    .enumerate()
                    .map(|(index, folder)| {
                        let mode = mode_in(&read_only, folder);
                        self.folder_row(index, folder, place_of(&places, folder), mode, cx)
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
            tr("projects-folders-heading"),
            Some(tr("projects-folders-line")),
            body,
            cx,
        )
        .into_any_element()
    }

    /// One Folder: its name, where it is on this Machine under it, or that
    /// it isn't here, its `mode` and the buttons that map, forget and detach
    /// it.
    fn folder_row(
        &self,
        index: usize,
        folder: &Path,
        place: Option<&FolderPlace>,
        mode: FolderMode,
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
        let connected = self.app.read(cx).connected();
        let project = self.project(cx);
        let mut buttons = h_flex()
            .gap_1()
            .child(self.mode_picker(index, folder, mode, connected, cx));
        if place.is_some_and(|place| place.here.is_none()) {
            let (app, folder) = (self.app.clone(), folder.to_path_buf());
            buttons = buttons.child(
                Button::new(("map-project-folder", index))
                    .dense()
                    .outline()
                    .label(tr("projects-folder-map"))
                    .tip(tr("projects-folder-map-tip"))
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
                    .dense()
                    .ghost()
                    .label(tr("projects-folder-forget"))
                    .tip(tr("projects-folder-forget-tip"))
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
            .dense()
            .ghost()
            .label(tr("projects-folder-detach"))
            .tip(tr("projects-folder-detach-project-tip"))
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

    /// The button showing whether every Task in the Project reads and
    /// writes `folder` or only reads it, dropping down the two. A Task can
    /// still make a read-and-write Folder read only for itself.
    fn mode_picker(
        &self,
        index: usize,
        folder: &Path,
        mode: FolderMode,
        connected: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let held_back = self.app.read(cx).new_work_held_back();
        let project = self.project(cx);
        let (app, folder) = (self.app.clone(), folder.to_path_buf());
        let modes = FolderModes {
            own: mode,
            project: FolderMode::ReadAndWrite,
        };
        wide_pick_button(
            Button::new(("project-folder-mode", index))
                .dense()
                .outline(),
            mode.label(),
            Anchor::TopLeft,
            !connected,
            modes.choices(held_back),
            |_, choice, _| PickRow {
                pick: Pick {
                    label: choice.label().into(),
                    detail: choice.detail.into(),
                    checked: choice.checked,
                },
                lead: None,
                disabled: !choice.enabled,
                separate: false,
            },
            move |choice, _, cx| {
                let (folder, mode) = (folder.clone(), choice.mode);
                app.update(cx, |app, cx| {
                    app.set_project_folder_mode(project, folder, mode, cx);
                });
            },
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
                ok: tr("projects-folder-detach").into(),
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

    /// Attach Folder: drops down the two modes, then asks for a Folder and
    /// gives it to every Task in the Project.
    fn attach_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let held_back = app.new_work_held_back();
        let connected = app.connected();
        let project = self.project(cx);
        let attach = self.app.clone();
        let button = Button::new("attach-project-folder")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(tr("main-window-project-attach-folder"))
            .tip(if held_back {
                HELD_BACK.get()
            } else {
                tr("projects-folder-attach-project-tip")
            });
        attach_menu_button(
            button,
            !connected || held_back,
            Anchor::TopLeft,
            move |mode, _, cx| {
                attach.update(cx, |app, cx| app.attach_project_folder(project, mode, cx));
            },
        )
    }
}
