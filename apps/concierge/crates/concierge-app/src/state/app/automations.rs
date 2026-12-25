//! What [`AppState`] does with Automations: reading them and their Runs from
//! the daemon, the requests the editor makes, and renaming, moving,
//! ordering, turning on and off and deleting one from the sidebar.
//!
//! Automations don't notify the app: a view that shows them subscribes to
//! [`ListChanged`], [`RunsChanged`] or both.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{
    AutomationInfo, AutomationSpec, Client, ClientError, ConnectorChangeSpec, RunInfo, RunNow,
};
use concierge_core::{AccountChoice, AutomationId, ProjectId, TaskId};
use gpui::{Context, EventEmitter, Task};

use super::{AppState, NOT_CONNECTED, failed};
use crate::model::automations::{AutomationList, run_deletion_note};
use crate::model::projects::{DropPlace, drop_place};
use crate::model::selection::Selection;
use crate::words::tr;

/// How many Runs the history asks for. The daemon may send fewer.
const RUN_HISTORY_LIMIT: u32 = 50;

/// How long the question before deleting a Task waits to hear whether the
/// Task is a Run. Past it, the question goes without the note.
const RUN_LOOKUP_WAIT: Duration = Duration::from_millis(500);

/// The Automations in their order, or one of them, changed.
pub(crate) struct ListChanged;

/// The Runs the open Automation's history shows, or whether reading them
/// failed, changed.
pub(crate) struct RunsChanged;

impl EventEmitter<ListChanged> for AppState {}

impl EventEmitter<RunsChanged> for AppState {}

/// The Automations and their Runs, and the reads that keep them current.
#[derive(Default)]
pub(super) struct Automations {
    list: AutomationList,
    /// The read of the list on its way.
    listing: Option<Task<()>>,
    /// The read of the open Automation's Runs on its way.
    history: Option<Task<()>>,
    /// The Runs moved during that read, so they are read once more after it.
    again: bool,
}

impl Automations {
    /// Returns the Automations and the Runs read for them.
    pub(super) const fn list(&self) -> &AutomationList {
        &self.list
    }
}

impl AppState {
    /// Returns the Automations and the Runs read for them.
    pub(crate) const fn automations(&self) -> &AutomationList {
        self.automations.list()
    }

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
        self.automations.listing = self.read(
            "Automations",
            |client| async move { client.list_automations().await },
            |this| this.automations.listing = None,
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
        let moved = self.automations.list.reset(automations);
        self.forget_deleted_automation_tabs(cx);
        if let Some(Selection::Automation(open)) = self.selection
            && self.automations().get(open).is_none()
        {
            // Deleted from another client: nothing left to keep the edits for.
            self.open(None, cx);
        }
        if moved {
            cx.emit(ListChanged);
        }
    }

    /// Reads the Automations and the open one's history after a sync brought
    /// changes to either.
    pub(super) fn automations_synced(&mut self, cx: &mut Context<'_, Self>) {
        self.load_automations(cx);
        self.runs_moved(cx);
    }

    /// Replaces the read of the open Automation's Runs with a new one, for
    /// when another Automation opens, the daemon comes back or the user tries
    /// again. When it can't, the history says so and offers to try again,
    /// unless it already has Runs to show. With no saved Automation open,
    /// nothing is read.
    pub(crate) fn reload_runs(&mut self, cx: &mut Context<'_, Self>) {
        self.automations.history = None;
        self.automations.again = false;
        let Some(Selection::Automation(open)) = self.selection else {
            return;
        };
        if self.automations.list.set_runs_failed(open, false) {
            cx.emit(RunsChanged);
        }
        self.automations.history = self.read(
            "Runs",
            move |client| async move { client.automation_runs(open, RUN_HISTORY_LIMIT).await },
            |this| this.automations.history = None,
            move |this, runs, cx| {
                match runs {
                    Some(runs) => this.runs_loaded(open, runs, cx),
                    None => this.runs_not_loaded(open, cx),
                }
                if std::mem::take(&mut this.automations.again) {
                    this.reload_runs(cx);
                }
            },
            cx,
        );
        if self.automations.history.is_none() {
            self.runs_not_loaded(open, cx);
        }
    }

    /// Reads the open Automation's Runs again because they may have moved. A
    /// burst of these makes one read after the one on its way, not one each.
    fn runs_moved(&mut self, cx: &mut Context<'_, Self>) {
        if self.automations.history.is_some() {
            self.automations.again = true;
        } else {
            self.reload_runs(cx);
        }
    }

    /// Reads the open Automation's Runs again if the Task `task`, which just
    /// changed or was deleted, may be one of them: it is one the history
    /// lists, or it is `new`, and a new Task may be a Run that just started.
    /// Other Tasks changing, as they do while Claude answers, leave the
    /// history alone.
    pub(super) fn run_task_changed(&mut self, task: TaskId, new: bool, cx: &mut Context<'_, Self>) {
        let Some(Selection::Automation(open)) = self.selection else {
            return;
        };
        if new
            || self
                .automations()
                .runs(open)
                .iter()
                .any(|run| run.task == task)
        {
            self.runs_moved(cx);
        }
    }

    /// Takes in the Runs the daemon listed for `automation`.
    pub(crate) fn runs_loaded(
        &mut self,
        automation: AutomationId,
        runs: Vec<RunInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.automations.list.set_runs(automation, runs) {
            cx.emit(RunsChanged);
        }
    }

    /// Says in the history of `automation` that its Runs couldn't be read.
    fn runs_not_loaded(&mut self, automation: AutomationId, cx: &mut Context<'_, Self>) {
        if self.automations.list.set_runs_failed(automation, true) {
            cx.emit(RunsChanged);
        }
    }

    /// Makes `change` to the list ahead of the daemon's next one, dropping a
    /// read still on its way, which would put the old list back. `change`
    /// says whether anything shown moved.
    fn revise(
        &mut self,
        change: impl FnOnce(&mut AutomationList) -> bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.automations.listing = None;
        if change(&mut self.automations.list) {
            cx.emit(ListChanged);
        }
    }

    /// Makes an Automation from `spec`, saying `connectors` about
    /// Connectors from the start when there are some, or replaces
    /// `target`'s settings. Resolves to the saved Automation, or to what the
    /// daemon said.
    ///
    /// A new Automation outside a Project goes in `account`, or in the
    /// Default Account with `None`; one in a Project lives where the Project
    /// does (ADR 0097).
    pub(crate) fn save_automation(
        &mut self,
        target: Option<AutomationId>,
        spec: AutomationSpec,
        connectors: Option<Vec<ConnectorChangeSpec>>,
        account: Option<AccountChoice>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<AutomationInfo, String>> {
        if let Some(refused) = self.refused_new_work() {
            return refused;
        }
        let account = account.filter(|_| spec.project.is_none() && self.accounts.offers_choice());
        self.automation_call(
            tr("app-couldnt-save-the-automation"),
            move |client| async move {
                match (target, connectors) {
                    (Some(id), _) => client.update_automation(id, spec).await,
                    (None, connectors) => {
                        client.create_automation_in(spec, connectors, account).await
                    }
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
                tr("app-couldnt-enable-the-automation")
            } else {
                tr("app-couldnt-disable-the-automation")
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
            tr("app-couldnt-rename-the-automation"),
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
            tr("app-couldnt-move-the-automation"),
            |spec| spec.project = project,
            cx,
        );
    }

    /// Sends `automation`'s settings as the list shows them, with `change`
    /// made to them, and shows the change straight away, so a second change
    /// made before the daemon answers builds on the first. An Automation the
    /// list no longer has, or a change that changes nothing, sends nothing;
    /// a refused one is undone by reading the list again, and `failure` says
    /// what couldn't be done.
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
        let Some(known) = self.automations().get(automation) else {
            return;
        };
        let mut spec = known.spec.clone();
        change(&mut spec);
        if spec == known.spec {
            return;
        }
        if self.client.is_none() {
            self.report(NOT_CONNECTED.to_string(), cx);
            return;
        }
        let mut shown = known.clone();
        shown.spec = spec.clone();
        self.revise(|list| list.changed(shown), cx);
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
    /// it takes that place among the Automations (see [`drop_place`]). A
    /// drop that changes nothing asks nothing.
    pub(crate) fn drop_automation(
        &mut self,
        automation: AutomationId,
        target: AutomationId,
        cx: &mut Context<'_, Self>,
    ) {
        let order: Vec<_> = self.automations().iter().map(|shown| shown.id).collect();
        let before = match drop_place(&order, automation, target) {
            Some(DropPlace::Above(before)) => Some(before),
            Some(DropPlace::Last) => None,
            None => return,
        };
        if self.error.take().is_some() {
            cx.notify();
        }
        let placed = self.automation_call(
            tr("app-couldnt-move-the-automation"),
            move |client| async move { client.place_automation(automation, before).await },
            |this, (), cx| this.load_automations(cx),
            cx,
        );
        Self::report_failure(placed, cx);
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
        self.revise(|list| list.changed(automation), cx);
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
                this.automations()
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
            tr("app-couldnt-delete-the-automation"),
            move |client| async move { client.delete_automation(automation).await },
            move |this, (), cx| {
                this.revise(
                    |list| {
                        list.removed(automation);
                        true
                    },
                    cx,
                );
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
    ) -> Task<Result<RunNow, String>> {
        if let Some(refused) = self.refused_new_work() {
            return refused;
        }
        self.automation_call(
            tr("app-couldnt-start-a-run"),
            move |client| async move { client.run_automation_now(automation).await },
            move |this, run, cx| {
                // Asked of the Run machines: their Runs arrive in the log.
                if matches!(run, RunNow::Started(_)) {
                    // The last Run and the history changed.
                    this.automations_synced(cx);
                }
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
            tr("app-couldnt-make-a-new-secret"),
            move |client| async move { client.rotate_webhook_secret(automation).await },
            |this, rotated, cx| this.revise(|list| list.changed(rotated.clone()), cx),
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
            return Task::ready(Err(NOT_CONNECTED.to_string()));
        };
        let finished = self.io.run(call(client));
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            this.update(cx, |this, cx| {
                match finished {
                    Some(Ok(answer)) => {
                        done(this, &answer, cx);
                        Ok(answer)
                    }
                    Some(Err(error)) => Err(refusal(failure, &error)),
                    // The runtime is shutting down with the app.
                    None => Err(NOT_CONNECTED.to_string()),
                }
            })
            .unwrap_or_else(|_gone| Err(NOT_CONNECTED.to_string()))
        })
    }
}

/// What to say when the daemon refused or couldn't be reached.
fn refusal(failure: &str, error: &ClientError) -> String {
    match error {
        ClientError::Daemon(refused) => refused.message.clone(),
        other => failed(failure, other),
    }
}

#[cfg(test)]
mod tests;
