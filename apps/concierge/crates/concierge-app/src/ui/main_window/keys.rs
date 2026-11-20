//! The in-app shortcuts' actions, and what the Main window does for each.
//! The keystrokes are the user's, in `state::shortcuts`; the app routes
//! every action but Quit to the Main window while the user is in it.

use ensemblr_ui::timeline::rail::{NextPrompt, PreviousPrompt, Step};
use gpui::{App, Context, KeyBinding, KeyDownEvent, Window};
use gpui_component::WindowExt as _;

use super::{
    MainWindow, NewChat, NextTask, OpenSettings, PreviousTask, Quit, SearchTasks, ToggleOutputs,
    ToggleSidebar,
};
use crate::model::shortcuts::Command;
use crate::state::app::AppState;

/// The binding of `command` to `keys`, in GPUI's text, with its action, for
/// every window. `None` when GPUI doesn't take the keystroke.
pub(crate) fn key_binding(command: Command, keys: &str, cx: &App) -> Option<KeyBinding> {
    let action: Box<dyn gpui::Action> = match command {
        Command::NewChat => Box::new(NewChat),
        Command::OpenSettings => Box::new(OpenSettings),
        Command::SearchTasks => Box::new(SearchTasks),
        Command::PreviousTask => Box::new(PreviousTask),
        Command::NextTask => Box::new(NextTask),
        Command::PreviousPrompt => Box::new(PreviousPrompt),
        Command::NextPrompt => Box::new(NextPrompt),
        Command::ToggleSidebar => Box::new(ToggleSidebar),
        Command::ToggleOutputs => Box::new(ToggleOutputs),
        Command::Quit => Box::new(Quit),
    };
    KeyBinding::load(keys, action, None, false, None, cx)
        .inspect_err(|error| tracing::warn!(%error, "GPUI refused a shortcut"))
        .ok()
}

impl MainWindow {
    /// Starts a Chat and opens it, as the New Chat button does.
    pub(crate) fn new_chat(&mut self, cx: &mut Context<'_, Self>) {
        self.app.update(cx, AppState::new_chat);
    }

    /// Opens Settings in place of the open Task. Settings already open
    /// gets the keyboard back, so Esc returns from it again.
    pub(crate) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.app.update(cx, AppState::open_settings);
        if let Some(settings) = &self.settings {
            settings.update(cx, |settings, cx| settings.focus(window, cx));
        }
    }

    /// Esc leaves Settings wherever the keyboard is in the Main window,
    /// unless something under it took the key first: the shortcut recorder,
    /// a menu or a text field. An open dialog keeps it.
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let keystroke = &event.keystroke;
        let escape = keystroke.key == "escape" && keystroke.modifiers.number_of_modifiers() == 0;
        if !escape || !self.app.read(cx).settings_open() || window.has_active_dialog(cx) {
            return;
        }
        cx.stop_propagation();
        self.app.update(cx, AppState::close_settings);
    }

    /// Puts the cursor in the search box, showing the sidebar first if it
    /// is hidden.
    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // Settings hides the sidebar the search sits in: leave it first,
        // and give the search the keyboard once the sidebar is drawn again,
        // after the Task it goes back to has claimed it.
        if self.app.read(cx).settings_open() {
            self.app.update(cx, AppState::close_settings);
            self.claim_search = true;
            cx.notify();
            return;
        }
        if !self.app.read(cx).sidebar_shown() {
            self.app.update(cx, AppState::toggle_sidebar);
        }
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    /// Scrolls the open Task's history a prompt back or on.
    pub(crate) fn jump_prompt(&self, step: Step, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(task) = &self.task {
            task.update(cx, |task, cx| task.jump_prompt(step, window, cx));
        }
    }

    /// Opens the Task below the open one in the sidebar, or above it when
    /// not `down`.
    pub(crate) fn select_adjacent(&mut self, down: bool, cx: &mut Context<'_, Self>) {
        let this = &*self;
        self.app.update(cx, |app, cx| {
            app.select_adjacent_in(down, cx, |app, selected| this.shown_order(app, selected));
        });
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{AccountEntry, TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, AccountChoice, AccountId, ApprovalMode, TaskId};
    use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
    use tokio::runtime::Runtime;

    use super::MainWindow;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::shortcuts;

    fn task_id() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
    }

    fn task() -> TaskInfo {
        TaskInfo {
            id: task_id(),
            title: None,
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
            account: AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        }
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }

    /// The Main window on the Task with Settings open, and the keyboard in
    /// the sidebar's search box.
    fn settings_open_with_the_keyboard(
        cx: &mut TestAppContext,
    ) -> (
        Entity<AppState>,
        Entity<MainWindow>,
        &mut VisualTestContext,
        Runtime,
    ) {
        cx.update(gpui_component::init);
        cx.update(|cx| shortcuts::start(None, super::key_binding, cx));
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
                cx,
            );
            app.select(Some(task_id()), cx);
        });
        let mut main = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();
        draw(cx);
        app.update(cx, AppState::open_settings);
        draw(cx);
        // Opening Settings gave it the keyboard; its sidebar, search and
        // all, is out of the way while it is open.
        draw(cx);
        (app, main, cx, runtime)
    }

    fn search_focused(main: &Entity<MainWindow>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| {
            main.read(cx)
                .search
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        })
    }

    #[gpui::test]
    fn escape_leaves_settings(cx: &mut TestAppContext) {
        let (app, _main, cx, _runtime) = settings_open_with_the_keyboard(cx);
        app.read_with(cx, |app, _| assert!(app.settings_open()));

        cx.simulate_keystrokes("escape");

        app.read_with(cx, |app, _| {
            assert!(!app.settings_open());
            assert_eq!(app.selected(), Some(task_id()));
        });
    }

    #[gpui::test]
    fn searching_from_settings_leaves_it_for_the_sidebar(cx: &mut TestAppContext) {
        let (app, main, cx, _runtime) = settings_open_with_the_keyboard(cx);

        cx.update(|window, cx| {
            main.update(cx, |main, cx| main.focus_search(window, cx));
        });
        draw(cx);
        cx.run_until_parked();
        draw(cx);

        app.read_with(cx, |app, _| assert!(!app.settings_open()));
        assert!(search_focused(&main, cx));
    }

    #[gpui::test]
    fn opening_settings_again_gives_it_the_keyboard(cx: &mut TestAppContext) {
        let (app, main, cx, _runtime) = settings_open_with_the_keyboard(cx);

        cx.update(|window, cx| {
            main.update(cx, |main, cx| main.open_settings(window, cx));
        });
        draw(cx);

        assert!(!search_focused(&main, cx));
        app.read_with(cx, |app, _| assert!(app.settings_open()));
    }

    #[gpui::test]
    fn next_task_skips_the_tasks_of_a_folded_account(cx: &mut TestAppContext) {
        let account = |last: &str| {
            AccountChoice::Account(
                format!("0190f0e2-6c1e-7b1a-9f00-0000000000{last}")
                    .parse::<AccountId>()
                    .unwrap(),
            )
        };
        let (home, work) = (account("a1"), account("a2"));
        let entries: Vec<AccountEntry> = [home, work]
            .iter()
            .map(|account| AccountEntry {
                account: account.account().unwrap(),
                server: "https://sync.example".to_owned(),
                email: "ada@example.com".to_owned(),
                alias: None,
                machines: Vec::new(),
                problem: None,
                sync: None,
                signed_out_elsewhere: false,
            })
            .collect();
        cx.update(gpui_component::init);
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let at_home: TaskId = "0190f0e2-6c1e-7b1a-9f00-000000000008".parse().unwrap();
        app.update(cx, |app, cx| {
            app.take_in_accounts(&entries, cx);
            app.take_in_default_account(Some(work), cx);
            let placed = [(at_home, home), (task_id(), work)].map(|(id, account)| TaskInfo {
                id,
                account,
                ..task()
            });
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(placed.to_vec())),
                cx,
            );
        });
        let mut main = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();
        draw(cx);
        // Home is not the Default Account and holds nothing open, so its
        // group is folded; Work's is open.
        cx.update(|_, cx| main.update(cx, |main, cx| main.select_adjacent(true, cx)));
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));
        cx.update(|_, cx| main.update(cx, |main, cx| main.select_adjacent(true, cx)));
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));
    }
}
