//! The sidebar's Task rows: the pinned Tasks, each Task's right-click
//! menu, which also opens its Scratch and its Project's directory in the
//! file manager, the box a Task is renamed in, and dragging a Task to pin
//! it, order a list or move it into a Project.

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::rc::Rc;

use concierge_client::{AccountThing, TaskInfo};
use concierge_core::{AccountChoice, ProjectId, TaskId};
use ensemblr_ui::menu::{Menu, Row};
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, WeakEntity, Window, div, px,
};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _};

use super::confirm::confirm_delete_task;
use super::projects::same_account;
use super::sidebar_row::{SidebarRow, rename_box};
use super::{MainWindow, placeholder, section, status_mark};
use crate::model::file_menu::TaskPlace;
use crate::model::placement::MovedKind;
use crate::model::storage::deletion::Deletion;
use crate::model::tasks;
use crate::state::app::AppState;
use crate::ui::composer::account_menu::account_icon;
use crate::ui::folders::{OPEN_SCRATCH, place_icon};
use crate::ui::placement::open_move;
use crate::words::{tr, tr_with};

/// A Task row the user is dragging, and what its preview shows.
#[derive(Debug, Clone)]
pub(super) struct DraggedTask {
    id: TaskId,
    title: SharedString,
    account: AccountChoice,
}

impl DraggedTask {
    /// The Task.
    pub(super) const fn id(&self) -> TaskId {
        self.id
    }

    /// Where the Task lives: it drops only among the things of that
    /// Account.
    pub(super) const fn account(&self) -> AccountChoice {
        self.account
    }
}

impl Render for DraggedTask {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        drag_preview(self.title.clone(), cx)
    }
}

/// What follows the pointer while a sidebar row is dragged: its title.
pub(super) fn drag_preview(title: SharedString, cx: &App) -> impl IntoElement {
    div()
        .max_w(px(220.))
        .px_2()
        .py_1()
        .rounded_md()
        .truncate()
        .text_body()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .shadow_md()
        .child(title)
}

/// Where a Task row sits, which says what a Task dropped on it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowPlace {
    /// Among the pinned Tasks: a Task dropped on it is pinned in its place.
    Pinned,
    /// Under a Project: a Task dropped on it moves into the Project, in its
    /// place.
    InProject,
    /// Among the Tasks that stand alone: a Task dropped on it leaves its
    /// Project, in its place.
    Standalone,
}

/// The box a Task is being renamed in, in place of its row.
pub(super) struct Renaming {
    task: TaskId,
    /// The title the row showed, so an unchanged one sends nothing.
    was: String,
    input: Entity<InputState>,
    _events: Subscription,
}

/// The Projects a Task can move into, by name, as its menu lists them.
/// Taken once each time the sidebar is drawn and shared by every row.
pub(super) type MenuProjects = Rc<[(ProjectId, SharedString)]>;

/// What a Task's right-click menu needs, taken when its row is drawn.
#[derive(Clone)]
struct MenuTarget {
    task: TaskId,
    title: SharedString,
    pinned: bool,
    project: Option<ProjectId>,
    account: AccountChoice,
    projects: MenuProjects,
    app: Entity<AppState>,
    view: WeakEntity<MainWindow>,
}

impl MainWindow {
    /// Shows the box to rename `task` in place of its row, with its title
    /// selected.
    pub(crate) fn start_renaming(
        &mut self,
        task: TaskId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(was) = self
            .app
            .read(cx)
            .tasks()
            .get(task)
            .map(|info| tasks::title(info).to_owned())
        else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(was.clone()));
        let events =
            cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    // Clicking away keeps the title, as Enter does.
                    InputEvent::PressEnter { .. } | InputEvent::Blur => this.finish_renaming(cx),
                    InputEvent::Change | InputEvent::Focus => {}
                },
            );
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.renaming = Some(Renaming {
            task,
            was,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Sends the title the box holds. A blank or unchanged one sends
    /// nothing, and the Task keeps its title; so does a Task deleted
    /// meanwhile.
    pub(super) fn finish_renaming(&mut self, cx: &mut Context<'_, Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        let title = renaming.input.read(cx).value().trim().to_owned();
        let known = self.app.read(cx).tasks().get(renaming.task).is_some();
        if known && !title.is_empty() && title != renaming.was {
            self.app
                .update(cx, |app, cx| app.rename_task(renaming.task, title, cx));
        }
        cx.notify();
    }

    fn cancel_renaming(&mut self, cx: &mut Context<'_, Self>) {
        if self.renaming.take().is_some() {
            cx.notify();
        }
    }

    /// The pinned Tasks, in their order, or nothing when none is pinned:
    /// the first is pinned from its menu. A Task dropped on the section
    /// goes below them all, one dropped on a row takes its place.
    ///
    /// The section doesn't appear for a drag, which would push every row
    /// below it down under the pointer.
    pub(super) fn pinned_section(
        &self,
        pinned: &[&TaskInfo],
        selected: Option<TaskId>,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        if pinned.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = pinned
            .iter()
            .map(|task| {
                let selected = selected == Some(task.id);
                self.task_row(task, selected, RowPlace::Pinned, projects, cx)
            })
            .collect();
        let app = self.app.clone();
        Some(
            drop_target(div().id("pinned"), cx)
                .on_drop(move |dragged: &DraggedTask, _, cx| {
                    app.update(cx, |app, cx| app.drop_on_pinned(dragged.id, None, cx));
                })
                .child(section(tr("main-window-tasks-pinned"), None, rows, cx))
                .into_any_element(),
        )
    }

    /// The Tasks that stand alone. A Task dropped on the section leaves its
    /// Project and is no longer pinned.
    ///
    /// Grouped by Account, `account` names the group: only its own Tasks
    /// drop on it, and an empty one shows nothing.
    pub(super) fn tasks_section(
        &self,
        standalone: &[&TaskInfo],
        selected: Option<TaskId>,
        projects: &MenuProjects,
        account: Option<AccountChoice>,
        headed: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let rows: Vec<AnyElement> = if standalone.is_empty() && account.is_none() {
            vec![placeholder(
                IconName::Inbox,
                tr("main-window-tasks-none"),
                cx,
            )]
        } else {
            standalone
                .iter()
                .map(|task| {
                    let selected = selected == Some(task.id);
                    self.task_row(task, selected, RowPlace::Standalone, projects, cx)
                })
                .collect()
        };
        let app = self.app.clone();
        let id = account.map_or_else(
            || ElementId::from("tasks"),
            |account| ElementId::from(SharedString::from(format!("tasks-{account}"))),
        );
        drop_target(div().id(id), cx)
            .can_drop(move |dragged, _, _| {
                account.is_none_or(|account| same_account(dragged, account))
            })
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                app.update(cx, |app, cx| app.drop_on_tasks(dragged.id, cx));
            })
            .map(|target| {
                if headed {
                    target.child(section(tr("main-window-tasks-heading"), None, rows, cx))
                } else {
                    target.child(ensemblr_ui::nav_row::list().children(rows))
                }
            })
            .into_any_element()
    }

    /// A Task's row. Right-click opens its menu; dragging it pins it,
    /// orders a list or moves it into a Project. While it's being renamed,
    /// the box takes its place.
    ///
    /// The row is identified by its Task, not by its place in the list, so
    /// its menu stays with the Task when the list changes.
    pub(super) fn task_row(
        &self,
        task: &TaskInfo,
        selected: bool,
        place: RowPlace,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        if let Some(renaming) = self
            .renaming
            .as_ref()
            .filter(|renaming| renaming.task == task.id)
        {
            return rename_box(Input::new(&renaming.input), None)
                .on_action(cx.listener(|this, _: &Escape, _, cx| this.cancel_renaming(cx)))
                .into_any_element();
        }
        let id = task.id;
        let title = tasks::title(task).to_owned();
        let row_id = ElementId::from(SharedString::from(format!("task-{id}")));
        let dragged = DraggedTask {
            id,
            title: title.clone().into(),
            account: task.account,
        };
        let target = MenuTarget {
            task: id,
            title: title.clone().into(),
            pinned: task.pinned.is_some(),
            project: task.project,
            account: task.account,
            projects: Rc::clone(projects),
            app: self.app.clone(),
            view: cx.entity().downgrade(),
        };
        let app = self.app.clone();
        let accounts = self.app.read(cx).accounts().clone();
        // Pinned Tasks stay together above the Account groups, so each says
        // where it lives.
        let mark = (place == RowPlace::Pinned && accounts.groups_sidebar()).then(|| {
            let name: SharedString = accounts.name(task.account).into();
            div()
                .id((row_id.clone(), "account"))
                .flex_none()
                .tip(name.clone())
                .child(
                    account_icon(task.account)
                        .xsmall()
                        .text_color(cx.theme().muted_foreground),
                )
                .into_any_element()
        });
        let account = task.account;
        SidebarRow::new(title)
            .selected(selected)
            .trailing(mark.into_iter().chain(status_mark(&task.status, cx)))
            .render(row_id, cx)
            // Moving into a list of another Account's isn't a drop (ADR 0097).
            .when(place != RowPlace::Pinned, |row| {
                row.can_drop(move |dragged, _, _| same_account(dragged, account))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |app, cx| app.select(Some(id), cx));
            }))
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .drag_over::<DraggedTask>({
                let app = app.clone();
                move |style, dragged, _, cx| {
                    let pinned = place == RowPlace::Pinned;
                    match app.read(cx).drop_lands_below(dragged.id, id, pinned) {
                        Some(below) => drop_line(style, below, cx),
                        None => style,
                    }
                }
            })
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                app.update(cx, |app, cx| match place {
                    RowPlace::Pinned => app.drop_on_pinned(dragged.id, Some(id), cx),
                    RowPlace::InProject | RowPlace::Standalone => {
                        app.drop_on_task(dragged.id, id, cx);
                    }
                });
            })
            .context_menu(move |menu, window, cx| task_menu(menu, &target, window, cx))
            .into_any_element()
    }

    /// The Projects every Task's menu lists, by name.
    pub(super) fn menu_projects(&self, cx: &Context<'_, Self>) -> MenuProjects {
        self.app
            .read(cx)
            .projects()
            .iter()
            .map(|project| (project.id, SharedString::from(project.name.clone())))
            .collect()
    }
}

/// The line a dragged Task would land beside, along the top or, with
/// `below`, the bottom of the row it is over. The row has a fixed height,
/// so the border takes nothing from the rows around it.
fn drop_line(style: StyleRefinement, below: bool, cx: &App) -> StyleRefinement {
    let line = style.border_color(cx.theme().primary);
    if below {
        line.border_b_2()
    } else {
        line.border_t_2()
    }
}

/// `element` lit up while a dragged Task is over it.
fn drop_target<E: Styled + gpui::InteractiveElement>(element: E, cx: &App) -> E {
    // The hover fill, as the Task list's rows say a drop shows.
    let lit = Fill::Hover.on_sidebar(cx);
    element
        .rounded_md()
        .drag_over::<DraggedTask>(move |style, _, _, _| style.bg(lit))
}

/// A Task's right-click menu: rename it, pin or unpin it, open its Scratch
/// and its Project's directory, move it into a Project or out of one, and
/// delete it.
fn task_menu(
    menu: PopupMenu,
    target: &MenuTarget,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let task = target.task;
    let view = target.view.clone();
    let rename = Row::new(tr("main-window-rename"))
        .icon(Lucide::Pencil)
        .on_click(move |_, window, cx| {
            let view = view.clone();
            // After the menu has closed and given focus back, so the box
            // keeps it.
            window.defer(cx, move |window, cx| {
                // The window is gone only when it closed.
                let _gone = view.update(cx, |this, cx| this.start_renaming(task, window, cx));
            });
        });
    let app = target.app.clone();
    let pin = if target.pinned {
        Row::new(tr("main-window-task-unpin"))
            .icon(Lucide::PinOff)
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.unpin_task(task, cx)))
    } else {
        Row::new(tr("main-window-task-pin"))
            .icon(Lucide::Pin)
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.pin_task(task, None, cx)))
    };
    let moves = target.clone();
    let (app, title) = (target.app.clone(), target.title.clone());
    let delete = Row::new(tr("main-window-delete"))
        .icon(Lucide::Trash)
        .danger()
        .on_click(move |_, window, cx| {
            let (app, title) = (app.clone(), title.clone());
            // After the menu has closed, so the question takes the focus.
            window.defer(cx, move |window, cx| {
                ask_to_delete(app, task, title, window, cx);
            });
        });
    // Only a Task outside a Project moves on its own; one in a Project
    // moves with it.
    let offers_move = target.project.is_none() && target.app.read(cx).accounts().offers_choice();
    let (move_app, move_title, from) = (target.app.clone(), target.title.clone(), target.account);
    let move_to = Row::new(tr("main-window-move-to-account"))
        .icon(Lucide::ArrowRightLeft)
        .on_click(move |_, window, cx| {
            let (app, title) = (move_app.clone(), move_title.clone());
            // After the menu has closed, so the dialog takes the focus.
            window.defer(cx, move |window, cx| {
                open_move(
                    app,
                    AccountThing::Task { id: task },
                    MovedKind::Task,
                    &title,
                    from,
                    window,
                    cx,
                );
            });
        });
    // Three groups: the Task itself, where it is and where it goes, and
    // Delete apart.
    let places = places_rows(target, cx);
    let rows = Menu::new()
        .row(rename)
        .row(pin)
        .separator()
        .rows(places)
        .submenu(
            tr("main-window-move-to-project"),
            Some(Icon::new(Lucide::FolderInput)),
            window,
            cx,
            |rows| project_rows(rows, &moves),
        )
        .rows(offers_move.then_some(move_to));
    rows.row(delete).build(menu, window, cx)
}

/// The rows that open the Task's Scratch, and its Project's directory when
/// it is in a Project, in the file manager.
fn places_rows(target: &MenuTarget, cx: &App) -> Vec<Row> {
    let task = target.task;
    let places = [
        Some((TaskPlace::Scratch, OPEN_SCRATCH.get())),
        target.project.map(|_| {
            (
                TaskPlace::ProjectDirectory,
                tr("main-window-task-open-project-directory"),
            )
        }),
    ];
    places
        .into_iter()
        .flatten()
        .map(|(place, label)| {
            let app = target.app.clone();
            Row::new(label)
                .icon(place_icon(&place, cx))
                .on_click(move |_, window, cx| {
                    let place = place.clone();
                    app.update(cx, |app, cx| app.open_task_place(task, place, window, cx));
                })
        })
        .collect()
}

/// The Projects a Task can move into, its own checked, and a way out of
/// its Project when it's in one.
fn project_rows(rows: Menu, target: &MenuTarget) -> Menu {
    let task = target.task;
    if target.projects.is_empty() {
        return rows.row(Row::new(tr("main-window-task-no-projects")).disabled(true));
    }
    let rows = target.projects.iter().fold(rows, |rows, (project, name)| {
        let project = *project;
        let app = target.app.clone();
        rows.row(
            Row::new(name.clone())
                .icon(Lucide::Box)
                .checked(target.project == Some(project))
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.move_task(task, Some(project), cx));
                }),
        )
    });
    if target.project.is_none() {
        return rows;
    }
    let app = target.app.clone();
    // It moves the Task out, it destroys nothing: a plain row.
    rows.separator().row(
        Row::new(tr("main-window-task-remove-from-project"))
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.move_task(task, None, cx))),
    )
}

/// Asks whether to delete `task`, once the daemon said whether it is a Run
/// and what it keeps on disk. Neither answer holds the question up for
/// long: without them, it is the plain question.
fn ask_to_delete(
    app: Entity<AppState>,
    task: TaskId,
    title: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let (note, storage) = app.update(cx, |app, cx| {
        (app.run_deletion_note(task, cx), app.task_storage(task, cx))
    });
    window
        .spawn(cx, async move |cx| {
            let (note, storage) = (note.await, storage.await);
            let _closed = cx.update(|window, cx| {
                confirm_delete_task(
                    tr_with(
                        "main-window-task-delete-question",
                        &[("title", title.as_ref().into())],
                    )
                    .into(),
                    storage.as_ref().map(Deletion::of),
                    note.as_deref(),
                    move |trash, cx| app.update(cx, |app, cx| app.delete_task(task, trash, cx)),
                    window,
                    cx,
                );
            });
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};

    use super::MainWindow;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn task() -> TaskInfo {
        TaskInfo {
            id: TASK.parse().unwrap(),
            title: Some("Receipts".to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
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
            ensemblr_projects: Vec::new(),
        }
    }

    #[gpui::test]
    fn a_blank_or_unchanged_title_sends_nothing_and_a_new_one_goes_out(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
                cx,
            );
        });
        let mut main: Option<Entity<MainWindow>> = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();
        let id: TaskId = TASK.parse().unwrap();
        let rename = |value: &'static str, cx: &mut gpui::VisualTestContext| {
            main.update_in(cx, |main, window, cx| main.start_renaming(id, window, cx));
            let input = main.read_with(cx, |main, _| main.renaming.as_ref().unwrap().input.clone());
            input.update_in(cx, |input, window, cx| input.set_value(value, window, cx));
            main.update(cx, MainWindow::finish_renaming);
            assert!(main.read_with(cx, |main, _| main.renaming.is_none()));
        };

        rename("   ", cx);
        rename(" Receipts ", cx);
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            None
        );

        // The new title went to the daemon, which isn't there.
        rename("Tax receipts", cx);
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            Some("Can't reach Concierge in the background.".to_owned())
        );
    }

    #[gpui::test]
    fn a_projects_tasks_start_their_titles_under_its_name(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        let project: concierge_core::ProjectId =
            "0190f0e2-6c1e-7b1a-9f00-0000000000bb".parse().unwrap();
        let inside = TaskInfo {
            project: Some(project),
            ..task()
        };
        let pinned = TaskInfo {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000002".parse().unwrap(),
            title: Some("Pinned".to_owned()),
            pinned: Some(0),
            ..task()
        };
        app.update(cx, |app, cx| {
            app.show_connected();
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![inside, pinned])),
                cx,
            );
            app.projects_loaded(
                vec![concierge_client::ProjectInfo {
                    id: project,
                    name: "Taxes".to_owned(),
                    folders: Vec::new(),
                    read_only: Vec::new(),
                    places: Vec::new(),
                    conflicts: Vec::new(),
                    account: concierge_core::AccountChoice::ThisMachineOnly,
                    ensemblr_projects: Vec::new(),
                }],
                cx,
            );
        });
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            gpui::base::Root::new(view, window, cx)
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        let project = cx.debug_bounds("sidebar-title-Taxes").unwrap().left();
        let nested = cx.debug_bounds("sidebar-title-Receipts").unwrap().left();
        let pinned = cx.debug_bounds("sidebar-title-Pinned").unwrap().left();

        assert_eq!(nested, project);
        assert_eq!(pinned, project);
    }

    #[test]
    fn deleting_a_task_adds_what_its_run_keeps_only_for_a_run() {
        use crate::model::storage::deletion::description;

        assert!(!description(None, None).contains("Run history"));
        let note = crate::model::automations::run_deletion_note("Receipts");
        let description = description(None, Some(&note));
        assert!(description.starts_with("Its conversation goes"));
        assert!(description.ends_with("Run history keeps the Run, without its conversation."));
    }
}
