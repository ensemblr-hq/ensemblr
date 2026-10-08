//! What [`AppState`] does with Automations: reading them and their Runs from
//! the daemon, and the requests the editor makes.

use std::future::Future;

use concierge_client::{AutomationInfo, AutomationSpec, Client, ClientError, RunInfo};
use concierge_core::AutomationId;
use gpui::{Context, Task};

use super::{AppState, NOT_CONNECTED};
use crate::model::selection::Selection;

/// How many Runs the history asks for. The daemon may send fewer.
const RUN_HISTORY_LIMIT: u32 = 50;

impl AppState {
    /// Reads the Automations from the daemon again, dropping a read still on
    /// its way. There is no subscription to them, so this runs on every
    /// connect, when the Main window comes back to the front, and after this
    /// UI changes one.
    pub(crate) fn load_automations(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let loaded = self.io.run(async move { client.list_automations().await });
        self.loading_automations = Some(cx.spawn(async move |this, cx| {
            let loaded = loaded.await;
            let _gone = this.update(cx, |this, cx| {
                this.loading_automations = None;
                match loaded {
                    Some(Ok(automations)) => this.automations_loaded(automations, cx),
                    // Nothing the user asked for failed, so no notice; the
                    // next load tries again.
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't read the Automations");
                    }
                    None => {}
                }
            });
        }));
    }

    /// Takes in the Automations the daemon listed. An open Automation that
    /// is no longer there, deleted from another client, closes.
    pub(crate) fn automations_loaded(
        &mut self,
        automations: Vec<AutomationInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.automations.reset(automations);
        if let Some(Selection::Automation(open)) = self.selection
            && self.automations.get(open).is_none()
        {
            self.selection = None;
        }
        cx.notify();
    }

    /// Reads the Runs of `automation` from the daemon again, dropping a read
    /// still on its way.
    pub(crate) fn load_runs(&mut self, automation: AutomationId, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.runs_stale = false;
        let loaded = self
            .io
            .run(async move { client.automation_runs(automation, RUN_HISTORY_LIMIT).await });
        self.loading_runs = Some(cx.spawn(async move |this, cx| {
            let loaded = loaded.await;
            let _gone = this.update(cx, |this, cx| {
                this.loading_runs = None;
                match loaded {
                    Some(Ok(runs)) => this.runs_loaded(automation, runs, cx),
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't read the Runs");
                    }
                    None => {}
                }
                if std::mem::take(&mut this.runs_stale) {
                    this.refresh_open_runs(cx);
                }
            });
        }));
    }

    /// Reads the Runs of the open Automation again, because the Task list
    /// moved and a Run is a Task. A burst of updates makes one read after
    /// the one on its way, not one each.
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

    /// Makes an Automation from `spec`, or replaces `target`'s settings.
    /// Resolves to the saved Automation, or to what the daemon said.
    pub(crate) fn save_automation(
        &mut self,
        target: Option<AutomationId>,
        spec: AutomationSpec,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<AutomationInfo, String>> {
        self.automation_call(
            "Couldn't save the Automation",
            move |client| async move {
                match target {
                    Some(id) => client.update_automation(id, spec).await,
                    None => client.create_automation(spec).await,
                }
            },
            |this, saved, _| {
                // A list read before this save would put the old one back.
                this.loading_automations = None;
                this.automations.changed(saved.clone());
            },
            cx,
        )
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
                    this.set_selection(None, cx);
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
            |this, rotated, _| this.automations.changed(rotated.clone()),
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
