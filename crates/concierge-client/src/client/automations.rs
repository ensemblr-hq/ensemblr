//! Automations and their Runs.

use concierge_core::{AccountChoice, AutomationId, TaskId};
use concierge_protocol::{
    AutomationInfo, AutomationSpec, ConnectorChangeSpec, Request, Response, RunInfo,
};

use super::Client;
use crate::error::ClientError;

/// What "run now" did (ADR 0078, 0092).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunNow {
    /// The Run started on this Machine, one of the Automation's Run
    /// machines.
    Started(RunInfo),
    /// This Machine isn't one of the Run machines: a request went to each
    /// of them through the Sync server, and each starts a Run when it hears
    /// it. The Runs show among the Automation's Runs once they have.
    Requested {
        /// The names of the Machines asked.
        machines: Vec<String>,
    },
}

impl RunNow {
    /// The Run, when it started on this Machine.
    #[must_use]
    pub fn started(self) -> Option<RunInfo> {
        match self {
            Self::Started(run) => Some(run),
            Self::Requested { .. } => None,
        }
    }
}

impl Client {
    /// Every Automation: the ones the user placed in that order, then the
    /// rest by name.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_automations(&self) -> Result<Vec<AutomationInfo>, ClientError> {
        match self.request(Request::ListAutomations).await? {
            Response::Automations { automations } => Ok(automations),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes an Automation. It runs on the daemon's Machine unless the spec
    /// picks its Run machines, and a webhook Trigger gets a secret the
    /// daemon makes up.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the name is blank, the schedule isn't a cron
    /// expression, a Folder isn't a directory, or a Grant needs a higher
    /// Access level.
    pub async fn create_automation(
        &self,
        spec: AutomationSpec,
    ) -> Result<AutomationInfo, ClientError> {
        self.create_automation_in(spec, None, None).await
    }

    /// Makes an Automation like [`Client::create_automation`], saying
    /// `connectors` about Connectors when given, in `account`, or the
    /// Default Account with `None`. One in a Project lives where the
    /// Project does (ADR 0097).
    ///
    /// # Errors
    ///
    /// As [`Client::create_automation_with_connectors`], and an Account
    /// the Machine isn't signed in to, or another than its Project's.
    pub async fn create_automation_in(
        &self,
        spec: AutomationSpec,
        connectors: Option<Vec<ConnectorChangeSpec>>,
        account: Option<AccountChoice>,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::CreateAutomation {
            spec,
            connectors,
            account,
        })
        .await
    }

    /// Makes an Automation from `spec` that says `connectors` about
    /// Connectors from the start, in one write, so no Run starts without
    /// them: `ConnectorChangeSpec`s made in order to choices that say
    /// nothing (ADR 0056).
    ///
    /// # Errors
    ///
    /// As [`Client::create_automation`], and a name that can't be a
    /// Connector's fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn create_automation_with_connectors(
        &self,
        spec: AutomationSpec,
        connectors: Vec<ConnectorChangeSpec>,
    ) -> Result<AutomationInfo, ClientError> {
        self.create_automation_in(spec, Some(connectors), None)
            .await
    }

    /// Replaces what the user edits in `automation`. A webhook keeps its
    /// secret unless the Trigger changed kind.
    ///
    /// # Errors
    ///
    /// As [`Client::create_automation`], and when there's no such
    /// Automation.
    pub async fn update_automation(
        &self,
        automation: AutomationId,
        spec: AutomationSpec,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::UpdateAutomation {
            automation,
            spec,
            connectors: None,
        })
        .await
    }

    /// Replaces what the user edits in `automation`, and everything it says
    /// about Connectors with `connectors`, in one write (ADR 0056).
    ///
    /// # Errors
    ///
    /// As [`Client::update_automation`], and a name that can't be a
    /// Connector's fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn update_automation_with_connectors(
        &self,
        automation: AutomationId,
        spec: AutomationSpec,
        connectors: Vec<ConnectorChangeSpec>,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::UpdateAutomation {
            automation,
            spec,
            connectors: Some(connectors),
        })
        .await
    }

    /// Turns `automation` on or off. A turned-off Automation's Trigger
    /// starts no Runs; "Run now" still does. Turning one back on doesn't
    /// catch up on the Runs its schedule missed.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation.
    pub async fn set_automation_enabled(
        &self,
        automation: AutomationId,
        enabled: bool,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::SetAutomationEnabled {
            automation,
            enabled,
        })
        .await
    }

    /// Puts `automation` just above `before` in the list of Automations,
    /// or below all of them with `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation.
    pub async fn place_automation(
        &self,
        automation: AutomationId,
        before: Option<AutomationId>,
    ) -> Result<(), ClientError> {
        self.done(Request::PlaceAutomation { automation, before })
            .await
    }

    /// Deletes `automation`. Its Runs, and the Tasks they are, stay.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation.
    pub async fn delete_automation(&self, automation: AutomationId) -> Result<(), ClientError> {
        self.done(Request::DeleteAutomation { automation }).await
    }

    /// Makes up a new secret for `automation`'s webhook, so the old one
    /// stops working.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation or it has no webhook.
    pub async fn rotate_webhook_secret(
        &self,
        automation: AutomationId,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::RotateWebhookSecret { automation })
            .await
    }

    /// The latest `limit` Runs of `automation`, newest first (the daemon
    /// caps `limit`). A deleted Automation's Runs are still there.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn automation_runs(
        &self,
        automation: AutomationId,
        limit: u32,
    ) -> Result<Vec<RunInfo>, ClientError> {
        match self
            .request(Request::AutomationRuns { automation, limit })
            .await?
        {
            Response::Runs { runs } => Ok(runs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The Run that `task` is, or `None` when no Automation started it. It
    /// answers for a deleted Task too: the Run stays in history.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn run_of_task(&self, task: TaskId) -> Result<Option<RunInfo>, ClientError> {
        match self.request(Request::RunOfTask { task }).await? {
            Response::RunOfTask { run } => Ok(run),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// "Run now": starts a Run of `automation`, whatever its Trigger is.
    /// On one of its Run machines the Run's Task has the prompt when this
    /// returns; from another Machine the request goes to each Run machine
    /// through the Sync server, and this says so with [`RunNow::Requested`].
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation.
    pub async fn run_automation_now(
        &self,
        automation: AutomationId,
    ) -> Result<RunNow, ClientError> {
        match self
            .request(Request::RunAutomationNow { automation })
            .await?
        {
            Response::Run { run } => Ok(RunNow::Started(run)),
            Response::RunRequested { machines } => Ok(RunNow::Requested { machines }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The terminal-command Trigger: starts a Run of `automation` if its
    /// Trigger is the terminal command.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Automation starts from something else.
    pub async fn trigger_automation(
        &self,
        automation: AutomationId,
    ) -> Result<RunInfo, ClientError> {
        self.run(Request::TriggerAutomation { automation }).await
    }

    async fn automation(&self, request: Request) -> Result<AutomationInfo, ClientError> {
        match self.request(request).await? {
            Response::Automation { automation } => Ok(*automation),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn run(&self, request: Request) -> Result<RunInfo, ClientError> {
        match self.request(request).await? {
            Response::Run { run } => Ok(run),
            _ => Err(ClientError::Unexpected),
        }
    }
}
