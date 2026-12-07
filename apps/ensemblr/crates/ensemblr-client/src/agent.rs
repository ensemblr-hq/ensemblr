//! [`Client`]'s phase 11 requests: a Session's Plan Mode and AFK, its
//! plan's review, checkpoints, linked directories, and the compute queue,
//! which [`Client::subscribe_queue`] follows as a [`QueueFeed`].

use std::fmt;
use std::path::PathBuf;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::connector::ConnectorSetting;
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::plan::PlanRecord;
use ensemblr_core::queue::JobId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    AgentRequest, AgentResponse, AgentUpdate, CheckpointInfo, CheckpointPreview, JobDetail,
    JobView, McpServerInfo, PlanAnswer, Request, Response, SessionSummary, Update,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::review::FeedEvent;
use crate::subscription::{Live, reopen};

/// A restore's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// The backup taken first, which restores what was there.
    pub backup: TurnId,
    /// How many files changed.
    pub files: u32,
    /// The Session branch that opened.
    pub branched: Option<SessionSummary>,
}

/// A Session's linked directories after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linked {
    /// They, in order.
    pub dirs: Vec<PathBuf>,
    /// A turn runs, so they apply on the next send.
    pub pending: bool,
}

impl Client {
    /// Turns `session`'s Plan Mode or AFK on or off: the modes after.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_session_modes(
        &self,
        session: SessionId,
        change: ModeChange,
    ) -> Result<SessionModes, ClientError> {
        match self
            .agent(AgentRequest::SetSessionModes { session, change })
            .await?
        {
            AgentResponse::Modes { modes } => Ok(modes),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Decides on `session`'s waiting plan: the Session a hand-off opened.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `no_pending_plan`.
    pub async fn answer_plan(
        &self,
        session: SessionId,
        answer: PlanAnswer,
    ) -> Result<Option<SessionSummary>, ClientError> {
        self.answer_revision(session, None, answer).await
    }

    /// [`Self::answer_plan`] for the plan's `revision` the user saw: a
    /// newer revision waiting instead answers `no_pending_plan`.
    ///
    /// # Errors
    ///
    /// As [`Self::answer_plan`].
    pub async fn answer_revision(
        &self,
        session: SessionId,
        revision: Option<u32>,
        answer: PlanAnswer,
    ) -> Result<Option<SessionSummary>, ClientError> {
        let request = AgentRequest::AnswerPlan {
            session,
            answer,
            revision,
        };
        match self.agent(request).await? {
            AgentResponse::PlanAnswered { opened } => Ok(opened),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `session`'s plan and its Markdown.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `no_pending_plan`.
    pub async fn read_plan(&self, session: SessionId) -> Result<(PlanRecord, String), ClientError> {
        match self.agent(AgentRequest::ReadPlan { session }).await? {
            AgentResponse::Plan { plan, markdown } => Ok((plan, markdown)),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `workspace`'s checkpoints, newest first, or `session`'s.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_checkpoints(
        &self,
        workspace: WorkspaceId,
        session: Option<SessionId>,
    ) -> Result<Vec<CheckpointInfo>, ClientError> {
        match self
            .agent(AgentRequest::ListCheckpoints { workspace, session })
            .await?
        {
            AgentResponse::Checkpoints { checkpoints } => Ok(checkpoints),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// What restoring `turn`'s checkpoint would change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `checkpoint_not_found`.
    pub async fn preview_checkpoint(
        &self,
        workspace: WorkspaceId,
        turn: TurnId,
    ) -> Result<CheckpointPreview, ClientError> {
        match self
            .agent(AgentRequest::PreviewCheckpoint { workspace, turn })
            .await?
        {
            AgentResponse::Preview { preview } => Ok(preview),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Restores `workspace`'s files to before `turn`, and with `branch`
    /// branches the conversation there.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `turns_running`.
    pub async fn restore_checkpoint(
        &self,
        workspace: WorkspaceId,
        turn: TurnId,
        branch: bool,
    ) -> Result<Restored, ClientError> {
        let request = AgentRequest::RestoreCheckpoint {
            workspace,
            turn,
            branch,
        };
        match self.agent(request).await? {
            AgentResponse::Restored {
                backup,
                files,
                branched,
            } => Ok(Restored {
                backup,
                files,
                branched,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sets `session`'s linked directories, all of them.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `linked_directory_invalid`.
    pub async fn set_linked_directories(
        &self,
        session: SessionId,
        dirs: Vec<PathBuf>,
    ) -> Result<Linked, ClientError> {
        match self
            .agent(AgentRequest::SetLinkedDirectories { session, dirs })
            .await?
        {
            AgentResponse::Linked { dirs, pending } => Ok(Linked { dirs, pending }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sets one of `session`'s Connectors for the Session alone (ADR 0145),
    /// answering its Connectors as they are now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as
    /// `connector_locked` for one whose setting can't change.
    pub async fn set_session_connector(
        &self,
        session: SessionId,
        server: String,
        setting: ConnectorSetting,
    ) -> Result<Vec<McpServerInfo>, ClientError> {
        match self
            .agent(AgentRequest::SetSessionConnector {
                session,
                server,
                setting,
            })
            .await?
        {
            AgentResponse::Connectors { servers } => Ok(servers),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The directories linked most recently, newest first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn linked_recents(&self) -> Result<Vec<PathBuf>, ClientError> {
        match self.agent(AgentRequest::ListLinkedRecents).await? {
            AgentResponse::Recents { dirs } => Ok(dirs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Every job of the compute queue.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_jobs(&self) -> Result<Vec<JobView>, ClientError> {
        match self.agent(AgentRequest::ListJobs).await? {
            AgentResponse::Jobs { jobs } => Ok(jobs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Cancels a job, queued or running.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `unknown_job`.
    pub async fn cancel_job(&self, job: JobId) -> Result<(), ClientError> {
        self.done(Request::Agent(AgentRequest::CancelJob { job }))
            .await
    }

    /// Reads working directory, history and live usage for `job`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, including `unknown_job`.
    pub async fn job_detail(&self, job: JobId) -> Result<JobDetail, ClientError> {
        match self.agent(AgentRequest::JobDetail { job }).await? {
            AgentResponse::JobDetail(detail) => Ok(detail),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Starts a queued job now, past the slots.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `agent` `unknown_job`.
    pub async fn start_job_now(&self, job: JobId) -> Result<(), ClientError> {
        self.done(Request::Agent(AgentRequest::StartJobNow { job }))
            .await
    }

    /// Follows the compute queue: every job now, then all of them again
    /// on each change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_queue(&self) -> Result<QueueFeed, ClientError> {
        let (live, start) = open_queue(self).await?;
        Ok(QueueFeed {
            client: self.clone(),
            live: Some(live),
            start,
        })
    }

    async fn agent(&self, request: AgentRequest) -> Result<AgentResponse, ClientError> {
        match self.request(Request::Agent(request)).await? {
            Response::Agent(response) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
    }
}

/// Follows the compute queue. Dropping it ends the subscription.
pub struct QueueFeed {
    client: Client,
    live: Option<Live>,
    start: Vec<JobView>,
}

impl fmt::Debug for QueueFeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueueFeed")
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl QueueFeed {
    /// Every job when the subscription last started.
    #[must_use]
    pub fn start(&self) -> &[JobView] {
        &self.start
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix, such as another protocol
    /// version.
    pub async fn next(&mut self) -> Result<FeedEvent<Vec<JobView>>, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.recv().await {
                if let Update::Agent(AgentUpdate::QueueChanged { jobs }) = update {
                    return Ok(FeedEvent::Changed(jobs));
                }
            }
            self.live = None;
            return Ok(FeedEvent::Disconnected);
        }
        let (live, start) = reopen(|| open_queue(&self.client)).await?;
        self.live = Some(live);
        self.start.clone_from(&start);
        Ok(FeedEvent::Resubscribed(start))
    }
}

/// Opens the queue's subscription on the current connection.
async fn open_queue(client: &Client) -> Result<(Live, Vec<JobView>), ClientError> {
    client
        .open_subscription(
            Request::Agent(AgentRequest::SubscribeQueue),
            |response| match response {
                Response::Agent(AgentResponse::Jobs { jobs }) => Some(jobs),
                _ => None,
            },
        )
        .await
}
