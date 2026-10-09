//! The Main window: its own title bar, the notices, the sidebar with search,
//! and the open Task or Automation. The sidebar, and each Task's Outputs
//! panel, can be hidden; the layout is kept between runs.

mod automations;
mod projects;
mod title_bar;

use std::time::Duration;

use concierge_client::{SearchHit, TaskInfo, TaskStatus};
use concierge_core::TaskId;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, KeyBinding, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled, StyledText, Subscription, Task, WeakEntity, Window,
    actions, div, hsla, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::spinner::Spinner;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, Theme, h_flex, v_flex,
};

use crate::model::projects::sidebar;
use crate::model::search::snippet;
use crate::model::selection::Selection;
use crate::model::status::{Connection, Notice, Remedy, Severity, Tray};
use crate::model::tasks;
use crate::state::app::AppState;
use crate::state::automation::AutomationModel;
use crate::state::task::TaskModel;
use crate::ui::automation_view::AutomationView;
use crate::ui::parts::{brand, brand_mark, heading, muted, no_text_selection};
use crate::ui::task_view::TaskView;
use crate::ui::window_frame;
use projects::{Naming, start_menu};

actions!(
    concierge,
    [
        /// Shows the Main window's sidebar, or hides it.
        ToggleSidebar,
        /// Shows the open Task's Outputs panel, or hides it.
        ToggleOutputs
    ]
);

/// The key that shows or hides the sidebar.
const TOGGLE_SIDEBAR_KEY: &str = "ctrl-b";

/// The key that shows or hides the open Task's Outputs panel.
const TOGGLE_OUTPUTS_KEY: &str = "ctrl-alt-b";

/// The Main window's shortcuts. The app acts on them only while the Main
/// window is the one the user is in.
pub(crate) fn key_bindings() -> [KeyBinding; 2] {
    [
        KeyBinding::new(TOGGLE_SIDEBAR_KEY, ToggleSidebar, None),
        KeyBinding::new(TOGGLE_OUTPUTS_KEY, ToggleOutputs, None),
    ]
}

/// How long typing must pause before the search runs.
const SEARCH_PAUSE: Duration = Duration::from_millis(200);

/// The most results a search shows.
const SEARCH_LIMIT: u32 = 50;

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

/// How wide the welcome line runs before it wraps, centred.
const WELCOME_TEXT_WIDTH: f32 = 420.;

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
    /// The Automation open in the window, and what opened it.
    automation: Option<(Selection, Entity<AutomationView>)>,
    search: Entity<InputState>,
    results: Search,
    searching: Option<Task<()>>,
    /// The box a new Project is being named in.
    naming: Option<Naming>,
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
                    });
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
        let mut this = Self {
            app,
            task: None,
            automation: None,
            search,
            results: Search::Idle,
            searching: None,
            naming: None,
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

    /// Opens the Task or Automation the app has selected, unless it is
    /// already open.
    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let selection = self.app.read(cx).selection();
        match selection {
            Some(Selection::Automation(_) | Selection::NewAutomation) => {
                self.task = None;
                self.open_automation(selection, window, cx);
            }
            Some(Selection::Task(_)) | None => {
                self.automation = None;
                self.open_task(self.app.read(cx).selected(), window, cx);
            }
        }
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
        let id = match selection {
            Selection::Automation(id) => Some(id),
            Selection::NewAutomation | Selection::Task(_) => None,
        };
        let app = self.app.clone();
        let model = cx.new(|cx| AutomationModel::new(app.clone(), id, cx));
        // A window opened over a closed one's edits starts clean.
        model.update(cx, |model, cx| model.sync_unsaved(cx));
        let view = cx.new(|cx| AutomationView::new(model, app, window, cx));
        self.automation = Some((selection, view));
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
        let busy = app.is_busy();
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
                                    .disabled(!connected || busy)
                                    .loading(app.is_creating())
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
            .children(connection_footer(
                app.connection(),
                !matches!(app.tray(), Tray::Shown),
                cx,
            ))
    }

    fn sections(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let selected = app.selected();
        let sidebar = sidebar(app.tasks(), app.projects());
        let mut next_row = 0;
        let projects = self.projects_section(&sidebar.projects, selected, &mut next_row, cx);
        let rows: Vec<AnyElement> = sidebar
            .standalone
            .iter()
            .map(|task| {
                next_row += 1;
                Self::task_row(next_row, task, selected == Some(task.id), false, cx)
            })
            .collect();
        v_flex()
            .gap_3()
            .child(projects)
            .child(section(
                "Tasks",
                None,
                if rows.is_empty() {
                    vec![placeholder(IconName::Inbox, "Your Tasks show up here", cx)]
                } else {
                    rows
                },
                cx,
            ))
            .child(self.automations_section(cx))
    }

    /// A Task's row; `nested` when it sits under a Project.
    fn task_row(
        index: usize,
        task: &TaskInfo,
        selected: bool,
        nested: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = task.id;
        h_flex()
            .id(("task", index))
            .h(px(ROW_HEIGHT))
            .gap_2()
            .px_2()
            .when(nested, |row| row.pl(px(NESTED_INDENT)))
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .when(selected, |row| {
                row.bg(cx.theme().sidebar_accent)
                    .text_color(cx.theme().sidebar_accent_foreground)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!selected, |row| {
                row.text_color(cx.theme().sidebar_foreground)
                    .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.6)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |app, cx| app.select(Some(id), cx));
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(tasks::title(task).to_owned()),
            )
            .children(status_mark(&task.status, cx))
            .into_any_element()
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

    fn welcome(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let connected = *app.connection() == Connection::Ready;
        let busy = app.is_busy();
        v_flex()
            .size_full()
            .justify_center()
            .items_center()
            .gap_5()
            .p_8()
            .child(brand_mark(px(44.)))
            .child(
                v_flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("What should Claude work on?"),
                    )
                    .child(
                        div()
                            .max_w(px(WELCOME_TEXT_WIDTH))
                            .text_center()
                            .child(muted(
                                "Start a Chat, work in one of your Folders, or pick up a Task \
                         from the sidebar.",
                                cx,
                            )),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("welcome-new-chat")
                            .primary()
                            .icon(IconName::Plus)
                            .label("New Chat")
                            .disabled(!connected || busy)
                            .loading(app.is_creating())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::new_chat);
                            })),
                    )
                    .child(
                        Button::new("welcome-new-cowork-task")
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label("New Cowork task")
                            .disabled(!connected || busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::new_cowork_task);
                            })),
                    ),
            )
    }

    /// The panel the open Task or Automation sits on. With no sidebar
    /// beside it, it clears the frame's left edge as it clears the right.
    fn content(&self, sidebar_hidden: bool, cx: &Context<'_, Self>) -> impl IntoElement {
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
                    .child(match (&self.automation, &self.task) {
                        (Some((_, automation)), _) => automation.clone().into_any_element(),
                        (None, Some(task)) => task.clone().into_any_element(),
                        (None, None) => self.welcome(cx).into_any_element(),
                    }),
            )
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let sidebar_hidden = self.app.read(cx).layout().sidebar_hidden();
        // The frame paints the chrome behind the title bar and the sidebar;
        // the open Task or Automation sits on an opaque panel inset from it.
        v_flex()
            .size_full()
            .text_color(cx.theme().foreground)
            .child(self.title_bar(window, cx))
            .child(self.notices(cx))
            .children(self.discard_prompt(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(!sidebar_hidden, |row| row.child(self.sidebar(cx)))
                    .child(self.content(sidebar_hidden, cx)),
            )
    }
}

/// The menu beside New Chat: New Cowork task and New Project.
fn new_menu(
    view: WeakEntity<MainWindow>,
    app: &Entity<AppState>,
    connected: bool,
    cx: &App,
) -> impl IntoElement {
    let app = app.clone();
    raised(Button::new("new-menu"), cx)
        .icon(IconName::ChevronDown)
        .tooltip("More ways to start")
        .disabled(!connected)
        .dropdown_menu(move |menu, _, cx| start_menu(menu, &view, &app, cx))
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

fn placeholder(icon: IconName, text: &'static str, cx: &App) -> AnyElement {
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

/// What the sidebar shows next to a Task that needs attention.
fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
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
        TaskStatus::AwaitingApproval => Some(dot(brand())),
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

/// The foot of the sidebar: a connection problem, if there is one, and the
/// Quit button, if the app has no tray icon. Nothing when it has neither.
fn connection_footer(
    connection: &Connection,
    show_quit: bool,
    cx: &App,
) -> Option<impl IntoElement> {
    let problem = connection_problem(connection, cx);
    if problem.is_none() && !show_quit {
        return None;
    }
    let footer = h_flex()
        .h(px(34.))
        .flex_none()
        .justify_end()
        .gap_2()
        .px_4()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .when_some(problem, |footer, (color, text)| {
            footer
                .child(div().size(px(6.)).rounded_full().bg(color))
                .child(div().flex_1().min_w_0().truncate().child(text))
        })
        // Without a tray icon the window is the only way to end the app.
        .when(show_quit, |footer| {
            footer.child(
                Button::new("quit")
                    .xsmall()
                    .ghost()
                    .text_color(cx.theme().muted_foreground)
                    .label("Quit")
                    .tooltip("Quit Concierge (Ctrl+Q)")
                    .on_click(|_, _, cx| cx.quit()),
            )
        });
    Some(footer)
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
