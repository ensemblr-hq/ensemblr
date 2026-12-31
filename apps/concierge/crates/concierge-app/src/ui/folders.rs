//! The Task view's Folders: a chip for each Folder the Task can reach and
//! the button that attaches another, in the context line under the
//! composer; and the header's button that opens the Task's Scratch in the
//! file manager, with a menu of every place the Task reaches beside it.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use std::path::Path;

use concierge_client::{FolderPlace, FolderTarget, ProjectInfo, TaskInfo};
use concierge_core::{FolderMode, TaskId};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::assets::IconName as Lucide;
use gpui::{
    Anchor, AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::menu::PopupMenu;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex};

use crate::model::file_menu::{TaskPlace, task_places};
use crate::model::folder_mode::FolderModes;
use crate::model::folders::{Mapping, can_forget, mapping, place_of, reachable, working_place};
use crate::model::grants::HELD_BACK;
use crate::state::app::AppState;
use crate::state::task::TaskModel;
use crate::ui::folder_mode::{READ_ONLY_GLYPH, mode_button, mode_menu};
use crate::ui::parts::{brand, file_name, quiet};
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// A chip's height: the dense control's, as its buttons are.
const CHIP_HEIGHT: f32 = 28.;

/// The widest a Folder's name grows in the context line. The name alone is
/// bounded, so a chip's buttons never take its room.
const NAME_MAX_WIDTH: f32 = 200.;
/// The least a chip shrinks to in a narrow line: its buttons and a few
/// letters, so it truncates inside its own rounded edge.
const CHIP_MIN_WIDTH: f32 = 96.;

/// The button in the Task's context line that attaches a Folder, read and
/// write or read only as the menu it opens picks (`TaskView`'s
/// `folder_button`); `labelled` when the line has no Folder to read beside
/// it, and off while the Task holds back changes.
pub(crate) fn attach_trigger(model: &Entity<TaskModel>, labelled: bool, cx: &App) -> Button {
    let held_back = model.read(cx).held_back(cx);
    quiet(Button::new("attach-folder"), cx)
        .dense()
        .icon(IconName::Plus)
        .when(labelled, |button| button.label(tr("projects-folder-add")))
        .tip(if held_back {
            HELD_BACK.get()
        } else {
            tr("projects-folder-attach")
        })
        .disabled(held_back)
}

/// What the button that opens the Task's Scratch says. The Scratch isn't a
/// Folder (GLOSSARY.md), so the words don't call it one.
pub(crate) const OPEN_SCRATCH: Msg = msg("projects-open-scratch");

/// What the arrow beside it opens: the Task's other places.
const OPEN_PLACE: Msg = msg("projects-open-place");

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
        .tip(OPEN_SCRATCH)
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
                .tip(OPEN_PLACE)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                    places_menu(menu, task, &places, &app, window, cx)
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
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let (own, folders): (Vec<&TaskPlace>, Vec<&TaskPlace>) = places
        .iter()
        .partition(|place| !matches!(place, TaskPlace::Folder(_)));
    let row = |place: &TaskPlace| {
        let (app, place) = (app.clone(), place.clone());
        Row::new(place.label())
            .icon(place_icon(&place, cx))
            .on_click(move |_, window, cx| {
                let place = place.clone();
                app.update(cx, |app, cx| app.open_task_place(task, place, window, cx));
            })
    };
    Menu::new()
        .rows(own.into_iter().map(row))
        .separator()
        .rows(folders.into_iter().map(row))
        .build(menu, window, cx)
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
    const fn ids(self) -> [&'static str; 4] {
        match self {
            Self::Project => [
                "project-folder",
                "forget-project-folder",
                "detach-project-folder",
                "project-folder-mode",
            ],
            Self::Task => ["folder", "forget-folder", "detach-folder", "folder-mode"],
        }
    }
}

/// The Task's Folders as chips for its context line, the Project's first, none
/// when there is no Folder. `model` is the Task's, `info` and `project` say
/// which Folders there are and where, and `cx` reads the theme.
pub(crate) fn folder_chips(
    model: &Entity<TaskModel>,
    info: &TaskInfo,
    project: Option<&ProjectInfo>,
    cx: &App,
) -> Vec<AnyElement> {
    let own = info.folders.as_slice();
    let from_project = project.map(|project| {
        tr_with(
            "projects-folder-from-project",
            &[("project", project.name.as_str().into())],
        )
    });
    let marks = info.read_only.as_slice();
    let everywhere: Vec<&FolderPlace> = project
        .iter()
        .flat_map(|project| &project.places)
        .chain(&info.places)
        .collect();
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
                working: None,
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
        working: None,
        target: FolderTarget::Task { id: info.id },
        detach: Some(model),
        modes: FolderModes::in_task(folder, marks, project),
    });
    project_chips
        .chain(own_chips)
        .map(|chip| Chip {
            working: chip.place.map(|place| working_place(place, &everywhere)),
            ..chip
        })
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
    /// The place the Task reaches it by: this copy's, or, when this one has
    /// none here, the other owner's copy of the same Folder.
    working: Option<&'a FolderPlace>,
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
    fn tip_text(&self, shown: &Path) -> String {
        let mut tooltip = shown.display().to_string();
        if self.modes.mode().is_read_only() {
            tooltip = format!("{tooltip}\n{}", FolderMode::ReadOnly);
        }
        if shown != self.folder {
            tooltip = format!(
                "{tooltip}\n{}",
                tr_with(
                    "projects-folder-attached-as",
                    &[("path", self.folder.display().to_string().into())],
                )
            );
        }
        if let Some(machine) = self.place.and_then(|place| place.attached_on.as_deref()) {
            tooltip = format!(
                "{tooltip}\n{}",
                tr_with(
                    "projects-folder-attached-on",
                    &[("machine", machine.into())]
                )
            );
        }
        if !self.note.is_empty() {
            tooltip = format!("{tooltip}\n{}", self.note);
        }
        tooltip
    }

    /// The chip: its name and, when it is mapped, the path here in the tooltip before
    /// `note`; when neither copy of it is here, a warning edge, the composer's
    /// warning mapping it. A Folder attached elsewhere and mapped here has a button
    /// that forgets the mapping. A Task's own Folder has the button that detaches
    /// it, disabled while the daemon is still at it. `model` is the Task's and `cx`
    /// reads the theme.
    fn render(&self, model: &Entity<TaskModel>, cx: &App) -> AnyElement {
        let [pill, forget, detach_id, mode_id] = self.owner.ids();
        let id = (pill, self.index);
        let folder = self.folder;
        let mapping = self.working.map(mapping);
        // Where it is here, or where it was attached.
        let shown = match &mapping {
            Some(Mapping::Here(here)) => *here,
            _ => folder,
        };
        let tooltip = SharedString::from(self.tip_text(shown));
        // The chip only names a Folder that isn't here: the warning above
        // the composer says what is wrong and offers Map….
        let missing = matches!(mapping, Some(Mapping::Missing { .. }));
        let removable = self.detach.is_some();
        let forgettable = self.place.is_some_and(can_forget);
        let (target, original) = (self.target, folder.to_path_buf());
        let forgetter = model.clone();
        h_flex()
            .id(id)
            .h(px(CHIP_HEIGHT))
            .min_w(px(CHIP_MIN_WIDTH))
            .flex_shrink(1.)
            // The mode button's own padding spaces its glyph from the name.
            .gap_0()
            .pl(px(2.))
            .pr(px(if removable || missing || forgettable {
                2.
            } else {
                10.
            }))
            .rounded_full()
            // Quiet as the line it sits in: an edge only for a Folder that
            // isn't on this Machine, a fill only under the pointer.
            .when(missing, |chip| {
                chip.border_1().border_color(cx.theme().warning.opacity(0.5))
            })
            .hover(|chip| chip.bg(Fill::Quiet.color(cx)))
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .tip(tooltip.clone())
            .child(
                div()
                    .flex_none()
                    .probe(format!("{mode_id}-{}", self.index))
                    .child(self.mode_button(mode_id, removable && !missing, model, cx)),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w(px(NAME_MAX_WIDTH))
                    .truncate()
                    .child(file_name(shown)),
            )
            .children(forgettable.then(|| {
                quiet(Button::new((forget, self.index)), cx)
                    .dense()
                    .label(tr("projects-folder-forget"))
                    .tip(tr("projects-folder-forget-tip"))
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
                    .tip(tr("projects-folder-detach-tip"))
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
            move |menu, window, cx| {
                let held_back = model.read(cx).held_back(cx);
                let (model, folder) = (model.clone(), folder.clone());
                mode_menu(
                    menu,
                    setting.choices(held_back),
                    window,
                    cx,
                    move |mode, _, cx| {
                        let folder = folder.clone();
                        model.update(cx, |model, cx| model.set_folder_mode(folder, mode, cx));
                    },
                )
            },
        )
    }
}
