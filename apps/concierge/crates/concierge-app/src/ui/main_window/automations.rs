//! The sidebar's Automations: a row for each, with its Project, what starts
//! its Runs and when it runs next, its right-click menu, the box it is
//! renamed in, dragging one to order them, and the button that starts a
//! new one.

use std::rc::Rc;

use concierge_client::{AccountThing, AutomationInfo};
use concierge_core::{AccountChoice, AutomationId, ProjectId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::confirm::confirm_delete;
use super::task_rows::{MenuProjects, drag_preview};
use super::{MainWindow, ROW_HEIGHT, callout, placeholder, section};
use crate::model::automations::{DELETION_NOTE, TriggerKind, deletion_question, summary};
use crate::model::grants::HELD_BACK;
use crate::model::placement::MovedKind;
use crate::model::selection::Selection;
use crate::state::app::AppState;
use crate::state::automation::AutomationModel;
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::{brand, now_ms, trigger_icon};
use crate::ui::placement::open_move;

/// What the Main window asks before it opens something else over the
/// editor's unsaved edits.
const DISCARD_QUESTION: &str = "Save the changes to this Automation?";

/// The height of an Automation's row: its name over what starts it.
const AUTOMATION_ROW_HEIGHT: f32 = 40.;

/// An Automation row the user is dragging, and what its preview shows.
#[derive(Debug, Clone)]
pub(super) struct DraggedAutomation {
    id: AutomationId,
    name: SharedString,
}

impl Render for DraggedAutomation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        drag_preview(self.name.clone(), cx)
    }
}

/// The box an Automation is being renamed in, in place of its row.
pub(super) struct AutomationRenaming {
    automation: AutomationId,
    /// The name the row showed, so an unchanged one sends nothing.
    was: String,
    input: Entity<InputState>,
    _events: Subscription,
}

/// What an Automation's right-click menu needs, taken when its row is
/// drawn.
#[derive(Clone)]
struct AutomationTarget {
    automation: AutomationId,
    name: SharedString,
    enabled: bool,
    project: Option<ProjectId>,
    account: AccountChoice,
    projects: MenuProjects,
    app: Entity<AppState>,
    view: WeakEntity<MainWindow>,
}

impl MainWindow {
    /// The question that stands in the way of opening something else while
    /// the editor holds unsaved edits: save them first, throw them away, or
    /// stay.
    pub(super) fn discard_prompt(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let app = self.app.read(cx);
        if !app.is_asking_to_discard() {
            return None;
        }
        let saving = app.is_saving_to_switch();
        let model = self
            .automation
            .as_ref()
            .map(|(_, view)| view.read(cx).model());
        let can_save = model.is_some_and(|model| model.read(cx).can_save(cx));
        let held_back = model.is_some_and(|model| model.read(cx).held_back(cx));
        let color = cx.theme().warning;
        Some(
            callout(h_flex().id("discard-prompt"), color)
                .child(Icon::new(IconName::TriangleAlert).small().text_color(color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(DISCARD_QUESTION),
                )
                .child(
                    Button::new("keep-editing")
                        .dense()
                        .outline()
                        .label("Keep editing")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app.update(cx, AppState::keep_editing);
                        })),
                )
                .child(
                    Button::new("discard-edits")
                        .dense()
                        .ghost()
                        .text_color(cx.theme().danger)
                        .label("Discard")
                        .disabled(saving)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.app.update(cx, AppState::discard_edits) {
                                window.remove_window();
                            }
                        })),
                )
                .child(
                    Button::new("save-edits")
                        .dense()
                        .primary()
                        .label("Save")
                        .when(held_back, |button| button.tooltip(HELD_BACK))
                        .loading(saving)
                        .disabled(saving || !can_save)
                        .on_click(cx.listener(|this, _, _, cx| this.save_before_leaving(cx))),
                )
                .into_any_element(),
        )
    }

    /// Saves the editor's edits, then opens what the user asked for, or
    /// closes the window. A save that doesn't go through leaves them in the
    /// editor, which says why.
    fn save_before_leaving(&mut self, cx: &mut Context<'_, Self>) {
        let Some(model) = self
            .automation
            .as_ref()
            .map(|(_, view)| view.read(cx).model().clone())
        else {
            return;
        };
        self.app.update(cx, AppState::save_before_switch);
        model.update(cx, AutomationModel::save);
    }

    /// Shows the box to rename `automation` in place of its row, with its
    /// name selected.
    pub(crate) fn start_renaming_automation(
        &mut self,
        automation: AutomationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(was) = self
            .app
            .read(cx)
            .automations()
            .get(automation)
            .map(|info| info.spec.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(was.clone()));
        let events =
            cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    // Clicking away keeps the name, as Enter does.
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        this.finish_renaming_automation(cx);
                    }
                    InputEvent::Change | InputEvent::Focus => {}
                },
            );
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.renaming_automation = Some(AutomationRenaming {
            automation,
            was,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Sends the name the box holds. A blank or unchanged one sends
    /// nothing, and the Automation keeps its name; so does an Automation
    /// deleted meanwhile.
    pub(super) fn finish_renaming_automation(&mut self, cx: &mut Context<'_, Self>) {
        let Some(renaming) = self.renaming_automation.take() else {
            return;
        };
        let name = renaming.input.read(cx).value().trim().to_owned();
        if !name.is_empty() && name != renaming.was {
            self.app.update(cx, |app, cx| {
                app.rename_automation(renaming.automation, name, cx);
            });
        }
        cx.notify();
    }

    fn cancel_renaming_automation(&mut self, cx: &mut Context<'_, Self>) {
        if self.renaming_automation.take().is_some() {
            cx.notify();
        }
    }

    /// The Automations section, in the order the daemon lists them.
    ///
    /// Grouped by Account, `group` holds the group's own Automations and
    /// whether the unsaved new one shows there: the section then lists only
    /// those, with no placeholder and no "New Automation" row, which the menu
    /// beside New Chat stands in for.
    pub(super) fn automations_section(
        &self,
        group: Option<(&[&AutomationInfo], bool)>,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let app = self.app.read(cx);
        let selection = app.selection();
        let connected = app.connected();
        let now = now_ms();
        let mut rows: Vec<AnyElement> = Vec::new();
        let new_here = group.is_none_or(|(_, new_here)| new_here);
        if new_here && matches!(selection, Some(Selection::NewAutomation(_))) {
            rows.push(new_row(cx));
        }
        let listed: Vec<&AutomationInfo> = match group {
            Some((automations, _)) => automations.to_vec(),
            None => app.automations().iter().collect(),
        };
        rows.extend(listed.into_iter().map(|info| {
            let open = selection == Some(Selection::Automation(info.id));
            self.automation_row(info, open, now, projects, cx)
        }));
        if group.is_some() {
            return section("Automations", None, rows, cx).into_any_element();
        }
        if rows.is_empty() {
            rows.push(placeholder(Lucide::Zap, "No Automations yet", cx));
        }
        rows.push(
            h_flex()
                .id("new-automation")
                .reachable()
                .h(px(ROW_HEIGHT))
                .gap_2()
                .px_2()
                .rounded_md()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .when(connected, |row| {
                    row.cursor_pointer()
                        .hover(|style| {
                            style
                                .bg(cx.theme().sidebar_accent.opacity(0.6))
                                .text_color(cx.theme().sidebar_foreground)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app.update(cx, AppState::start_new_automation);
                        }))
                })
                .when(!connected, |row| row.opacity(0.5))
                .child(Icon::new(IconName::Plus).small())
                .child("New Automation")
                .into_any_element(),
        );
        section("Automations", None, rows, cx).into_any_element()
    }

    /// What `info`'s right-click menu needs.
    fn automation_target(
        &self,
        info: &AutomationInfo,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> AutomationTarget {
        AutomationTarget {
            automation: info.id,
            name: info.spec.name.clone().into(),
            enabled: info.enabled,
            project: info.spec.project,
            account: info.account,
            projects: Rc::clone(projects),
            app: self.app.clone(),
            view: cx.entity().downgrade(),
        }
    }

    /// An Automation's row: its name over its Project and how it stands,
    /// dimmed while it is turned off. Right-click opens its menu; dragging
    /// it orders the Automations. While it's being renamed, the box takes
    /// its place.
    ///
    /// The row is identified by the Automation, not its place in the list,
    /// so hover and menu state stay with it when the list changes.
    fn automation_row(
        &self,
        info: &AutomationInfo,
        open: bool,
        now: u64,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = info.id;
        if let Some(renaming) = self
            .renaming_automation
            .as_ref()
            .filter(|renaming| renaming.automation == id)
        {
            return div()
                .py_1()
                .on_action(
                    cx.listener(|this, _: &Escape, _, cx| this.cancel_renaming_automation(cx)),
                )
                .child(Input::new(&renaming.input).dense())
                .into_any_element();
        }
        let kind = TriggerKind::of(&info.spec.trigger);
        let line = summary(info, project_name(info, projects), now);
        let row_id = ElementId::from(SharedString::from(format!("automation-{id}")));
        let muted = cx.theme().muted_foreground;
        let second = if line.problem.is_some() {
            cx.theme().warning
        } else {
            muted
        };
        let name = SharedString::from(info.spec.name.clone());
        let dragged = DraggedAutomation {
            id,
            name: name.clone(),
        };
        let target = self.automation_target(info, projects, cx);
        let app = self.app.clone();
        // A problem takes one short line with its sign, the whole of it in
        // the tooltip; the Automation's screen says what to do about it.
        let said = line.problem.clone().map(SharedString::from);
        h_flex()
            .id(row_id)
            .reachable()
            .h(px(AUTOMATION_ROW_HEIGHT))
            .when_some(said, |row, said| {
                row.tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
            })
            .gap_2()
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .when(open, |row| {
                row.bg(cx.theme().sidebar_accent)
                    .text_color(cx.theme().sidebar_accent_foreground)
            })
            .when(!open, |row| {
                row.text_color(cx.theme().sidebar_foreground)
                    .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.6)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |app, cx| app.select_automation(id, cx));
            }))
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .drag_over::<DraggedAutomation>(|style, _, _, cx| {
                style.bg(cx.theme().sidebar_accent.opacity(0.6))
            })
            .on_drop(move |dragged: &DraggedAutomation, _, cx| {
                app.update(cx, |app, cx| app.drop_automation(dragged.id, id, cx));
            })
            .child(
                Icon::new(trigger_icon(kind))
                    .small()
                    .text_color(if info.armed {
                        cx.theme().sidebar_foreground
                    } else {
                        muted
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_body()
                            .when(open, |name| name.font_weight(FontWeight::MEDIUM))
                            .when(!info.enabled, |name| name.text_color(muted))
                            .child(name),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .min_w_0()
                            .text_small()
                            .text_color(second)
                            .when(line.problem.is_some(), |text| {
                                text.child(Icon::new(IconName::TriangleAlert).xsmall().flex_none())
                            })
                            .child(div().min_w_0().truncate().child(line.text)),
                    ),
            )
            .context_menu(move |menu, window, cx| automation_menu(menu, &target, window, cx))
            .into_any_element()
    }
}

/// The name of `info`'s Project, when it has one the sidebar knows.
fn project_name<'a>(info: &AutomationInfo, projects: &'a MenuProjects) -> Option<&'a str> {
    let project = info.spec.project?;
    projects
        .iter()
        .find(|(known, _)| *known == project)
        .map(|(_, name)| name.as_ref())
}

/// An Automation's right-click menu: rename it, turn it off or on, move it
/// into a Project or out of one, and delete it.
fn automation_menu(
    menu: PopupMenu,
    target: &AutomationTarget,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let automation = target.automation;
    let held_back = target.app.read(cx).new_work_held_back();
    let view = target.view.clone();
    let rename = PopupMenuItem::new("Rename")
        .icon(Lucide::Pencil)
        .disabled(held_back)
        .on_click(move |_, window, cx| {
            let view = view.clone();
            // After the menu has closed and given focus back, so the box
            // keeps it.
            window.defer(cx, move |window, cx| {
                // The window is gone only when it closed.
                let _gone = view.update(cx, |this, cx| {
                    this.start_renaming_automation(automation, window, cx);
                });
            });
        });
    let app = target.app.clone();
    let enabled = target.enabled;
    let switch = PopupMenuItem::new(if enabled { "Disable" } else { "Enable" })
        .icon(if enabled { Lucide::Pause } else { Lucide::Play })
        // Turning one off stays possible.
        .disabled(held_back && !enabled)
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| {
                app.switch_automation(automation, !enabled, cx);
            });
        });
    let moves = target.clone();
    // Only an Automation outside a Project moves on its own; one in a
    // Project moves with it.
    let offers_move = target.project.is_none() && target.app.read(cx).accounts().offers_choice();
    let (move_app, move_name, from) = (target.app.clone(), target.name.clone(), target.account);
    let move_to = PopupMenuItem::new("Move to Account…")
        .icon(Lucide::ArrowRightLeft)
        .on_click(move |_, window, cx| {
            let (app, name) = (move_app.clone(), move_name.clone());
            // After the menu has closed, so the dialog takes the focus.
            window.defer(cx, move |window, cx| {
                open_move(
                    app,
                    AccountThing::Automation { id: automation },
                    MovedKind::Automation,
                    &name,
                    from,
                    window,
                    cx,
                );
            });
        });
    let (app, name) = (target.app.clone(), target.name.clone());
    let delete =
        PopupMenuItem::new("Delete…")
            .icon(Lucide::Trash)
            .on_click(move |_, window, cx| {
                let (app, name) = (app.clone(), name.clone());
                // After the menu has closed, so the question takes the focus.
                window.defer(cx, move |window, cx| {
                    confirm_delete(
                        deletion_question(&name).into(),
                        DELETION_NOTE.into(),
                        move |cx| {
                            app.update(cx, |app, cx| {
                                app.delete_automation_from_sidebar(automation, cx);
                            });
                        },
                        window,
                        cx,
                    );
                });
            });
    menu.item(rename)
        .item(switch)
        .separator()
        .submenu_with_icon(
            Some(Icon::new(Lucide::FolderInput)),
            "Move to Project",
            window,
            cx,
            move |menu, _, _| project_menu(menu, &moves, held_back),
        )
        .when(offers_move, |menu| menu.item(move_to))
        .when(held_back, |menu| {
            menu.separator().item(PopupMenuItem::label(HELD_BACK))
        })
        .separator()
        .item(delete)
}

/// The Projects an Automation's Runs can go into, and none, with the one it
/// has checked.
fn project_menu(menu: PopupMenu, target: &AutomationTarget, held_back: bool) -> PopupMenu {
    let automation = target.automation;
    let app = target.app.clone();
    let mut menu = menu.scrollable(true).item(
        PopupMenuItem::new("No Project")
            .checked(target.project.is_none())
            .disabled(held_back)
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.move_automation(automation, None, cx));
            }),
    );
    if target.projects.is_empty() {
        return menu;
    }
    menu = menu.separator();
    for (project, name) in target.projects.iter() {
        let project = *project;
        let app = target.app.clone();
        menu = menu.item(
            PopupMenuItem::new(name.clone())
                .icon(IconName::Folder)
                .checked(target.project == Some(project))
                .disabled(held_back)
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| {
                        app.move_automation(automation, Some(project), cx);
                    });
                }),
        );
    }
    menu
}

/// The row of the Automation being written, until it is saved.
fn new_row(cx: &Context<'_, MainWindow>) -> AnyElement {
    h_flex()
        .h(px(AUTOMATION_ROW_HEIGHT))
        .gap_2()
        .px_2()
        .rounded_md()
        .bg(cx.theme().sidebar_accent)
        .text_color(cx.theme().sidebar_accent_foreground)
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(IconName::Plus).small().text_color(brand(cx)))
        .child("New Automation")
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        AutomationInfo, AutomationSpec, TaskInfo, TaskListEvent, TaskStatus, TriggerSpec,
    };
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};

    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::ui::main_window::MainWindow;

    fn automation_id() -> AutomationId {
        "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
    }

    fn task_id() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
    }

    fn automation() -> AutomationInfo {
        AutomationInfo {
            id: automation_id(),
            slug: "receipts".to_owned(),
            spec: AutomationSpec {
                name: "Receipts".to_owned(),
                prompt: "Sort the new receipts".to_owned(),
                project: None,
                folders: Vec::new(),
                read_only: Vec::new(),
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Ask,
                trigger: TriggerSpec::TerminalCommand,
                machines: None,
            },
            machine_names: Vec::new(),
            runs_here: true,
            enabled: true,
            armed: true,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
            account: concierge_core::AccountChoice::ThisMachineOnly,
        }
    }

    fn run_task() -> TaskInfo {
        TaskInfo {
            id: task_id(),
            title: Some("Sort the new receipts".to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
        }
    }

    #[gpui::test]
    fn the_content_pane_follows_what_the_sidebar_opens(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![run_task()])),
                cx,
            );
            app.automations_loaded(vec![automation()], cx);
        });
        let mut main: Option<Entity<MainWindow>> = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();
        let panes = |cx: &gpui::VisualTestContext| {
            main.read_with(cx, |main, _| {
                (main.automation_view().is_some(), main.task_view().is_some())
            })
        };
        assert_eq!(panes(cx), (false, false));

        app.update(cx, AppState::start_new_automation);
        cx.run_until_parked();
        assert_eq!(panes(cx), (true, false));

        app.update(cx, |app, cx| app.select_automation(automation_id(), cx));
        cx.run_until_parked();
        assert_eq!(panes(cx), (true, false));

        // A Run is a Task: choosing one in the history opens it.
        app.update(cx, |app, cx| app.select(Some(task_id()), cx));
        cx.run_until_parked();
        assert_eq!(panes(cx), (false, true));
    }

    #[gpui::test]
    fn a_blank_or_unchanged_automation_name_sends_nothing_and_a_new_one_goes_out(
        cx: &mut TestAppContext,
    ) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| app.automations_loaded(vec![automation()], cx));
        let mut main: Option<Entity<MainWindow>> = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();
        let rename = |value: &'static str, cx: &mut gpui::VisualTestContext| {
            main.update_in(cx, |main, window, cx| {
                main.start_renaming_automation(automation_id(), window, cx);
            });
            let input = main.read_with(cx, |main, _| {
                main.renaming_automation.as_ref().unwrap().input.clone()
            });
            input.update_in(cx, |input, window, cx| input.set_value(value, window, cx));
            main.update(cx, MainWindow::finish_renaming_automation);
            assert!(main.read_with(cx, |main, _| main.renaming_automation.is_none()));
        };

        rename("   ", cx);
        rename(" Receipts ", cx);
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            None
        );

        // The new name went to the daemon, which isn't there.
        rename("Tax receipts", cx);
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            Some("Can't reach Concierge in the background.".to_owned())
        );
    }
}
