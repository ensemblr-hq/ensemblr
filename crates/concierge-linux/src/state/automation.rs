//! The open Automation's editor: the draft the form fills in, the request in
//! flight and what the daemon last said about it.

use concierge_core::{AutomationId, TaskId};
use gpui::{App, Context, Entity, Subscription, Task};

use crate::model::automations::AutomationDraft;
use crate::state::app::AppState;
use crate::state::folder_chooser::choose_folder;

/// What the editor waits for the daemon to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pending {
    Saving,
    Deleting,
    Starting,
    Rotating,
    /// Turning the Automation on (`true`) or off.
    Switching(bool),
}

/// What a request that finished says next to the form.
const SAVED: &str = "Saved.";
const STARTED: &str = "Started a Run. It shows in the history below.";
const ROTATED: &str = "Made a new secret. The old one no longer works.";

/// One Automation being edited, or a new one being written.
pub(crate) struct AutomationModel {
    app: Entity<AppState>,
    /// The saved Automation, or `None` while the draft is a new one.
    id: Option<AutomationId>,
    draft: AutomationDraft,
    /// The draft as last saved, to tell whether the form has unsaved changes.
    baseline: AutomationDraft,
    /// What the daemon, or the form, last refused.
    error: Option<String>,
    /// What the last request that worked did.
    note: Option<String>,
    pending: Option<Pending>,
    confirming_delete: bool,
    /// Keeps the form in step with what the daemon says about the
    /// Automation.
    _following: Subscription,
}

impl AutomationModel {
    /// The editor for `id`, filled in from the Automation the app knows, or
    /// a blank one for `None`.
    pub(crate) fn new(
        app: Entity<AppState>,
        id: Option<AutomationId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let draft = id
            .and_then(|id| {
                app.read(cx)
                    .automations()
                    .get(id)
                    .map(AutomationDraft::from_info)
            })
            .unwrap_or_default();
        Self {
            _following: cx.observe(&app, |this, _, cx| this.follow_daemon(cx)),
            app,
            id,
            baseline: draft.clone(),
            draft,
            error: None,
            note: None,
            pending: None,
            confirming_delete: false,
        }
    }

    /// Takes in a change to the Automation the daemon reported, such as a
    /// rename from the sidebar or an edit from another client, in every
    /// field the user hasn't changed in the form. What they typed stays.
    fn follow_daemon(&mut self, cx: &mut Context<'_, Self>) {
        let Some(id) = self.id else {
            return;
        };
        if self.pending == Some(Pending::Saving) {
            return;
        }
        let Some(known) = self.app.read(cx).automations().get(id) else {
            return;
        };
        let known = AutomationDraft::from_info(known);
        if known != self.baseline {
            self.draft = self.draft.rebased(&self.baseline, &known);
            self.baseline = known;
            cx.notify();
        }
    }

    pub(crate) const fn id(&self) -> Option<AutomationId> {
        self.id
    }

    pub(crate) const fn draft(&self) -> &AutomationDraft {
        &self.draft
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) const fn pending(&self) -> Option<Pending> {
        self.pending
    }

    pub(crate) const fn is_confirming_delete(&self) -> bool {
        self.confirming_delete
    }

    /// Whether a Computer use session holds back what this editor asks the
    /// daemon: Save, Run now and turning the Automation on.
    pub(crate) fn held_back(&self, cx: &App) -> bool {
        self.app.read(cx).new_work_held_back()
    }

    /// Whether the form can be saved: it differs from what was last saved,
    /// or it is a new Automation, which is only saved once.
    pub(crate) fn is_dirty(&self) -> bool {
        self.id.is_none() || self.has_unsaved_changes()
    }

    /// Whether the form holds something typed that would be lost by opening
    /// something else.
    pub(crate) fn has_unsaved_changes(&self) -> bool {
        self.draft != self.baseline
    }

    /// Tells the app whether this editor has edits that would be lost, so it
    /// asks before opening something else.
    pub(crate) fn sync_unsaved(&self, cx: &mut Context<'_, Self>) {
        let unsaved = self.has_unsaved_changes();
        self.app
            .update(cx, |app, cx| app.set_unsaved_edits(unsaved, cx));
    }

    /// Whether the form takes edits. It doesn't while a save is on its way:
    /// the daemon's answer replaces the draft, and anything typed meanwhile
    /// would be lost with it.
    pub(crate) fn is_editable(&self) -> bool {
        self.pending != Some(Pending::Saving)
    }

    /// Changes the draft. What the last request said no longer fits.
    pub(crate) fn edit(
        &mut self,
        change: impl FnOnce(&mut AutomationDraft),
        cx: &mut Context<'_, Self>,
    ) {
        if !self.is_editable() {
            return;
        }
        change(&mut self.draft);
        self.note = None;
        self.sync_unsaved(cx);
        cx.notify();
    }

    /// Sends the draft to the daemon: a new Automation, or the changes to
    /// the open one. What the form lacks, or the daemon refuses, shows next
    /// to it, and the draft stays as it is.
    pub(crate) fn save(&mut self, cx: &mut Context<'_, Self>) {
        if self.pending.is_some() {
            return;
        }
        let spec = match self.draft.to_spec() {
            Ok(spec) => spec,
            Err(missing) => {
                self.error = Some(missing.to_string());
                cx.notify();
                return;
            }
        };
        let creating = self.id.is_none();
        let id = self.id;
        let saved = self
            .app
            .update(cx, |app, cx| app.save_automation(id, spec, cx));
        self.start(
            Pending::Saving,
            saved,
            move |this, saved, cx| {
                this.id = Some(saved.id);
                this.draft = AutomationDraft::from_info(&saved);
                this.baseline = this.draft.clone();
                this.note = Some(SAVED.to_owned());
                this.sync_unsaved(cx);
                if creating {
                    // Opens the saved Automation in place of this blank form.
                    this.app
                        .update(cx, |app, cx| app.select_automation(saved.id, cx));
                }
            },
            cx,
        );
    }

    /// Asks which Folder the Automation's Runs get on top of its Project's.
    pub(crate) fn add_folder(&mut self, cx: &mut Context<'_, Self>) {
        self.choose(AutomationDraft::add_folder, cx);
    }

    /// Asks which Folder the Trigger watches.
    pub(crate) fn choose_watched_folder(&mut self, cx: &mut Context<'_, Self>) {
        self.choose(|draft, folder| draft.watched = Some(folder), cx);
    }

    fn choose(
        &mut self,
        apply: impl FnOnce(&mut AutomationDraft, std::path::PathBuf) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        self.error = None;
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                Ok(Some(folder)) => this.edit(|draft| apply(draft, folder), cx),
                Ok(None) => {}
                Err(error) => {
                    this.error = Some(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Shows the question before a delete.
    pub(crate) fn ask_to_delete(&mut self, cx: &mut Context<'_, Self>) {
        if self.id.is_some() && self.pending.is_none() {
            self.confirming_delete = true;
            cx.notify();
        }
    }

    pub(crate) fn cancel_delete(&mut self, cx: &mut Context<'_, Self>) {
        self.confirming_delete = false;
        cx.notify();
    }

    /// Deletes the open Automation. The app closes it once the daemon has.
    pub(crate) fn delete(&mut self, cx: &mut Context<'_, Self>) {
        self.confirming_delete = false;
        self.ask_daemon(
            Pending::Deleting,
            AppState::delete_automation,
            |_, (), _| {},
            cx,
        );
    }

    /// "Run now": starts a Run of the saved Automation.
    pub(crate) fn run_now(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_daemon(
            Pending::Starting,
            AppState::run_automation_now,
            |this, _run, _| this.note = Some(STARTED.to_owned()),
            cx,
        );
    }

    /// Whether the switch shows the saved Automation turned on: what was
    /// asked while the daemon hasn't answered, else what it has. `None`
    /// while the Automation isn't saved.
    pub(crate) fn shows_enabled(&self, cx: &App) -> Option<bool> {
        if let Some(Pending::Switching(enabled)) = self.pending {
            return Some(enabled);
        }
        let id = self.id?;
        self.app
            .read(cx)
            .automations()
            .get(id)
            .map(|info| info.enabled)
    }

    /// Turns the saved Automation on or off at once. It isn't part of the
    /// draft: whatever the form holds, saved or not, stays as it is.
    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<'_, Self>) {
        self.ask_daemon(
            Pending::Switching(enabled),
            move |app, id, cx| app.set_automation_enabled(id, enabled, cx),
            |_, _switched, _| {},
            cx,
        );
    }

    /// Makes up a new secret for the webhook.
    pub(crate) fn rotate_secret(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_daemon(
            Pending::Rotating,
            AppState::rotate_webhook_secret,
            |this, _rotated, _| this.note = Some(ROTATED.to_owned()),
            cx,
        );
    }

    /// Asks the app to do `request` to the saved Automation, unless the
    /// editor is busy or the Automation isn't saved, and runs `done` with the
    /// answer.
    fn ask_daemon<T: 'static>(
        &mut self,
        pending: Pending,
        request: impl FnOnce(
            &mut AppState,
            AutomationId,
            &mut Context<'_, AppState>,
        ) -> Task<Result<T, String>>,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(id) = self.id.filter(|_| self.pending.is_none()) else {
            return;
        };
        let asked = self.app.update(cx, |app, cx| request(app, id, cx));
        self.start(pending, asked, done, cx);
    }

    /// Opens the Task a Run is.
    pub(crate) fn open_run(&self, task: TaskId, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, cx| app.select(Some(task), cx));
    }

    /// Waits for `request`, then runs `done` with its answer or shows what
    /// went wrong. `pending` holds other requests off meanwhile.
    fn start<T: 'static>(
        &mut self,
        pending: Pending,
        request: Task<Result<T, String>>,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        self.pending = Some(pending);
        self.error = None;
        self.note = None;
        cx.spawn(async move |this, cx| {
            let answered = request.await;
            let _gone = this.update(cx, |this, cx| {
                this.pending = None;
                match answered {
                    Ok(answer) => done(this, answer, cx),
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use concierge_client::{
        AutomationInfo, AutomationSpec, TaskInfo, TaskListEvent, TaskStatus, TriggerSpec,
    };
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, MachineId, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use serde_json::json;
    use tokio::runtime::Runtime;

    use super::{AutomationModel, Pending};
    use crate::model::automations::AutomationDraft;
    use crate::model::grants::HELD_BACK;
    use crate::model::selection::Selection;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
    use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

    fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        (cx.new(|_| AppState::new(io)), runtime)
    }

    fn automation_id() -> AutomationId {
        "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
    }

    fn task_id() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
    }

    fn receipts() -> AutomationInfo {
        AutomationInfo {
            id: automation_id(),
            spec: AutomationSpec {
                name: "Receipts".to_owned(),
                prompt: "Sort the new receipts".to_owned(),
                project: None,
                folders: vec!["/home/me/Receipts".into()],
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Auto,
                trigger: TriggerSpec::Schedule {
                    cron: "0 9 * * MON".to_owned(),
                },
            },
            home_machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                .parse::<MachineId>()
                .unwrap(),
            enabled: true,
            armed: true,
            problem: None,
            next_run: Some(1),
            last_run: None,
            webhook: None,
        }
    }

    fn run_task() -> TaskInfo {
        TaskInfo {
            id: task_id(),
            title: Some("Sort the new receipts".to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            model: None,
            thinking_level: None,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
        }
    }

    #[gpui::test]
    fn an_open_automation_fills_the_form_from_what_the_daemon_has(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));

        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.draft(), &AutomationDraft::from_info(&receipts()));
            assert_eq!(editor.draft().to_spec(), Ok(receipts().spec));
            assert!(!editor.is_dirty());
        });
    }

    #[gpui::test]
    fn saving_without_the_daemon_says_so_and_keeps_the_draft(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
        editor.update(cx, |editor, cx| {
            editor.edit(
                |draft| {
                    draft.name = "Receipts".to_owned();
                    draft.prompt = "Sort the new receipts".to_owned();
                    draft.schedule = "0 9 * * MON".to_owned();
                },
                cx,
            );
        });
        let written = editor.read_with(cx, |editor, _| editor.draft().clone());

        editor.update(cx, AutomationModel::save);
        cx.run_until_parked();

        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.error(), Some(NOT_CONNECTED));
            assert_eq!(editor.draft(), &written);
            assert_eq!(editor.pending(), None);
            assert_eq!(editor.id(), None);
            assert!(editor.is_dirty());
        });
        app.read_with(cx, |app, _| assert_eq!(app.selection(), None));
    }

    #[gpui::test]
    fn a_draft_that_lacks_something_is_not_sent(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

        editor.update(cx, AutomationModel::save);

        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.error(), Some("Give the Automation a name."));
            assert_eq!(editor.pending(), None);
        });
    }

    #[gpui::test]
    fn choosing_a_run_opens_its_task(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![run_task()])),
                cx,
            );
            app.automations_loaded(vec![receipts()], cx);
            app.select_automation(automation_id(), cx);
        });
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Automation(automation_id()))
            );
        });
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

        editor.update(cx, |editor, cx| editor.open_run(task_id(), cx));

        app.read_with(cx, |app, _| {
            assert_eq!(app.selection(), Some(Selection::Task(task_id())));
            assert_eq!(app.selected(), Some(task_id()));
        });
    }

    #[gpui::test]
    fn running_now_and_deleting_wait_for_the_automation_to_be_saved(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

        editor.update(cx, |editor, cx| {
            editor.run_now(cx);
            editor.rotate_secret(cx);
            editor.ask_to_delete(cx);
        });

        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.pending(), None);
            assert!(!editor.is_confirming_delete());
            assert_eq!(editor.error(), None);
        });
    }

    #[gpui::test]
    fn deleting_asks_first_and_the_question_can_be_withdrawn(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

        editor.update(cx, AutomationModel::ask_to_delete);
        editor.read_with(cx, |editor, _| assert!(editor.is_confirming_delete()));
        editor.update(cx, AutomationModel::cancel_delete);
        editor.read_with(cx, |editor, _| assert!(!editor.is_confirming_delete()));

        // Confirmed, with no daemon to do it.
        editor.update(cx, |editor, cx| {
            editor.ask_to_delete(cx);
            editor.delete(cx);
        });
        cx.run_until_parked();
        editor.read_with(cx, |editor, _| {
            assert!(!editor.is_confirming_delete());
            assert_eq!(editor.error(), Some(NOT_CONNECTED));
            assert_eq!(editor.pending(), None);
        });
        app.read_with(cx, |app, _| {
            assert!(app.automations().get(automation_id()).is_some());
        });
    }

    #[gpui::test]
    fn while_a_session_runs_the_editor_saves_runs_and_turns_on_nothing(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let off = AutomationInfo {
            enabled: false,
            ..receipts()
        };
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![off], cx);
            app.set_computer_use_session(Some(task_id()), cx);
        });
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
        editor.update(cx, |editor, cx| {
            editor.edit(|draft| draft.prompt = "Sort them by month".to_owned(), cx);
        });
        editor.read_with(cx, |editor, cx| assert!(editor.held_back(cx)));

        for ask in [
            AutomationModel::save
                as fn(&mut AutomationModel, &mut gpui::Context<'_, AutomationModel>),
            AutomationModel::run_now,
            |editor, cx| editor.set_enabled(true, cx),
        ] {
            editor.update(cx, |editor, cx| {
                editor.error = None;
                ask(editor, cx);
            });
            cx.run_until_parked();

            // Without the guard the answer would be that no daemon is here.
            editor.read_with(cx, |editor, _| {
                assert_eq!(editor.error(), Some(HELD_BACK));
                assert_eq!(editor.pending(), None);
            });
        }

        // Turning it off needs nothing the session could reach for: it goes
        // for the daemon, which isn't here.
        editor.update(cx, |editor, cx| editor.set_enabled(false, cx));
        cx.run_until_parked();
        editor.read_with(cx, |editor, _| {
            assert_ne!(editor.error(), Some(HELD_BACK));
        });
    }

    #[gpui::test]
    fn edits_typed_while_a_save_is_on_its_way_are_refused(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

        editor.update(cx, |editor, cx| {
            editor.pending = Some(Pending::Saving);
            editor.edit(|draft| draft.name = "Typed too late".to_owned(), cx);
        });

        editor.read_with(cx, |editor, _| {
            assert!(!editor.is_editable());
            assert_eq!(editor.draft().name, "Receipts");
            assert!(!editor.has_unsaved_changes());
        });
    }

    #[gpui::test]
    fn the_app_asks_before_opening_something_else_over_unsaved_edits(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![run_task()])),
                cx,
            );
            app.automations_loaded(vec![receipts()], cx);
            app.select_automation(automation_id(), cx);
        });
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

        // Nothing typed yet: a Run opens at once.
        editor.update(cx, |editor, cx| editor.open_run(task_id(), cx));
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));

        app.update(cx, |app, cx| app.select_automation(automation_id(), cx));
        editor.update(cx, |editor, cx| {
            editor.edit(|draft| draft.prompt = "Sort them by month".to_owned(), cx);
            editor.open_run(task_id(), cx);
        });
        app.read_with(cx, |app, _| {
            assert!(app.is_asking_to_discard());
            assert_eq!(
                app.selection(),
                Some(Selection::Automation(automation_id()))
            );
        });

        // Saved edits are nothing to lose: the question goes away.
        editor.update(cx, |editor, cx| {
            editor.baseline = editor.draft.clone();
            editor.sync_unsaved(cx);
        });
        app.read_with(cx, |app, _| assert!(!app.is_asking_to_discard()));
    }

    #[gpui::test]
    fn a_change_the_daemon_reports_comes_into_every_field_the_user_left_alone(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
        let renamed = |name: &str| {
            let mut changed = receipts();
            changed.spec.name = name.to_owned();
            changed
        };

        app.update(cx, |app, cx| {
            app.automations_loaded(vec![renamed("Receipts 2026")], cx);
        });
        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.draft().name, "Receipts 2026");
            assert!(!editor.has_unsaved_changes());
        });

        editor.update(cx, |editor, cx| {
            editor.edit(|draft| draft.prompt = "Mine".to_owned(), cx);
        });
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![renamed("Receipts 2027")], cx);
        });
        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.draft().name, "Receipts 2027");
            assert_eq!(editor.draft().prompt, "Mine");
            assert!(editor.has_unsaved_changes());
        });

        editor.update(cx, |editor, cx| {
            editor.edit(|draft| draft.name = "My receipts".to_owned(), cx);
        });
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![renamed("Receipts 2028")], cx);
        });
        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.draft().name, "My receipts");
            assert_eq!(editor.draft().prompt, "Mine");
        });
    }

    #[gpui::test]
    fn switching_the_automation_off_goes_out_at_once_and_spares_a_dirty_draft(
        cx: &mut TestAppContext,
    ) {
        // What the daemon has, which the switch changes.
        let known = Arc::new(Mutex::new(receipts()));
        let fake = FakeDaemon::start(move |request| {
            let mut known = known.lock().unwrap();
            match request["type"].as_str() {
                Some("list_automations") => {
                    json!({"ok": {"type": "automations", "automations": [*known]}})
                }
                Some("set_automation_enabled") => {
                    known.enabled = request["enabled"].as_bool().unwrap();
                    known.armed = known.enabled;
                    json!({"ok": {"type": "automation", "automation": *known}})
                }
                _ => refused("unsupported", "not in this test"),
            }
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| {
                app.automations().get(automation_id()).is_some()
            })
        });
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
        editor.update(cx, |editor, cx| {
            editor.edit(|draft| draft.prompt = "Mine".to_owned(), cx);
        });

        editor.update(cx, |editor, cx| editor.set_enabled(false, cx));
        // The switch shows what was asked while the daemon answers.
        editor.read_with(cx, |editor, cx| {
            assert_eq!(editor.shows_enabled(cx), Some(false));
        });
        wait_until(cx, |cx| {
            editor.read_with(cx, |editor, _| editor.pending().is_none())
        });

        assert_eq!(
            fake.requests("set_automation_enabled"),
            [json!({
                "type": "set_automation_enabled",
                "automation": automation_id().to_string(),
                "enabled": false,
            })]
        );
        assert_eq!(
            fake.requests("update_automation"),
            Vec::<serde_json::Value>::new()
        );
        app.read_with(cx, |app, _| {
            assert!(!app.automations().get(automation_id()).unwrap().enabled);
        });
        editor.read_with(cx, |editor, cx| {
            assert_eq!(editor.shows_enabled(cx), Some(false));
            assert_eq!(editor.error(), None);
            assert_eq!(editor.draft().prompt, "Mine");
            assert!(editor.has_unsaved_changes());
        });
    }

    #[gpui::test]
    fn an_unsaved_automation_has_no_switch(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

        editor.update(cx, |editor, cx| editor.set_enabled(false, cx));

        editor.read_with(cx, |editor, cx| {
            assert_eq!(editor.shows_enabled(cx), None);
            assert_eq!(editor.pending(), None);
        });
    }
}
