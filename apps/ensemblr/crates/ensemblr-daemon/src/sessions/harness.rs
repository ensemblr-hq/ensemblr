//! The Harnesses a Session runs on, behind one type (ADR 0087), as
//! Concierge's `harness.rs`.
//!
//! [`Backend`] and [`Session`] return `impl Future`, so they can't be used
//! as `dyn`. The daemon holds a [`HarnessBackend`] and a [`HarnessSession`]
//! instead, enums over each Harness's that hand every call to the one they
//! hold. Every Harness sends the same [`Event`]s, so nothing outside this
//! file knows which runs. Phase 5 has the fake only; phase 6 adds Claude
//! Code, Codex and Pi as variants here.

use ensemblr_base::ThinkingLevel;
use ensemblr_core::HarnessId;
use ensemblr_fake_harness::{FakeBackend, FakeSession};
use ensemblr_harness::{
    Backend, Event, Exit, PendingMcpStatus, PendingTitle, PermissionDecision, PermissionMode,
    PermissionRequestId, Session, SessionError, SessionOptions, SessionStart, SpawnSettings,
    StartError,
};

/// Starts sessions on one Harness.
#[derive(Debug, Clone)]
pub(crate) enum HarnessBackend {
    /// The fake, under `ENSEMBLR_NEXT_FAKE_HARNESS=1` only.
    Fake(FakeBackend),
}

impl HarnessBackend {
    /// Which Harness it starts.
    pub(crate) const fn harness(&self) -> HarnessId {
        match self {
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
        match self {
            Self::Fake(backend) => backend
                .start(settings, start)
                .await
                .map(HarnessSession::Fake),
        }
    }
}

/// A running session on any Harness.
#[derive(Debug)]
pub(crate) enum HarnessSession {
    /// A fake session.
    Fake(FakeSession),
}

/// Runs `$body` on whichever session `$session` holds, as `$inner`.
macro_rules! either {
    ($session:expr, $inner:ident => $body:expr) => {
        match $session {
            HarnessSession::Fake($inner) => $body,
        }
    };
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

    async fn interrupt(&mut self) -> Result<(), SessionError> {
        either!(self, session => session.interrupt().await)
    }

    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        either!(self, session => session.stop_background(id).await)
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
