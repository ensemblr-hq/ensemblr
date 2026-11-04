//! The sidebar's Projects: each Project with its Tasks under it, its
//! actions and right-click menu, the box a Project is named or renamed in,
//! and dragging a Project to order them or folding one away. Clicking a
//! Project opens its screen (`ui::project_view`).

use concierge_client::{AccountThing, ProjectInfo};
use concierge_core::{AccountChoice, FolderMode, Name, ProjectId, TaskId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use gpui_component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::confirm::confirm_delete;
use super::task_rows::{DraggedTask, MenuProjects, RowPlace, drag_preview};
use super::{MainWindow, ROW_HEIGHT, placeholder, section};
use crate::model::grants::HELD_BACK;
use crate::model::placement::{MovedKind, next_account};
use crate::model::projects::{DELETION_NOTE, ProjectGroup, deletion_question};
use crate::model::selection::Selection;
use crate::state::app::AppState;
use crate::ui::composer::account_menu::account_icon;
use crate::ui::conflicts::conflict_badge;
use crate::ui::connectors::{CONNECTORS_GLYPH, open_project_connectors};
use crate::ui::folder_mode::READ_ONLY_GLYPH;
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::brand;
use crate::ui::placement::open_move;

/// What the hover group of a Project row is called, so its actions show
/// while the pointer is over it.
const ROW_GROUP: &str = "project-row";

/// A Project row the user is dragging, and what its preview shows.
#[derive(Debug, Clone)]
pub(super) struct DraggedProject {
    id: ProjectId,
    name: SharedString,
}

impl Render for DraggedProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        drag_preview(self.name.clone(), cx)
    }
}

/// The box a new Project is being named in, and the Account it goes in.
pub(super) struct Naming {
    input: Entity<InputState>,
    account: AccountChoice,
    _events: Subscription,
}

/// The box a Project is being renamed in, in place of its row.
pub(super) struct ProjectRenaming {
    project: ProjectId,
    /// The name the row showed, so an unchanged one sends nothing.
    was: String,
    input: Entity<InputState>,
    _events: Subscription,
}

/// What a Project's menus need, taken when its row is drawn.
#[derive(Clone)]
struct ProjectTarget {
    project: ProjectId,
    name: SharedString,
    account: AccountChoice,
    app: Entity<AppState>,
    view: WeakEntity<MainWindow>,
}

impl MainWindow {
    /// The macOS menu bar's New Project: shows the sidebar if it is hidden,
    /// then the box to name a new Project. Nothing happens while the daemon
    /// isn't there, when the sidebar hides its New Project button.
    #[cfg_attr(
        all(not(target_os = "macos"), not(test)),
        expect(dead_code, reason = "only the macOS menu bar asks")
    )]
    pub(crate) fn new_project(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        if !app.connected() {
            return;
        }
        if !app.sidebar_shown() {
            self.app.update(cx, AppState::toggle_sidebar);
        }
        self.start_naming(window, cx);
    }

    /// Shows the box to name a new Project, as the sidebar's "+" does, for
    /// the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn start_naming_project(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.start_naming(window, cx);
    }

    /// Shows the box to name a new Project in the Default Account, with the
    /// cursor in it.
    pub(super) fn start_naming(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.start_naming_in(None, window, cx);
    }

    /// Shows the box to name a new Project in `account`, or in the Default
    /// Account.
    pub(super) fn start_naming_in(
        &mut self,
        account: Option<AccountChoice>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let account = account.unwrap_or_else(|| self.app.read(cx).accounts().default_choice());
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Name the Project"));
        let events =
            cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter { .. } => this.finish_naming(cx),
                    InputEvent::Blur => this.cancel_naming(cx),
                    InputEvent::Change | InputEvent::Focus => {}
                },
            );
        input.update(cx, |input, cx| input.focus(window, cx));
        self.naming = Some(Naming {
            input,
            account,
            _events: events,
        });
        cx.notify();
    }

    /// Creates the Project the box names. A blank name sends nothing and
    /// leaves the box open.
    fn finish_naming(&mut self, cx: &mut Context<'_, Self>) {
        let Some(naming) = &self.naming else {
            return;
        };
        let Ok(name) = Name::new(naming.input.read(cx).value().to_string()) else {
            return;
        };
        let account = naming.account;
        self.naming = None;
        self.app
            .update(cx, |app, cx| app.create_project(name, Some(account), cx));
        cx.notify();
    }

    fn cancel_naming(&mut self, cx: &mut Context<'_, Self>) {
        if self.naming.take().is_some() {
            cx.notify();
        }
    }

    /// The Account a new Project is being named for, while the box is open.
    pub(super) fn naming_account(&self) -> Option<AccountChoice> {
        self.naming.as_ref().map(|naming| naming.account)
    }

    /// Whether the box for a new Project is open for `account`.
    pub(super) fn naming_in(&self, account: AccountChoice) -> bool {
        self.naming
            .as_ref()
            .is_some_and(|naming| naming.account == account)
    }

    /// Moves the new Project to the next place the Machine offers.
    fn next_naming_account(&mut self, cx: &mut Context<'_, Self>) {
        let choices = self.app.read(cx).accounts().choices();
        if let Some(naming) = &mut self.naming {
            naming.account = next_account(naming.account, &choices);
            cx.notify();
        }
    }

    /// Shows the box to rename `project` in place of its row, with its
    /// name selected.
    pub(crate) fn start_renaming_project(
        &mut self,
        project: ProjectId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(was) = self
            .app
            .read(cx)
            .projects()
            .get(project)
            .map(|info| info.name.clone())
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
                        this.finish_renaming_project(cx);
                    }
                    InputEvent::Change | InputEvent::Focus => {}
                },
            );
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.renaming_project = Some(ProjectRenaming {
            project,
            was,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Sends the name the box holds. A blank or unchanged one sends
    /// nothing, and the Project keeps its name; so does a Project deleted
    /// meanwhile.
    pub(super) fn finish_renaming_project(&mut self, cx: &mut Context<'_, Self>) {
        let Some(renaming) = self.renaming_project.take() else {
            return;
        };
        let typed = renaming.input.read(cx).value().trim().to_owned();
        let known = self.app.read(cx).projects().contains(renaming.project);
        if known
            && typed != renaming.was
            && let Ok(name) = Name::new(typed)
        {
            self.app
                .update(cx, |app, cx| app.rename_project(renaming.project, name, cx));
        }
        cx.notify();
    }

    fn cancel_renaming_project(&mut self, cx: &mut Context<'_, Self>) {
        if self.renaming_project.take().is_some() {
            cx.notify();
        }
    }

    /// The Projects section, each Project with its Tasks under it, unless
    /// the user collapsed it: then only the open Task shows under it, if
    /// it's there. A Task dropped on a Project, or on one of its Tasks,
    /// moves into it; a Project dropped on another takes its place.
    ///
    /// Grouped by Account, `account` names the group: its "+" makes the
    /// Project there, and the box for a new Project shows in the group it
    /// goes in.
    pub(super) fn projects_section(
        &self,
        groups: &[&ProjectGroup<'_>],
        selected: Option<TaskId>,
        projects: &MenuProjects,
        account: Option<AccountChoice>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let mut rows: Vec<AnyElement> = self
            .naming
            .as_ref()
            .filter(|naming| account.is_none_or(|account| account == naming.account))
            .map(|naming| self.naming_row(naming, cx))
            .into_iter()
            .collect();
        let layout = self.app.read(cx).layout();
        for group in groups {
            let collapsed = layout.project_collapsed(group.project.id);
            rows.push(self.project_row(group.project, group.holds(selected), collapsed, cx));
            rows.extend(group.shown(collapsed, selected).map(|task| {
                let selected = selected == Some(task.id);
                self.task_row(task, selected, RowPlace::InProject, projects, cx)
            }));
        }
        if rows.is_empty() && account.is_none() {
            rows.push(placeholder(IconName::Folder, "No Projects yet", cx));
        }
        let connected = self.app.read(cx).connected();
        section(
            "Projects",
            Some(
                // One per Account group: its own id, so each keeps its own
                // focus and only the one the keyboard is on wears the ring.
                Button::new(SharedString::from(format!("new-project-{account:?}")))
                    .ghost()
                    .dense()
                    .icon(IconName::Plus)
                    .tooltip("New Project")
                    .when(!connected, Styled::invisible)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_naming_in(account, window, cx);
                    }))
                    .into_any_element(),
            ),
            rows,
            cx,
        )
        .into_any_element()
    }

    /// The box a new Project is named in and, once the Machine has an
    /// Account, the place it goes in under it: a click moves it to the next
    /// place. The line takes no focus, so the box stays open.
    fn naming_row(&self, naming: &Naming, cx: &Context<'_, Self>) -> AnyElement {
        let accounts = self.app.read(cx).accounts().clone();
        let place = accounts.offers_choice().then(|| {
            let next = next_account(naming.account, &accounts.choices());
            let tooltip: SharedString = format!("Click for {}", accounts.name(next)).into();
            h_flex()
                .id("new-project-account")
                .reachable()
                .gap_1p5()
                .px_2()
                .pb_1()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .cursor_pointer()
                .hover(|style| style.text_color(cx.theme().sidebar_foreground))
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| this.next_naming_account(cx)))
                .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                .child(account_icon(naming.account).xsmall())
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(format!("In {}", accounts.name(naming.account))),
                )
        });
        gpui_component::v_flex()
            .child(
                name_box(&naming.input, cx)
                    .on_action(cx.listener(|this, _: &Escape, _, cx| this.cancel_naming(cx))),
            )
            .children(place)
            .into_any_element()
    }

    /// A Project's row. Clicking it opens the Project's screen, and
    /// clicking its folder, a chevron under the pointer, folds its Tasks
    /// away or brings them back; right-click, or the button that shows on
    /// hover and while it holds the open Task, opens its menu. Dragging it
    /// orders the Projects. While it's being renamed, the box takes its
    /// place.
    ///
    /// The row and what hangs off it are identified by the Project, not by
    /// its place in the list, so hover and menu state stay with the Project
    /// when the list changes.
    fn project_row(
        &self,
        project: &ProjectInfo,
        holds_selected: bool,
        collapsed: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = project.id;
        if let Some(renaming) = self
            .renaming_project
            .as_ref()
            .filter(|renaming| renaming.project == id)
        {
            return name_box(&renaming.input, cx)
                .on_action(cx.listener(|this, _: &Escape, _, cx| this.cancel_renaming_project(cx)))
                .into_any_element();
        }
        let row_id = ElementId::from(SharedString::from(format!("project-{id}")));
        let app = self.app.read(cx);
        let open = app.selection() == Some(Selection::Project(id));
        let tooltip = project_tooltip(project);
        let name = SharedString::from(project.name.clone());
        let target = ProjectTarget {
            project: id,
            name: name.clone(),
            account: project.account,
            app: self.app.clone(),
            view: cx.entity().downgrade(),
        };
        let menu_target = target.clone();
        let dragged = DraggedProject {
            id,
            name: name.clone(),
        };
        let (tasks_app, projects_app) = (self.app.clone(), self.app.clone());
        let account = project.account;
        h_flex()
            .id(row_id.clone()).reachable()
            .group(ROW_GROUP)
            // A Task of another Account can't move in: it moves to this
            // Project's Account first (ADR 0097).
            .can_drop(move |dragged, _, _| same_account(dragged, account))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |app, cx| app.select_project(id, cx));
            }))
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .drag_over::<DraggedTask>(|style, _, _, cx| {
                style.bg(cx.theme().sidebar_accent.opacity(0.6))
            })
            .drag_over::<DraggedProject>(|style, _, _, cx| {
                style.bg(cx.theme().sidebar_accent.opacity(0.6))
            })
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                tasks_app.update(cx, |app, cx| app.drop_on_project(dragged.id(), id, cx));
            })
            .on_drop(move |dragged: &DraggedProject, _, cx| {
                projects_app.update(cx, |app, cx| app.drop_project(dragged.id, id, cx));
            })
            .h(px(ROW_HEIGHT))
            .gap_2()
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .when(open, |row| {
                row.bg(cx.theme().sidebar_accent)
                    .text_color(cx.theme().sidebar_accent_foreground)
            })
            .when(!open, |row| {
                row.text_color(cx.theme().sidebar_foreground)
                    .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.4)))
            })
            .child(Self::fold_button(&row_id, id, collapsed, cx))
            .child(
                div()
                    .id((row_id.clone(), "name"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                    .child(name),
            )
            .children(conflict_badge(
                (row_id.clone(), "badge"),
                project,
                &self.app,
                cx,
            ))
            .child(Self::row_actions(
                &row_id,
                !holds_selected && !open,
                menu_target,
                cx,
            ))
            .context_menu(move |menu, _, cx| project_menu(menu, &target, cx))
            .into_any_element()
    }

    /// New Task and the menu's button at the end of a Project's row,
    /// `hidden` until the pointer is over the row. A press or a click on
    /// one is the action's, not the row's: it neither opens the Project nor
    /// drags it.
    fn row_actions(
        row_id: &ElementId,
        hidden: bool,
        target: ProjectTarget,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let app = target.app.read(cx);
        let (blocked, held_back) = (app.start_blocked(), app.new_work_held_back());
        let id = target.project;
        h_flex()
            .id((row_id.clone(), "actions"))
            .gap_0p5()
            .when(hidden, |actions| {
                actions.invisible().group_hover(ROW_GROUP, Styled::visible)
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Button::new((row_id.clone(), "new-task"))
                    .ghost()
                    .dense()
                    .icon(IconName::Plus)
                    .tooltip(if held_back {
                        HELD_BACK
                    } else {
                        "New Task in this Project"
                    })
                    .disabled(blocked)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app.update(cx, |app, cx| app.new_project_task(id, cx));
                    })),
            )
            .child(
                Button::new((row_id.clone(), "menu"))
                    .ghost()
                    .dense()
                    .icon(IconName::Ellipsis)
                    .tooltip("Project actions")
                    .dropdown_menu(move |menu, _, cx| project_menu(menu, &target, cx)),
            )
    }

    /// The folder at the start of `project`'s row, a chevron under the
    /// pointer: a click on it folds the Project's Tasks away or brings them
    /// back. A press or a click on it is its own: it neither opens the
    /// Project nor drags it.
    fn fold_button(
        row_id: &ElementId,
        project: ProjectId,
        collapsed: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        div()
            .id((row_id.clone(), "fold"))
            .reachable()
            .flex_none()
            .tooltip(move |window, cx| {
                Tooltip::new(if collapsed {
                    "Show its Tasks"
                } else {
                    "Fold its Tasks away"
                })
                .build(window, cx)
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.app
                    .update(cx, |app, cx| app.toggle_project(project, cx));
            }))
            .child(disclosure(collapsed, cx))
    }
}

/// The box a Project's name is typed in, with the Project's icon.
fn name_box(input: &Entity<InputState>, cx: &App) -> gpui::Div {
    div().py_0p5().child(
        Input::new(input)
            .dense()
            .prefix(Icon::new(IconName::Folder).small().text_color(brand(cx))),
    )
}

/// The icon at the start of a Project's row: an open folder while its
/// Tasks show, a closed one while they're folded away, and under the
/// pointer the chevron that says what a click does.
fn disclosure(collapsed: bool, cx: &App) -> impl IntoElement {
    let (folder, chevron) = if collapsed {
        (IconName::Folder, IconName::ChevronRight)
    } else {
        (IconName::FolderOpen, IconName::ChevronDown)
    };
    let color = cx.theme().muted_foreground;
    div()
        .relative()
        .flex_none()
        .child(
            div()
                .group_hover(ROW_GROUP, Styled::invisible)
                .child(Icon::new(folder).small().text_color(color)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .invisible()
                .group_hover(ROW_GROUP, Styled::visible)
                .child(Icon::new(chevron).small().text_color(color)),
        )
}

/// A Project's menu, from right-clicking its row or its actions button:
/// open its screen, rename it, open its Instructions or its Connectors,
/// attach a Folder, and delete it.
fn project_menu(menu: PopupMenu, target: &ProjectTarget, cx: &App) -> PopupMenu {
    let project = target.project;
    let held_back = target.app.read(cx).new_work_held_back();
    let view = target.view.clone();
    let screen = target.app.clone();
    let open = PopupMenuItem::new("Open Project")
        .icon(IconName::FolderOpen)
        .on_click(move |_, _, cx| {
            screen.update(cx, |app, cx| app.select_project(project, cx));
        });
    let rename =
        PopupMenuItem::new("Rename")
            .icon(Lucide::Pencil)
            .on_click(move |_, window, cx| {
                let view = view.clone();
                // After the menu has closed and given focus back, so the box
                // keeps it.
                window.defer(cx, move |window, cx| {
                    // The window is gone only when it closed.
                    let _gone = view.update(cx, |this, cx| {
                        this.start_renaming_project(project, window, cx);
                    });
                });
            });
    let instructions = target.app.clone();
    let (folder, read_only_folder) = (target.app.clone(), target.app.clone());
    let (connectors_app, connectors_name) = (target.app.clone(), target.name.clone());
    let connectors = PopupMenuItem::new("Connectors…")
        .icon(CONNECTORS_GLYPH)
        .on_click(move |_, window, cx| {
            let (app, name) = (connectors_app.clone(), connectors_name.clone());
            // After the menu has closed, so the dialog takes the focus.
            window.defer(cx, move |window, cx| {
                open_project_connectors(project, name, app, window, cx);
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
                        move |cx| app.update(cx, |app, cx| app.delete_project(project, cx)),
                        window,
                        cx,
                    );
                });
            });
    let move_to = move_item(target, cx);
    menu.item(open)
        .separator()
        .item(rename)
        .item(
            PopupMenuItem::new("Instructions")
                .icon(IconName::BookOpen)
                .on_click(move |_, _, cx| {
                    instructions.update(cx, |app, cx| app.open_instructions(project, cx));
                }),
        )
        .item(connectors)
        .item(
            PopupMenuItem::new("Attach Folder")
                .icon(Lucide::FolderPlus)
                .disabled(held_back)
                .on_click(move |_, _, cx| {
                    folder.update(cx, |app, cx| {
                        app.attach_project_folder(project, FolderMode::ReadAndWrite, cx);
                    });
                }),
        )
        .item(
            PopupMenuItem::new("Attach Folder read only")
                .icon(READ_ONLY_GLYPH)
                .disabled(held_back)
                .on_click(move |_, _, cx| {
                    read_only_folder.update(cx, |app, cx| {
                        app.attach_project_folder(project, FolderMode::ReadOnly, cx);
                    });
                }),
        )
        .when(held_back, |menu| {
            menu.separator().item(PopupMenuItem::label(HELD_BACK))
        })
        .when_some(move_to, |menu, move_to| menu.separator().item(move_to))
        .separator()
        .item(delete)
}

/// "Move to…", which asks where the Project goes with everything in it,
/// once the Machine has an Account to choose (ADR 0097).
fn move_item(target: &ProjectTarget, cx: &App) -> Option<PopupMenuItem> {
    if !target.app.read(cx).accounts().offers_choice() {
        return None;
    }
    let (project, from) = (target.project, target.account);
    let (app, name) = (target.app.clone(), target.name.clone());
    Some(
        PopupMenuItem::new("Move to…")
            .icon(IconName::Globe)
            .on_click(move |_, window, cx| {
                let (app, name) = (app.clone(), name.clone());
                // After the menu has closed, so the dialog takes the focus.
                window.defer(cx, move |window, cx| {
                    open_move(
                        app,
                        AccountThing::Project { id: project },
                        MovedKind::Project,
                        &name,
                        from,
                        window,
                        cx,
                    );
                });
            }),
    )
}

/// Whether `dragged`, when it is a Task, lives in `account`: only then can
/// it drop on a Project or a Task of that Account. Anything else drops as
/// before.
pub(super) fn same_account(dragged: &dyn std::any::Any, account: AccountChoice) -> bool {
    dragged
        .downcast_ref::<DraggedTask>()
        .is_none_or(|task| task.account() == account)
}

/// The Project's name, then the Folders every Task in it gets, each
/// read-only one said to be.
fn project_tooltip(project: &ProjectInfo) -> SharedString {
    let folders: Vec<String> = project
        .folders
        .iter()
        .map(|folder| {
            if project.read_only.contains(folder) {
                format!("{} · {}", folder.display(), FolderMode::ReadOnly)
            } else {
                folder.display().to_string()
            }
        })
        .collect();
    if folders.is_empty() {
        format!("{}\nNo Folders yet", project.name).into()
    } else {
        format!("{}\n{}", project.name, folders.join("\n")).into()
    }
}

/// The menu beside New Chat: New Cowork task and New Project.
pub(super) fn new_menu(
    view: WeakEntity<MainWindow>,
    app: &Entity<AppState>,
    connected: bool,
    cx: &App,
) -> impl IntoElement {
    let app = app.clone();
    super::raised(Button::new("new-menu"), cx)
        .icon(IconName::ChevronDown)
        .tooltip("More ways to start")
        .disabled(!connected)
        .dropdown_menu(move |menu, _, cx| start_menu(menu, &view, &app, cx))
}

/// The items of the menu beside New Chat: a Cowork task and a Project.
fn start_menu(
    menu: PopupMenu,
    view: &WeakEntity<MainWindow>,
    app: &Entity<AppState>,
    cx: &App,
) -> PopupMenu {
    let (blocked, held_back) = {
        let app = app.read(cx);
        (app.start_blocked(), app.new_work_held_back())
    };
    let cowork = app.clone();
    let naming = view.clone();
    let grouped = app.read(cx).accounts().groups_sidebar();
    let automation = app.clone();
    menu.item(
        PopupMenuItem::new("New Cowork task")
            .icon(IconName::FolderOpen)
            .disabled(blocked)
            .on_click(move |_, _, cx| cowork.update(cx, AppState::new_cowork_task)),
    )
    .item(
        PopupMenuItem::new("New Project")
            .icon(IconName::Folder)
            .on_click(move |_, window, cx| {
                // The window is gone only when it closed.
                let _gone = naming.update(cx, |this, cx| this.start_naming(window, cx));
            }),
    )
    // Grouped by Account, the sidebar has no Automations section of its
    // own to start one from.
    .when(grouped, |menu| {
        menu.item(
            PopupMenuItem::new("New Automation")
                .icon(IconName::Calendar)
                .on_click(move |_, _, cx| {
                    automation.update(cx, AppState::start_new_automation);
                }),
        )
    })
    .when(held_back, |menu| {
        menu.separator().item(PopupMenuItem::label(HELD_BACK))
    })
}

#[cfg(test)]
mod tests;
