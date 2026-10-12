//! The Task view's Folders: a chip for each Folder the Task can reach, the
//! button that attaches another, and the button that opens the Task's
//! Scratch in the file manager, with a menu of every place the Task reaches
//! beside it.

use std::path::{Path, PathBuf};

use concierge_client::{ProjectInfo, TaskInfo};
use concierge_core::TaskId;
use gpui::assets::IconName as Lucide;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use crate::model::file_menu::{TaskPlace, task_places};
use crate::model::grants::HELD_BACK;
use crate::state::app::AppState;
use crate::state::task::TaskModel;
use crate::ui::parts::{brand, file_name};

/// A chip's height.
const CHIP_HEIGHT: f32 = 24.;

/// The height of the rule between the button that opens the Task's places
/// and the one that attaches a Folder.
const RULE_HEIGHT: f32 = 16.;

/// The button in the Task header that attaches a Folder.
pub(crate) fn attach_button(model: &Entity<TaskModel>, cx: &App) -> impl IntoElement {
    let held_back = model.read(cx).held_back(cx);
    let model = model.clone();
    Button::new("attach-folder")
        .small()
        .ghost()
        .icon(Lucide::FolderPlus)
        .tooltip(if held_back {
            HELD_BACK
        } else {
            "Attach a Folder"
        })
        .disabled(held_back)
        .on_click(move |_, _, cx| model.update(cx, TaskModel::attach_folder))
}

/// What the button that opens the Task's Scratch says. The Scratch isn't a
/// Folder (GLOSSARY.md), so the words don't call it one.
pub(crate) const OPEN_SCRATCH: &str = "Open Scratch";

/// The button in the Task header that opens the Task's Scratch in the file
/// manager. When the Task reaches more, its Project's directory or Folders,
/// a menu beside it lists them all. A rule after it keeps it apart from the
/// button that attaches a Folder, whose folder icon looks much like its own.
pub(crate) fn places_button(model: &Entity<TaskModel>, info: &TaskInfo, cx: &App) -> AnyElement {
    let task = info.id;
    let app = model.read(cx).app().clone();
    let project_folders = info
        .project
        .and_then(|id| app.read(cx).projects().get(id))
        .map(|project| project.folders.clone())
        .unwrap_or_default();
    let places = task_places(info.project.is_some(), &project_folders, &info.folders);
    let opener = app.clone();
    let button = Button::new("open-scratch")
        .small()
        .ghost()
        .icon(IconName::FolderOpen)
        .tooltip(OPEN_SCRATCH)
        .on_click(move |_, window, cx| {
            opener.update(cx, |app, cx| {
                app.open_task_place(task, TaskPlace::Scratch, window, cx);
            });
        });
    let control = if places.len() == 1 {
        button.into_any_element()
    } else {
        DropdownButton::new("task-places")
            .small()
            .ghost()
            .button(button)
            .dropdown_menu(move |menu, _, _| places_menu(menu, task, &places, &app))
            .into_any_element()
    };
    h_flex()
        .flex_none()
        .gap_1()
        .child(control)
        .child(
            div()
                .w(px(1.))
                .h(px(RULE_HEIGHT))
                .mx_0p5()
                .bg(cx.theme().border),
        )
        .into_any_element()
}

/// The header's menu of `task`'s places: its own, then its Folders under a
/// separator.
pub(crate) fn places_menu(
    menu: PopupMenu,
    task: TaskId,
    places: &[TaskPlace],
    app: &Entity<AppState>,
) -> PopupMenu {
    let (own, folders): (Vec<&TaskPlace>, Vec<&TaskPlace>) = places
        .iter()
        .partition(|place| !matches!(place, TaskPlace::Folder(_)));
    let item = |place: &TaskPlace| {
        let (app, place) = (app.clone(), place.clone());
        PopupMenuItem::new(place.label())
            .icon(place_icon(&place))
            .on_click(move |_, window, cx| {
                let place = place.clone();
                app.update(cx, |app, cx| app.open_task_place(task, place, window, cx));
            })
    };
    let menu = own
        .into_iter()
        .fold(menu, |menu, place| menu.item(item(place)));
    if folders.is_empty() {
        return menu;
    }
    folders
        .into_iter()
        .fold(menu.separator(), |menu, place| menu.item(item(place)))
}

/// A place's icon. The Project's directory has the Project's own, as the
/// sidebar draws it, so it doesn't pass for the Scratch.
pub(crate) fn place_icon(place: &TaskPlace) -> Icon {
    match place {
        TaskPlace::Scratch => Icon::new(IconName::FolderOpen),
        TaskPlace::ProjectDirectory => Icon::new(IconName::Folder).text_color(brand()),
        TaskPlace::Folder(_) => Icon::new(IconName::Folder),
    }
}

/// The strip under the Task header: the Project's Folders, which the Task
/// gets from it, then the Task's own, which it can detach. `None` when the
/// Task reaches no Folder.
pub(crate) fn folder_strip(
    model: &Entity<TaskModel>,
    own: &[PathBuf],
    project: Option<&ProjectInfo>,
    cx: &App,
) -> Option<AnyElement> {
    let inherited = project.map_or(&[][..], |project| project.folders.as_slice());
    if own.is_empty() && inherited.is_empty() {
        return None;
    }
    let from_project = project.map(|project| format!("From the Project {}", project.name));
    let chips = inherited
        .iter()
        .enumerate()
        .map(|(index, folder)| {
            let note = from_project.clone().unwrap_or_default();
            chip(("project-folder", index), folder, &note, None, cx)
        })
        .chain(
            own.iter()
                .enumerate()
                .map(|(index, folder)| chip(("folder", index), folder, "", Some(model), cx)),
        );
    Some(
        h_flex()
            .id("folders")
            .flex_none()
            .flex_wrap()
            .gap_1p5()
            .px_4()
            .py_1p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .children(chips)
            .into_any_element(),
    )
}

/// One Folder: its name, the full path in the tooltip before `note`, and,
/// given the Task's model, a button that detaches it, disabled while the
/// daemon is still at it.
fn chip(
    id: (&'static str, usize),
    folder: &Path,
    note: &str,
    detach: Option<&Entity<TaskModel>>,
    cx: &App,
) -> AnyElement {
    let tooltip = SharedString::from(if note.is_empty() {
        folder.display().to_string()
    } else {
        format!("{}\n{note}", folder.display())
    });
    let removable = detach.is_some();
    h_flex()
        .id(id)
        .h(px(CHIP_HEIGHT))
        .gap_1p5()
        .pl_2()
        .pr(px(if removable { 2. } else { 10. }))
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .text_xs()
        .text_color(cx.theme().secondary_foreground)
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            Icon::new(if removable {
                IconName::Folder
            } else {
                IconName::FolderClosed
            })
            .xsmall()
            .text_color(cx.theme().muted_foreground),
        )
        .child(file_name(folder))
        .children(detach.map(|model| {
            let pending = model.read(cx).is_detaching(folder);
            let model = model.clone();
            let folder = folder.to_path_buf();
            Button::new("detach")
                .ghost()
                .xsmall()
                .icon(IconName::Close)
                .tooltip("Detach this Folder")
                .disabled(pending)
                .on_click(move |_, _, cx| {
                    let folder = folder.clone();
                    model.update(cx, |model, cx| model.detach_folder(folder, cx));
                })
        }))
        .into_any_element()
}
