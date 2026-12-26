//! A Project's automations through a [`Client`] (ADR 0250): one method for
//! each [`AutomationRequest`]. The Control layer has no such calls; these
//! reach the daemon over its socket only.

use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::{
    AutomationList, AutomationRequest, AutomationResponse, AutomationRunView, AutomationView,
    Request, Response,
};

use crate::client::Client;
use crate::error::ClientError;

/// A run and its log, as `automation_log` answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLog {
    /// The run.
    pub run: AutomationRunView,
    /// The log, redacted; the end of it when `truncated`.
    pub text: String,
    /// `text` is the end of a longer log.
    pub truncated: bool,
}

impl Client {
    /// Sends one automation request.
    ///
    /// # Arguments
    ///
    /// * `request` - What to ask.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, or
    /// answers with another kind of response.
    async fn automation_answer(
        &self,
        request: AutomationRequest,
    ) -> Result<AutomationResponse, ClientError> {
        match self.request(Request::Automation(request)).await? {
            Response::Automation(answer) => Ok(answer),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The automations `project`'s checkout declares, as of its last fetch.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_automations(
        &self,
        project: ProjectId,
    ) -> Result<AutomationList, ClientError> {
        match self
            .automation_answer(AutomationRequest::List { project })
            .await?
        {
            AutomationResponse::Listed(list) => Ok(list),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Fetches `project`'s automation checkout now when no run holds the
    /// Project, then lists.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn refresh_automations(
        &self,
        project: ProjectId,
    ) -> Result<AutomationList, ClientError> {
        match self
            .automation_answer(AutomationRequest::Refresh { project })
            .await?
        {
            AutomationResponse::Listed(list) => Ok(list),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Turns `automation` on. `shown` is what the user was shown; the daemon
    /// refuses with `automation` `command_changed` when the checkout declares
    /// something else now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn enable_automation(
        &self,
        project: ProjectId,
        automation: AutomationName,
        shown: Shown,
    ) -> Result<AutomationView, ClientError> {
        match self
            .automation_answer(AutomationRequest::Enable {
                project,
                automation,
                shown,
            })
            .await?
        {
            AutomationResponse::Enabled { automation } => Ok(*automation),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Turns `automation` off.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn disable_automation(
        &self,
        project: ProjectId,
        automation: AutomationName,
    ) -> Result<AutomationView, ClientError> {
        match self
            .automation_answer(AutomationRequest::Disable {
                project,
                automation,
            })
            .await?
        {
            AutomationResponse::Disabled { automation } => Ok(*automation),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Queues a run of `automation` now. Refused while it is off or changed
    /// or while one of the Project's runs is queued or running.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn run_automation_now(
        &self,
        project: ProjectId,
        automation: AutomationName,
    ) -> Result<AutomationRunView, ClientError> {
        match self
            .automation_answer(AutomationRequest::RunNow {
                project,
                automation,
            })
            .await?
        {
            AutomationResponse::Started { run } => Ok(run),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// A run of `automation` and its log: `run`'s, or the latest.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn automation_log(
        &self,
        project: ProjectId,
        automation: AutomationName,
        run: Option<AutomationRunId>,
    ) -> Result<RunLog, ClientError> {
        match self
            .automation_answer(AutomationRequest::Logs {
                project,
                automation,
                run,
            })
            .await?
        {
            AutomationResponse::Log {
                run,
                text,
                truncated,
            } => Ok(RunLog {
                run,
                text,
                truncated,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }
}
