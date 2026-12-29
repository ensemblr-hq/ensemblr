//! A command run's log panel: opened on the latest run or an earlier one,
//! kept true to the list, closed.

use ensemblr_client::ClientError;
use ensemblr_core::{AutomationName, AutomationRunId};
use gpui::Context;

use super::Automations;
use crate::model::automations::{LogState, OpenLog};
use crate::strings::failures;

impl Automations {
    /// Keeps the open log true to the list: closes it when its automation
    /// is no longer declared, and reads it again when the latest run is
    /// another run than the one asked for, or that run's outcome changed
    /// (it finished).
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    pub(super) fn follow_latest_run(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(open), Some(list)) = (&self.log, &self.list) else {
            return;
        };
        let automation = open.automation;
        let Some(declared) = list.automations.iter().find(|view| view.name == automation) else {
            self.close_log(cx);
            return;
        };
        if self.log_of.is_some() {
            return;
        }
        let latest = declared.latest.as_ref().map(|run| (run.id, run.outcome));
        if latest != self.log_run {
            self.show_log(automation, cx);
        }
    }

    /// Opens the panel on `automation`'s latest run, asked for by its id,
    /// and reads its log. The reply is dropped when another request was
    /// made since.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation whose log to show.
    /// * `cx` - The entity's context.
    pub(crate) fn show_log(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        self.read_log(automation, None, cx);
    }

    /// The same for the earlier run `run`, which a newer run doesn't replace.
    pub(crate) fn show_run_log(
        &mut self,
        automation: AutomationName,
        run: AutomationRunId,
        cx: &mut Context<'_, Self>,
    ) {
        self.read_log(automation, Some(run), cx);
    }

    /// The earlier run whose log is open; `None` for the latest.
    pub(crate) const fn log_of(&self) -> Option<AutomationRunId> {
        self.log_of
    }

    /// Opens the panel on `run`, or on the latest run with `None`.
    fn read_log(
        &mut self,
        automation: AutomationName,
        run: Option<AutomationRunId>,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(project), Some(client)) = (self.project, self.client(cx)) else {
            return;
        };
        let Some(io) = self.app.read(cx).io().cloned() else {
            return;
        };
        let latest = self
            .list
            .as_ref()
            .and_then(|list| list.automations.iter().find(|view| view.name == automation))
            .and_then(|view| view.latest.as_ref());
        let asked = run.or_else(|| latest.map(|run| run.id));
        self.log_of = run;
        self.log_run = latest.map(|run| (run.id, run.outcome));
        self.log = Some(OpenLog {
            automation,
            state: LogState::Loading,
        });
        self.log_requests += 1;
        let request = self.log_requests;
        cx.notify();
        let reading =
            io.run(async move { client.automation_log(project, automation, asked).await });
        cx.spawn(async move |this, cx| {
            let answer = reading.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.log_requests != request {
                    return;
                }
                let state = match answer {
                    Ok(log) => LogState::Shown {
                        text: log.text,
                        truncated: log.truncated,
                    },
                    Err(error) => LogState::Failed(failures::of(&error)),
                };
                this.log = Some(OpenLog { automation, state });
                cx.notify();
            });
        })
        .detach();
    }

    /// Closes the log panel, and drops any reply still on its way.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    pub(crate) fn close_log(&mut self, cx: &mut Context<'_, Self>) {
        self.log_requests += 1;
        self.log_run = None;
        self.log_of = None;
        if self.log.take().is_some() {
            cx.notify();
        }
    }
}
