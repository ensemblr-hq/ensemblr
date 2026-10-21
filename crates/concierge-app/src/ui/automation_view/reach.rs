//! What each Run can reach, in the rows Settings uses: the Project and
//! Folders, the Access level and Approval mode with a line on what the
//! chosen one does, and a switch for each Grant.

use std::path::Path;

use concierge_client::ProjectInfo;
use concierge_core::{AccessLevel, Harness, ProjectId};
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::switch::Switch;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::AutomationView;
use crate::model::approval::is_warning;
use crate::model::automations::AutomationDraft;
use crate::model::automations::form::approval_note;
use crate::model::defaults::APPROVAL_MODES;
use crate::model::grants::{access_items, describe_level, grant_items};
use crate::state::automation::AutomationModel;
use crate::ui::access::{MENU_WIDTH, access_menu};
use crate::ui::never_ask::confirm_never_ask;
use crate::ui::parts::file_name;
use crate::ui::settings::choices::{Pick, picker_marked};
use crate::ui::settings::parts::{dimmable_row, group, row, section};

/// A Folder chip's height.
const CHIP_HEIGHT: f32 = 24.;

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
                "Project",
                Some("Its Instructions, Memory and Folders come with every Run.".into()),
                self.project_picker(draft, editable, cx).into_any_element(),
                None,
                cx,
            ),
            row(
                "Folders",
                Some("Each Run can read and write these, on top of its Project's.".into()),
                self.add_folder(editable).into_any_element(),
                self.folders(draft, cx),
                cx,
            ),
        ];
        section(
            "Project and Folders",
            Some("What each Run works on."),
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
                "Access level",
                Some(describe_level(draft.access).into()),
                self.access_picker(draft.access, editable)
                    .into_any_element(),
                None,
                cx,
            ),
            row(
                "Approval mode",
                Some(approval_note(draft.approval_mode).into()),
                self.approval_picker(draft, editable).into_any_element(),
                None,
                cx,
            ),
        ];
        section(
            "Access",
            Some("How far each Run can reach, and whether it asks first."),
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
                    grant.to_string(),
                    Some(item.note.into()),
                    switch.into_any_element(),
                    None,
                    item.enabled,
                    cx,
                )
            })
            .collect();
        section(
            "Grants",
            Some("What each Run can reach past its Access level."),
            group(rows, cx),
            cx,
        )
    }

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
            .map_or("No Project", |(_, name)| name.as_str())
            .to_owned();
        let model = self.model.clone();
        Button::new("automation-project")
            .small()
            .outline()
            .icon(IconName::Folder)
            .max_w_full()
            .label(label)
            .dropdown_caret(true)
            .disabled(!editable)
            .dropdown_menu(move |menu, _, _| {
                let none = model.clone();
                let menu = menu.item(
                    PopupMenuItem::new("No Project")
                        .checked(current.is_none())
                        .on_click(move |_, _, cx| {
                            none.update(cx, |model, cx| model.edit(|d| d.project = None, cx));
                        }),
                );
                projects.iter().fold(menu, |menu, (id, name)| {
                    let (model, id) = (model.clone(), *id);
                    menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(current == Some(id))
                            .on_click(move |_, _, cx| {
                                model.update(cx, |model, cx| {
                                    model.edit(|d| d.project = Some(id), cx);
                                });
                            }),
                    )
                })
            })
    }

    fn add_folder(&self, editable: bool) -> impl IntoElement {
        let model = self.model.clone();
        Button::new("add-folder")
            .small()
            .outline()
            .icon(IconName::FolderOpen)
            .label("Add Folder")
            .disabled(!editable)
            .on_click(move |_, _, cx| model.update(cx, AutomationModel::add_folder))
    }

    /// The Project's own Folders, which each Run gets from it, then the
    /// Automation's, which can be removed. `None` when there are none.
    fn folders(&self, draft: &AutomationDraft, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let project: Option<ProjectInfo> = draft
            .project
            .and_then(|id| self.app.read(cx).projects().get(id).cloned());
        let inherited = project.as_ref().map_or(&[][..], |p| p.folders.as_slice());
        if inherited.is_empty() && draft.folders.is_empty() {
            return None;
        }
        let note = project
            .as_ref()
            .map(|project| format!("From the Project {}", project.name))
            .unwrap_or_default();
        Some(
            h_flex()
                .flex_wrap()
                .gap_1p5()
                .children(inherited.iter().enumerate().map(|(index, folder)| {
                    chip(("project-folder", index), folder, &note, None, cx)
                }))
                .children(draft.folders.iter().enumerate().map(|(index, folder)| {
                    chip(("folder", index), folder, "", Some(&self.model), cx)
                }))
                .into_any_element(),
        )
    }

    fn access_picker(&self, current: AccessLevel, editable: bool) -> impl IntoElement {
        let model = self.model.clone();
        Button::new("automation-access")
            .small()
            .outline()
            .label(current.to_string())
            .dropdown_caret(true)
            .disabled(!editable)
            .dropdown_menu(move |menu, _, cx| {
                // The draft's Grants, so a lower level says which it drops.
                let items = access_items(current, &model.read(cx).draft().grants);
                let model = model.clone();
                access_menu(menu, MENU_WIDTH, items, None, false, move |level, cx| {
                    model.update(cx, |model, cx| model.edit(|d| d.set_access(level), cx));
                })
            })
    }

    fn approval_picker(&self, draft: &AutomationDraft, editable: bool) -> impl IntoElement {
        let picks = APPROVAL_MODES
            .iter()
            .map(|(mode, detail)| Pick {
                label: mode.to_string().into(),
                detail: (*detail).into(),
                checked: *mode == draft.approval_mode,
            })
            .collect();
        let model = self.model.clone();
        picker_marked(
            "automation-approval",
            draft.approval_mode.to_string(),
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

/// One Folder: its name, the full path in the tooltip before `note`, and,
/// given the editor, a button that takes it out of the draft.
fn chip(
    id: (&'static str, usize),
    folder: &Path,
    note: &str,
    remove: Option<&Entity<AutomationModel>>,
    cx: &App,
) -> AnyElement {
    let tooltip = SharedString::from(if note.is_empty() {
        folder.display().to_string()
    } else {
        format!("{}\n{note}", folder.display())
    });
    let removable = remove.is_some();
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
        .children(remove.map(|model| {
            let model = model.clone();
            let folder = folder.to_path_buf();
            Button::new("remove-folder")
                .ghost()
                .xsmall()
                .icon(IconName::Close)
                .tooltip("Take this Folder out")
                .on_click(move |_, _, cx| {
                    let folder = folder.clone();
                    model.update(cx, |model, cx| {
                        model.edit(|d| d.remove_folder(&folder), cx);
                    });
                })
        }))
        .into_any_element()
}
