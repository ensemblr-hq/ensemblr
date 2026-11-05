//! The Task view's Folders: a chip for each Folder the Task can reach, the
//! button that attaches another, and the button that opens the Task's
//! Scratch in the file manager, with a menu of every place the Task reaches
//! beside it.

use ensemblr_ui::parts::Dense as _;
use gpui::prelude::FluentBuilder as _;
use std::path::Path;

use concierge_client::{FolderPlace, FolderTarget, ProjectInfo, TaskInfo};
use concierge_core::{FolderMode, TaskId};
use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::{
    AnyElement, App, Div, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex};

use crate::model::file_menu::{TaskPlace, task_places};
use crate::model::folder_mode::FolderModes;
use crate::model::folder_mode::attach_choices;
use crate::model::folders::{Mapping, can_forget, mapping, missing_note, place_of, reachable};
use crate::model::grants::HELD_BACK;
use crate::state::app::AppState;
use crate::state::task::TaskModel;
use crate::ui::folder_mode::{READ_ONLY_GLYPH, attach_menu_button, mode_button, mode_menu};
use crate::ui::parts::{brand, file_name};

/// A chip's height.
const CHIP_HEIGHT: f32 = 28.;

/// The widest a Folder's chip grows in the Task's header.
const CHIP_MAX_WIDTH: f32 = 240.;
/// The least a chip shrinks to in a narrow row: its buttons and a few
/// letters, so it truncates inside its own rounded edge.
const CHIP_MIN_WIDTH: f32 = 96.;

/// The chips sit in the Task's header, where a missing Folder's note and
/// its Map… button would crowd out the header's buttons.
const HEADER_CHIPS: bool = true;

/// The height of the rule between the button that opens the Task's places
/// and the one that attaches a Folder.
const RULE_HEIGHT: f32 = 16.;

/// The button in the Task header that attaches a Folder, read and write or
/// read only as its menu picks; `labelled` where the header has room for
/// its words, so it reads apart from the Scratch's folder beside it.
pub(crate) fn attach_button(
    model: &Entity<TaskModel>,
    labelled: bool,
    cx: &App,
) -> impl IntoElement {
    let held_back = model.read(cx).held_back(cx);
    let model = model.clone();
    let button = Button::new("attach-folder")
        .ghost()
        .icon(IconName::Plus)
        .when(labelled, |button| button.label("Add Folder"))
        .tooltip(if held_back {
            HELD_BACK
        } else {
            "Attach a Folder"
        });
    attach_menu_button(button, held_back, move |mode, _, cx| {
        model.update(cx, |model, cx| model.attach_folder(mode, cx));
    })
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
    let places = places_of(info, &app, cx);
    let opener = app.clone();
    let button = Button::new("open-scratch")
        .ghost()
        .icon(Lucide::ExternalLink)
        .label("Open")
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
            .ghost()
            .button(button)
            .dropdown_menu(move |menu, _, cx| places_menu(menu, task, &places, &app, cx))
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

/// The places `info`'s Task can open here: its own, then its Project's
/// and its own Folders. Each Folder opens where it is on this Machine, and
/// one that isn't here has nowhere to open.
fn places_of(info: &TaskInfo, app: &Entity<AppState>, cx: &App) -> Vec<TaskPlace> {
    let project = info.project.and_then(|id| app.read(cx).projects().get(id));
    let project_folders = project
        .map(|project| reachable(&project.folders, &project.places))
        .unwrap_or_default();
    let own = reachable(&info.folders, &info.places);
    task_places(info.project.is_some(), &project_folders, &own)
}

/// What a narrow header shows in place of the Folder chips, Open and Add
/// Folder: one button, "Folders" and how many, whose menu opens the Task's
/// places and, under a label, attaches a Folder. The Access level and the
/// Outputs keep their words.
pub(crate) fn folders_overflow(
    model: &Entity<TaskModel>,
    info: &TaskInfo,
    folders: usize,
    cx: &App,
) -> AnyElement {
    let task = info.id;
    let app = model.read(cx).app().clone();
    let places = places_of(info, &app, cx);
    let held_back = model.read(cx).held_back(cx);
    let model = model.clone();
    Button::new("task-folders-overflow")
        .ghost()
        .icon(IconName::Folder)
        .label(if folders == 0 {
            "Folders".to_owned()
        } else {
            format!("Folders {folders}")
        })
        .dropdown_caret(true)
        .tooltip("Open or attach a Folder")
        .debug_selector(|| "task-folders".to_owned())
        .dropdown_menu(move |menu, _, cx| {
            let menu = places_menu(menu, task, &places, &app, cx)
                .separator()
                .label("Add Folder");
            if held_back {
                return menu.item(PopupMenuItem::new(HELD_BACK).disabled(true));
            }
            let model = model.clone();
            mode_menu(menu, attach_choices(), move |mode, _, cx| {
                model.update(cx, |model, cx| model.attach_folder(mode, cx));
            })
        })
        .into_any_element()
}

/// The header's menu of `task`'s places: its own, then its Folders under a
/// separator.
pub(crate) fn places_menu(
    menu: PopupMenu,
    task: TaskId,
    places: &[TaskPlace],
    app: &Entity<AppState>,
    cx: &App,
) -> PopupMenu {
    let (own, folders): (Vec<&TaskPlace>, Vec<&TaskPlace>) = places
        .iter()
        .partition(|place| !matches!(place, TaskPlace::Folder(_)));
    let item = |place: &TaskPlace| {
        let (app, place) = (app.clone(), place.clone());
        PopupMenuItem::new(place.label())
            .icon(place_icon(&place, cx))
            .on_click(move |_, window, cx| {
                let place = place.clone();
                app.update(cx, |app, cx| app.open_task_place(task, place, window, cx));
            })
    };
    let menu = own
        .into_iter()
        .fold(menu.scrollable(true), |menu, place| menu.item(item(place)));
    if folders.is_empty() {
        return menu;
    }
    folders
        .into_iter()
        .fold(menu.separator(), |menu, place| menu.item(item(place)))
}

/// A place's icon. The Project's directory has the Project's own, as the
/// sidebar draws it, so it doesn't pass for the Scratch.
pub(crate) fn place_icon(place: &TaskPlace, cx: &App) -> Icon {
    match place {
        TaskPlace::Scratch => Icon::new(IconName::FolderOpen),
        TaskPlace::ProjectDirectory => Icon::new(Lucide::Box).text_color(brand(cx)),
        TaskPlace::Folder(_) => Icon::new(IconName::Folder),
    }
}

/// Whose Folder a chip stands for.
#[derive(Clone, Copy)]
enum Owner {
    /// The Task's Project, which shares it with every Task in it.
    Project,
    /// The Task itself, which can detach it.
    Task,
}

impl Owner {
    const fn ids(self) -> [&'static str; 5] {
        match self {
            Self::Project => [
                "project-folder",
                "map-project-folder",
                "forget-project-folder",
                "detach-project-folder",
                "project-folder-mode",
            ],
            Self::Task => [
                "folder",
                "map-folder",
                "forget-folder",
                "detach-folder",
                "folder-mode",
            ],
        }
    }
}

/// The Task's Folders as chips, the Project's first, for the header's row;
/// none when it has no Folder.
pub(crate) fn folder_chips(
    model: &Entity<TaskModel>,
    info: &TaskInfo,
    project: Option<&ProjectInfo>,
    cx: &App,
) -> Vec<AnyElement> {
    let own = info.folders.as_slice();
    let from_project = project.map(|project| format!("From the Project {}", project.name));
    let marks = info.read_only.as_slice();
    let project_chips = project.into_iter().flat_map(|project| {
        let note = from_project.clone().unwrap_or_default();
        let target = FolderTarget::Project { id: project.id };
        project
            .folders
            .iter()
            .enumerate()
            .map(move |(index, folder)| Chip {
                owner: Owner::Project,
                index,
                folder,
                note: note.clone(),
                place: place_of(&project.places, folder),
                target,
                detach: None,
                modes: FolderModes::in_task(folder, marks, Some(project)),
            })
    });
    let own_chips = own.iter().enumerate().map(|(index, folder)| Chip {
        owner: Owner::Task,
        index,
        folder,
        note: String::new(),
        place: place_of(&info.places, folder),
        target: FolderTarget::Task { id: info.id },
        detach: Some(model),
        modes: FolderModes::in_task(folder, marks, project),
    });
    project_chips
        .chain(own_chips)
        .map(|chip| chip.render(model, cx))
        .collect()
}

/// One Folder of the strip.
struct Chip<'a> {
    owner: Owner,
    index: usize,
    folder: &'a Path,
    /// Said in the tooltip after the path.
    note: String,
    /// Where the daemon says it is on this Machine, when it has said.
    place: Option<&'a FolderPlace>,
    target: FolderTarget,
    /// The Task's model, for a Folder the Task can detach.
    detach: Option<&'a Entity<TaskModel>>,
    /// The Task's own setting for it, and its Project's.
    modes: FolderModes,
}

impl Chip<'_> {
    /// The tooltip: the path `shown`, how the Folder was attached when that
    /// differs, that Claude only reads it, the Machine it was attached on,
    /// and the `note`.
    fn tooltip(&self, shown: &Path) -> String {
        let mut tooltip = shown.display().to_string();
        if self.modes.mode().is_read_only() {
            tooltip = format!("{tooltip}\n{}", FolderMode::ReadOnly);
        }
        if shown != self.folder {
            tooltip = format!("{tooltip}\nAttached as {}", self.folder.display());
        }
        if let Some(machine) = self.place.and_then(|place| place.attached_on.as_deref()) {
            tooltip = format!("{tooltip}\nAttached on {machine}");
        }
        if !self.note.is_empty() {
            tooltip = format!("{tooltip}\n{}", self.note);
        }
        tooltip
    }

    /// Its name and, when it is mapped, the path here in the tooltip before
    /// `note`; when it isn't, that it isn't, and a button that maps it. A
    /// Folder attached elsewhere and mapped here has a button that forgets
    /// the mapping. A Task's own Folder has the button that detaches it,
    /// disabled while the daemon is still at it.
    fn render(&self, model: &Entity<TaskModel>, cx: &App) -> AnyElement {
        let [pill, map, forget, detach_id, mode_id] = self.owner.ids();
        let id = (pill, self.index);
        let folder = self.folder;
        let mapping = self.place.map(mapping);
        // Where it is here, or where it was attached.
        let shown = match &mapping {
            Some(Mapping::Here(here)) => *here,
            _ => folder,
        };
        let tooltip = SharedString::from(self.tooltip(shown));
        let missing = match mapping {
            Some(Mapping::Missing { attached_on }) => Some(missing_note(attached_on)),
            _ => None,
        };
        let removable = self.detach.is_some();
        let forgettable = self.place.is_some_and(can_forget);
        let (target, original) = (self.target, folder.to_path_buf());
        let mapper = model.clone();
        let map_from = original.clone();
        let forgetter = model.clone();
        h_flex()
            .id(id)
            .h(px(CHIP_HEIGHT))
            .max_w(px(CHIP_MAX_WIDTH))
            .min_w(px(CHIP_MIN_WIDTH))
            .flex_shrink(1.)
            .gap_2()
            .pl(px(2.))
            .pr(px(if removable || missing.is_some() || forgettable {
                2.
            } else {
                10.
            }))
            .rounded_full()
            .border_1()
            .border_color(if missing.is_some() {
                cx.theme().warning.opacity(0.5)
            } else {
                cx.theme().border
            })
            .bg(cx.theme().secondary)
            .text_small()
            .text_color(cx.theme().secondary_foreground)
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .child(self.mode_button(mode_id, removable && missing.is_none(), model, cx))
            .child(div().min_w_0().truncate().child(file_name(shown)))
            // The header's chip names the Folder; the warning above the
            // composer says what is wrong and offers Map….
            .children(missing.filter(|_| !HEADER_CHIPS).map(|note| warning_note(note, cx)))
            .children(
                self.place
                    .is_some_and(|place| !HEADER_CHIPS && place.here.is_none())
                    .then(|| {
                        Button::new((map, self.index))
                            .ghost()
                            .dense()
                            .label("Map…")
                            .tooltip("Choose where this Folder is on this Machine")
                            .on_click(move |_, _, cx| {
                                let folder = map_from.clone();
                                mapper.update(cx, |model, cx| model.map_folder(target, folder, cx));
                            })
                    }),
            )
            .children(forgettable.then(|| {
                Button::new((forget, self.index))
                    .ghost()
                    .dense()
                    .label("Forget mapping")
                    .tooltip("Forget this path on this Machine")
                    .on_click(move |_, _, cx| {
                        let folder = original.clone();
                        forgetter.update(cx, |model, cx| model.forget_mapping(target, folder, cx));
                    })
            }))
            .children(self.detach.map(|detaching| {
                let pending = detaching.read(cx).is_detaching(folder);
                let detaching = detaching.clone();
                let folder = folder.to_path_buf();
                Button::new((detach_id, self.index))
                    .ghost()
                    .dense()
                    .icon(IconName::Close)
                    .tooltip("Detach this Folder")
                    .disabled(pending)
                    .on_click(move |_, _, cx| {
                        let folder = folder.clone();
                        detaching.update(cx, |model, cx| model.detach_folder(folder, cx));
                    })
            }))
            .into_any_element()
    }
}

impl Chip<'_> {
    /// The button at the chip's start: the Folder, or the lock when the Task
    /// only reads it, opening the menu that switches between the two. An
    /// `open` folder is the Task's own and on this Machine.
    fn mode_button(
        &self,
        id: &'static str,
        open: bool,
        model: &Entity<TaskModel>,
        cx: &App,
    ) -> impl IntoElement {
        let setting = self.modes;
        let glyph = if setting.mode().is_read_only() {
            Icon::new(READ_ONLY_GLYPH)
        } else if open {
            Icon::new(IconName::Folder)
        } else {
            Icon::new(IconName::FolderClosed)
        };
        let (model, folder) = (model.clone(), self.folder.to_path_buf());
        mode_button(
            (id, self.index),
            glyph.text_color(cx.theme().muted_foreground),
            false,
            move |menu, _, cx| {
                let held_back = model.read(cx).held_back(cx);
                let (model, folder) = (model.clone(), folder.clone());
                mode_menu(menu, setting.choices(held_back), move |mode, _, cx| {
                    let folder = folder.clone();
                    model.update(cx, |model, cx| model.set_folder_mode(folder, mode, cx));
                })
            },
        )
    }
}

/// The chip's note that its Folder isn't on this Machine, which truncates
/// before it pushes the chip's buttons out.
fn warning_note(note: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_color(cx.theme().warning)
        .child(note.into())
}
