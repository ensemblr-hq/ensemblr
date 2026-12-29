//! Automations through a [`Client`] (ADR 0250, 0275, 0276): one method for
//! each [`AutomationRequest`]. The Control layer has no such calls; these
//! reach the daemon over its socket only.

use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::GiveUpScope;
use ensemblr_protocol::{
    AutomationHost, AutomationList, AutomationRequest, AutomationResponse, AutomationRunView,
    AutomationView, Request, Response, ShownMachines,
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

/// A forge repository's labels, as `automation_forge_labels` answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeLabels {
    /// Their names.
    pub names: Vec<String>,
    /// The repository has more than these.
    pub truncated: bool,
}

impl Client {
    /// The automations of every Project of the daemon's Environment that
    /// declares one.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn automation_overview(&self) -> Result<Vec<AutomationList>, ClientError> {
        match self.automation_answer(AutomationRequest::Overview).await? {
            AutomationResponse::Overview { projects } => Ok(projects),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Who runs automations, as the daemon's Environment knows.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn automation_host(&self) -> Result<AutomationHost, ClientError> {
        self.automation_host_answer(AutomationRequest::Host).await
    }

    /// Sets the Environment's limit on pickups, or clears it with `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_automation_limit(
        &self,
        limit: Option<PickupLimit>,
    ) -> Result<AutomationHost, ClientError> {
        self.automation_host_answer(AutomationRequest::SetLimit { limit })
            .await
    }

    /// Selects `key` for `repositories`, or the default for an empty list.
    /// A `None` key makes the repositories follow the default again. With
    /// `shown`, it is refused once other Machines than those run them.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn select_automation_repositories(
        &self,
        repositories: Vec<String>,
        key: Option<MachineKey>,
        shown: Option<ShownMachines>,
    ) -> Result<AutomationHost, ClientError> {
        self.automation_host_answer(AutomationRequest::SelectMachine {
            repositories,
            key,
            shown,
        })
        .await
    }

    /// Takes the Machine `key`, which owes the displayed `scopes`, off the stopping list on
    /// the user's word that it won't come back.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn give_up_automation_machine(
        &self,
        key: MachineKey,
        scopes: Vec<GiveUpScope>,
    ) -> Result<AutomationHost, ClientError> {
        self.automation_host_answer(AutomationRequest::GiveUpMachine { key, scopes })
            .await
    }

    /// The labels of `project`'s forge repository.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn automation_forge_labels(
        &self,
        project: ProjectId,
    ) -> Result<ForgeLabels, ClientError> {
        match self
            .automation_answer(AutomationRequest::ForgeLabels { project })
            .await?
        {
            AutomationResponse::Labels { names, truncated } => Ok(ForgeLabels { names, truncated }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends a request that answers with who runs automations.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, or
    /// answers with something else.
    async fn automation_host_answer(
        &self,
        request: AutomationRequest,
    ) -> Result<AutomationHost, ClientError> {
        match self.automation_answer(request).await? {
            AutomationResponse::Host(host) => Ok(host),
            _ => Err(ClientError::Unexpected),
        }
    }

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

    /// Reads retained runs of `project`'s `automation`, strictly before `before`; returns the page and its continuation cursor.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon refuses or cannot be reached. An expired
    /// cursor is refused as `UnknownRun`; callers restart paging without it.
    pub async fn automation_runs(
        &self,
        project: ProjectId,
        automation: AutomationName,
        before: Option<AutomationRunId>,
    ) -> Result<(Vec<AutomationRunView>, Option<AutomationRunId>), ClientError> {
        match self
            .automation_answer(AutomationRequest::Runs {
                project,
                automation,
                before,
            })
            .await?
        {
            AutomationResponse::Runs { runs, next } => Ok((runs, next)),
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
