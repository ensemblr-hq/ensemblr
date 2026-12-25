//! What each Run can reach, in the rows Settings uses: the Project and
//! Folders, each read and write or read only, the Access level and Approval mode with a line on what the
//! chosen one does, and a switch for each Grant.

use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use std::path::Path;

use concierge_client::ProjectInfo;
use concierge_core::{AccessLevel, FolderMode, Harness, ProjectId};
use ensemblr_ui::labels;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::nested::{self, Inner};
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
use gpui::{
    Anchor, AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, px,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex};

use super::AutomationView;
use crate::model::approval::is_warning;
use crate::model::automations::AutomationDraft;
use crate::model::automations::form::approval_note;
use crate::model::defaults::APPROVAL_MODES;
use crate::model::folder_mode::FolderModes;
use crate::model::grants::{access_items, describe_level, grant_items};
use crate::model::names;
use crate::state::automation::AutomationModel;
use crate::ui::access::{MENU_WIDTH, access_menu};
use crate::ui::folder_mode::{READ_ONLY_GLYPH, attach_menu_button, mode_button, mode_menu};
use crate::ui::never_ask::confirm_never_ask;
use crate::ui::parts::file_name;
use crate::ui::settings::choices::{Pick, picker_marked};
use crate::ui::settings::parts::{dimmable_row, group, row, section};
use crate::words::{msg, tr, tr_with};

/// A Folder chip's height.
const CHIP_HEIGHT: f32 = 28.;

impl AutomationView {
    /// The Project and the Folders each Run gets.
    pub(super) fn where_section(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let rows = vec![
            row(
                tr("automations-where-project"),
                Some(tr("automations-where-project-line").into()),
                self.project_picker(draft, editable, cx).into_any_element(),
                None,
                cx,
            ),
            row(
                tr("automations-where-folders"),
                Some(tr("automations-where-folders-line").into()),
                self.add_folder(editable).into_any_element(),
                self.folders(draft, editable, cx),
                cx,
            ),
        ];
        section(
            tr("automations-where-title"),
            Some(tr("automations-where-line")),
            group(rows, cx),
            cx,
        )
    }

    /// The Access level and the Approval mode.
    pub(super) fn access_section(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let rows = vec![
            row(
                tr("automations-access-level"),
                Some(describe_level(draft.access).into()),
                self.access_picker(draft.access, editable)
                    .into_any_element(),
                None,
                cx,
            ),
            row(
                tr("automations-approval-mode"),
                Some(approval_note(draft.approval_mode).into()),
                self.approval_picker(draft, editable).into_any_element(),
                None,
                cx,
            ),
        ];
        section(
            tr("automations-access-title"),
            Some(tr("automations-access-line")),
            group(rows, cx),
            cx,
        )
    }

    /// A switch for each Grant. One the Access level or this machine
    /// doesn't allow is greyed out with the reason; the daemon checks them
    /// again on save, and its refusal shows over the form.
    pub(super) fn grants_section(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let items = grant_items(
            draft.access,
            &draft.grants,
            self.app.read(cx).grant_statuses(),
            Harness::ClaudeCode,
        );
        let rows = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let model = self.model.clone();
                let grant = item.grant;
                let switch = Switch::new(("automation-grant", index))
                    .checked(item.on)
                    .disabled(!editable || !item.enabled)
                    .on_click(move |on, _, cx| {
                        let on = *on;
                        model.update(cx, |model, cx| model.edit(|d| d.set_grant(grant, on), cx));
                    });
                dimmable_row(
                    labels::grant(grant),
                    Some(item.note.into()),
                    switch.into_any_element(),
                    None,
                    item.enabled,
                    cx,
                )
            })
            .collect();
        section(
            tr("automations-grants-title"),
            Some(tr("automations-grants-line")),
            group(rows, cx),
            cx,
        )
    }

    /// The menu of the Project `draft` runs in, or none, wired through `cx`
    /// and off unless `editable`.
    fn project_picker(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let projects: Vec<(ProjectId, String)> = self
            .app
            .read(cx)
            .projects()
            .iter()
            .map(|project| (project.id, project.name.clone()))
            .collect();
        let current = draft.project;
        let label = current
            .and_then(|id| projects.iter().find(|(known, _)| *known == id))
            .map_or(tr("automations-no-project"), |(_, name)| name.as_str())
            .to_owned();
        let model = self.model.clone();
        Button::new("automation-project")
            .dense()
            .outline()
            .icon(Lucide::Box)
            .max_w_full()
            .label(label)
            .disabled(!editable)
            .menu_caret(!editable)
            .dropdown_menu(move |menu, window, cx| {
                let none = model.clone();
                let rows = Menu::new().row(
                    Row::new(tr("automations-no-project"))
                        .checked(current.is_none())
                        .on_click(move |_, _, cx| {
                            none.update(cx, |model, cx| model.edit(|d| d.set_project(None), cx));
                        }),
                );
                projects
                    .iter()
                    .fold(rows, |rows, (id, name)| {
                        let (model, id) = (model.clone(), *id);
                        rows.row(
                            Row::new(name.clone())
                                .checked(current == Some(id))
                                .on_click(move |_, _, cx| {
                                    model.update(cx, |model, cx| {
                                        model.edit(|d| d.set_project(Some(id)), cx);
                                    });
                                }),
                        )
                    })
                    .build(menu, window, cx)
            })
    }

    /// Add Folder: drops down the two modes, then asks for the Folder.
    fn add_folder(&self, editable: bool) -> impl IntoElement {
        let model = self.model.clone();
        let button = Button::new("add-folder")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(tr("automations-add-folder"))
            .menu_caret(!editable);
        attach_menu_button(button, !editable, Anchor::TopLeft, move |mode, _, cx| {
            model.update(cx, |model, cx| model.add_folder(mode, cx));
        })
    }

    /// The Project's own Folders, which each Run gets from it, then the
    /// Automation's, which can be removed. Each shows whether the Runs only
    /// read it and switches it while `editable`. `None` when there are none.
    fn folders(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let project: Option<ProjectInfo> = draft
            .project
            .and_then(|id| self.app.read(cx).projects().get(id).cloned());
        let inherited = project.as_ref().map_or(&[][..], |p| p.folders.as_slice());
        let project_marks = project.as_ref().map_or(&[][..], |p| p.read_only.as_slice());
        if inherited.is_empty() && draft.folders.is_empty() {
            return None;
        }
        let note = project
            .as_ref()
            .map(|project| {
                tr_with(
                    "automations-folder-from-project",
                    &[("name", project.name.as_str().into())],
                )
            })
            .unwrap_or_default();
        Some(
            h_flex()
                .flex_wrap()
                .gap_2()
                .children(inherited.iter().enumerate().map(|(index, folder)| {
                    let modes = FolderModes::of(folder, &draft.read_only, project_marks);
                    let chip = Chip {
                        ids: ["project-folder", "project-folder-mode"],
                        index,
                        folder,
                        note: &note,
                        modes,
                        removable: false,
                    };
                    chip.render(&self.model, editable, cx)
                }))
                .children(draft.folders.iter().enumerate().map(|(index, folder)| {
                    let modes = FolderModes::of(folder, &draft.read_only, project_marks);
                    let chip = Chip {
                        ids: ["folder", "folder-mode"],
                        index,
                        folder,
                        note: "",
                        modes,
                        removable: true,
                    };
                    chip.render(&self.model, editable, cx)
                }))
                .into_any_element(),
        )
    }

    /// The menu of Access levels with `current` ticked, off unless
    /// `editable`. Its items read the draft's Grants, so a lower level says
    /// which of them it drops.
    fn access_picker(&self, current: AccessLevel, editable: bool) -> impl IntoElement {
        let model = self.model.clone();
        Button::new("automation-access")
            .dense()
            .outline()
            .label(labels::access_level(current))
            .disabled(!editable)
            .menu_caret(!editable)
            .dropdown_menu(move |menu, window, cx| {
                let items = access_items(current, &model.read(cx).draft().grants);
                let model = model.clone();
                access_menu(
                    menu,
                    MENU_WIDTH,
                    items,
                    None,
                    false,
                    move |level, cx| {
                        model.update(cx, |model, cx| model.edit(|d| d.set_access(level), cx));
                    },
                    window,
                    cx,
                )
            })
    }

    fn approval_picker(&self, draft: &AutomationDraft, editable: bool) -> impl IntoElement {
        let picks = APPROVAL_MODES
            .iter()
            .map(|(mode, detail)| Pick {
                label: names::approval_mode(*mode).into(),
                detail: (*detail).into(),
                checked: *mode == draft.approval_mode,
            })
            .collect();
        let model = self.model.clone();
        picker_marked(
            "automation-approval",
            names::approval_mode(draft.approval_mode),
            !editable,
            is_warning(draft.approval_mode),
            picks,
            move |index, window, cx| {
                let Some((mode, _)) = APPROVAL_MODES.get(index).copied() else {
                    return;
                };
                let asked = model.update(cx, |model, cx| model.pick_approval_mode(mode, cx));
                if let Some(question) = asked {
                    let model = model.clone();
                    confirm_never_ask(question, window, cx, move |cx| {
                        model.update(cx, |model, cx| model.edit(|d| d.approval_mode = mode, cx));
                    });
                }
            },
        )
    }
}

/// One Folder of the editor.
struct Chip<'a> {
    /// The chip's id and its mode button's, each with `index`.
    ids: [&'static str; 2],
    index: usize,
    folder: &'a Path,
    /// Said in the tooltip after the path.
    note: &'a str,
    /// The draft's setting for it, and its Project's.
    modes: FolderModes,
    /// Whether it is the Automation's own, which can be taken out.
    removable: bool,
}

impl Chip<'_> {
    /// Its name, the full path and whether each Run only reads it in the
    /// tooltip before the note, the button that switches that while
    /// `editable`, and a button that takes an own Folder out of the draft.
    fn render(&self, model: &Entity<AutomationModel>, editable: bool, cx: &App) -> AnyElement {
        let mut tooltip = self.folder.display().to_string();
        if self.modes.mode().is_read_only() {
            tooltip = format!("{tooltip}\n{}", FolderMode::ReadOnly);
        }
        if !self.note.is_empty() {
            tooltip = format!("{tooltip}\n{}", self.note);
        }
        let tooltip = SharedString::from(tooltip);
        let removable = self.removable;
        let ([id, mode_id], index) = (self.ids, self.index);
        h_flex()
            .id((id, index))
            .h(px(CHIP_HEIGHT))
            .gap_2()
            .pl(px(2.))
            .pr(px(if removable {
                nested::inset(CHIP_HEIGHT)
            } else {
                10.
            }))
            .rounded_full()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .text_small()
            .text_color(cx.theme().secondary_foreground)
            .tip(tooltip.clone())
            .child(self.mode_button((mode_id, index), model, editable, cx))
            .child(file_name(self.folder))
            .children(removable.then(|| {
                let model = model.clone();
                let folder = self.folder.to_path_buf();
                Inner::icon(
                    ("remove-folder", index),
                    IconName::Close,
                    nested::size(CHIP_HEIGHT),
                )
                .tip(msg("automations-remove-folder-tip"))
                .on_click(move |_, _, cx| {
                    let folder = folder.clone();
                    model.update(cx, |model, cx| {
                        model.edit(|d| d.remove_folder(&folder), cx);
                    });
                })
            }))
            .into_any_element()
    }

    /// The button at the chip's start: the Folder, or the lock when each Run
    /// only reads it, opening the menu that switches between the two.
    fn mode_button(
        &self,
        id: (&'static str, usize),
        model: &Entity<AutomationModel>,
        editable: bool,
        cx: &App,
    ) -> impl IntoElement {
        let setting = self.modes;
        let glyph = if setting.mode().is_read_only() {
            Icon::new(READ_ONLY_GLYPH)
        } else if self.removable {
            Icon::new(IconName::Folder)
        } else {
            Icon::new(IconName::FolderClosed)
        };
        let (model, folder) = (model.clone(), self.folder.to_path_buf());
        mode_button(
            id,
            glyph.text_color(cx.theme().muted_foreground),
            !editable,
            Anchor::TopLeft,
            move |menu, window, cx| {
                let (model, folder) = (model.clone(), folder.clone());
                mode_menu(
                    menu,
                    setting.choices(false),
                    window,
                    cx,
                    move |mode, _, cx| {
                        let folder = folder.clone();
                        model.update(cx, |model, cx| {
                            model.edit(|d| d.set_folder_mode(&folder, mode), cx);
                        });
                    },
                )
            },
        )
    }
}
