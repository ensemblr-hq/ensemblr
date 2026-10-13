//! The Main window: its own title bar, the notices, the sidebar with search,
//! and the open Task, Project or Automation. The sidebar, and each Task's Outputs
//! panel, can be hidden; the layout is kept between runs.

mod automations;
pub(crate) mod confirm;
mod keys;
mod projects;
mod setup;
mod task_rows;
mod title_bar;
mod welcome;

#[cfg(test)]
pub(crate) use confirm::confirm_delete_task;
pub(crate) use keys::key_binding;
#[cfg(target_os = "macos")]
pub(crate) use title_bar::TRAFFIC_LIGHTS;

use std::time::Duration;

use concierge_client::{SearchHit, TaskStatus};
use concierge_core::{ProjectId, TaskId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled, StyledText, Subscription, Task, Window, actions, div,
    hsla, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::spinner::Spinner;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, Theme, h_flex, v_flex,
};

use crate::model::grants::HELD_BACK;
use crate::model::projects::sidebar;
use crate::model::search::snippet;
use crate::model::selection::Selection;
use crate::model::shortcuts::Command;
use crate::model::status::{Connection, Notice, Remedy, Severity};
use crate::model::tasks;
use crate::state::app::AppState;
use crate::state::automation::AutomationModel;
use crate::state::shortcuts;
use crate::state::task::TaskModel;
use crate::ui::automation_view::AutomationView;
use crate::ui::parts::{brand, heading, muted, no_text_selection};
use crate::ui::project_view::ProjectView;
use crate::ui::settings::SettingsView;
use crate::ui::task_view::TaskView;
use crate::ui::window_frame;
use automations::AutomationRenaming;
use projects::{Naming, ProjectRenaming, new_menu};
use task_rows::Renaming;

actions!(
    concierge,
    [
        /// Ends the app, from any window, whether or not anything could
        /// bring a window back.
        Quit,
        /// Starts a Chat and opens it.
        NewChat,
        /// Opens Settings in the Main window.
        OpenSettings,
        /// Puts the cursor in the sidebar's search box.
        SearchTasks,
        /// Opens the Task above the open one in the sidebar.
        PreviousTask,
        /// Opens the Task below the open one in the sidebar.
        NextTask,
        /// Shows the Main window's sidebar, or hides it.
        ToggleSidebar,
        /// Shows the open Task's Outputs panel, or hides it.
        ToggleOutputs
    ]
);

/// How long typing must pause before the search runs.
const SEARCH_PAUSE: Duration = Duration::from_millis(200);

/// The most results a search shows.
const SEARCH_LIMIT: u32 = 50;

/// The height of the sidebar's foot.
const FOOTER_HEIGHT: f32 = 40.;

/// The sidebar's width.
const SIDEBAR_WIDTH: f32 = 252.;

/// The height of a sidebar row.
pub(super) const ROW_HEIGHT: f32 = 28.;

/// How far a Task row under a Project is indented, so its title lines up
/// with the Project's name.
const NESTED_INDENT: f32 = 30.;

/// The gap between the content panel and the frame's right and bottom
/// edges, so the panel's corners clear the frame's.
const PANEL_INSET: f32 = 6.;

/// How round the content panel's corners are.
const PANEL_RADIUS: f32 = 9.;

/// How opaque the content panel is. It lets a little of the blurred desktop
/// through the chrome; the composer and code blocks on it stay solid.
const PANEL_OPACITY: f32 = 0.78;

/// What the search box has found.
enum Search {
    /// Nothing typed: the sidebar lists the Tasks.
    Idle,
    /// The search is running.
    Running,
    /// The daemon answered.
    Found(Vec<SearchHit>),
    /// The daemon couldn't search.
    Failed(String),
}

/// The Main window's root view.
pub(crate) struct MainWindow {
    app: Entity<AppState>,
    task: Option<Entity<TaskView>>,
    /// The Project whose screen is open in the window.
    project: Option<Entity<ProjectView>>,
    /// The Automation open in the window, and what opened it.
    automation: Option<(Selection, Entity<AutomationView>)>,
    /// Settings, while it is open. The Task open before it stays, so going
    /// back finds it as it was.
    settings: Option<Entity<SettingsView>>,
    search: Entity<InputState>,
    results: Search,
    searching: Option<Task<()>>,
    /// The box a new Project is being named in.
    naming: Option<Naming>,
    /// The box a Task is being renamed in.
    renaming: Option<Renaming>,
    /// The box a Project is being renamed in.
    renaming_project: Option<ProjectRenaming>,
    /// The box an Automation is being renamed in.
    renaming_automation: Option<AutomationRenaming>,
    /// The title bar was pressed; moving the pointer now moves the window.
    moving_window: bool,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    pub(crate) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search every Task"));
        let subscriptions = vec![
            cx.observe_in(&app, window, |this, _, window, cx| {
                // The edits the user saved before closing the window are
                // saved: it closes now, as Discard would have closed it.
                if this.app.update(cx, |app, _| app.take_close_request()) {
                    window.remove_window();
                    return;
                }
                this.open_selected(window, cx);
            }),
            cx.subscribe_in(&search, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.search(cx);
                }
            }),
            // The daemon doesn't tell the UI about Projects, Automations or Grants, so
            // another client's changes, or a portal that appeared, show up when
            // the user comes back to this window.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.app.update(cx, |app, cx| {
                        app.load_projects(cx);
                        app.load_automations(cx);
                        app.check_grants(cx);
                        app.check_claude_on_return(cx);
                    });
                    // The Instructions may have changed in the editor.
                    if let Some(project) = &this.project {
                        project.update(cx, ProjectView::refresh);
                    }
                }
            }),
            // Light or dark follows the desktop, and changes with it.
            window.observe_window_appearance(|window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
            }),
        ];
        Theme::sync_system_appearance(Some(window), cx);
        window_frame::round(window, cx);
        // Closing the window from the desktop asks first while the editor
        // holds unsaved edits; the title bar's own button does the same.
        let closing = app.clone();
        window.on_window_should_close(cx, move |_, cx| closing.update(cx, AppState::ask_to_close));
        // The Setup screen polls only while a Main window is open.
        app.update(cx, |app, cx| app.note_main_window(true, cx));
        cx.on_release(|this: &mut Self, cx| {
            this.app
                .update(cx, |app, cx| app.note_main_window(false, cx));
        })
        .detach();
        let mut this = Self {
            app,
            task: None,
            project: None,
            automation: None,
            settings: None,
            search,
            results: Search::Idle,
            searching: None,
            naming: None,
            renaming: None,
            renaming_project: None,
            renaming_automation: None,
            moving_window: false,
            _subscriptions: subscriptions,
        };
        this.open_selected(window, cx);
        this
    }

    /// The Task view open in the window, if any.
    #[cfg(test)]
    pub(crate) const fn task_view(&self) -> Option<&Entity<TaskView>> {
        self.task.as_ref()
    }

    /// Settings, while it is open in the window.
    #[cfg(test)]
    pub(crate) const fn settings_view(&self) -> Option<&Entity<SettingsView>> {
        self.settings.as_ref()
    }

    /// The Project screen open in the window, if any.
    #[cfg(test)]
    pub(crate) const fn project_view(&self) -> Option<&Entity<ProjectView>> {
        self.project.as_ref()
    }

    /// The Automation view open in the window, if any.
    #[cfg(test)]
    pub(crate) fn automation_view(&self) -> Option<&Entity<AutomationView>> {
        self.automation.as_ref().map(|(_, view)| view)
    }

    /// Shows the sidebar if it is hidden, and hides it if it is shown.
    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<'_, Self>) {
        self.app.update(cx, AppState::toggle_sidebar);
    }

    /// Shows the open Task's Outputs panel if it is hidden, and hides it if
    /// it is shown. Nothing happens while no Task with Outputs is open.
    pub(crate) fn toggle_outputs(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(task) = &self.task {
            task.update(cx, TaskView::toggle_outputs);
        }
    }

    /// Opens the Task, Project, Automation or Settings the app has
    /// selected, unless it is already open.
    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let selection = self.app.read(cx).selection();
        let leaving_settings =
            self.settings.is_some() && !matches!(selection, Some(Selection::Settings(_)));
        match selection {
            Some(Selection::Settings(_)) => {
                // The editor's edits are gone by now, so it goes; the Task
                // stays for when the user comes back.
                self.automation = None;
                self.project = None;
                self.open_settings_view(window, cx);
                return;
            }
            Some(Selection::Automation(_) | Selection::NewAutomation(_)) => {
                self.task = None;
                self.project = None;
                self.settings = None;
                self.open_automation(selection, window, cx);
            }
            Some(Selection::Project(project)) => {
                self.task = None;
                self.automation = None;
                self.settings = None;
                self.open_project(project, window, cx);
            }
            Some(Selection::Task(_)) | None => {
                self.automation = None;
                self.project = None;
                self.settings = None;
                self.open_task(self.app.read(cx).selected(), window, cx);
            }
        }
        if leaving_settings && let Some(task) = &self.task {
            task.update(cx, |view, cx| view.focus_composer(window, cx));
        }
    }

    /// Shows Settings, unless it is already shown, and gives it the
    /// keyboard.
    fn open_settings_view(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.settings.is_some() {
            cx.notify();
            return;
        }
        let app = self.app.clone();
        let view = cx.new(|cx| SettingsView::new(app, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        self.settings = Some(view);
        cx.notify();
    }

    /// Opens the editor for `selection`, a saved Automation or a new one.
    fn open_automation(
        &mut self,
        selection: Option<Selection>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(selection) = selection else {
            return;
        };
        if self
            .automation
            .as_ref()
            .is_some_and(|(open, _)| *open == selection)
        {
            cx.notify();
            return;
        }
        let (id, project) = match selection {
            Selection::Automation(id) => (Some(id), None),
            Selection::NewAutomation(project) => (None, project),
            Selection::Task(_) | Selection::Project(_) | Selection::Settings(_) => (None, None),
        };
        // A new Automation just saved stays in its editor, which now follows
        // it: its Connectors may still have changes on their way.
        if let Some((Selection::NewAutomation(_), view)) = &self.automation
            && id.is_some()
            && view.read(cx).model().read(cx).id() == id
        {
            self.automation = Some((selection, view.clone()));
            cx.notify();
            return;
        }
        let app = self.app.clone();
        let model = cx.new(|cx| match id {
            Some(_) => AutomationModel::new(app.clone(), id, cx),
            None => AutomationModel::new_in(app.clone(), project, cx),
        });
        // A window opened over a closed one's edits starts clean.
        model.update(cx, |model, cx| model.sync_unsaved(cx));
        let view = cx.new(|cx| AutomationView::new(model, app, window, cx));
        // A new Automation starts with its name, a saved one with the tab it
        // opens on, so the screen's keys work at once.
        view.update(cx, |view, cx| view.focus_first(window, cx));
        self.automation = Some((selection, view));
        cx.notify();
    }

    /// Opens `project`'s screen, unless it is already open, and gives it
    /// the keyboard.
    fn open_project(
        &mut self,
        project: ProjectId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .project
            .as_ref()
            .is_some_and(|view| view.read(cx).project(cx) == project)
        {
            cx.notify();
            return;
        }
        let app = self.app.clone();
        let view = cx.new(|cx| ProjectView::new(app, project, window, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        self.project = Some(view);
        cx.notify();
    }

    /// Opens the Task `selected`, unless it is already open.
    fn open_task(
        &mut self,
        selected: Option<TaskId>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let open = self
            .task
            .as_ref()
            .map(|view| view.read(cx).model().read(cx).id());
        if selected == open {
            cx.notify();
            return;
        }
        self.task = selected.map(|id| {
            let app = self.app.clone();
            let model = cx.new(|cx| {
                let mut model = TaskModel::new(id, app, cx);
                model.follow(cx);
                model
            });
            let view = cx.new(|cx| TaskView::new(model, window, cx));
            view.update(cx, |view, cx| view.focus_composer(window, cx));
            view
        });
        cx.notify();
    }

    fn search(&mut self, cx: &mut Context<'_, Self>) {
        let query = self.search.read(cx).value().trim().to_owned();
        let app = self.app.read(cx);
        let (Some(client), false) = (app.client().cloned(), query.is_empty()) else {
            self.results = Search::Idle;
            self.searching = None;
            cx.notify();
            return;
        };
        let io = app.io().clone();
        self.results = Search::Running;
        self.searching = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_PAUSE).await;
            let found = io
                .run(async move { client.search(query, SEARCH_LIMIT).await })
                .await;
            let _gone = this.update(cx, |this, cx| {
                this.results = match found {
                    Some(Ok(hits)) => Search::Found(hits),
                    Some(Err(error)) => Search::Failed(error.to_string()),
                    None => Search::Idle,
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn sidebar(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let connected = *app.connection() == Connection::Ready;
        let held_back = app.new_work_held_back();
        // No background of its own: the sidebar is the frame's chrome.
        no_text_selection(v_flex())
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .child(
                v_flex()
                    .gap_2()
                    .px_2p5()
                    .pt_1()
                    .pb_2()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                raised(Button::new("new-chat"), cx)
                                    .flex_1()
                                    .icon(IconName::Plus)
                                    .label("New Chat")
                                    .disabled(!connected || app.start_blocked())
                                    .loading(app.is_creating())
                                    .when(held_back, |button| button.tooltip(HELD_BACK))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.app.update(cx, AppState::new_chat);
                                    })),
                            )
                            .child(new_menu(cx.entity().downgrade(), &self.app, connected, cx)),
                    )
                    .child(
                        Input::new(&self.search)
                            .bg(raised_fill_color(cx))
                            .border_color(raised_edge(cx))
                            .cleanable(true)
                            .disabled(!connected)
                            .prefix(Icon::new(IconName::Search).small()),
                    ),
            )
            .child(
                v_flex()
                    .id("sidebar-list")
                    .flex_1()
                    .min_h_0()
                    .px_1p5()
                    .pb_2()
                    .overflow_y_scrollbar()
                    .child(match &self.results {
                        Search::Idle => self.sections(cx).into_any_element(),
                        Search::Running => h_flex()
                            .justify_center()
                            .p_6()
                            .child(Spinner::new().small())
                            .into_any_element(),
                        Search::Found(hits) => self.results(hits, cx).into_any_element(),
                        Search::Failed(error) => div()
                            .p_2()
                            .child(muted(error.clone(), cx))
                            .into_any_element(),
                    }),
            )
            .child(sidebar_footer(app.connection(), app.settings_open(), cx))
    }

    /// The pinned Tasks, the Projects with theirs, the Tasks that stand
    /// alone, and the Automations.
    fn sections(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let selected = app.selected();
        let sidebar = sidebar(app.tasks(), app.projects());
        let projects = self.menu_projects(cx);
        v_flex()
            .gap_3()
            .children(self.pinned_section(&sidebar.pinned, selected, &projects, cx))
            .child(self.projects_section(&sidebar.projects, selected, &projects, cx))
            .child(self.tasks_section(&sidebar.standalone, selected, &projects, cx))
            .child(self.automations_section(&projects, cx))
    }

    fn results(&self, hits: &[SearchHit], cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let highlight = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            color: Some(cx.theme().foreground),
            background_color: Some(brand().opacity(0.25)),
            ..HighlightStyle::default()
        };
        let rows: Vec<AnyElement> = hits
            .iter()
            .enumerate()
            .map(|(index, hit)| {
                let title = app
                    .tasks()
                    .get(hit.task)
                    .map_or(tasks::UNTITLED, tasks::title)
                    .to_owned();
                let (text, matches) = snippet(&hit.snippet);
                let task = hit.task;
                v_flex()
                    .id(("hit", index))
                    .gap_0p5()
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.6)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app.update(cx, |app, cx| app.select(Some(task), cx));
                    }))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .line_clamp(3)
                            .child(StyledText::new(text).with_highlights(
                                matches.into_iter().map(|range| (range, highlight)),
                            )),
                    )
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty();
        section(
            "Search results",
            None,
            if empty {
                vec![placeholder(IconName::Search, "Nothing matches", cx)]
            } else {
                rows
            },
            cx,
        )
    }

    fn notices(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let mut notices = app.notices();
        let failed_request = app.error().map(|error| Notice {
            severity: Severity::Error,
            title: error.to_owned(),
            detail: None,
            remedy: None,
            also: None,
        });
        let dismissable = notices.len();
        notices.extend(failed_request);
        v_flex().children(
            notices
                .into_iter()
                .enumerate()
                .map(|(index, notice)| notice_banner(index, notice, index >= dismissable, cx)),
        )
    }

    /// The open Task, Project or Automation, Settings, or the welcome, on
    /// the panel.
    fn content(&self, sidebar_hidden: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let shown = if let Some(settings) = &self.settings {
            settings.clone().into_any_element()
        } else if let Some((_, automation)) = &self.automation {
            automation.clone().into_any_element()
        } else if let Some(project) = &self.project {
            project.clone().into_any_element()
        } else if let Some(task) = &self.task {
            task.clone().into_any_element()
        } else {
            self.welcome(cx).into_any_element()
        };
        panel(sidebar_hidden, shown, cx)
    }
}

/// The panel the window's content sits on. With no sidebar beside it, it
/// clears the frame's left edge as it clears the right.
fn panel(sidebar_hidden: bool, content: AnyElement, cx: &App) -> impl IntoElement {
    div()
        .flex_1()
        .h_full()
        .min_w_0()
        .when(sidebar_hidden, |panel| panel.pl(px(PANEL_INSET)))
        .pr(px(PANEL_INSET))
        .pb(px(PANEL_INSET))
        .child(
            div()
                .size_full()
                .overflow_hidden()
                .rounded(px(PANEL_RADIUS))
                .border_1()
                .border_color(cx.theme().sidebar_border)
                .bg(window_frame::see_through(
                    cx.theme().background.opacity(PANEL_OPACITY),
                    cx,
                ))
                .child(content),
        )
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let sidebar_hidden = app.layout().sidebar_hidden();
        let setup = app.setup();
        // The frame paints the chrome behind the title bar and the sidebar;
        // the open Task or Automation sits on an opaque panel inset from it.
        // The Setup screen takes the whole width until Claude Code is set up.
        let body = match setup {
            Some(setup) => {
                panel(true, self.setup_screen(setup, cx).into_any_element(), cx).into_any_element()
            }
            None => h_flex()
                .size_full()
                .when(!sidebar_hidden, |row| row.child(self.sidebar(cx)))
                .child(self.content(sidebar_hidden, cx))
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(self.title_bar(window, cx))
            .child(self.notices(cx))
            .children(self.discard_prompt(cx))
            .child(h_flex().flex_1().min_h_0().child(body))
    }
}

/// The fill of a control that sits on the translucent chrome, such as New
/// Chat and the search box: lighter than the chrome in both modes, so it
/// stands out whatever the blur behind it shows.
fn raised_fill_color(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        hsla(0., 0., 1., 0.08)
    } else {
        hsla(0., 0., 1., 0.62)
    }
}

/// `button` raised off the chrome like the search box: the same fill and
/// edge, lighter under the pointer and when pressed.
///
/// The fill and the border are set on the button itself: a custom variant
/// mixes its colour towards black and draws no border.
fn raised(button: Button, cx: &App) -> Button {
    let fill = raised_fill_color(cx);
    let step = if cx.theme().is_dark() { 0.05 } else { 0.2 };
    let variant = ButtonCustomVariant::new(cx)
        .color(fill)
        .hover(Hsla {
            a: fill.a + step,
            ..fill
        })
        .active(Hsla {
            a: fill.a + 2. * step,
            ..fill
        })
        .foreground(cx.theme().sidebar_foreground);
    button
        .custom(variant)
        .bg(fill)
        .border_1()
        .border_color(raised_edge(cx))
}

/// The edge of a raised control: a clear line against the chrome.
fn raised_edge(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        hsla(0., 0., 1., 0.13)
    } else {
        hsla(0., 0., 0., 0.12)
    }
}

/// A group of sidebar rows under a heading, with an optional `action` at
/// the heading's end.
fn section(
    title: &'static str,
    action: Option<AnyElement>,
    rows: Vec<AnyElement>,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .gap_0p5()
        .child(
            h_flex()
                .h(px(24.))
                .pl_2()
                .pr_0p5()
                .justify_between()
                .child(heading(title, cx))
                .children(action),
        )
        .children(rows)
}

fn placeholder(icon: impl Into<Icon>, text: &'static str, cx: &App) -> AnyElement {
    h_flex()
        .h(px(ROW_HEIGHT))
        .gap_2()
        .px_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground.opacity(0.8))
        .child(Icon::new(icon).small())
        .child(text)
        .into_any_element()
}

/// A notice in the chrome over the panel, tinted with `color`.
pub(super) fn callout<E: Styled + InteractiveElement>(element: E, color: Hsla) -> E {
    no_text_selection(element)
        .gap_3()
        .mx(px(PANEL_INSET))
        .mb(px(PANEL_INSET))
        .px_3()
        .py_2()
        .rounded(px(PANEL_RADIUS))
        .bg(color.opacity(0.1))
        .border_1()
        .border_color(color.opacity(0.28))
}

/// What the sidebar shows next to a Task that needs attention. The
/// Project screen's Tasks carry the same.
pub(crate) fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
    let dot = |color| {
        div()
            .size(px(7.))
            .rounded_full()
            .bg(color)
            .into_any_element()
    };
    match status {
        TaskStatus::Idle => None,
        TaskStatus::Working => Some(Spinner::new().xsmall().into_any_element()),
        TaskStatus::AwaitingApproval | TaskStatus::AwaitingAnswer => Some(dot(brand())),
        TaskStatus::Failed { .. } => Some(dot(cx.theme().danger)),
    }
}

/// The warning or error the foot of the sidebar shows while the daemon isn't
/// there. Being connected needs no line, and connecting has its banner.
fn connection_problem(connection: &Connection, cx: &App) -> Option<(Hsla, &'static str)> {
    match connection {
        Connection::Ready | Connection::Connecting => None,
        Connection::Reconnecting => Some((cx.theme().warning, "Reconnecting…")),
        Connection::Unreachable { .. } => Some((cx.theme().danger, "The daemon isn't running")),
        Connection::Unanswered { .. } => Some((cx.theme().warning, "The daemon isn't answering")),
        Connection::Incompatible { .. } | Connection::Failed { .. } => {
            Some((cx.theme().danger, "Can't talk to the daemon"))
        }
    }
}

/// The foot of the sidebar: the button that opens Settings, lit while
/// Settings is open, and a connection problem beside it when there is one.
fn sidebar_footer(
    connection: &Connection,
    settings_open: bool,
    cx: &Context<'_, MainWindow>,
) -> impl IntoElement {
    let problem = connection_problem(connection, cx);
    h_flex()
        .h(px(FOOTER_HEIGHT))
        .flex_none()
        .gap_2()
        .px_2p5()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(
            Button::new("open-settings")
                .small()
                .ghost()
                .icon(IconName::Settings)
                .when(settings_open, |button| button.bg(cx.theme().sidebar_accent))
                .tooltip(format!(
                    "Settings ({})",
                    shortcuts::keys(Command::OpenSettings, cx)
                ))
                .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
        )
        .when_some(problem, |footer, (color, text)| {
            footer
                .child(div().size(px(6.)).flex_none().rounded_full().bg(color))
                .child(div().flex_1().min_w_0().truncate().child(text))
        })
}

fn notice_banner(
    index: usize,
    notice: Notice,
    dismissable: bool,
    cx: &Context<'_, MainWindow>,
) -> impl IntoElement {
    let (color, icon) = match notice.severity {
        Severity::Info => (cx.theme().muted_foreground, IconName::Info),
        Severity::Warning => (cx.theme().warning, IconName::TriangleAlert),
        Severity::Error => (cx.theme().danger, IconName::CircleAlert),
    };
    callout(h_flex().id(("notice", index)), color)
        .child(Icon::new(icon).text_color(color))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(notice.title),
                )
                .children(notice.detail.map(|detail| {
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail)
                })),
        )
        .children(
            [notice.remedy, notice.also]
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(button, remedy)| remedy_button(index, button, remedy, cx)),
        )
        .when(dismissable, |banner| {
            banner.child(
                Button::new(SharedString::from(format!("dismiss-{index}")))
                    .small()
                    .ghost()
                    .icon(IconName::Close)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app.update(cx, AppState::dismiss_error);
                    })),
            )
        })
}

/// The button for one of a notice's remedies. `button` tells a notice's two
/// apart.
fn remedy_button(
    index: usize,
    button: usize,
    remedy: Remedy,
    cx: &Context<'_, MainWindow>,
) -> impl IntoElement {
    let label = match remedy {
        Remedy::Reconnect => "Try again",
        Remedy::CheckClaude => "Check again",
        Remedy::HideHotkeyNotice => "Got it",
        Remedy::RestartWhenIdle => "Restart when idle",
        Remedy::RestartNow => "Restart now",
        Remedy::CancelRestart => "Cancel",
        Remedy::RestartService => "Restart daemon",
    };
    Button::new(SharedString::from(format!("remedy-{index}-{button}")))
        .small()
        .outline()
        .label(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.app.update(cx, |app, cx| match remedy {
                Remedy::Reconnect => app.connect(cx),
                Remedy::CheckClaude => app.check_claude(cx),
                Remedy::HideHotkeyNotice => app.hide_hotkey_notice(cx),
                Remedy::RestartWhenIdle => app.restart_daemon(false, cx),
                Remedy::RestartNow => app.restart_daemon(true, cx),
                Remedy::CancelRestart => app.cancel_restart(cx),
                Remedy::RestartService => app.restart_service(cx),
            });
        }))
}
