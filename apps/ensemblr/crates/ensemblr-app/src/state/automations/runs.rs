//! The runs dialog's list: every retained run of one automation, read a page
//! at a time when the dialog opens and again when its latest run changes.

use ensemblr_client::{AutomationRunView, Client, ClientError, RunOutcome};
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use gpui::Context;

use super::Automations;
use crate::strings::failures;

/// The most pages one read follows: the daemon keeps 50 runs, 20 a page.
const MAX_PAGES: usize = 5;

/// Where the list of runs stands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RunsState {
    /// Asked, not answered.
    Reading,
    Failed(String),
    /// Newest first.
    Shown(Vec<AutomationRunView>),
}

/// The runs of one automation, while its dialog is open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RunsList {
    pub(crate) automation: AutomationName,
    pub(crate) state: RunsState,
}

impl Automations {
    /// The list of the open dialog.
    pub(crate) const fn runs(&self) -> Option<&RunsList> {
        self.runs.as_ref()
    }

    /// Opens the list of `automation`'s runs and reads it. Runs already shown
    /// stay up while they are read again; with no daemon to ask and none
    /// shown, the list says it isn't connected.
    ///
    /// # Arguments
    ///
    /// * `automation` - Whose runs to list.
    /// * `cx` - The entity's context.
    pub(crate) fn show_runs(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        self.runs_latest = self.latest_of(automation);
        let shown = self
            .runs
            .take()
            .filter(|open| open.automation == automation)
            .map(|open| open.state)
            .filter(|state| matches!(state, RunsState::Shown(_)));
        self.run_requests += 1;
        cx.notify();
        let io = self.app.read(cx).io().cloned();
        let (Some(project), Some(client), Some(io)) = (self.project, self.client(cx), io) else {
            let state = shown
                .unwrap_or_else(|| RunsState::Failed(failures::of(&ClientError::Disconnected)));
            self.runs = Some(RunsList { automation, state });
            return;
        };
        self.runs = Some(RunsList {
            automation,
            state: shown.unwrap_or(RunsState::Reading),
        });
        let request = self.run_requests;
        let reading = io.run(async move { every_run(&client, project, automation).await });
        cx.spawn(async move |this, cx| {
            let answer = reading.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.run_requests != request {
                    return;
                }
                let state = match answer {
                    Ok(runs) => RunsState::Shown(runs),
                    Err(error) => RunsState::Failed(failures::of(&error)),
                };
                this.runs = Some(RunsList { automation, state });
                cx.notify();
            });
        })
        .detach();
    }

    /// Reads the open list again when its automation's latest run is another
    /// one, or has ended since.
    pub(super) fn follow_runs(&mut self, cx: &mut Context<'_, Self>) {
        let Some(automation) = self.runs.as_ref().map(|open| open.automation) else {
            return;
        };
        if self.latest_of(automation) != self.runs_latest {
            self.show_runs(automation, cx);
        }
    }

    /// Closes the list, and drops any reply still on its way.
    pub(crate) fn close_runs(&mut self, cx: &mut Context<'_, Self>) {
        self.run_requests += 1;
        if self.runs.take().is_some() {
            cx.notify();
        }
    }

    /// The latest run of `automation` and how it stands.
    fn latest_of(&self, automation: AutomationName) -> Option<(AutomationRunId, RunOutcome)> {
        self.list
            .as_ref()?
            .automations
            .iter()
            .find(|view| view.name == automation)?
            .latest
            .as_ref()
            .map(|run| (run.id, run.outcome))
    }
}

/// Every retained run of `automation`, newest first.
///
/// # Errors
///
/// What the daemon refuses a page for.
async fn every_run(
    client: &Client,
    project: ProjectId,
    automation: AutomationName,
) -> Result<Vec<AutomationRunView>, ClientError> {
    let mut runs = Vec::new();
    let mut before = None;
    for _ in 0..MAX_PAGES {
        let (page, next) = client.automation_runs(project, automation, before).await?;
        runs.extend(page);
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }
    Ok(runs)
}
