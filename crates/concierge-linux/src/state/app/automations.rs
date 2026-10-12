//! What [`AppState`] does with Automations: reading them and their Runs from
//! the daemon, the requests the editor makes, and renaming, moving,
//! ordering, turning on and off and deleting one from the sidebar.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{
    AutomationInfo, AutomationSpec, Client, ClientError, ConnectorChangeSpec, RunInfo,
};
use concierge_core::{AutomationId, ProjectId, TaskId};
use gpui::{Context, Task};

use super::projects::Dropped;
use super::{AppState, NOT_CONNECTED};
use crate::model::automations::run_deletion_note;
use crate::model::selection::Selection;

/// How many Runs the history asks for. The daemon may send fewer.
const RUN_HISTORY_LIMIT: u32 = 50;

/// How long the question before deleting a Task waits to hear whether the
/// Task is a Run. Past it, the question goes without the note.
const RUN_LOOKUP_WAIT: Duration = Duration::from_millis(500);

impl AppState {
    /// Writes Automations' prompts into `directory` to open them in the
    /// user's own editor (ADR 0062).
    pub(crate) fn keep_prompts_in(&mut self, directory: Option<PathBuf>) {
        self.prompt_directory = directory;
    }

    /// Where an Automation's prompt goes to open in the user's editor.
    pub(crate) fn prompt_directory(&self) -> Option<&Path> {
        self.prompt_directory.as_deref()
    }

    /// Reads the Automations from the daemon again, dropping a read still on
    /// its way. There is no subscription to them, so this runs on every
    /// connect, when the Main window comes back to the front, and after this
    /// UI changes one.
    pub(crate) fn load_automations(&mut self, cx: &mut Context<'_, Self>) {
        self.loading_automations = self.read(
            "Automations",
            |client| async move { client.list_automations().await },
            |this| this.loading_automations = None,
            |this, automations, cx| {
                if let Some(automations) = automations {
                    this.automations_loaded(automations, cx);
                }
            },
            cx,
        );
    }

    /// Takes in the Automations the daemon listed. An open Automation that
    /// is no longer there, deleted from another client, closes.
    pub(crate) fn automations_loaded(
        &mut self,
        automations: Vec<AutomationInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.automations.reset(automations);
        self.forget_deleted_automation_tabs(cx);
        if let Some(Selection::Automation(open)) = self.selection
            && self.automations.get(open).is_none()
        {
            // Deleted from another client: nothing left to keep the edits for.
            self.open(None, cx);
        }
        cx.notify();
    }

    /// Reads the Runs of `automation` from the daemon again, dropping a read
    /// still on its way. When it can't, the history says so and offers to
    /// try again, unless it already has Runs to show.
    pub(crate) fn load_runs(&mut self, automation: AutomationId, cx: &mut Context<'_, Self>) {
        self.runs_stale = false;
        self.automations.set_runs_failed(automation, false);
        self.loading_runs = self.read(
            "Runs",
            move |client| async move { client.automation_runs(automation, RUN_HISTORY_LIMIT).await },
            |this| this.loading_runs = None,
            move |this, runs, cx| {
                match runs {
                    Some(runs) => this.runs_loaded(automation, runs, cx),
                    None => this.runs_not_loaded(automation, cx),
                }
                if std::mem::take(&mut this.runs_stale) {
                    this.refresh_open_runs(cx);
                }
            },
            cx,
        );
        if self.loading_runs.is_none() {
            self.runs_not_loaded(automation, cx);
        }
    }

    /// The Runs of `automation` couldn't be read.
    fn runs_not_loaded(&mut self, automation: AutomationId, cx: &mut Context<'_, Self>) {
        self.automations.set_runs_failed(automation, true);
        cx.notify();
    }

    /// Reads the Runs of the open Automation again, because the Task list
    /// moved and a Run is a Task, or the daemon came back. A burst of updates
    /// makes one read after the one on its way, not one each.
    pub(super) fn refresh_open_runs(&mut self, cx: &mut Context<'_, Self>) {
        let Some(Selection::Automation(open)) = self.selection else {
            return;
        };
        if self.loading_runs.is_some() {
            self.runs_stale = true;
        } else {
            self.load_runs(open, cx);
        }
    }

    /// Reads the open Automation's Runs again if the Task that just changed
    /// may be one of them: it is one the history lists, or it is new, and a
    /// new Task may be a Run that just started. Other Tasks changing, as
    /// they do while Claude answers, leave the history alone.
    pub(super) fn refresh_runs_for(&mut self, task: TaskId, new: bool, cx: &mut Context<'_, Self>) {
        let Some(Selection::Automation(open)) = self.selection else {
            return;
        };
        if new
            || self
                .automations
                .runs(open)
                .iter()
                .any(|run| run.task == task)
        {
            self.refresh_open_runs(cx);
        }
    }

    /// Takes in the Runs the daemon listed for `automation`.
    pub(crate) fn runs_loaded(
        &mut self,
        automation: AutomationId,
        runs: Vec<RunInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.automations.set_runs(automation, runs);
        cx.notify();
    }

    /// Makes an Automation from `spec`, saying `connectors` about
    /// Connectors from the start when there are some, or replaces
    /// `target`'s settings. Resolves to the saved Automation, or to what the
    /// daemon said.
    pub(crate) fn save_automation(
        &mut self,
        target: Option<AutomationId>,
        spec: AutomationSpec,
        connectors: Option<Vec<ConnectorChangeSpec>>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<AutomationInfo, String>> {
        if let Some(refused) = self.refused_new_work() {
            return refused;
        }
        self.automation_call(
            "Couldn't save the Automation",
            move |client| async move {
                match (target, connectors) {
                    (Some(id), _) => client.update_automation(id, spec).await,
                    (None, Some(connectors)) => {
                        client
                            .create_automation_with_connectors(spec, connectors)
                            .await
                    }
                    (None, None) => client.create_automation(spec).await,
                }
            },
            |this, saved, cx| this.automation_changed(saved.clone(), cx),
            cx,
        )
    }

    /// Turns `automation` on or off, at once and apart from any edits the
    /// editor holds: being on isn't part of what Save sends.
    pub(crate) fn set_automation_enabled(
        &mut self,
        automation: AutomationId,
        enabled: bool,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<AutomationInfo, String>> {
        // Turning one off stays possible.
        if let Some(refused) = self.refused_new_work().filter(|_| enabled) {
            return refused;
        }
        self.automation_call(
            if enabled {
                "Couldn't enable the Automation"
            } else {
                "Couldn't disable the Automation"
            },
            move |client| async move { client.set_automation_enabled(automation, enabled).await },
            |this, switched, cx| this.automation_changed(switched.clone(), cx),
            cx,
        )
    }

    /// Turns `automation` on or off from the sidebar, which shows what went
    /// wrong in the Main window's notice.
    pub(crate) fn switch_automation(
        &mut self,
        automation: AutomationId,
        enabled: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let switched = self.set_automation_enabled(automation, enabled, cx);
        Self::report_failure(switched, cx);
    }

    /// Gives `automation` the name the user typed, keeping the rest of what
    /// the daemon has for it.
    pub(crate) fn rename_automation(
        &mut self,
        automation: AutomationId,
        name: String,
        cx: &mut Context<'_, Self>,
    ) {
        self.update_spec(
            automation,
            "Couldn't rename the Automation",
            |spec| spec.name = name,
            cx,
        );
    }

    /// Moves `automation`'s Runs into `project`, or out of any for `None`,
    /// keeping the rest of what the daemon has for it.
    pub(crate) fn move_automation(
        &mut self,
        automation: AutomationId,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.update_spec(
            automation,
            "Couldn't move the Automation",
            |spec| spec.project = project,
            cx,
        );
    }

    /// Sends `automation`'s settings as the list shows them, with `change`
    /// made to them, and shows the change straight away. An Automation the
    /// list no longer has, or a change that changes nothing, sends nothing;
    /// a refused one is undone by reading the list again.
    fn update_spec(
        &mut self,
        automation: AutomationId,
        failure: &'static str,
        change: impl FnOnce(&mut AutomationSpec),
        cx: &mut Context<'_, Self>,
    ) {
        if self.refuse_new_work(cx) {
            return;
        }
        let Some(known) = self.automations.get(automation) else {
            return;
        };
        let mut spec = known.spec.clone();
        change(&mut spec);
        if spec == known.spec {
            return;
        }
        if self.client.is_none() {
            self.report(NOT_CONNECTED.to_owned(), cx);
            return;
        }
        // The list shows the change at once, so a second one made before
        // the daemon answers builds on it instead of sending the first one
        // back. A list read before it would put the old settings back.
        let mut shown = known.clone();
        shown.spec = spec.clone();
        self.loading_automations = None;
        self.automations.changed(shown);
        cx.notify();
        let updated = self.automation_call(
            failure,
            move |client| async move { client.update_automation(automation, spec).await },
            |this, saved, cx| this.automation_changed(saved.clone(), cx),
            cx,
        );
        cx.spawn(async move |this, cx| {
            if let Err(error) = updated.await {
                // The daemon kept what it had, so the list reads it again.
                let _gone = this.update(cx, |this, cx| {
                    this.load_automations(cx);
                    this.report(error, cx);
                });
            }
        })
        .detach();
    }

    /// The Automation `automation` was dropped on the Automation `target`:
    /// it takes that place among the Automations (see
    /// [`drop_place`](crate::model::projects::drop_place)).
    pub(crate) fn drop_automation(
        &mut self,
        automation: AutomationId,
        target: AutomationId,
        cx: &mut Context<'_, Self>,
    ) {
        let order = self.automations.iter().map(|shown| shown.id).collect();
        self.place_dropped(
            &Dropped {
                order,
                dragged: automation,
                target,
            },
            "Couldn't move the Automation",
            move |client, before| async move { client.place_automation(automation, before).await },
            Self::load_automations,
            cx,
        );
    }

    /// Deletes `automation` from the sidebar, which shows what went wrong
    /// in the Main window's notice.
    pub(crate) fn delete_automation_from_sidebar(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) {
        let deleted = self.delete_automation(automation, cx);
        Self::report_failure(deleted, cx);
    }

    /// Takes in an Automation the daemon just answered with, then reads the
    /// list again: nothing pushes Automations, and a new name or a new one
    /// may move it among those listed by name.
    fn automation_changed(&mut self, automation: AutomationInfo, cx: &mut Context<'_, Self>) {
        // A list read before this would put the old one back.
        self.loading_automations = None;
        self.automations.changed(automation);
        self.load_automations(cx);
    }

    /// Shows what `request` resolves to in the Main window's notice, when
    /// it failed.
    fn report_failure<T: 'static>(request: Task<Result<T, String>>, cx: &mut Context<'_, Self>) {
        cx.spawn(async move |this, cx| {
            if let Err(error) = request.await {
                let _gone = this.update(cx, |this, cx| this.report(error, cx));
            }
        })
        .detach();
    }

    /// What the question before deleting `task` should add: that the Task is
    /// a Run of an Automation, and Run history keeps the Run. Resolves to
    /// `None` when it isn't a Run, when the Automation isn't listed, or when
    /// the daemon doesn't say; deleting never waits on the answer being
    /// there.
    pub(crate) fn run_deletion_note(
        &self,
        task: TaskId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<String>> {
        let Some(client) = self.client.clone() else {
            return Task::ready(None);
        };
        let asked = self.io.run(async move {
            tokio::time::timeout(RUN_LOOKUP_WAIT, client.run_of_task(task)).await
        });
        cx.spawn(async move |this, cx| {
            let run = match asked.await {
                Some(Ok(Ok(Some(run)))) => run,
                Some(Ok(Ok(None))) | None => return None,
                Some(Err(_)) => {
                    tracing::debug!("the daemon didn't say in time whether the Task is a Run");
                    return None;
                }
                Some(Ok(Err(error))) => {
                    tracing::debug!(%error, "couldn't tell whether the Task is a Run");
                    return None;
                }
            };
            this.update(cx, |this, _| {
                this.automations
                    .get(run.automation)
                    .map(|automation| run_deletion_note(&automation.spec.name))
            })
            .ok()
            .flatten()
        })
    }

    /// Deletes `automation`. Its Runs, and the Tasks they are, stay.
    pub(crate) fn delete_automation(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<(), String>> {
        self.automation_call(
            "Couldn't delete the Automation",
            move |client| async move { client.delete_automation(automation).await },
            move |this, (), cx| {
                this.loading_automations = None;
                this.automations.removed(automation);
                if this.selection == Some(Selection::Automation(automation)) {
                    // Whatever the editor held went with the Automation.
                    this.open(None, cx);
                }
            },
            cx,
        )
    }

    /// "Run now": starts a Run of `automation`.
    pub(crate) fn run_automation_now(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<RunInfo, String>> {
        if let Some(refused) = self.refused_new_work() {
            return refused;
        }
        self.automation_call(
            "Couldn't start a Run",
            move |client| async move { client.run_automation_now(automation).await },
            move |this, _run, cx| {
                this.load_runs(automation, cx);
                // The last Run changed.
                this.load_automations(cx);
            },
            cx,
        )
    }

    /// Makes up a new secret for `automation`'s webhook.
    pub(crate) fn rotate_webhook_secret(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<AutomationInfo, String>> {
        self.automation_call(
            "Couldn't make a new secret",
            move |client| async move { client.rotate_webhook_secret(automation).await },
            |this, rotated, _| {
                // A list read before this would put the old secret back.
                this.loading_automations = None;
                this.automations.changed(rotated.clone());
            },
            cx,
        )
    }

    /// Runs `call` with the client on the runtime, then `done` here with
    /// what it answered. Resolves to the answer, or to what to tell the user
    /// next to the form: the daemon's own words when it refused, since it
    /// writes them for a person.
    fn automation_call<T, F>(
        &mut self,
        failure: &'static str,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, &T, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<T, String>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let Some(client) = self.client.clone() else {
            return Task::ready(Err(NOT_CONNECTED.to_owned()));
        };
        let finished = self.io.run(call(client));
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            this.update(cx, |this, cx| {
                let answered = match finished {
                    Some(Ok(answer)) => {
                        done(this, &answer, cx);
                        Ok(answer)
                    }
                    Some(Err(error)) => Err(refusal(failure, &error)),
                    // The runtime is shutting down with the app.
                    None => Err(NOT_CONNECTED.to_owned()),
                };
                cx.notify();
                answered
            })
            .unwrap_or_else(|_gone| Err(NOT_CONNECTED.to_owned()))
        })
    }
}

/// What to say when the daemon refused or couldn't be reached.
fn refusal(failure: &str, error: &ClientError) -> String {
    match error {
        ClientError::Daemon(refused) => refused.message.clone(),
        other => format!("{failure}: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::TaskListEvent;
    use concierge_client::{
        AutomationInfo, AutomationSpec, RunCause, RunInfo, RunState, TaskStatus, TriggerSpec,
    };
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, MachineId, ProjectId, TaskId};
    use gpui::{AppContext as _, Entity, Task, TestAppContext};
    use serde_json::{Value, json};
    use tokio::runtime::Runtime;

    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

    fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        (cx.new(|_| AppState::new(io)), runtime)
    }

    fn automation_id() -> AutomationId {
        "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
    }

    fn task(n: u8) -> TaskId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
            .parse()
            .unwrap()
    }

    fn receipts() -> AutomationInfo {
        AutomationInfo {
            id: automation_id(),
            slug: "receipts".to_owned(),
            spec: AutomationSpec {
                name: "Receipts".to_owned(),
                prompt: "Sort the new receipts".to_owned(),
                project: None,
                folders: Vec::new(),
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Auto,
                trigger: TriggerSpec::LoginOrWake,
            },
            home_machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                .parse::<MachineId>()
                .unwrap(),
            enabled: true,
            armed: true,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
        }
    }

    fn run() -> RunInfo {
        RunInfo {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap(),
            automation: automation_id(),
            task: task(1),
            cause: RunCause::Schedule,
            started: 0,
            title: None,
            task_deleted: false,
            status: TaskStatus::Idle,
            outcome: None,
            state: RunState::Running,
        }
    }

    fn open(app: &Entity<AppState>, cx: &mut TestAppContext) {
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![receipts()], cx);
            app.select_automation(automation_id(), cx);
        });
    }

    #[gpui::test]
    fn runs_that_cant_be_read_say_so_instead_of_loading_forever(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        // No daemon answers here, so the read can't even start.
        open(&app, cx);

        app.read_with(cx, |app, _| {
            assert!(app.automations().runs_failed(automation_id()));
            assert!(!app.automations().has_runs(automation_id()));
        });
    }

    #[gpui::test]
    fn runs_already_shown_stay_when_a_later_read_fails(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        open(&app, cx);
        app.update(cx, |app, cx| {
            app.runs_loaded(automation_id(), vec![run()], cx);
            app.load_runs(automation_id(), cx);
        });

        app.read_with(cx, |app, _| {
            assert!(!app.automations().runs_failed(automation_id()));
            assert_eq!(app.automations().runs(automation_id()).len(), 1);
        });
    }

    #[gpui::test]
    fn only_a_task_that_may_be_a_run_of_the_open_automation_reads_the_runs_again(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = app(cx);
        open(&app, cx);
        app.update(cx, |app, cx| {
            app.runs_loaded(automation_id(), vec![run()], cx);
        });
        // A read is already on its way, so a decision to read again shows as
        // a mark that another is due.
        let read_again = |task: TaskId, new: bool, cx: &mut TestAppContext| {
            app.update(cx, |app, cx| {
                app.loading_runs = Some(Task::ready(()));
                app.runs_stale = false;
                app.refresh_runs_for(task, new, cx);
            });
            app.read_with(cx, |app, _| app.runs_stale)
        };

        assert!(!read_again(task(9), false, cx), "another Task changed");
        assert!(read_again(task(1), false, cx), "a Run changed");
        assert!(read_again(task(9), true, cx), "a new Task may be a Run");
    }

    #[gpui::test]
    fn deleting_a_task_that_is_a_run_reads_the_open_history_again(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        open(&app, cx);
        app.update(cx, |app, cx| {
            app.runs_loaded(automation_id(), vec![run()], cx);
        });
        let read_again = |deleted: TaskId, cx: &mut TestAppContext| {
            app.update(cx, |app, cx| {
                app.loading_runs = Some(Task::ready(()));
                app.runs_stale = false;
                app.receive(ListFeed::Event(TaskListEvent::Deleted(deleted)), cx);
            });
            app.read_with(cx, |app, _| app.runs_stale)
        };

        assert!(!read_again(task(9), cx), "another Task was deleted");
        assert!(read_again(task(1), cx), "a Run's Task was deleted");
    }

    #[gpui::test]
    fn deleting_a_runs_task_gets_a_note_naming_its_automation(cx: &mut TestAppContext) {
        let (app, _fake, _runtime) = connected(
            vec![receipts()],
            |request| match request["type"].as_str() {
                Some("run_of_task") if request["task"] == json!(task(1).to_string()) => {
                    json!({"ok": {"type": "run_of_task", "run": run()}})
                }
                Some("run_of_task") => json!({"ok": {"type": "run_of_task", "run": null}}),
                _ => refused("unsupported", "not in this test"),
            },
            cx,
        );

        let run_note = app.update(cx, |app, cx| app.run_deletion_note(task(1), cx));
        let plain_note = app.update(cx, |app, cx| app.run_deletion_note(task(2), cx));
        let notes = std::rc::Rc::new(std::cell::RefCell::new((None, None)));
        let seen = notes.clone();
        cx.spawn(async move |_| {
            *seen.borrow_mut() = (run_note.await, plain_note.await);
        })
        .detach();
        wait_until(cx, |_| notes.borrow().0.is_some());

        assert_eq!(
            notes.borrow().0.as_deref(),
            Some(
                "This Task is a Run of Receipts. Run history keeps the Run, without its \
                 conversation."
            )
        );
        assert_eq!(notes.borrow().1, None);
    }

    #[gpui::test]
    fn a_task_whose_run_cant_be_looked_up_gets_no_note(cx: &mut TestAppContext) {
        let (app, _fake, _runtime) = connected(
            vec![receipts()],
            |_| refused("internal", "Something broke."),
            cx,
        );

        let note = app.update(cx, |app, cx| app.run_deletion_note(task(1), cx));
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Some(String::new())));
        let sink = seen.clone();
        cx.spawn(async move |_| {
            *sink.borrow_mut() = note.await;
        })
        .detach();
        wait_until(cx, |_| seen.borrow().is_none());
    }

    #[gpui::test]
    fn the_runs_are_read_again_when_the_daemon_comes_back(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        open(&app, cx);
        app.update(cx, |app, _| {
            app.loading_runs = Some(Task::ready(()));
            app.runs_stale = false;
        });

        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        });

        app.read_with(cx, |app, _| assert!(app.runs_stale));
    }

    fn numbered(n: u8, name: &str) -> AutomationInfo {
        let mut info = receipts();
        info.id = format!("0190f0e2-6c1e-7b1a-9f00-0000000002{n:02}")
            .parse()
            .unwrap();
        info.spec.name = name.to_owned();
        info.slug = concierge_core::Slug::of(name).to_string();
        info
    }

    /// An app connected to a fake daemon that lists `listed` and answers
    /// what `respond` does with everything else. Waits for the first list.
    fn connected(
        listed: Vec<AutomationInfo>,
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
        cx: &mut TestAppContext,
    ) -> (Entity<AppState>, FakeDaemon, Runtime) {
        let count = listed.len();
        let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("list_automations") => {
                json!({"ok": {"type": "automations", "automations": listed}})
            }
            _ => respond(request),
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
            app.read_with(cx, |app, _| app.automations().iter().count() == count)
        });
        (app, fake, runtime)
    }

    #[gpui::test]
    fn a_drop_places_the_automation_then_reads_the_list_again(cx: &mut TestAppContext) {
        let [a, b, c] = [numbered(1, "A"), numbered(2, "B"), numbered(3, "C")];
        let (app, fake, _runtime) = connected(
            vec![a.clone(), b.clone(), c.clone()],
            |request| match request["type"].as_str() {
                Some("place_automation") => done(),
                _ => refused("unsupported", "not in this test"),
            },
            cx,
        );
        let lists = fake.requests("list_automations").len();

        app.update(cx, |app, cx| {
            // On itself: nothing to ask.
            app.drop_automation(a.id, a.id, cx);
            // Down the list: below the target.
            app.drop_automation(a.id, b.id, cx);
            // Up the list: above it.
            app.drop_automation(c.id, a.id, cx);
            // Down onto the last one: last.
            app.drop_automation(b.id, c.id, cx);
        });
        wait_until(cx, |_| {
            fake.requests("place_automation").len() == 3
                && fake.requests("list_automations").len() == lists + 3
        });
        // Long enough for a request that shouldn't have gone out to arrive.
        std::thread::sleep(std::time::Duration::from_millis(200));
        cx.run_until_parked();

        let [a, b, c] = [a.id, b.id, c.id].map(|id| id.to_string());
        let places = fake.requests("place_automation");
        assert_eq!(places.len(), 3);
        for place in [
            json!({"type": "place_automation", "automation": a, "before": c}),
            json!({"type": "place_automation", "automation": c, "before": a}),
            json!({"type": "place_automation", "automation": b, "before": null}),
        ] {
            assert!(places.contains(&place), "{place} wasn't asked for");
        }
    }

    #[gpui::test]
    fn a_move_made_before_a_rename_is_answered_keeps_the_new_name(cx: &mut TestAppContext) {
        let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-0000000000bb".parse().unwrap();
        let answer = receipts();
        let (app, fake, _runtime) = connected(
            vec![receipts()],
            move |request| match request["type"].as_str() {
                Some("update_automation") => {
                    json!({"ok": {"type": "automation", "automation": answer}})
                }
                _ => refused("unsupported", "not in this test"),
            },
            cx,
        );

        app.update(cx, |app, cx| {
            // What it already has: nothing to ask.
            app.rename_automation(automation_id(), "Receipts".to_owned(), cx);
            app.move_automation(automation_id(), None, cx);
            app.rename_automation(automation_id(), "Receipts 2026".to_owned(), cx);
            app.move_automation(automation_id(), Some(project), cx);
        });
        wait_until(cx, |_| fake.requests("update_automation").len() == 2);
        std::thread::sleep(std::time::Duration::from_millis(200));
        cx.run_until_parked();

        let mut renamed = receipts().spec;
        renamed.name = "Receipts 2026".to_owned();
        let mut moved = renamed.clone();
        moved.project = Some(project);
        let id = automation_id().to_string();
        let updates = fake.requests("update_automation");
        assert_eq!(updates.len(), 2);
        for update in [
            json!({"type": "update_automation", "automation": id, "spec": renamed}),
            json!({"type": "update_automation", "automation": id, "spec": moved}),
        ] {
            assert!(updates.contains(&update), "{update} wasn't asked for");
        }
    }

    #[gpui::test]
    fn switching_from_the_sidebar_shows_a_refusal_in_the_notice(cx: &mut TestAppContext) {
        let (app, fake, _runtime) = connected(
            vec![receipts()],
            |request| match request["type"].as_str() {
                Some("set_automation_enabled") => refused("invalid_request", "Not today."),
                _ => refused("unsupported", "not in this test"),
            },
            cx,
        );

        app.update(cx, |app, cx| {
            app.switch_automation(automation_id(), false, cx);
        });
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.error() == Some("Not today."))
        });

        assert_eq!(
            fake.requests("set_automation_enabled"),
            [json!({
                "type": "set_automation_enabled",
                "automation": automation_id().to_string(),
                "enabled": false,
            })]
        );
        app.read_with(cx, |app, _| {
            assert!(app.automations().get(automation_id()).unwrap().enabled);
        });
    }

    mod held_back;
}
