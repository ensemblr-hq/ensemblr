//! [`Client`]'s Session requests (phases 5 and 6): open one, talk to it,
//! answer what it asks, follow it, read its timeline, and the Harnesses and
//! models behind them.

use ensemblr_core::catalogue::Catalogue;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{SessionId, ThinkingLevel, WorkspaceId};
use ensemblr_protocol::{
    BackgroundOutput, DaemonMetrics, GoalChange, HarnessInfo, NewSession, QuestionAnswer, Request,
    Response, SessionSummary, SessionView, Taken, TimelinePage, TimelinePrompt,
};

use crate::client::{Changed, Client};
use crate::error::ClientError;
use crate::subscription::{Live, SessionSubscription};

impl Client {
    /// Asks `session` to stop its background `task` with the given `run` token. Success means the
    /// request was accepted or the task already ended.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn stop_background(
        &self,
        session: SessionId,
        task: String,
        run: String,
    ) -> Result<(), ClientError> {
        self.done(Request::StopBackground { session, task, run })
            .await
    }

    /// Asks `session` to move the shell command the tool call `call` runs to the
    /// background. Success means it moved, or had already ended or moved.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn move_to_background(
        &self,
        session: SessionId,
        call: String,
    ) -> Result<(), ClientError> {
        self.done(Request::MoveToBackground { session, call }).await
    }

    /// Returns the retained output tail for `task` in `session` with the given `run` token.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached, refuses, or
    /// returns an unexpected response.
    pub async fn read_background_output(
        &self,
        session: SessionId,
        task: String,
        run: String,
    ) -> Result<BackgroundOutput, ClientError> {
        match self
            .request(Request::ReadBackgroundOutput { session, task, run })
            .await?
        {
            Response::BackgroundOutput(output) => Ok(output),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Applies the user's goal `change` in `session`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn change_goal(
        &self,
        session: SessionId,
        change: GoalChange,
    ) -> Result<(), ClientError> {
        self.done(Request::ChangeGoal { session, change }).await
    }
}

impl Client {
    /// Opens a Session in a live Workspace on the Harness `model` names
    /// (`fake/mix-a`), and sends it `prompt`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn start_session(
        &self,
        workspace: WorkspaceId,
        model: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Result<SessionSummary, ClientError> {
        self.open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace,
            model: Some(model.into()),
            thinking: None,
            prompt: Some(Message::text(prompt)),
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
        .await
    }

    /// Opens a Session as `new` says.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn open_session(&self, new: NewSession) -> Result<SessionSummary, ClientError> {
        self.started(Request::StartSession(new)).await
    }

    /// Sends a Session a message: it starts a turn, or, while one runs,
    /// does what config.json's follow-up behaviour says.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn send_message(
        &self,
        session: SessionId,
        text: impl Into<String>,
    ) -> Result<Disposition, ClientError> {
        self.send(session, Message::text(text), SendHow::Auto).await
    }

    /// Ends the Harness for `session` and returns its updated summary.
    ///
    /// # Errors
    ///
    /// Returns a client error if the request fails.
    pub async fn restart_harness(&self, session: SessionId) -> Result<SessionSummary, ClientError> {
        self.session(Request::RestartHarness { session }).await
    }

    /// Sets Continue at reset to `on` for `session` and returns its updated summary.
    ///
    /// # Errors
    ///
    /// Returns a client error if the request fails.
    pub async fn continue_at_reset(
        &self,
        session: SessionId,
        on: bool,
    ) -> Result<SessionSummary, ClientError> {
        self.session(Request::ContinueAtReset { session, on }).await
    }

    /// Stops the turn a Session runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn interrupt_session(&self, session: SessionId) -> Result<(), ClientError> {
        self.done(Request::InterruptSession { session }).await
    }

    /// Closes a Session, and says how many queued messages went with it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn close_session(&self, session: SessionId) -> Result<u32, ClientError> {
        match self.request(Request::CloseSession { session }).await? {
            Response::Closed { dropped } => Ok(dropped),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Reopens a closed Session, its tab last; an open one comes back as
    /// it is.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn reopen_session(&self, session: SessionId) -> Result<SessionSummary, ClientError> {
        self.session(Request::ReopenSession { session }).await
    }

    /// Branches a Session at the user prompt `at`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as
    /// with `branch_unsupported`.
    pub async fn branch_session(
        &self,
        session: SessionId,
        at: TimelineSeq,
    ) -> Result<SessionSummary, ClientError> {
        self.started(Request::BranchSession {
            session,
            at,
            id: None,
        })
        .await
    }

    /// [`Self::branch_session`], the branch taking `id`, which the app
    /// picked so its tab for the branch knows the summary when it lands
    /// before the answer.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as
    /// with `invalid_request` for an `id` a Session has.
    pub async fn branch_session_as(
        &self,
        session: SessionId,
        at: TimelineSeq,
        id: SessionId,
    ) -> Result<SessionSummary, ClientError> {
        self.started(Request::BranchSession {
            session,
            at,
            id: Some(id),
        })
        .await
    }

    /// Moves a Session to another model of its Harness.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_session_model(
        &self,
        session: SessionId,
        model: Option<String>,
    ) -> Result<SessionSummary, ClientError> {
        self.session(Request::SetSessionModel { session, model })
            .await
    }

    /// Changes a Session's thinking level.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_session_thinking(
        &self,
        session: SessionId,
        thinking: Option<ThinkingLevel>,
    ) -> Result<SessionSummary, ClientError> {
        self.session(Request::SetSessionThinking { session, thinking })
            .await
    }

    /// Promotes a sub-agent to an Orchestrator: its tab gets a composer,
    /// and the Session that spawned it no longer owns it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn promote_session(&self, session: SessionId) -> Result<SessionSummary, ClientError> {
        self.session(Request::PromoteSession { session }).await
    }

    /// Names a Session's chat tab.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn rename_session(
        &self,
        session: SessionId,
        name: impl Into<String>,
    ) -> Result<SessionSummary, ClientError> {
        let name = name.into();
        self.session(Request::RenameSession { session, name }).await
    }

    /// Tells the daemon the user has read a Session up to its latest entry.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn mark_read(&self, session: SessionId) -> Result<(), ClientError> {
        self.done(Request::MarkRead { session }).await
    }

    /// Answers a permission request.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn answer_approval(
        &self,
        session: SessionId,
        request: impl Into<String>,
        answer: ApprovalAnswer,
    ) -> Result<(), ClientError> {
        let request = request.into();
        self.done(Request::AnswerApproval {
            session,
            request,
            answer,
        })
        .await
    }

    /// Answers Questions, or declines to.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn answer_question(
        &self,
        session: SessionId,
        request: impl Into<String>,
        answer: QuestionAnswer,
    ) -> Result<(), ClientError> {
        let request = request.into();
        self.done(Request::AnswerQuestion {
            session,
            request,
            answer,
        })
        .await
    }

    /// Replaces a Session's queue with `queue`. `prompt_ids` are the ids the
    /// messages were queued under, by place: a message whose id the daemon no
    /// longer has queued (it already started) is dropped. `base` holds the
    /// prompt ids of the queue of `session` as the client read it: a message
    /// queued since, under another id, stays after the client's.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn edit_queue_from(
        &self,
        session: SessionId,
        queue: Vec<Message>,
        prompt_ids: Vec<Option<PromptId>>,
        base: Vec<PromptId>,
    ) -> Result<(), ClientError> {
        self.done(Request::EditQueue {
            session,
            queue,
            prompt_ids,
            base,
        })
        .await
    }

    /// Sends the message queued as `prompt_id` now: what the daemon did
    /// with it, or `None` when it had already left the queue, so nothing
    /// was sent again.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn send_queued(
        &self,
        session: SessionId,
        prompt_id: PromptId,
    ) -> Result<Option<Disposition>, ClientError> {
        match self
            .request(Request::SendQueued { session, prompt_id })
            .await?
        {
            Response::Sent { disposition } => Ok(Some(disposition)),
            Response::Done => Ok(None),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Takes `prompt_id` from `session`'s queue for editing as `take`, and
    /// returns who has it. After a lost answer, ask again under the same
    /// `take`.
    ///
    /// # Errors
    /// Returns a client error if the daemon cannot be reached or refuses the take.
    pub async fn take_queued(
        &self,
        session: SessionId,
        prompt_id: PromptId,
        take: TakeId,
    ) -> Result<Taken, ClientError> {
        let request = Request::TakeQueued {
            session,
            prompt_id,
            take,
        };
        match self.request(request).await? {
            Response::TakenQueued { taken } => Ok(taken),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Lets a held queue go again.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn resume_queue(&self, session: SessionId) -> Result<(), ClientError> {
        self.done(Request::ResumeQueue { session }).await
    }

    /// A page of a Session's timeline: the `limit` entries before
    /// `before`, or the latest.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_timeline(
        &self,
        session: SessionId,
        before: Option<TimelineSeq>,
        limit: u32,
    ) -> Result<TimelinePage, ClientError> {
        let request = Request::ReadTimeline {
            session,
            before,
            after: None,
            limit,
        };
        match self.request(request).await? {
            Response::Timeline { page } => Ok(page),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Every prompt of a Session's timeline, oldest first, with the start
    /// of each and of its answer.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_prompts(
        &self,
        session: SessionId,
    ) -> Result<Vec<TimelinePrompt>, ClientError> {
        match self.request(Request::ReadPrompts { session }).await? {
            Response::Prompts { prompts } => Ok(prompts),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Each Harness and whether it runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_harnesses(&self) -> Result<Vec<HarnessInfo>, ClientError> {
        self.harnesses(Request::ListHarnesses).await
    }

    /// Asks each Harness again whether it runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn probe_harnesses(&self) -> Result<Vec<HarnessInfo>, ClientError> {
        self.harnesses(Request::ProbeHarnesses).await
    }

    /// Every model the Ready Harnesses offer.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_models(&self) -> Result<Catalogue, ClientError> {
        match self.request(Request::ListModels).await? {
            Response::Models { catalogue } => Ok(catalogue),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sets a Workspace's own Permission mode, or with `None` goes back to
    /// config.json's.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_permission_mode(
        &self,
        workspace: WorkspaceId,
        mode: Option<PermissionMode>,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::SetPermissionMode { workspace, mode })
            .await
    }

    /// Names a Workspace's branch as an agent would.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as
    /// with `not_nameable` once the user renamed it.
    pub async fn set_branch_name(
        &self,
        workspace: WorkspaceId,
        name: impl Into<String>,
    ) -> Result<Changed, ClientError> {
        let name = name.into();
        self.changed(Request::SetBranchName { workspace, name })
            .await
    }

    /// The daemon's counters since it started.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn metrics(&self) -> Result<DaemonMetrics, ClientError> {
        match self.request(Request::Metrics).await? {
            Response::Metrics { metrics } => Ok(metrics),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Follows one Session in full: its changes, at most one frame of them
    /// at a time, or a resync when this client fell behind.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_session(
        &self,
        session: SessionId,
    ) -> Result<SessionSubscription, ClientError> {
        let (live, view) = self.open_session_subscription(session).await?;
        Ok(SessionSubscription::new(self.clone(), session, live, view))
    }

    /// Opens a Session subscription on the current connection.
    pub(crate) async fn open_session_subscription(
        &self,
        session: SessionId,
    ) -> Result<(Live, Box<SessionView>), ClientError> {
        self.open_subscription(
            Request::SubscribeSession { session },
            |response| match response {
                Response::SessionSubscribed { view } => Some(view),
                _ => None,
            },
        )
        .await
    }

    async fn started(&self, request: Request) -> Result<SessionSummary, ClientError> {
        match self.request(request).await? {
            Response::SessionStarted { summary } => Ok(summary),
            _ => Err(ClientError::Unexpected),
        }
    }

    pub(crate) async fn session(&self, request: Request) -> Result<SessionSummary, ClientError> {
        match self.request(request).await? {
            Response::Session { summary } => Ok(summary),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn harnesses(&self, request: Request) -> Result<Vec<HarnessInfo>, ClientError> {
        match self.request(request).await? {
            Response::Harnesses { harnesses } => Ok(harnesses),
            _ => Err(ClientError::Unexpected),
        }
    }
}
