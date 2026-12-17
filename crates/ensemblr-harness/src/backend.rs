//! The small backend trait the daemon drives Tasks through (ADR 0001).
//!
//! One implementation drives the user's `claude` CLI (`ensemblr-claude`),
//! another their `codex app-server` (`ensemblr-codex`). The traits leave
//! room for another backend without the daemon knowing which one runs.

use std::future::Future;
use std::pin::Pin;

use ensemblr_base::{SessionId, ThinkingLevel};

use crate::error::{SessionError, StartError};
use crate::event::{BackgroundOutput, Event, GoalChange};
use crate::mcp::McpServerStatus;
use crate::options::{SessionCapabilities, SessionOptions};
use crate::permission::{PermissionDecision, PermissionRequestId};
use crate::settings::{PermissionMode, SessionStart, SpawnSettings};

/// Starts sessions.
pub trait Backend: Send + Sync {
    /// A running session.
    type Session: Session;

    /// Whether a denial's message reaches the model. Codex's declined call
    /// carries no text, so a caller that refuses one tells the agent why
    /// some other way, a Steer say (ADR 0104's mechanism, phase 11).
    const REFUSAL_REACHES_MODEL: bool = true;

    /// Starts a session with `settings`, new or resumed.
    ///
    /// It's ready when this returns: the next step is
    /// [`Session::send_user_message`].
    fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> impl Future<Output = Result<Self::Session, StartError>> + Send;

    /// Starts `new`, a branch of the session `from` that keeps everything
    /// up to and including `at`, and nothing after it (a Session branch,
    /// ADR 0110). It's ready when it returns, like [`Backend::start`]; a
    /// Harness that picks its own ids reports the branch's in
    /// [`Session::session_id`].
    ///
    /// A Harness that can't branch answers
    /// [`StartError::BranchUnsupported`], the default.
    fn branch(
        &self,
        settings: &SpawnSettings,
        from: SessionId,
        at: BranchPoint,
        new: SessionId,
    ) -> impl Future<Output = Result<Self::Session, StartError>> + Send {
        let _ = (settings, from, at, new);
        std::future::ready(Err(StartError::BranchUnsupported))
    }
}

/// Where a session branch forks: a replay's
/// [`UserMessage::branch_point`](crate::UserMessage::branch_point).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BranchPoint(pub String);

/// One running Claude Code session: the conversation behind a Task.
///
/// Every method takes `&mut self`, so one owner drives a session. Events
/// keep arriving while a control request waits for its answer, and
/// [`Session::next_event`] is cancel safe, so the owner can `select!`
/// between it and its own commands. Dropping a session ends its process.
pub trait Session: Send + Sized {
    /// The Claude Code session this process holds.
    fn session_id(&self) -> SessionId;

    /// The next event, or `None` once the process has exited and everything
    /// it wrote has been read. Cancel safe.
    fn next_event(&mut self) -> impl Future<Output = Option<Event>> + Send;

    /// Sends the user's next message. Claude starts on it at once, or after
    /// the turn in progress.
    fn send_user_message(
        &mut self,
        text: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Sends a message into the turn in progress, so the agent takes it
    /// into account before the turn ends (a Steer); with no turn running it
    /// starts one, as [`Session::send_user_message`] does. The default is
    /// [`Session::send_user_message`]: Claude Code merges a message sent
    /// mid-turn into the turn by itself. A Harness that can't take one into
    /// the turn running answers [`SessionError::Refused`], and the message
    /// isn't sent.
    fn steer(&mut self, text: &str) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.send_user_message(text)
    }

    /// Stops the turn in progress. Its [`Event::Result`] still arrives.
    /// Claude Code stops the Subagents and background shell commands along
    /// with it, except where the Session asked to stop them one by one
    /// ([`SessionCapabilities::interrupt_spares_background`]). The Harness
    /// may still start a run by itself for work it already holds;
    /// [`StopHold`](crate::StopHold) stops those.
    fn interrupt(&mut self) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Stops one piece of work Claude Code runs beside the conversation,
    /// such as a Subagent, by the id from its
    /// [`BackgroundStarted`](crate::BackgroundStarted). Its
    /// [`BackgroundEnded`](crate::BackgroundEnded) still arrives, with
    /// [`BackgroundOutcome::Stopped`](crate::BackgroundOutcome::Stopped).
    fn stop_background(
        &mut self,
        id: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Stops the task with `id` if its Harness `run` is still current.
    /// Reports whether the Stop was handled or the run had already gone.
    /// Harnesses with unique task IDs or no run tracking use the task ID alone.
    fn stop_background_run(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> impl Future<Output = Result<BackgroundStop, SessionError>> + Send {
        let _ = run;
        let stop = self.stop_background(id);
        async move { stop.await.map(|()| BackgroundStop::Sent) }
    }

    /// Returns the retained output tail and its size for the task with `id`.
    fn background_output(
        &mut self,
        id: &str,
    ) -> impl Future<Output = Result<BackgroundOutput, SessionError>> + Send {
        let pending = self.request_background_output(id);
        async move { pending?.await }
    }

    /// Requests a tail for `id`, returning a reply future independent of this Session.
    ///
    /// # Errors
    ///
    /// Returns a refusal if output is unsupported.
    fn request_background_output(
        &mut self,
        id: &str,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        let _ = id;
        Err(SessionError::Refused(
            "background output is unsupported".to_owned(),
        ))
    }

    /// Requests a detached output reply for task `id` and its reported Harness `run`.
    /// The default uses the task ID alone for Harnesses without reusable IDs.
    ///
    /// # Errors
    ///
    /// Returns a refusal if unsupported or a run-gone error if the run was replaced.
    fn request_background_output_run(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        let _ = run;
        self.request_background_output(id)
    }

    /// Applies the user's native goal `change`, returning success once accepted.
    /// The default refuses the request.
    fn change_goal(
        &mut self,
        change: GoalChange,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let _ = change;
        std::future::ready(Err(SessionError::Refused(
            "native goal changes are unsupported".to_owned(),
        )))
    }

    /// Returns the activity operations supported by this running session.
    fn capabilities(&self) -> SessionCapabilities {
        SessionCapabilities::default()
    }

    /// Switches the permission mode for the rest of the session.
    fn set_permission_mode(
        &mut self,
        mode: PermissionMode,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Switches the model from the next turn on. `None` goes back to
    /// Claude Code's default.
    ///
    /// The model is a value from [`SessionOptions::models`] or any other
    /// name `--model` takes; one that is empty, too long, or holds
    /// whitespace or control characters fails with
    /// [`SessionError::InvalidModel`] before anything is sent.
    fn set_model(
        &mut self,
        model: Option<&str>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Switches the thinking level, Claude Code's effort, from the next
    /// request to the model on, so a turn under way may finish on it.
    ///
    /// There is no way back to Claude Code's default: the user's settings
    /// can pick it, and Claude Code 2.1.292 only clears the session's own
    /// level to `medium`. A session that should run on the default starts
    /// again without `--effort`. Claude Code accepts a level the model
    /// doesn't offer without a word, so pick one from
    /// [`SessionOptions::models`].
    fn set_thinking_level(
        &mut self,
        level: ThinkingLevel,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// The models and slash commands the session offers, as Claude Code
    /// last reported them: its handshake, then what each turn adds.
    fn options(&self) -> &SessionOptions;

    /// Asks Claude Code to title the session after `description`, the
    /// user's first message, the way it titles its own sessions. Returns at
    /// once with the wait for the title. The wait doesn't hold the session,
    /// so events keep arriving while Claude Code works on it, and dropping
    /// it forgets the request.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] when the process has already gone.
    fn request_title(&mut self, description: &str) -> Result<PendingTitle, SessionError>;

    /// Asks Claude Code which MCP servers the session loaded, how each is
    /// reached, whether it connected and which tools it offers. Returns at
    /// once with the wait for the answer, which doesn't hold the session,
    /// like [`Session::request_title`].
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] when the process has already gone.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError>;

    /// Answers an [`Event::PermissionRequest`].
    fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> impl Future<Output = Result<(), SessionError>> + Send;

    /// Whether the process has already exited.
    fn has_exited(&mut self) -> bool;

    /// Ends the session: lets the process exit by itself if it does so
    /// quickly, and kills it otherwise.
    fn stop(self) -> impl Future<Output = Result<Exit, SessionError>> + Send;

    /// Ends the session now, whatever it is doing: asks the process and
    /// everything it started to terminate, and kills them if the process
    /// hasn't exited within a short grace. For a `claude` that won't end
    /// its turn.
    fn terminate(self) -> impl Future<Output = Result<Exit, SessionError>> + Send;
}

/// Outcome of a run-aware Stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundStop {
    /// The Harness handled the Stop. Lifecycle events settle the row.
    /// The task-ID fallback also uses this outcome for a successful no-op.
    Sent,
    /// The expected run no longer owns the task, so no Stop was sent.
    RunGone,
}

/// The pending plain-text tail for one background task.
pub type PendingBackgroundOutput =
    Pin<Box<dyn Future<Output = Result<BackgroundOutput, SessionError>> + Send>>;

/// The title Claude Code is making for a session: the title, or `None`
/// when it made none, as for a slash command.
pub type PendingTitle = Pin<Box<dyn Future<Output = Result<Option<String>, SessionError>> + Send>>;

/// The MCP servers Claude Code is reporting for a session, in its order.
pub type PendingMcpStatus =
    Pin<Box<dyn Future<Output = Result<Vec<McpServerStatus>, SessionError>> + Send>>;

/// How a session's process ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exit {
    /// Its exit code, or `None` if a signal ended it.
    pub code: Option<i32>,
    /// The end of what it wrote to stderr.
    pub stderr: String,
}
