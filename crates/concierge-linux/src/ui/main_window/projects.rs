//! The sidebar's Projects: each Project with its Tasks under it, its
//! actions, and the box a new Project is named in.

use concierge_client::ProjectInfo;
use concierge_core::{Name, ProjectId, TaskId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::task_rows::{DraggedTask, MenuProjects, RowPlace};
use super::{MainWindow, ROW_HEIGHT, placeholder, section};
use crate::model::projects::ProjectGroup;
use crate::state::app::AppState;
use crate::ui::parts::brand;

/// What the hover group of a Project row is called, so its actions show
/// while the pointer is over it.
const ROW_GROUP: &str = "project-row";

/// The box a new Project is being named in.
pub(super) struct Naming {
    input: Entity<InputState>,
    _events: Subscription,
}

impl MainWindow {
    /// Shows the box to name a new Project, with the cursor in it.
    pub(super) fn start_naming(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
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
        self.naming = None;
        self.app.update(cx, |app, cx| app.create_project(name, cx));
        cx.notify();
    }

    fn cancel_naming(&mut self, cx: &mut Context<'_, Self>) {
        if self.naming.take().is_some() {
            cx.notify();
        }
    }

    /// The Projects section, each Project with its Tasks under it. A Task
    /// dropped on a Project, or on one of its Tasks, moves into it.
    pub(super) fn projects_section(
        &self,
        groups: &[ProjectGroup<'_>],
        selected: Option<TaskId>,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let mut rows: Vec<AnyElement> = self
            .naming
            .as_ref()
            .map(|naming| Self::naming_row(naming, cx))
            .into_iter()
            .collect();
        for group in groups {
            let holds_selected = group.tasks.iter().any(|task| Some(task.id) == selected);
            rows.push(self.project_row(group.project, holds_selected, cx));
            let place = RowPlace::InProject(group.project.id);
            rows.extend(
                group.tasks.iter().map(|task| {
                    self.task_row(task, selected == Some(task.id), place, projects, cx)
                }),
            );
        }
        if rows.is_empty() {
            rows.push(placeholder(IconName::Folder, "No Projects yet", cx));
        }
        let connected = self.app.read(cx).client().is_some();
        section(
            "Projects",
            Some(
                Button::new("new-project")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip("New Project")
                    .when(!connected, Styled::invisible)
                    .on_click(cx.listener(|this, _, window, cx| this.start_naming(window, cx)))
                    .into_any_element(),
            ),
            rows,
            cx,
        )
        .into_any_element()
    }

    fn naming_row(naming: &Naming, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .py_0p5()
            .on_action(cx.listener(|this, _: &Escape, _, cx| this.cancel_naming(cx)))
            .child(
                Input::new(&naming.input)
                    .small()
                    .prefix(Icon::new(IconName::Folder).small().text_color(brand())),
            )
            .into_any_element()
    }

    /// A Project's row. Its actions show on hover, and always while it
    /// holds the open Task.
    ///
    /// The row and what hangs off it are identified by the Project, not by
    /// its place in the list, so hover and menu state stay with the Project
    /// when the list changes.
    fn project_row(
        &self,
        project: &ProjectInfo,
        holds_selected: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = project.id;
        let row_id = ElementId::from(SharedString::from(format!("project-{id}")));
        let busy = self.app.read(cx).is_busy();
        let tooltip = project_tooltip(project);
        let app = self.app.clone();
        h_flex()
            .id(row_id.clone())
            .group(ROW_GROUP)
            .drag_over::<DraggedTask>(|style, _, _, cx| {
                style.bg(cx.theme().sidebar_accent.opacity(0.6))
            })
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                app.update(cx, |app, cx| app.drop_on_project(dragged.id(), id, cx));
            })
            .h(px(ROW_HEIGHT))
            .gap_2()
            .px_2()
            .rounded_md()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().sidebar_foreground)
            .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.4)))
            .child(
                Icon::new(if holds_selected {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                })
                .small()
                .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .id((row_id.clone(), "name"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                    .child(project.name.clone()),
            )
            .child(
                h_flex()
                    .gap_0p5()
                    .when(!holds_selected, |actions| {
                        actions.invisible().group_hover(ROW_GROUP, Styled::visible)
                    })
                    .child(
                        Button::new((row_id.clone(), "new-task"))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .tooltip("New Task in this Project")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.app.update(cx, |app, cx| app.new_project_task(id, cx));
                            })),
                    )
                    .child(self.project_menu((row_id, "menu").into(), id)),
            )
            .into_any_element()
    }

    fn project_menu(&self, button: ElementId, project: ProjectId) -> impl IntoElement {
        let app = self.app.clone();
        Button::new(button)
            .ghost()
            .xsmall()
            .icon(IconName::Ellipsis)
            .tooltip("Project actions")
            .dropdown_menu(move |menu, _, _| {
                let instructions = app.clone();
                let folder = app.clone();
                menu.item(
                    PopupMenuItem::new("Instructions")
                        .icon(IconName::BookOpen)
                        .on_click(move |_, _, cx| {
                            instructions.update(cx, |app, cx| app.open_instructions(project, cx));
                        }),
                )
                .item(
                    PopupMenuItem::new("Attach Folder")
                        .icon(IconName::FolderOpen)
                        .on_click(move |_, _, cx| {
                            folder.update(cx, |app, cx| app.attach_project_folder(project, cx));
                        }),
                )
            })
    }
}

/// The Project's name, then the Folders every Task in it gets.
fn project_tooltip(project: &ProjectInfo) -> SharedString {
    let folders: Vec<String> = project
        .folders
        .iter()
        .map(|folder| folder.display().to_string())
        .collect();
    if folders.is_empty() {
        format!("{}\nNo Folders yet", project.name).into()
    } else {
        format!("{}\n{}", project.name, folders.join("\n")).into()
    }
}

/// The items of the menu beside New Chat: a Cowork task and a Project.
pub(super) fn start_menu(
    menu: PopupMenu,
    view: &WeakEntity<MainWindow>,
    app: &Entity<AppState>,
    cx: &App,
) -> PopupMenu {
    let busy = app.read(cx).is_busy();
    let cowork = app.clone();
    let naming = view.clone();
    menu.item(
        PopupMenuItem::new("New Cowork task")
            .icon(IconName::FolderOpen)
            .disabled(busy)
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
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, Entity, TestAppContext};

    use super::MainWindow;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;

    #[gpui::test]
    fn a_blank_project_name_sends_nothing_and_keeps_the_box_open(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        let mut main: Option<Entity<MainWindow>> = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();

        main.update_in(cx, MainWindow::start_naming);
        let input = main.read_with(cx, |main, _| main.naming.as_ref().unwrap().input.clone());
        input.update_in(cx, |input, window, cx| input.set_value("   ", window, cx));
        main.update(cx, MainWindow::finish_naming);

        assert!(main.read_with(cx, |main, _| main.naming.is_some()));
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            None
        );

        input.update_in(cx, |input, window, cx| input.set_value("Taxes", window, cx));
        main.update(cx, MainWindow::finish_naming);

        // The name went to the daemon, which isn't there.
        assert!(main.read_with(cx, |main, _| main.naming.is_none()));
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            Some("Concierge isn't connected to its daemon.".to_owned())
        );
    }
}
