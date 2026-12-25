//! What the user does to an Automation, from its editor and the sidebar:
//! saving, turning on and off, renaming, moving, ordering, deleting, running
//! it now and renewing its webhook's secret. Each is a request to the daemon.

use std::future::Future;

use concierge_client::{
    AutomationInfo, AutomationSpec, Client, ClientError, ConnectorChangeSpec, RunNow,
};
use concierge_core::{AccountChoice, AutomationId, ProjectId};
use gpui::{Context, Task};

use super::ListChanged;
use crate::model::automations::AutomationList;
use crate::model::projects::{DropPlace, drop_place};
use crate::model::selection::Selection;
use crate::state::app::{AppState, NOT_CONNECTED, failed};
use crate::words::tr;

impl AppState {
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
