//! Settings in the Main window: opening it in place of the open Task or
//! Automation, moving between its sections, and going back.

use gpui::Context;

use super::AppState;
use crate::model::selection::{Selection, SettingsSection};

impl AppState {
    /// Opens Settings on the section the user last looked at. Settings
    /// already open stays as it is. Unsaved edits in the Automation editor
    /// are asked about first, as for any other switch.
    pub(crate) fn open_settings(&mut self, cx: &mut Context<'_, Self>) {
        if self.settings_open() {
            return;
        }
        self.set_selection(Some(Selection::Settings(self.settings_section)), cx);
    }

    /// Shows `section` of Settings, opening Settings if it isn't open.
    pub(crate) fn show_settings_section(
        &mut self,
        section: SettingsSection,
        cx: &mut Context<'_, Self>,
    ) {
        self.settings_section = section;
        self.set_selection(Some(Selection::Settings(section)), cx);
    }

    /// Shows Settings' Network section, from a Task's notice, with the
    /// hosts its proxy `refused` offered to add.
    pub(crate) fn open_network_settings(
        &mut self,
        refused: Vec<String>,
        cx: &mut Context<'_, Self>,
    ) {
        self.refused_hosts = refused;
        self.show_settings_section(SettingsSection::Network, cx);
    }

    /// The hosts the Network section offers to add, from the notice the
    /// user last followed to it.
    pub(crate) fn refused_hosts(&self) -> &[String] {
        &self.refused_hosts
    }

    /// Shows Settings' Connectors section, from a Task's notice, with the
    /// Connectors it named pointed out.
    pub(crate) fn open_connectors_settings(
        &mut self,
        connectors: Vec<String>,
        cx: &mut Context<'_, Self>,
    ) {
        self.pointed_connectors = connectors;
        self.show_settings_section(SettingsSection::Connectors, cx);
    }

    /// The Connectors the Connectors section points out, from the notice
    /// the user last followed to it.
    pub(crate) fn pointed_connectors(&self) -> &[String] {
        &self.pointed_connectors
    }

    /// Stops offering the refused hosts.
    pub(crate) fn dismiss_refused_hosts(&mut self, cx: &mut Context<'_, Self>) {
        if !self.refused_hosts.is_empty() {
            self.refused_hosts = Vec::new();
            cx.notify();
        }
    }

    /// Leaves Settings for what was open before it: a Task, an Automation,
    /// or the welcome when that is gone or nothing was open.
    pub(crate) fn close_settings(&mut self, cx: &mut Context<'_, Self>) {
        if !self.settings_open() {
            return;
        }
        // A notice points them out for this visit only.
        self.pointed_connectors = Vec::new();
        let back = self.before_settings.take().filter(|before| match before {
            Selection::Task(task) => self.tasks.get(*task).is_some(),
            Selection::Automation(automation) => self.automations.get(*automation).is_some(),
            Selection::Project(project) => self.projects.contains(*project),
            Selection::NewAutomation(_) => true,
            Selection::Settings(_) => false,
        });
        self.open(back, cx);
    }

    /// Whether Settings is open in the Main window.
    pub(crate) const fn settings_open(&self) -> bool {
        matches!(self.selection, Some(Selection::Settings(_)))
    }

    /// The Settings section shown, or the one Settings opens on next.
    pub(crate) const fn settings_section(&self) -> SettingsSection {
        match self.selection {
            Some(Selection::Settings(section)) => section,
            _ => self.settings_section,
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use crate::model::selection::{Selection, SettingsSection};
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

    /// The app with the Task listed and open.
    fn on_the_task(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let (app, runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
                cx,
            );
            app.select(Some(task_id()), cx);
        });
        (app, runtime)
    }

    #[gpui::test]
    fn settings_opens_on_general_and_closing_it_returns_to_the_task(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);

        app.update(cx, AppState::open_settings);
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Settings(SettingsSection::General))
            );
            assert_eq!(app.selected(), None);
        });

        app.update(cx, AppState::close_settings);
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));
    }

    #[gpui::test]
    fn opening_settings_again_keeps_the_section_and_what_to_go_back_to(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);
        app.update(cx, |app, cx| {
            app.open_settings(cx);
            app.show_settings_section(SettingsSection::About, cx);
            app.open_settings(cx);
        });
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Settings(SettingsSection::About))
            );
        });

        app.update(cx, AppState::close_settings);
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));
        // The next visit starts where the last one ended.
        app.update(cx, AppState::open_settings);
        app.read_with(cx, |app, _| {
            assert_eq!(app.settings_section(), SettingsSection::About);
        });
    }

    #[gpui::test]
    fn a_task_deleted_while_settings_is_open_returns_to_the_welcome(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);
        app.update(cx, |app, cx| {
            app.open_settings(cx);
            app.receive(ListFeed::Event(TaskListEvent::Deleted(task_id())), cx);
            app.close_settings(cx);
        });

        app.read_with(cx, |app, _| assert_eq!(app.selection(), None));
    }

    #[gpui::test]
    fn unsaved_automation_edits_hold_settings_until_discarded(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);
        app.update(cx, |app, cx| {
            app.start_new_automation(cx);
            app.set_unsaved_edits(true, cx);
            app.open_settings(cx);
        });
        app.read_with(cx, |app, _| {
            assert!(app.is_asking_to_discard());
            assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
        });

        app.update(cx, AppState::discard_edits);
        app.read_with(cx, |app, _| assert!(app.settings_open()));
    }

    #[gpui::test]
    fn the_next_task_from_settings_is_the_one_after_the_task_open_before_it(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = app(cx);
        let ids: Vec<TaskId> = (1..=3)
            .map(|n| {
                format!("0190f0e2-6c1e-7b1a-9f00-00000000001{n}")
                    .parse()
                    .unwrap()
            })
            .collect();
        let tasks = ids
            .iter()
            .enumerate()
            .map(|(place, id)| TaskInfo {
                id: *id,
                place: i64::try_from(place).unwrap(),
                ..task()
            })
            .collect();
        // Down twice from nothing open opens the second row.
        let second = app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks)), cx);
            app.select_adjacent(true, cx);
            let first = app.selected();
            app.select_adjacent(true, cx);
            assert_ne!(app.selected(), first);
            app.selected().unwrap()
        });
        let third = app.update(cx, |app, cx| {
            app.select_adjacent(true, cx);
            let third = app.selected().unwrap();
            app.select(Some(second), cx);
            third
        });

        app.update(cx, |app, cx| {
            app.open_settings(cx);
            app.select_adjacent(true, cx);
        });

        app.read_with(cx, |app, _| {
            assert!(!app.settings_open());
            assert_eq!(app.selected(), Some(third));
        });
    }

    #[gpui::test]
    fn a_notices_link_opens_the_network_section_with_the_refused_hosts(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);

        app.update(cx, |app, cx| {
            app.open_network_settings(vec!["mcp.linear.app".to_owned()], cx);
        });
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Settings(SettingsSection::Network))
            );
            assert_eq!(app.refused_hosts(), ["mcp.linear.app"]);
        });

        // They stay offered across leaving Settings, until dismissed.
        app.update(cx, |app, cx| {
            app.close_settings(cx);
            app.open_settings(cx);
        });
        app.read_with(cx, |app, _| assert_eq!(app.refused_hosts().len(), 1));
        app.update(cx, AppState::dismiss_refused_hosts);
        app.read_with(cx, |app, _| assert_eq!(app.refused_hosts().len(), 0));
    }

    #[gpui::test]
    fn a_notices_link_opens_connectors_pointing_out_the_ones_it_named(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);

        app.update(cx, |app, cx| {
            app.open_connectors_settings(vec!["plugin:hm:mailspring".to_owned()], cx);
        });
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Settings(SettingsSection::Connectors))
            );
            assert_eq!(app.pointed_connectors(), ["plugin:hm:mailspring"]);
        });

        // Only for this visit.
        app.update(cx, |app, cx| {
            app.close_settings(cx);
            app.open_settings(cx);
        });
        app.read_with(cx, |app, _| assert_eq!(app.pointed_connectors().len(), 0));
    }

    #[gpui::test]
    fn the_daemon_saying_the_connectors_changed_moves_the_revision(cx: &mut TestAppContext) {
        let (app, _runtime) = on_the_task(cx);

        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::ConnectorsChanged), cx);
        });

        app.read_with(cx, |app, _| assert_eq!(app.connectors_revision(), 1));
    }

    #[gpui::test]
    fn a_task_clicked_in_the_sidebar_leaves_settings_for_it(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
                cx,
            );
            app.open_settings(cx);
            app.select(Some(task_id()), cx);
        });

        app.read_with(cx, |app, _| {
            assert!(!app.settings_open());
            assert_eq!(app.selected(), Some(task_id()));
        });
    }
}
