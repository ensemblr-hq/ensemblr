//! The Harnesses a Session runs on, behind one type (ADR 0087), as
//! Concierge's `harness.rs`.
//!
//! [`Backend`] and [`Session`] return `impl Future`, so they can't be used
//! as `dyn`. The daemon holds a [`HarnessBackend`] and a [`HarnessSession`]
//! instead, enums over each Harness's that hand every call to the one they
//! hold. Every Harness sends the same [`Event`]s, so nothing outside this
//! file knows which runs. Claude Code, Codex and Pi run the user's own
//! programs, which `harnesses` finds and probes; the fake plays scripts.

use ensemblr_base::ThinkingLevel;
use ensemblr_claude::{CliBackend, CliSession};
use ensemblr_codex::{CodexBackend, CodexSession};
use ensemblr_core::HarnessId;
use ensemblr_fake_harness::{FakeBackend, FakeSession};
use ensemblr_harness::{
    Backend, BackgroundStop, BranchPoint, Event, Exit, GoalChange, PendingBackgroundOutput,
    PendingMcpStatus, PendingTitle, PermissionDecision, PermissionMode, PermissionRequestId,
    Session, SessionCapabilities, SessionError, SessionOptions, SessionStart, SpawnSettings,
    StartError,
};
use ensemblr_pi::{PiBackend, PiSession};

/// Starts sessions on one Harness.
#[derive(Debug, Clone)]
pub(crate) enum HarnessBackend {
    /// The user's `claude`.
    ClaudeCode(CliBackend),
    /// The user's `codex app-server`.
    Codex(CodexBackend),
    /// The user's `pi --mode rpc`.
    Pi(PiBackend),
    /// The fake, under `ENSEMBLR_NEXT_FAKE_HARNESS=1` only.
    Fake(FakeBackend),
}

/// Runs `$body` on whichever backend `$backend` holds, as `$inner`, and
/// wraps the session it starts. Each start is boxed: the drivers' are
/// large futures, which the requests that start a Session would carry.
macro_rules! starting {
    ($backend:expr, $inner:ident => $body:expr) => {
        match $backend {
            HarnessBackend::ClaudeCode($inner) => Box::pin($body)
                .await
                .map(|session| HarnessSession::ClaudeCode(Box::new(session))),
            HarnessBackend::Codex($inner) => Box::pin($body)
                .await
                .map(|session| HarnessSession::Codex(Box::new(session))),
            HarnessBackend::Pi($inner) => Box::pin($body)
                .await
                .map(|session| HarnessSession::Pi(Box::new(session))),
            HarnessBackend::Fake($inner) => $body
                .await
                .map(|session| HarnessSession::Fake(Box::new(session))),
        }
    };
}

impl HarnessBackend {
    /// Which Harness it starts.
    pub(crate) const fn harness(&self) -> HarnessId {
        match self {
            Self::ClaudeCode(_) => HarnessId::ClaudeCode,
            Self::Codex(_) => HarnessId::Codex,
            Self::Pi(_) => HarnessId::Pi,
            Self::Fake(_) => HarnessId::Fake,
        }
    }

    /// Starts a session as `start` says.
    ///
    /// # Errors
    ///
    /// Why the Harness didn't start.
    pub(crate) async fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> Result<HarnessSession, StartError> {
        starting!(self, backend => backend.start(settings, start))
    }

    /// Starts `new`, a branch of `from` that keeps everything up to and
    /// including `at` (`Backend::branch`).
    ///
    /// # Errors
    ///
    /// Why it didn't start; `StartError::BranchUnsupported` from a Harness
    /// that can't branch.
    pub(crate) async fn branch(
        &self,
        settings: &SpawnSettings,
        from: ensemblr_base::SessionId,
        at: BranchPoint,
        new: ensemblr_base::SessionId,
    ) -> Result<HarnessSession, StartError> {
        starting!(self, backend => backend.branch(settings, from, at, new))
    }

    /// Whether it can branch a session, so the app offers Branch: Claude
    /// Code forks with `--fork-session`, Codex with `thread/fork`; Pi
    /// can't yet (phase 6 Q6).
    pub(crate) fn can_branch(&self) -> bool {
        match self {
            Self::ClaudeCode(_) | Self::Codex(_) => true,
            Self::Pi(_) => false,
            Self::Fake(backend) => backend.config().branches,
        }
    }

    /// Whether it picks its sessions' ids itself (Codex): the daemon
    /// records the id `Session::session_id` reports before the first
    /// message (Concierge ADR 0087).
    pub(crate) fn picks_id(&self) -> bool {
        match self {
            Self::Codex(_) => true,
            Self::ClaudeCode(_) | Self::Pi(_) => false,
            Self::Fake(backend) => backend.config().picks_id,
        }
    }

    /// Whether `error`, from starting a resumed session, is the Harness
    /// saying it has no such conversation (spec 5's `resume_failed`
    /// `not_found`).
    pub(crate) fn not_found(&self, error: &StartError) -> bool {
        match self {
            Self::ClaudeCode(_) => ensemblr_claude::session_not_found(error),
            Self::Codex(_) => ensemblr_codex::thread_not_found(error),
            Self::Pi(_) => ensemblr_pi::session_not_found(error),
            Self::Fake(_) => ensemblr_fake_harness::session_not_found(error),
        }
    }
}

/// A running session on any Harness. Driver state is boxed so its size
/// does not inflate the actor's command futures.
#[derive(Debug)]
pub(crate) enum HarnessSession {
    /// A Claude Code session.
    ClaudeCode(Box<CliSession>),
    /// A Codex thread.
    Codex(Box<CodexSession>),
    /// A Pi session.
    Pi(Box<PiSession>),
    /// A fake session.
    Fake(Box<FakeSession>),
}

/// Runs `$body` on whichever session `$session` holds, as `$inner`.
macro_rules! either {
    ($session:expr, $inner:ident => $body:expr) => {
        match $session {
            HarnessSession::ClaudeCode($inner) => $body,
            HarnessSession::Codex($inner) => $body,
            HarnessSession::Pi($inner) => $body,
            HarnessSession::Fake($inner) => $body,
        }
    };
}

impl HarnessSession {
    /// Whether a denial's message reaches the model
    /// (`Backend::REFUSAL_REACHES_MODEL`): not on Codex, whose declined
    /// call carries no text, so the gate steers the reason in after
    /// (phase 11).
    pub(crate) const fn refusal_reaches_model(&self) -> bool {
        match self {
            Self::ClaudeCode(_) => <CliBackend as Backend>::REFUSAL_REACHES_MODEL,
            Self::Codex(_) => <CodexBackend as Backend>::REFUSAL_REACHES_MODEL,
            Self::Pi(_) => <PiBackend as Backend>::REFUSAL_REACHES_MODEL,
            Self::Fake(_) => <FakeBackend as Backend>::REFUSAL_REACHES_MODEL,
        }
    }
}

impl Session for HarnessSession {
    fn session_id(&self) -> ensemblr_base::SessionId {
        either!(self, session => session.session_id())
    }

    async fn next_event(&mut self) -> Option<Event> {
        either!(self, session => session.next_event().await)
    }

    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        either!(self, session => session.send_user_message(text).await)
    }

    async fn steer(&mut self, text: &str) -> Result<(), SessionError> {
        either!(self, session => session.steer(text).await)
    }

    async fn interrupt(&mut self) -> Result<(), SessionError> {
        either!(self, session => session.interrupt().await)
    }

    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        either!(self, session => session.stop_background(id).await)
    }

    /// Stops task `id` while it still belongs to the expected Harness `run`.
    /// Reports whether it was handled or the run had already gone.
    ///
    /// # Errors
    ///
    /// Returns a refusal or transport failure from the Harness.
    async fn stop_background_run(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> Result<BackgroundStop, SessionError> {
        either!(self, session => session.stop_background_run(id, run).await)
    }

    /// Reads the retained background output for `id` from this Harness.
    fn request_background_output(
        &mut self,
        id: &str,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        either!(self, session => session.request_background_output(id))
    }

    /// Returns a detached output reply for task `id` and Harness `run`.
    ///
    /// # Errors
    ///
    /// Returns a run-gone error on replacement or a request failure.
    fn request_background_output_run(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        either!(self, session => session.request_background_output_run(id, run))
    }

    /// Forwards the native goal mutation `change` to this Harness.
    async fn change_goal(&mut self, change: GoalChange) -> Result<(), SessionError> {
        either!(self, session => session.change_goal(change).await)
    }

    /// Returns the activity operations currently offered by this Harness.
    fn capabilities(&self) -> SessionCapabilities {
        either!(self, session => session.capabilities())
    }

    async fn set_permission_mode(&mut self, mode: PermissionMode) -> Result<(), SessionError> {
        either!(self, session => session.set_permission_mode(mode).await)
    }

    async fn set_model(&mut self, model: Option<&str>) -> Result<(), SessionError> {
        either!(self, session => session.set_model(model).await)
    }

    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        either!(self, session => session.set_thinking_level(level).await)
    }

    fn options(&self) -> &SessionOptions {
        either!(self, session => session.options())
    }

    fn request_title(&mut self, description: &str) -> Result<PendingTitle, SessionError> {
        either!(self, session => session.request_title(description))
    }

    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        either!(self, session => session.request_mcp_status())
    }

    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        either!(self, session => session.answer_permission(request, decision).await)
    }

    fn has_exited(&mut self) -> bool {
        either!(self, session => session.has_exited())
    }

    async fn stop(self) -> Result<Exit, SessionError> {
        either!(self, session => session.stop().await)
    }

    async fn terminate(self) -> Result<Exit, SessionError> {
        either!(self, session => session.terminate().await)
    }
}
