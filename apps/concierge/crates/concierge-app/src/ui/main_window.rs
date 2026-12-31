//! The Main window: its own title bar, the notices, the sidebar with search,
//! and the open Task, Project or Automation. The sidebar, and each Task's Outputs
//! panel, can be hidden; the layout is kept between runs.

mod account_groups;
mod automations;
mod chrome;
pub(crate) mod confirm;
#[cfg(test)]
mod drag_tests;
mod keys;
mod projects;
mod setup;
#[cfg(any(test, feature = "ui-snapshots"))]
mod shown_search;
mod sidebar_row;
mod star;
mod task_rows;
mod title_bar;
#[cfg(feature = "ui-snapshots")]
pub(crate) use title_bar::begin_snapshot_run;
mod welcome;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use confirm::confirm_delete_task;
pub(crate) use keys::key_binding;
#[cfg(target_os = "macos")]
pub(crate) use title_bar::TRAFFIC_LIGHTS;

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use std::time::Duration;

use concierge_client::SearchHit;
use concierge_core::{AccountChoice, AutomationId, ProjectId, TaskId};
// The content panel and the raised controls, shared with Ensemblr (ADR 0119).
use ensemblr_ui::chrome::{
    PANEL_INSET, PANEL_RADIUS, panel, raised, raised_edge, raised_fill_color,
};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::title_bar::Chrome;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, HighlightStyle,
    InteractiveElement, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled, StyledText, Subscription, Task, Window, actions, div, linear_color_stop,
    linear_gradient, px,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, Theme, h_flex, v_flex,
};

use crate::model::grants::HELD_BACK;
use crate::model::placement::groups::by_account;
use crate::model::projects::{ProjectGroup, sidebar};
use crate::model::search::snippet;
use crate::model::selection::{Selection, Switch};
use crate::model::status::{Connection, Notice, Remedy, Severity};
use crate::model::tasks;
use crate::state::app::{AppState, CloseMain, ListChanged};
use crate::state::automation::AutomationModel;
use crate::state::task::TaskModel;
use crate::ui::automation_view::AutomationView;
use crate::ui::keyboard::Reach as _;
use crate::ui::keyboard::TabStops as _;
use crate::ui::parts::{brand, heading, muted, no_text_selection};
use crate::ui::project_view::ProjectView;
use crate::ui::settings::SettingsView;
use crate::ui::task_view::TaskView;
use crate::ui::window_frame;
use crate::words::tr;
pub(crate) use chrome::status_mark;
use chrome::{callout, notice_banner, sidebar_footer};
pub(crate) use projects::delete_project_row;
use projects::{Naming, new_menu};
use sidebar_row::placeholder;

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

/// How tall the fade is where the sidebar's list meets its footer.
const SIDEBAR_FADE: f32 = 20.;

/// The sidebar's width.
pub(crate) const SIDEBAR_WIDTH: f32 = 252.;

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

/// The box a row is being renamed in, in place of the row.
struct Renaming<Id> {
    id: Id,
    /// The name the row showed, so an unchanged one sends nothing.
    was: String,
    input: Entity<InputState>,
    _events: Subscription,
}

/// The Main window's root view.
pub(crate) struct MainWindow {
    app: Entity<AppState>,
    /// The platform title band a snapshot asks to draw. Real windows read
    /// theirs from the window itself.
    snapshot_chrome: Option<Chrome>,
    /// Whether the search takes the keyboard after the next frame: the
    /// search shortcut left Settings, and the Task it went back to claims
    /// the keyboard as it draws.
    claim_search: bool,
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
    renaming: Option<Renaming<TaskId>>,
    /// The box a Project is being renamed in.
    renaming_project: Option<Renaming<ProjectId>>,
    /// The Account groups the user folded to their heading, for this run.
    folded_accounts: std::collections::HashSet<AccountChoice>,
    /// The Account groups the user opened that start folded to their
    /// heading: an empty one, or one they aren't working in.
    opened_empty: std::collections::HashSet<AccountChoice>,
    /// The box an Automation is being renamed in.
    renaming_automation: Option<Renaming<AutomationId>>,
    /// The title bar was pressed; moving the pointer now moves the window.
    moving_window: bool,
    /// Where the sidebar's list is scrolled to.
    sidebar_scroll: gpui::ScrollHandle,
    /// How far the Setup screen is scrolled, in a window too short for it.
    setup_scroll: gpui::ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    pub(crate) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self::with_chrome(app, None, window, cx)
    }

    /// A Main window whose title band draws `chrome`, regardless of the
    /// platform running a snapshot.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn new_for_snapshot(
        app: Entity<AppState>,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self::with_chrome(app, Some(chrome), window, cx)
    }

    /// A Main window on `app`, whose title band draws `snapshot_chrome` or,
    /// with none, the real `window`'s own. Subscribes through `cx` to what it
    /// shows, and returns it with the selected view open.
    fn with_chrome(
        app: Entity<AppState>,
        snapshot_chrome: Option<Chrome>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || tr("main-window-search-placeholder"))
        });
        let mut subscriptions = vec![
            cx.observe_in(&app, window, |this, _, window, cx| {
                this.open_selected(window, cx);
                this.invite_to_star(window, cx);
            }),
            cx.subscribe_in(&app, window, |_, _, _: &CloseMain, window, _| {
                window.remove_window();
            }),
            cx.subscribe(&app, |_, _, _: &ListChanged, cx| cx.notify()),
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
                        app.load_harnesses(cx);
                        app.load_accounts(cx);
                        app.load_automations(cx);
                        app.check_grants(cx);
                        app.check_setup_on_return(cx);
                    });
                    // The Instructions may have changed in the editor.
                    if let Some(project) = &this.project {
                        project.update(cx, ProjectView::refresh);
                    }
                }
            }),
        ];
        if snapshot_chrome.is_none() {
            // Light or dark follows the desktop, and changes with it.
            subscriptions.push(window.observe_window_appearance(|window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
            }));
            Theme::sync_system_appearance(Some(window), cx);
        }
        window_frame::round(window, cx);
        // Closing the window from the desktop asks first while the editor
        // holds unsaved edits; the title bar's own button does the same.
        let closing = app.clone();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, |app, cx| app.leave(Switch::CloseWindow, cx))
        });
        // The Setup screen polls only while a Main window is open.
        app.update(cx, |app, cx| app.note_main_window(true, cx));
        cx.on_release(|this: &mut Self, cx| {
            this.app
                .update(cx, |app, cx| app.note_main_window(false, cx));
        })
        .detach();
        let mut this = Self {
            app,
            snapshot_chrome,
            task: None,
            project: None,
            automation: None,
            settings: None,
            search,
            claim_search: false,
            results: Search::Idle,
            searching: None,
            naming: None,
            renaming: None,
            renaming_project: None,
            folded_accounts: std::collections::HashSet::new(),
            opened_empty: std::collections::HashSet::new(),
            renaming_automation: None,
            moving_window: false,
            sidebar_scroll: gpui::ScrollHandle::new(),
            setup_scroll: gpui::ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        this.open_selected(window, cx);
        cx.defer_in(window, Self::watch_for_star_invite);
        this
    }

    /// The Task view open in the window, if any.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn task_view(&self) -> Option<&Entity<TaskView>> {
        self.task.as_ref()
    }

    /// Settings, while it is open in the window.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn settings_view(&self) -> Option<&Entity<SettingsView>> {
        self.settings.as_ref()
    }

    /// The Project screen open in the window, if any.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn project_view(&self) -> Option<&Entity<ProjectView>> {
        self.project.as_ref()
    }

    /// The Automation view open in the window, if any.
    #[cfg(any(test, feature = "ui-snapshots"))]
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
    ///
    /// Draws it in `window` through `cx`. The Automation editor goes when
    /// Settings opens, as its edits are gone by then; the Task stays for when
    /// the user comes back.
    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let selection = self.app.read(cx).selection();
        let leaving_settings =
            self.settings.is_some() && !matches!(selection, Some(Selection::Settings(_)));
        match selection {
            Some(Selection::Settings(_)) => {
                self.automation = None;
                self.project = None;
                self.open_settings_view(window, cx);
                return;
            }
            Some(selection @ (Selection::Automation(_) | Selection::NewAutomation(_))) => {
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

    /// Shows the box `id` is renamed in, in the field of `self` that `slot`
    /// picks: it holds what `name` reads for it, focused and all selected,
    /// and calls `finish` on Enter or when the keyboard leaves it, so clicking
    /// away keeps the name. Does nothing for an `id` with no name.
    ///
    /// `window` and `cx` make the field and subscribe to it.
    fn open_rename<Id: Copy>(
        &mut self,
        id: Id,
        name: fn(&AppState, Id) -> Option<String>,
        slot: fn(&mut Self) -> &mut Option<Renaming<Id>>,
        finish: fn(&mut Self, &mut Context<'_, Self>),
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(was) = name(self.app.read(cx), id) else {
            return;
        };
        let held = was.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(held));
        let events =
            cx.subscribe_in(
                &input,
                window,
                move |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter { .. } | InputEvent::Blur => finish(this, cx),
                    InputEvent::Change | InputEvent::Focus => {}
                },
            );
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        *slot(self) = Some(Renaming {
            id,
            was,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Opens the editor for `selection`, a saved Automation or a new one, in
    /// `window` through `cx`.
    ///
    /// A new Automation just saved stays in its editor, which now follows it,
    /// since its Connectors may still have changes on their way. A new one
    /// starts with its name, a saved one with the tab it opens on, so the
    /// screen's keys work at once.
    fn open_automation(
        &mut self,
        selection: Selection,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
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
        let view = cx.new(|cx| AutomationView::new(model, app, window, cx));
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
}

impl MainWindow {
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
        let chrome = window_frame::see_through(cx.theme().sidebar, cx);
        no_text_selection(v_flex())
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .relative()
            .child(
                v_flex()
                    .gap_2()
                    .px_2()
                    .pt_1()
                    .pb_2()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                raised(Button::new("new-chat"), cx)
                                    .flex_1()
                                    .icon(IconName::Plus)
                                    .label(tr("main-window-welcome-new-chat"))
                                    .disabled(!connected || app.start_blocked())
                                    .loading(app.is_creating())
                                    .when(held_back, |button| button.tip(HELD_BACK))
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
                // Its scrollbar shows while there is more to scroll to, so
                // a short window says the list goes on.
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                v_flex()
                    .id("sidebar-list")
                    .size_full()
                    .px_2()
                    // Room for a renamed first row's focus ring.
                    .pt_0p5()
                    .pb_2()
                    .overflow_y_scroll()
                    .track_scroll(&self.sidebar_scroll)
                    .child(match &self.results {
                        Search::Idle => self.sections(cx).into_any_element(),
                        Search::Running => h_flex()
                            .justify_center()
                            .p_6()
                            .child(ensemblr_ui::status_mark::spinner(14., cx.theme().muted_foreground))
                            .into_any_element(),
                        Search::Found(hits) => self.results(hits, cx).into_any_element(),
                        Search::Failed(error) => div()
                            .p_2()
                            .child(muted(error.clone(), cx))
                            .into_any_element(),
                    }),
                    )
                    .child(Scrollbar::vertical(&self.sidebar_scroll)),
            )
            .child(sidebar_footer(app.connection(), app.settings_open(), cx))
            // The list fades into the footer, so a row running under it
            // reads as more to scroll to rather than cut off. Over a blur
            // the chrome is see-through, and a fade into it would lay a
            // second, darker tint over the sidebar's own.
            .when(chrome.a >= 1., |sidebar| sidebar.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(FOOTER_HEIGHT))
                    .h(px(SIDEBAR_FADE))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(chrome.opacity(0.), 0.),
                        linear_color_stop(chrome, 1.),
                    )),
            ))
    }

    /// The pinned Tasks, the Projects with theirs, the Tasks that stand
    /// alone, and the Automations. Once the Machine has two Accounts, the
    /// pinned Tasks stay on top and the rest is grouped under each Account
    /// (ADR 0097).
    fn sections(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let selected = app.selected();
        let sidebar = sidebar(app.tasks(), app.projects());
        let projects = self.menu_projects(cx);
        let pinned = self.pinned_section(&sidebar.pinned, selected, &projects, cx);
        let accounts = app.accounts();
        if !accounts.groups_sidebar() {
            let groups: Vec<&ProjectGroup<'_>> = sidebar.projects.iter().collect();
            return v_flex()
                .gap_3()
                .children(pinned)
                .child(self.projects_section(&groups, selected, &projects, None, cx))
                .child(self.tasks_section(&sidebar.standalone, selected, &projects, None, true, cx))
                .child(self.automations_section(None, &projects, cx));
        }
        let default = accounts.default_choice();
        let also: Vec<AccountChoice> = self.naming_account().into_iter().chain([default]).collect();
        let groups = by_account(&sidebar, app.automations().iter(), accounts, &also);
        let groups: Vec<AnyElement> = groups
            .iter()
            .map(|group| {
                self.account_group(group, group.account == default, selected, &projects, cx)
            })
            .collect();
        v_flex().gap_3().children(pinned).children(groups)
    }

    /// The sidebar's search results: a row per hit in `hits`, or that nothing
    /// matched, read through `cx`.
    fn results(&self, hits: &[SearchHit], cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let highlight = match_highlight(cx);
        let mut rows: Vec<AnyElement> = hits
            .iter()
            .enumerate()
            .map(|(index, hit)| {
                let title = app
                    .tasks()
                    .get(hit.task)
                    .map_or(tasks::UNTITLED.get(), tasks::title)
                    .to_owned();
                let (text, matches) = snippet(&hit.snippet);
                let task = hit.task;
                v_flex()
                    .id(("hit", index))
                    .reachable()
                    .gap_1()
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(Fill::Hover.on_sidebar(cx)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app.update(cx, |app, cx| app.select(Some(task), cx));
                    }))
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .line_clamp(3)
                            .text_ellipsis()
                            .child(StyledText::new(text).with_highlights(
                                matches.into_iter().map(|range| (range, highlight)),
                            )),
                    )
                    .into_any_element()
            })
            .collect();
        if rows.is_empty() {
            rows.push(placeholder(
                IconName::Search,
                tr("main-window-search-no-match"),
                cx,
            ));
        }
        section(tr("main-window-search-results"), None, rows, cx)
    }

    /// Stacks the daemon's notices above the panel, avoiding a duplicate offline notice
    /// when the empty pane already provides its own reconnect action.
    fn notices(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let mut notices = app.notices();
        let pane_says_offline = self.settings.is_none()
            && self.automation.is_none()
            && self.project.is_none()
            && self.task.is_none()
            && matches!(
                app.connection(),
                Connection::Unreachable { .. } | Connection::Unanswered { .. }
            );
        if pane_says_offline {
            notices.retain(|notice| notice.remedy != Some(Remedy::Reconnect));
        }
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

    /// The update toast, while the update controls have a notice, read from
    /// them through `cx` on every draw.
    fn update_toast(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        self.app
            .read(cx)
            .updates()
            .and_then(|controls| ensemblr_ui::updates::toast(controls, cx))
            .into_iter()
            .collect()
    }

    /// Where the update toast goes: floating at the panel's top right, under
    /// the header every Task and Project page shares, or, `in_settings`,
    /// whose pages have no fixed header, at the top of the page. Reads the
    /// notice through `cx`. Returns the floating stack, if there is a toast.
    fn placed_toast(&self, in_settings: bool, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let header = if in_settings {
            0.
        } else {
            crate::ui::task_view::HEADER_HEIGHT
        };
        ensemblr_ui::toast::stack(px(header), px(PANEL_INSET), self.update_toast(cx))
    }

    /// The open Task, Project or Automation, or the welcome, on the panel.
    fn content(&self, sidebar_hidden: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let shown = if let Some((_, automation)) = &self.automation {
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

impl Render for MainWindow {
    /// Draws the Main `window` with `cx` and returns its element tree.
    ///
    /// A search asked for is focused after this draw, since the views drawn
    /// later read whether the sidebar folded. The frame paints the chrome
    /// behind the title bar and the sidebar, and the open Task or Automation
    /// sits on an opaque panel inset from it. Settings draws its own nav in the
    /// sidebar's place, beside its own panel, so there is one navigation column,
    /// not two. The Setup screen takes the whole width until Claude Code is set
    /// up.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if std::mem::take(&mut self.claim_search) {
            cx.defer_in(window, |this, window, cx| {
                this.search
                    .update(cx, |search, cx| search.focus(window, cx));
            });
        }
        let width = f32::from(window.viewport_size().width);
        self.app.update(cx, |app, _| app.fit_window(width));
        let app = self.app.read(cx);
        let in_settings = matches!(app.selection(), Some(Selection::Settings(_)));
        let sidebar_hidden = !app.sidebar_shown() || in_settings;
        let setup = app.setup();
        let body = match setup {
            Some(setup) => {
                panel(true, self.setup_screen(&setup, cx).into_any_element(), cx).into_any_element()
            }
            None if in_settings && let Some(settings) = &self.settings => {
                settings.clone().into_any_element()
            }
            None => h_flex()
                .size_full()
                .when(!sidebar_hidden, |row| row.child(self.sidebar(cx)))
                .child(self.content(sidebar_hidden, cx))
                .into_any_element(),
        };
        let toast = self.placed_toast(in_settings, cx);
        v_flex()
            .size_full()
            .text_color(cx.theme().foreground)
            .tab_stops()
            .on_key_down(cx.listener(Self::on_key_down))
            .child(self.title_bar(window, cx))
            .child(self.notices(cx))
            .children(self.discard_prompt(cx))
            .child(
                h_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .children(toast),
            )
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
    ensemblr_ui::nav_row::list()
        .child(
            h_flex()
                // Room for a dense button where there is one, no more.
                .h(px(if action.is_some() {
                    ensemblr_ui::parts::DENSE_CONTROL
                } else {
                    24.
                }))
                .pl_2()
                .pr_0p5()
                .justify_between()
                .child(heading(title, cx))
                .children(action),
        )
        .children(rows)
}

/// How a search excerpt marks a match, in the theme read through `cx`.
///
/// It sets no weight. GPUI picks where a clamped text ends by the widths of
/// its own font, so a heavier match would push the ellipsis out of the three
/// lines.
fn match_highlight(cx: &App) -> HighlightStyle {
    HighlightStyle {
        color: Some(cx.theme().foreground),
        background_color: Some(brand(cx).opacity(0.25)),
        ..HighlightStyle::default()
    }
}

#[cfg(test)]
mod highlight_tests {
    use super::match_highlight;

    #[gpui::test]
    fn a_search_match_sets_no_weight(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);

        let highlight = cx.update(|cx| match_highlight(cx));

        assert_eq!(highlight.font_weight, None);
        assert!(highlight.background_color.is_some());
    }
}
