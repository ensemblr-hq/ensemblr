//! The open Automation's editor: the draft the form fills in, the request in
//! flight and what the daemon last said about it.

use concierge_core::{AutomationId, TaskId};
use gpui::{Context, Entity, Task};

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
}

impl AutomationModel {
    /// The editor for `id`, filled in from the Automation the app knows, or
    /// a blank one for `None`.
    pub(crate) fn new(
        app: Entity<AppState>,
        id: Option<AutomationId>,
        cx: &Context<'_, Self>,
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

    /// Whether the form differs from what was last saved. A new Automation
    /// always does.
    pub(crate) fn is_dirty(&self) -> bool {
        self.id.is_none() || self.draft != self.baseline
    }

    /// Changes the draft. What the last request said no longer fits.
    pub(crate) fn edit(
        &mut self,
        change: impl FnOnce(&mut AutomationDraft),
        cx: &mut Context<'_, Self>,
    ) {
        change(&mut self.draft);
        self.note = None;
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
        let Some(id) = self.id.filter(|_| self.pending.is_none()) else {
            return;
        };
        self.confirming_delete = false;
        let deleted = self.app.update(cx, |app, cx| app.delete_automation(id, cx));
        self.start(Pending::Deleting, deleted, |_, (), _| {}, cx);
    }

    /// "Run now": starts a Run of the saved Automation.
    pub(crate) fn run_now(&mut self, cx: &mut Context<'_, Self>) {
        let Some(id) = self.id.filter(|_| self.pending.is_none()) else {
            return;
        };
        let started = self
            .app
            .update(cx, |app, cx| app.run_automation_now(id, cx));
        self.start(
            Pending::Starting,
            started,
            |this, _run, _| this.note = Some(STARTED.to_owned()),
            cx,
        );
    }

    /// Makes up a new secret for the webhook.
    pub(crate) fn rotate_secret(&mut self, cx: &mut Context<'_, Self>) {
        let Some(id) = self.id.filter(|_| self.pending.is_none()) else {
            return;
        };
        let rotated = self
            .app
            .update(cx, |app, cx| app.rotate_webhook_secret(id, cx));
        self.start(
            Pending::Rotating,
            rotated,
            |this, _rotated, _| this.note = Some(ROTATED.to_owned()),
            cx,
        );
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
    use concierge_client::{
        AutomationInfo, AutomationSpec, TaskInfo, TaskListEvent, TaskStatus, TriggerSpec,
    };
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, MachineId, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use super::AutomationModel;
    use crate::model::automations::AutomationDraft;
    use crate::model::selection::Selection;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};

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
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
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
}
