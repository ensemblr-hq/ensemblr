//! The Task view's Folders: a chip for each Folder the Task can reach, and
//! the button that attaches another.

use std::path::{Path, PathBuf};

use concierge_client::ProjectInfo;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use crate::model::grants::HELD_BACK;
use crate::state::task::TaskModel;
use crate::ui::parts::file_name;

/// A chip's height.
const CHIP_HEIGHT: f32 = 24.;

/// The button in the Task header that attaches a Folder.
pub(crate) fn attach_button(model: &Entity<TaskModel>, cx: &App) -> impl IntoElement {
    let held_back = model.read(cx).held_back(cx);
    let model = model.clone();
    Button::new("attach-folder")
        .small()
        .ghost()
        .icon(IconName::FolderOpen)
        .tooltip(if held_back {
            HELD_BACK
        } else {
            "Attach a Folder"
        })
        .disabled(held_back)
        .on_click(move |_, _, cx| model.update(cx, TaskModel::attach_folder))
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
