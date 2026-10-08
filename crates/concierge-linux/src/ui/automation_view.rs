//! The Automation view: the editor for the open Automation, or for a new
//! one, with its Run history under it.

mod history;
mod trigger;

use std::path::Path;

use concierge_client::ProjectInfo;
use concierge_core::{AccessLevel, ApprovalMode, Grant, ProjectId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tag::Tag;
use gpui_component::tooltip::Tooltip;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::automations::AutomationDraft;
use crate::state::app::AppState;
use crate::state::automation::{AutomationModel, Pending};
use crate::ui::parts::{brand, file_name, muted, now_ms};

/// How wide the form gets, so lines stay readable.
const FORM_WIDTH: f32 = 760.;

/// How tall the prompt's box is.
const PROMPT_HEIGHT: f32 = 120.;

/// A Folder chip's height.
const CHIP_HEIGHT: f32 = 24.;

/// The open Automation.
pub(crate) struct AutomationView {
    model: Entity<AutomationModel>,
    app: Entity<AppState>,
    name: Entity<InputState>,
    prompt: Entity<TextareaState>,
    schedule: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl AutomationView {
    pub(crate) fn new(
        model: Entity<AutomationModel>,
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let draft = model.read(cx).draft().clone();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Name the Automation")
                .default_value(draft.name.clone())
        });
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("What should Claude do each time this runs?")
                .default_value(draft.prompt.clone())
        });
        let schedule = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("0 9 * * MON")
                .default_value(draft.schedule.clone())
        });
        let subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            // The daemon's answers, such as the next Run, change what shows.
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.subscribe_in(&name, window, |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    this.model
                        .update(cx, |model, cx| model.edit(|d| d.name = value, cx));
                }
            }),
            cx.subscribe_in(&prompt, window, |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    this.model
                        .update(cx, |model, cx| model.edit(|d| d.prompt = value, cx));
                }
            }),
            cx.subscribe_in(
                &schedule,
                window,
                |this, input, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = input.read(cx).value().to_string();
                        this.model
                            .update(cx, |model, cx| model.edit(|d| d.schedule = value, cx));
                    }
                },
            ),
        ];
        Self {
            model,
            app,
            name,
            prompt,
            schedule,
            _subscriptions: subscriptions,
        }
    }

    /// The editor this view shows.
    pub(crate) const fn model(&self) -> &Entity<AutomationModel> {
        &self.model
    }

    /// The bar over the form: the name, whether the Trigger is armed, and
    /// Run now and Save.
    fn header(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let draft = model.draft();
        let title = if draft.name.trim().is_empty() {
            "New Automation".to_owned()
        } else {
            draft.name.trim().to_owned()
        };
        let info = model
            .id()
            .and_then(|id| self.app.read(cx).automations().get(id));
        let pending = model.pending();
        let connected = self.app.read(cx).client().is_some();
        let saved = model.id().is_some();
        let (last, armed) = info.map_or((None, None), |info| (info.last_run, Some(info.armed)));
        let (save, run) = (self.model.clone(), self.model.clone());
        h_flex()
            .id("automation-header")
            .h(px(52.))
            .flex_none()
            .gap_3()
            .px_5()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(armed.map(|armed| {
                        if armed {
                            Tag::success()
                                .outline()
                                .child("Armed")
                                .xsmall()
                                .rounded_full()
                        } else {
                            Tag::secondary().child("Not armed").xsmall().rounded_full()
                        }
                    }))
                    .when(model.is_dirty() && saved, |row| {
                        row.child(muted("Unsaved changes", cx))
                    })
                    .children(last.map(|last| {
                        muted(
                            format!(
                                "Last Run {}",
                                crate::model::automations::relative(last, now_ms())
                            ),
                            cx,
                        )
                    })),
            )
            .child(
                Button::new("run-now")
                    .small()
                    .outline()
                    .icon(IconName::Play)
                    .label("Run now")
                    .tooltip(if model.is_dirty() {
                        "Starts a Run of the saved Automation, without your unsaved changes"
                    } else {
                        "Starts a Run now, without waiting for the Trigger"
                    })
                    .loading(pending == Some(Pending::Starting))
                    .disabled(!saved || !connected || pending.is_some())
                    .on_click(move |_, _, cx| run.update(cx, AutomationModel::run_now)),
            )
            .child(
                Button::new("save-automation")
                    .small()
                    .primary()
                    .icon(IconName::Check)
                    .label("Save")
                    .loading(pending == Some(Pending::Saving))
                    .disabled(!model.is_dirty() || pending.is_some())
                    .on_click(move |_, _, cx| save.update(cx, AutomationModel::save)),
            )
    }

    /// What the last request refused, or did, in one line under the header.
    fn message(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        if let Some(error) = model.error() {
            return Some(
                h_flex()
                    .id("automation-error")
                    .gap_2()
                    .items_start()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small())
                    .child(div().flex_1().min_w_0().child(error.to_owned()))
                    .into_any_element(),
            );
        }
        model.note().map(|note| {
            h_flex()
                .id("automation-note")
                .gap_2()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(
                    Icon::new(IconName::CircleCheck)
                        .small()
                        .text_color(cx.theme().success),
                )
                .child(note.to_owned())
                .into_any_element()
        })
    }

    /// Why the Trigger isn't armed or can't fire, when the daemon says.
    fn problem(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let id = self.model.read(cx).id()?;
        let problem = self
            .app
            .read(cx)
            .automations()
            .get(id)?
            .problem
            .clone()
            .filter(|text| !text.is_empty())?;
        let color = cx.theme().warning;
        Some(
            h_flex()
                .id("automation-problem")
                .gap_2()
                .items_start()
                .p_3()
                .rounded_md()
                .bg(color.opacity(0.12))
                .border_1()
                .border_color(color.opacity(0.3))
                .text_sm()
                .child(Icon::new(IconName::TriangleAlert).small().text_color(color))
                .child(div().flex_1().min_w_0().child(problem))
                .into_any_element(),
        )
    }

    fn project_picker(&self, draft: &AutomationDraft, cx: &Context<'_, Self>) -> impl IntoElement {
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
            .label(label)
            .dropdown_caret(true)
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

    /// The Project's own Folders, which each Run gets from it, then the
    /// Automation's, which can be removed, then the button that adds one.
    fn folders(&self, draft: &AutomationDraft, cx: &Context<'_, Self>) -> impl IntoElement {
        let project: Option<ProjectInfo> = draft
            .project
            .and_then(|id| self.app.read(cx).projects().get(id).cloned());
        let inherited = project.as_ref().map_or(&[][..], |p| p.folders.as_slice());
        let note = project
            .as_ref()
            .map(|project| format!("From the Project {}", project.name))
            .unwrap_or_default();
        let model = self.model.clone();
        h_flex()
            .flex_wrap()
            .gap_1p5()
            .children(
                inherited.iter().enumerate().map(|(index, folder)| {
                    chip(("project-folder", index), folder, &note, None, cx)
                }),
            )
            .children(
                draft.folders.iter().enumerate().map(|(index, folder)| {
                    chip(("folder", index), folder, "", Some(&self.model), cx)
                }),
            )
            .child(
                Button::new("add-folder")
                    .small()
                    .outline()
                    .icon(IconName::FolderOpen)
                    .label("Add Folder")
                    .on_click(move |_, _, cx| model.update(cx, AutomationModel::add_folder)),
            )
    }

    fn approval_picker(&self, current: ApprovalMode) -> impl IntoElement {
        let model = self.model.clone();
        Button::new("automation-approval")
            .small()
            .outline()
            .label(current.to_string())
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                [ApprovalMode::Ask, ApprovalMode::Auto]
                    .into_iter()
                    .fold(menu, |menu, mode| {
                        let model = model.clone();
                        menu.item(
                            PopupMenuItem::new(mode.to_string())
                                .checked(mode == current)
                                .on_click(move |_, _, cx| {
                                    model.update(cx, |model, cx| {
                                        model.edit(|d| d.approval_mode = mode, cx);
                                    });
                                }),
                        )
                    })
            })
    }

    fn access_picker(&self, current: AccessLevel) -> impl IntoElement {
        let model = self.model.clone();
        Button::new("automation-access")
            .small()
            .outline()
            .label(current.to_string())
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                [
                    AccessLevel::Sandboxed,
                    AccessLevel::FolderAccess,
                    AccessLevel::HomeAccess,
                    AccessLevel::FullAccess,
                ]
                .into_iter()
                .fold(menu, |menu, level| {
                    let model = model.clone();
                    menu.item(
                        PopupMenuItem::new(level.to_string())
                            .checked(level == current)
                            .on_click(move |_, _, cx| {
                                model.update(cx, |model, cx| {
                                    model.edit(|d| d.access = level, cx);
                                });
                            }),
                    )
                })
            })
    }

    /// The Grants the Automation has, which stay as they are until the
    /// daemon can switch them.
    fn grants_picker(grants: Vec<Grant>) -> impl IntoElement {
        Button::new("automation-grants")
            .small()
            .outline()
            .label(match grants.len() {
                0 => "No Grants".to_owned(),
                1 => "1 Grant".to_owned(),
                count => format!("{count} Grants"),
            })
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                let menu = Grant::ALL.into_iter().fold(menu, |menu, grant| {
                    menu.item(
                        PopupMenuItem::new(grant.to_string())
                            .checked(grants.contains(&grant))
                            .disabled(true),
                    )
                });
                menu.separator().item(PopupMenuItem::label(
                    "The daemon can't switch Grants on yet.",
                ))
            })
    }

    /// Delete, with the question before it.
    fn delete_row(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        model.id()?;
        let pending = model.pending();
        let (ask, confirm, cancel) = (self.model.clone(), self.model.clone(), self.model.clone());
        Some(if model.is_confirming_delete() {
            h_flex()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .child("Delete this Automation? Its Runs, and the Tasks they are, stay."),
                )
                .child(
                    Button::new("confirm-delete")
                        .small()
                        .danger()
                        .label("Delete")
                        .on_click(move |_, _, cx| confirm.update(cx, AutomationModel::delete)),
                )
                .child(
                    Button::new("cancel-delete")
                        .small()
                        .outline()
                        .label("Cancel")
                        .on_click(move |_, _, cx| {
                            cancel.update(cx, AutomationModel::cancel_delete);
                        }),
                )
                .into_any_element()
        } else {
            h_flex()
                .child(
                    Button::new("delete-automation")
                        .small()
                        .ghost()
                        .icon(IconName::Delete)
                        .label("Delete Automation")
                        .loading(pending == Some(Pending::Deleting))
                        .disabled(pending.is_some())
                        .on_click(move |_, _, cx| ask.update(cx, AutomationModel::ask_to_delete)),
                )
                .into_any_element()
        })
    }
}

impl Render for AutomationView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let draft = self.model.read(cx).draft().clone();
        let form = v_flex()
            .w_full()
            .max_w(px(FORM_WIDTH))
            .gap_5()
            .p_6()
            .children(self.message(cx))
            .children(self.problem(cx))
            .child(field(
                "Name",
                None,
                Input::new(&self.name).into_any_element(),
                cx,
            ))
            .child(field(
                "Prompt",
                Some("What Claude is asked on every Run."),
                Textarea::new(&self.prompt)
                    .h(px(PROMPT_HEIGHT))
                    .into_any_element(),
                cx,
            ))
            .child(field(
                "Project",
                None,
                h_flex()
                    .child(self.project_picker(&draft, cx))
                    .into_any_element(),
                cx,
            ))
            .child(field(
                "Folders",
                Some("Each Run can reach these, on top of its Project's."),
                self.folders(&draft, cx).into_any_element(),
                cx,
            ))
            .child(field(
                "Access level and Approval mode",
                Some("How far each Run can reach, and whether it asks first. Grants reach past that."),
                h_flex()
                    .gap_2()
                    .child(self.access_picker(draft.access))
                    .child(self.approval_picker(draft.approval_mode))
                    .child(Self::grants_picker(draft.grants.clone()))
                    .into_any_element(),
                cx,
            ))
            .child(self.trigger_section(&draft, cx))
            .children(self.delete_row(cx))
            .child(self.history(cx));
        v_flex().size_full().child(self.header(cx)).child(
            h_flex()
                .id("automation-body")
                .flex_1()
                .min_h_0()
                .justify_center()
                .items_start()
                .overflow_y_scrollbar()
                .child(form),
        )
    }
}

/// A form row: a label over `content`, with an optional hint under it.
fn field(
    label: &'static str,
    hint: Option<&str>,
    content: AnyElement,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .gap_1p5()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
        .child(content)
        .children(hint.map(|hint| {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(hint.to_owned())
        }))
}

/// A button that puts `text` on the clipboard.
fn copy_button(id: &'static str, what: &'static str, text: String) -> impl IntoElement {
    Button::new(id)
        .small()
        .ghost()
        .icon(IconName::Copy)
        .tooltip(format!("Copy the {what}"))
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        })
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
            .text_color(if removable {
                brand()
            } else {
                cx.theme().muted_foreground
            }),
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
