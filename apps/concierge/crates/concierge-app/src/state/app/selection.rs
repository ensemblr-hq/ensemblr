//! What [`AppState`] has open in the Main window, and the question before
//! the editor's unsaved edits are saved or thrown away.

use concierge_core::{AutomationId, ProjectId, TaskId};
use gpui::Context;

use super::AppState;
use crate::model::projects::step;
use crate::model::selection::{Selection, Switch};

impl AppState {
    /// Opens `task` in the Main window, or nothing.
    pub(crate) fn select(&mut self, task: Option<TaskId>, cx: &mut Context<'_, Self>) {
        self.set_selection(task.map(Selection::Task), cx);
    }

    /// Opens the Task one row below the open one in the sidebar, or above
    /// it when not `down`. In Settings, the Task open before it counts as
    /// the open one. Past either end nothing changes.
    #[cfg(test)]
    pub(crate) fn select_adjacent(&mut self, down: bool, cx: &mut Context<'_, Self>) {
        self.select_adjacent_in(down, cx, |app, selected| {
            crate::model::projects::sidebar(&app.tasks, &app.projects)
                .shown_order(|project| app.layout.project_collapsed(project), selected)
        });
    }

    /// [`Self::select_adjacent`] over the order `order` gives for the open
    /// Task: the window passes the rows it shows, which the Account groups
    /// and their folds decide.
    pub(crate) fn select_adjacent_in(
        &mut self,
        down: bool,
        cx: &mut Context<'_, Self>,
        order: impl FnOnce(&Self, Option<TaskId>) -> Vec<TaskId>,
    ) {
        let selected = self.selected().or(match self.before_settings {
            Some(Selection::Task(task)) if self.settings_open() => Some(task),
            _ => None,
        });
        let order = order(self, selected);
        if let Some(task) = step(&order, selected, down) {
            self.select(Some(task), cx);
        }
    }

    /// Opens `automation`'s editor and Run history in the Main window.
    pub(crate) fn select_automation(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_selection(Some(Selection::Automation(automation)), cx);
    }

    /// Opens the editor for an Automation that isn't saved yet.
    pub(crate) fn start_new_automation(&mut self, cx: &mut Context<'_, Self>) {
        self.start_new_automation_in(None, cx);
    }

    /// Opens the editor for an Automation that isn't saved yet, set to run
    /// in `project`, or in none.
    pub(crate) fn start_new_automation_in(
        &mut self,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_selection(Some(Selection::NewAutomation(project)), cx);
    }

    /// Opens `project`'s screen in the Main window.
    pub(crate) fn select_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.set_selection(Some(Selection::Project(project)), cx);
    }

    /// Opens `selection`, unless the editor holds unsaved edits: then it
    /// waits for the user to say whether to discard them.
    pub(super) fn set_selection(
        &mut self,
        selection: Option<Selection>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.selection == selection {
            return;
        }
        if self.unsaved_edits {
            self.pending_switch = Some(Switch::Open(selection));
            cx.notify();
            return;
        }
        self.open(selection, cx);
    }

    /// Opens `selection` whatever the editor holds. Its edits are gone, or
    /// its Automation is.
    pub(super) fn open(&mut self, selection: Option<Selection>, cx: &mut Context<'_, Self>) {
        self.unsaved_edits = false;
        self.pending_switch = None;
        self.saving_to_switch = false;
        if self.selection != selection {
            let into_settings = matches!(selection, Some(Selection::Settings(_)));
            if into_settings && !self.settings_open() {
                self.before_settings = self.selection;
            }
            self.selection = selection;
            if let Some(Selection::Automation(automation)) = selection {
                self.load_runs(automation, cx);
            }
        }
        cx.notify();
    }

    /// The open editor says whether it holds edits that aren't saved. Once
    /// it has saved the ones the user chose to save before going on, what
    /// they asked for happens.
    pub(crate) fn set_unsaved_edits(&mut self, unsaved: bool, cx: &mut Context<'_, Self>) {
        if self.unsaved_edits == unsaved {
            return;
        }
        self.unsaved_edits = unsaved;
        if !unsaved {
            let switch = self.pending_switch.take();
            if std::mem::take(&mut self.saving_to_switch)
                && let Some(switch) = switch
                && self.finish_switch(switch, cx)
            {
                self.closing_main_window = true;
            }
        }
        cx.notify();
    }

    /// Whether the user asked to open something else and has to say what
    /// becomes of the unsaved edits first.
    pub(crate) const fn is_asking_to_discard(&self) -> bool {
        self.pending_switch.is_some()
    }

    /// The user chose to save the unsaved edits before going on. The editor
    /// saves them, and what they asked for waits until it says they are.
    pub(crate) fn save_before_switch(&mut self, cx: &mut Context<'_, Self>) {
        if self.pending_switch.is_some() && !self.saving_to_switch {
            self.saving_to_switch = true;
            cx.notify();
        }
    }

    /// Whether the editor is saving the edits so the user can go on.
    pub(crate) const fn is_saving_to_switch(&self) -> bool {
        self.saving_to_switch
    }

    /// The save the user chose before going on didn't go through: they stay
    /// in the editor, which says why.
    pub(crate) fn save_refused(&mut self, cx: &mut Context<'_, Self>) {
        if std::mem::take(&mut self.saving_to_switch) {
            self.pending_switch = None;
            cx.notify();
        }
    }

    /// Whether the Main window should close now that the edits the user
    /// saved before closing it are saved. It says so once.
    pub(crate) fn take_close_request(&mut self) -> bool {
        std::mem::take(&mut self.closing_main_window)
    }

    /// Whether the Main window may close now. While the editor holds
    /// unsaved edits it may not: the user is asked first.
    pub(crate) fn ask_to_close(&mut self, cx: &mut Context<'_, Self>) -> bool {
        self.before_leaving(Switch::CloseWindow, cx)
    }

    /// Returns whether `switch` may proceed or must first ask about unsaved edits.
    pub(crate) fn before_leaving(&mut self, switch: Switch, cx: &mut Context<'_, Self>) -> bool {
        if !self.unsaved_edits {
            return true;
        }
        self.pending_switch = Some(switch);
        cx.notify();
        false
    }

    /// The user chose to throw the unsaved edits away: opens what they asked
    /// for. True when what they asked for is closing the Main window, which
    /// the window then does.
    pub(crate) fn discard_edits(&mut self, cx: &mut Context<'_, Self>) -> bool {
        self.saving_to_switch = false;
        let Some(switch) = self.pending_switch.take() else {
            return false;
        };
        if !matches!(switch, Switch::Restart(..)) {
            self.unsaved_edits = false;
        }
        cx.notify();
        self.finish_switch(switch, cx)
    }

    /// Continues the saved or discarded switch and reports whether to close the Main window.
    fn finish_switch(&mut self, switch: Switch, cx: &mut Context<'_, Self>) -> bool {
        match switch {
            Switch::Open(to) => {
                self.open(to, cx);
                false
            }
            Switch::CloseWindow => true,
            Switch::Quit => {
                cx.defer(crate::app::quit_after_edits);
                false
            }
            Switch::Restart(version, window) => {
                self.continue_update_restart(version, window, cx);
                false
            }
        }
    }

    /// The user chose to keep editing.
    pub(crate) fn keep_editing(&mut self, cx: &mut Context<'_, Self>) {
        self.saving_to_switch = false;
        if self.pending_switch.take().is_some() {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use crate::model::selection::Selection;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};

    fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        (cx.new(|_| AppState::new(io)), runtime)
    }

    fn task_id() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
    }

    fn automation_id() -> AutomationId {
        "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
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
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        }
    }

    fn editing(app: &Entity<AppState>, cx: &mut TestAppContext) {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
                cx,
            );
            app.start_new_automation(cx);
            app.set_unsaved_edits(true, cx);
        });
    }

    #[gpui::test]
    fn an_editor_with_nothing_to_lose_gives_way_at_once(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, AppState::start_new_automation);

        app.update(cx, |app, cx| app.select(Some(task_id()), cx));

        app.read_with(cx, |app, _| {
            assert_eq!(app.selected(), Some(task_id()));
            assert!(!app.is_asking_to_discard());
        });
    }

    #[gpui::test]
    fn unsaved_edits_hold_the_switch_until_the_user_discards_them(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        editing(&app, cx);

        app.update(cx, |app, cx| app.select(Some(task_id()), cx));
        app.read_with(cx, |app, _| {
            assert!(app.is_asking_to_discard());
            assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
        });

        app.update(cx, AppState::discard_edits);
        app.read_with(cx, |app, _| {
            assert!(!app.is_asking_to_discard());
            assert_eq!(app.selected(), Some(task_id()));
        });

        // The edits went with the editor: the next switch isn't held up.
        app.update(cx, |app, cx| app.select(None, cx));
        app.read_with(cx, |app, _| assert_eq!(app.selection(), None));
    }

    /// The app with unsaved edits in the editor, asked to open the Task.
    fn asked_to_open_the_task(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let (app, runtime) = app(cx);
        editing(&app, cx);
        app.update(cx, |app, cx| app.select(Some(task_id()), cx));
        (app, runtime)
    }

    #[gpui::test]
    fn keeping_on_editing_or_a_refused_save_leaves_everything_as_it_was(cx: &mut TestAppContext) {
        let refused_save = |app: &mut AppState, cx: &mut gpui::Context<'_, AppState>| {
            app.save_before_switch(cx);
            app.save_refused(cx);
        };
        let ways: [fn(&mut AppState, &mut gpui::Context<'_, AppState>); 2] =
            [AppState::keep_editing, refused_save];
        for stay in ways {
            let (app, _runtime) = asked_to_open_the_task(cx);

            app.update(cx, stay);

            app.read_with(cx, |app, _| {
                assert!(!app.is_asking_to_discard());
                assert!(!app.is_saving_to_switch());
                assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
            });
            // Still unsaved: asking again asks again.
            app.update(cx, |app, cx| app.select(Some(task_id()), cx));
            app.read_with(cx, |app, _| assert!(app.is_asking_to_discard()));
        }
    }

    #[gpui::test]
    fn choosing_save_opens_what_was_asked_for_once_the_edits_are_saved(cx: &mut TestAppContext) {
        let (app, _runtime) = asked_to_open_the_task(cx);

        app.update(cx, AppState::save_before_switch);
        app.read_with(cx, |app, _| {
            assert!(app.is_saving_to_switch());
            assert!(app.is_asking_to_discard());
            assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
        });

        // The editor saved them.
        app.update(cx, |app, cx| app.set_unsaved_edits(false, cx));
        app.read_with(cx, |app, _| {
            assert!(!app.is_saving_to_switch());
            assert!(!app.is_asking_to_discard());
            assert_eq!(app.selected(), Some(task_id()));
        });
    }

    #[gpui::test]
    fn saving_before_closing_the_main_window_closes_it_once_saved(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        editing(&app, cx);
        assert!(!app.update(cx, AppState::ask_to_close));

        app.update(cx, AppState::save_before_switch);
        assert!(!app.update(cx, |app, _| app.take_close_request()));

        app.update(cx, |app, cx| app.set_unsaved_edits(false, cx));
        assert!(app.update(cx, |app, _| app.take_close_request()));
        assert!(!app.update(cx, |app, _| app.take_close_request()));
    }

    #[gpui::test]
    fn an_automation_deleted_elsewhere_closes_without_asking(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.select_automation(automation_id(), cx);
            app.set_unsaved_edits(true, cx);
            app.automations_loaded(Vec::new(), cx);
        });

        app.read_with(cx, |app, _| {
            assert_eq!(app.selection(), None);
            assert!(!app.is_asking_to_discard());
        });
        app.update(cx, |app, cx| app.select(Some(task_id()), cx));
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));
    }

    #[gpui::test]
    fn closing_the_main_window_over_unsaved_edits_asks_first(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        assert!(app.update(cx, AppState::ask_to_close));
        editing(&app, cx);

        assert!(!app.update(cx, AppState::ask_to_close));
        app.read_with(cx, |app, _| assert!(app.is_asking_to_discard()));
        app.update(cx, AppState::keep_editing);
        app.read_with(cx, |app, _| assert!(!app.is_asking_to_discard()));

        assert!(!app.update(cx, AppState::ask_to_close));
        assert!(app.update(cx, AppState::discard_edits));
        app.read_with(cx, |app, _| {
            assert!(!app.is_asking_to_discard());
            assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
        });
        assert!(app.update(cx, AppState::ask_to_close));
    }
}
