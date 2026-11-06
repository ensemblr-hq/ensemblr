//! The Task view's Folders: a chip for each Folder the Task can reach and
//! the button that attaches another, in the context line under the
//! composer; and the header's button that opens the Task's Scratch in the
//! file manager, with a menu of every place the Task reaches beside it.

use ensemblr_ui::parts::Dense as _;
use gpui::prelude::FluentBuilder as _;
use std::path::Path;

use concierge_client::{FolderPlace, FolderTarget, ProjectInfo, TaskInfo};
use concierge_core::{FolderMode, TaskId};
use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::{
    Anchor, AnyElement, App, Div, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex};

use crate::model::file_menu::{TaskPlace, task_places};
use crate::model::folder_mode::FolderModes;
use crate::model::folders::{Mapping, can_forget, mapping, missing_note, place_of, reachable};
use crate::model::grants::HELD_BACK;
use crate::state::app::AppState;
use crate::state::task::TaskModel;
use crate::ui::folder_mode::{READ_ONLY_GLYPH, attach_menu_button, mode_button, mode_menu};
use crate::ui::parts::{brand, file_name, quiet};

/// A chip's height: the dense control's, as its buttons are.
const CHIP_HEIGHT: f32 = 28.;

/// The widest a Folder's chip grows in the context line.
const CHIP_MAX_WIDTH: f32 = 240.;
/// The least a chip shrinks to in a narrow line: its buttons and a few
/// letters, so it truncates inside its own rounded edge.
const CHIP_MIN_WIDTH: f32 = 96.;

/// The chips sit in the Task's quiet context line, where a missing
/// Folder's note and its Map… button would crowd out the rest; the warning
/// above the composer says what is wrong and offers Map….
const LINE_CHIPS: bool = true;

/// The button in the Task's context line that attaches a Folder, read and
/// write or read only as its menu picks, which opens upward from under the
/// composer; `labelled` when the line has no Folder to read beside it.
pub(crate) fn attach_button(
    model: &Entity<TaskModel>,
    labelled: bool,
    cx: &App,
) -> impl IntoElement {
    let held_back = model.read(cx).held_back(cx);
    let model = model.clone();
    let button = quiet(Button::new("attach-folder"), cx)
        .dense()
        .icon(IconName::Plus)
        .when(labelled, |button| button.label("Add Folder"))
        .tooltip(if held_back {
            HELD_BACK
        } else {
            "Attach a Folder"
        });
    attach_menu_button(button, held_back, Anchor::BottomLeft, move |mode, _, cx| {
        model.update(cx, |model, cx| model.attach_folder(mode, cx));
    })
}

/// What the button that opens the Task's Scratch says. The Scratch isn't a
/// Folder (GLOSSARY.md), so the words don't call it one.
pub(crate) const OPEN_SCRATCH: &str = "Open Scratch";

/// What the arrow beside it opens: the Task's other places.
const OPEN_PLACE: &str = "Open a Folder of this Task";

/// The header's icon that opens the Task's Scratch in the file manager.
/// When the Task reaches more, its Project's directory or Folders, a menu
/// beside it lists them all.
pub(crate) fn places_button(model: &Entity<TaskModel>, info: &TaskInfo, cx: &App) -> AnyElement {
    let task = info.id;
    let app = model.read(cx).app().clone();
    let places = places_of(info, &app, cx);
    let opener = app.clone();
    let button = Button::new("open-scratch")
        .ghost()
        .icon(Lucide::ExternalLink)
        .tooltip(OPEN_SCRATCH)
        .on_click(move |_, window, cx| {
            opener.update(cx, |app, cx| {
                app.open_task_place(task, TaskPlace::Scratch, window, cx);
            });
        });
    if places.len() == 1 {
        return button.into_any_element();
    }
    // Two buttons, not a split one: the split button's arrow can't carry
    // a tooltip, and every icon-only button has one.
    h_flex()
        .child(button)
        .child(
            Button::new("task-places")
                .ghost()
                .dropdown_caret(true)
                .tooltip(OPEN_PLACE)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                    places_menu(menu, task, &places, &app, cx)
                }),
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

/// The Task's Folders as chips, the Project's first, for its context line;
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
            // The mode button's own padding spaces its glyph from the name.
            .gap_0()
            .pl(px(2.))
            .pr(px(if removable || missing.is_some() || forgettable {
                2.
            } else {
                10.
            }))
            .rounded_full()
            // Quiet as the line it sits in: an edge only for a Folder that
            // isn't on this Machine, a fill only under the pointer.
            .when(missing.is_some(), |chip| {
                chip.border_1().border_color(cx.theme().warning.opacity(0.5))
            })
            .hover(|chip| chip.bg(cx.theme().muted.opacity(0.5)))
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .child(self.mode_button(mode_id, removable && missing.is_none(), model, cx))
            .child(div().min_w_0().truncate().child(file_name(shown)))
            // The line's chip names the Folder; the warning above the
            // composer says what is wrong and offers Map….
            .children(missing.filter(|_| !LINE_CHIPS).map(|note| warning_note(note, cx)))
            .children(
                self.place
                    .is_some_and(|place| !LINE_CHIPS && place.here.is_none())
                    .then(|| {
                        quiet(Button::new((map, self.index)), cx)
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
                quiet(Button::new((forget, self.index)), cx)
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
                quiet(Button::new((detach_id, self.index)), cx)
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
            Anchor::BottomLeft,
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
