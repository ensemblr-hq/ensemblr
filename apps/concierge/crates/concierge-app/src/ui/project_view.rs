//! The Project screen: what a Project holds, in one place. A header holds
//! its name, edited in place, New Task and a menu with Rename and Delete;
//! eight tabs below it list its Tasks, the Outputs they made, its Folders
//! with Attach and Detach, its Automations, its Instructions, its Memory,
//! its Connectors and, where Ensemblr is installed, its Ensemblr Bridge
//! under Ensemblr's e. It is built like the Automation screen, from the
//! sections, groups and rows Settings uses (ADR 0072).

mod automations;
mod ensemblr;
mod folders;
mod header;
mod instructions;
mod memory;
mod outputs;
mod tasks;

use concierge_client::ProjectInfo;
use concierge_core::{Name, ProjectId};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tab_strip;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, actions, div, px,
};
use gpui_component::button::Button;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::projects::screen::ProjectTab;
use crate::state::app::{AppState, ListChanged};
use crate::state::ensemblr_links::{EnsemblrLinksModel, Owner};
use crate::state::project::ProjectModel;
use crate::ui::automation_view::{FORM_WIDTH, INSET};
use crate::ui::connectors::ensemblr_links::LinkField;
use crate::ui::connectors::{ConnectorList, Place};
use crate::ui::keyboard::{Reach as _, Reachable};
use crate::ui::parts::muted;
use crate::words::tr;

actions!(
    project,
    [
        /// Shows the Tasks tab.
        ShowTasksTab,
        /// Shows the Outputs tab.
        ShowOutputsTab,
        /// Shows the Folders tab.
        ShowFoldersTab,
        /// Shows the Automations tab.
        ShowAutomationsTab,
        /// Shows the Instructions tab.
        ShowInstructionsTab,
        /// Shows the Memory tab.
        ShowMemoryTab,
        /// Shows the Connectors tab.
        ShowConnectorsTab,
        /// Shows the Ensemblr tab.
        ShowEnsemblrTab
    ]
);

/// The key context the screen's own keys work in.
const KEY_CONTEXT: &str = "Project";

/// Binds the screen's keys: Ctrl+1 to Ctrl+8 show the tabs while the
/// keyboard is anywhere in the screen; ⌘ takes Ctrl's place on macOS, as
/// on the Automation screen.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys(ensemblr_ui::keys::bindings(
        KEY_CONTEXT,
        [
            ("secondary-1", Box::new(ShowTasksTab)),
            ("secondary-2", Box::new(ShowOutputsTab)),
            ("secondary-3", Box::new(ShowFoldersTab)),
            ("secondary-4", Box::new(ShowAutomationsTab)),
            ("secondary-5", Box::new(ShowInstructionsTab)),
            ("secondary-6", Box::new(ShowMemoryTab)),
            ("secondary-7", Box::new(ShowConnectorsTab)),
            ("secondary-8", Box::new(ShowEnsemblrTab)),
        ],
        cx,
    ));
}

/// The open Project.
pub(crate) struct ProjectView {
    model: Entity<ProjectModel>,
    app: Entity<AppState>,
    /// The screen's own, so its keys work while no field has the keyboard.
    focus: FocusHandle,
    tab: ProjectTab,
    /// The name, edited in place.
    name: Entity<InputState>,
    /// The Connectors every Task in the Project gets.
    connectors: Entity<ConnectorList>,
    /// The Ensemblr Projects every Task in the Project reaches.
    ensemblr_links: Entity<EnsemblrLinksModel>,
    /// The Project's links as the Ensemblr tab picks them.
    ensemblr_field: Entity<LinkField>,
    _subscriptions: Vec<Subscription>,
}

impl ProjectView {
    pub(crate) fn new(
        app: Entity<AppState>,
        project: ProjectId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let model = cx.new(|cx| ProjectModel::new(app.clone(), project, cx));
        let tab = app.read(cx).project_tab(project);
        let shown_name = app
            .read(cx)
            .projects()
            .get(project)
            .map(|info| info.name.clone())
            .unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || tr("projects-name-placeholder"))
                .default_value(shown_name)
        });
        let listed = model.read(cx).connectors().clone();
        let connectors = cx.new(|cx| ConnectorList::new(listed, Place::Project, cx));
        let ensemblr_links =
            cx.new(|cx| EnsemblrLinksModel::new(app.clone(), Owner::Project(project), cx));
        let ensemblr_field = cx.new(|cx| LinkField::new(ensemblr_links.clone(), window, cx));
        let subscriptions = vec![
            cx.observe(&ensemblr_links, |_, _, cx| cx.notify()),
            // A rename from the sidebar or another client shows here, unless
            // the user is typing a name of their own.
            cx.observe_in(&app, window, |this, _, window, cx| {
                this.show_name(window, cx);
                cx.notify();
            }),
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.subscribe(&app, |_, _, _: &ListChanged, cx| cx.notify()),
            cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| {
                match event {
                    // Clicking away keeps the name, as Enter does.
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        this.finish_renaming(window, cx);
                    }
                    InputEvent::Change | InputEvent::Focus => {}
                }
            }),
        ];
        Self {
            model,
            app,
            focus: cx.focus_handle(),
            tab,
            name,
            connectors,
            ensemblr_links,
            ensemblr_field,
            _subscriptions: subscriptions,
        }
    }

    /// The Project the screen shows.
    pub(crate) fn project(&self, cx: &App) -> ProjectId {
        self.model.read(cx).project()
    }

    /// What the app knows of the Project, until it is deleted.
    fn info<'a>(&self, cx: &'a App) -> Option<&'a ProjectInfo> {
        self.app.read(cx).projects().get(self.project(cx))
    }

    /// What the screen reads from the daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn model(&self) -> &Entity<ProjectModel> {
        &self.model
    }

    /// The Ensemblr Projects the Project links.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn ensemblr_links(&self) -> &Entity<EnsemblrLinksModel> {
        &self.ensemblr_links
    }

    /// The tab that shows: the one the user chose, except the Ensemblr tab
    /// while Ensemblr isn't installed, which falls back to Tasks.
    pub(crate) fn tab(&self, cx: &App) -> ProjectTab {
        if self.tab == ProjectTab::Ensemblr && self.ensemblr_links.read(cx).is_hidden(cx) {
            ProjectTab::Tasks
        } else {
            self.tab
        }
    }

    /// Reads the Outputs, the Instructions and the Memory again, as when
    /// the Main window comes back to the front.
    pub(crate) fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.model.update(cx, ProjectModel::refresh);
    }

    /// Gives the screen the keyboard, so its keys work at once.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        window.focus(&self.focus, cx);
    }

    /// Shows `tab` and keeps it as the tab the Project opens on in this
    /// run. The Outputs are read again as their tab shows: a Task may have
    /// made one since.
    pub(crate) fn show_tab(&mut self, tab: ProjectTab, cx: &mut Context<'_, Self>) {
        if self.tab == tab || (tab == ProjectTab::Ensemblr && self.ensemblr_hidden(cx)) {
            return;
        }
        self.tab = tab;
        let project = self.project(cx);
        self.app
            .update(cx, |app, _| app.show_project_tab(project, tab));
        if tab == ProjectTab::Outputs {
            self.model.update(cx, ProjectModel::read_outputs);
        }
        cx.notify();
    }

    /// Puts the Project's name in the box, unless the box has the keyboard
    /// or a rename the user just made hasn't been answered: the box keeps
    /// what was typed until the list holds it, or the rename fails.
    fn show_name(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let project = self.project(cx);
        if self.app.read(cx).is_renaming_project(project) {
            return;
        }
        let Some(known) = self.info(cx).map(|info| info.name.clone()) else {
            return;
        };
        let typing = self.name.read(cx).focus_handle(cx).is_focused(window);
        if !typing && self.name.read(cx).value() != known.as_str() {
            self.name
                .update(cx, |input, cx| input.set_value(known, window, cx));
        }
    }

    /// Sends the name the box holds. A blank or unchanged one sends
    /// nothing, and the box shows the Project's name again.
    fn finish_renaming(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(was) = self.info(cx).map(|info| info.name.clone()) else {
            return;
        };
        let typed = self.name.read(cx).value().trim().to_owned();
        let project = self.project(cx);
        match Name::new(typed.clone()) {
            Ok(name) if typed != was => {
                self.app
                    .update(cx, |app, cx| app.rename_project(project, name, cx));
            }
            _ => self
                .name
                .update(cx, |input, cx| input.set_value(was, window, cx)),
        }
    }

    /// Puts the cursor in the name with all of it selected, as the menu's
    /// Rename does.
    pub(crate) fn start_renaming(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    fn tab_bar(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        // The first label lines up with the Project's name.
        let shown = self.tab(cx);
        let ensemblr = !self.ensemblr_hidden(cx);
        tab_strip::strip("project-tabs", cx)
            .pl(px(INSET - tab_strip::TAB_PAD))
            .children(
                ProjectTab::ALL
                    .into_iter()
                    .filter(|&tab| ensemblr || tab != ProjectTab::Ensemblr)
                    .map(|tab| {
                        let active = tab == shown;
                        tab_strip::tab(tab.label(), active, cx)
                            .children(
                                (tab == ProjectTab::Ensemblr)
                                    .then(|| self.ensemblr_tab_mark(active, cx)),
                            )
                            .child(tab_strip::label(tab.label(), active, cx))
                            .when(active, |row| row.child(tab_strip::underline(cx)))
                            .on_click(cx.listener(move |this, _, _, cx| this.show_tab(tab, cx)))
                    }),
            )
    }

    /// `sections` in a column as wide as Settings' panes, scrolling on its
    /// own under `id`, its left edge under the Project's name and tabs.
    pub(crate) fn column(id: &'static str, sections: Vec<AnyElement>) -> AnyElement {
        h_flex()
            .id(id)
            .size_full()
            .items_start()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(FORM_WIDTH))
                    .gap_6()
                    .px(px(INSET))
                    .py_6()
                    .children(sections),
            )
            .into_any_element()
    }

    /// What the tab that shows holds.
    fn tab_content(&self, cx: &Context<'_, Self>) -> AnyElement {
        match self.tab(cx) {
            ProjectTab::Tasks => Self::column("project-tasks", vec![self.tasks_section(cx)]),
            ProjectTab::Outputs => Self::column("project-outputs", vec![self.outputs_section(cx)]),
            ProjectTab::Folders => Self::column("project-folders", vec![self.folders_section(cx)]),
            ProjectTab::Automations => {
                Self::column("project-automations", vec![self.automations_section(cx)])
            }
            ProjectTab::Instructions => {
                Self::column("project-instructions", vec![self.instructions_section(cx)])
            }
            ProjectTab::Memory => Self::column("project-memory", vec![self.memory_section(cx)]),
            ProjectTab::Connectors => {
                Self::column("project-connectors", vec![self.connectors_section(cx)])
            }
            ProjectTab::Ensemblr => Self::column("project-ensemblr", self.ensemblr_sections(cx)),
        }
    }
}

impl Render for ProjectView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("project")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &ShowTasksTab, _, cx| {
                this.show_tab(ProjectTab::Tasks, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowOutputsTab, _, cx| {
                this.show_tab(ProjectTab::Outputs, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowFoldersTab, _, cx| {
                this.show_tab(ProjectTab::Folders, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowAutomationsTab, _, cx| {
                this.show_tab(ProjectTab::Automations, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowInstructionsTab, _, cx| {
                this.show_tab(ProjectTab::Instructions, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowMemoryTab, _, cx| {
                this.show_tab(ProjectTab::Memory, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowConnectorsTab, _, cx| {
                this.show_tab(ProjectTab::Connectors, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowEnsemblrTab, _, cx| {
                this.show_tab(ProjectTab::Ensemblr, cx);
            }))
            .size_full()
            .text_color(cx.theme().foreground)
            .child(self.header(window, cx))
            .child(self.tab_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.tab_content(cx)),
            )
    }
}

/// What a list shows while its first read is on its way.
fn loading(cx: &App) -> AnyElement {
    h_flex()
        .justify_center()
        .p_4()
        .child(ensemblr_ui::status_mark::spinner(
            14.,
            cx.theme().muted_foreground,
        ))
        .into_any_element()
}

/// What a list shows when the daemon couldn't give it, `said` saying so,
/// with the way to try again.
fn failed(
    id: &'static str,
    said: &'static str,
    model: &Entity<ProjectModel>,
    cx: &App,
) -> AnyElement {
    let model = model.clone();
    h_flex()
        .gap_3()
        .child(muted(SharedString::from(said), cx))
        .child(
            Button::new(id)
                .dense()
                .outline()
                .label(tr("projects-try-again"))
                .on_click(move |_, _, cx| model.update(cx, ProjectModel::refresh)),
        )
        .into_any_element()
}

/// A row of a list on the screen: the pointer, the hover and the click
/// that open what it shows, as the Run history's rows have.
fn clickable(row: Stateful<Div>, cx: &App) -> Reachable {
    let hover = Fill::Quiet.color(cx);
    row.reachable()
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

#[cfg(test)]
mod tests;
