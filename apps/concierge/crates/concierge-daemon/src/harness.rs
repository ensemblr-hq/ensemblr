//! The Harness a Task's turns run on, behind one type (ADR 0087).
//!
//! [`Backend`] and [`Session`] return `impl Future`, so they can't be used
//! as `dyn`. The Task actor holds a [`HarnessSession`] instead, an enum over
//! Claude Code's, Codex's and Pi's sessions that implements [`Session`] by
//! handing every call to the one it holds. All send the same
//! [`Event`](ensemblr_harness::Event)s, so nothing else in the actor knows
//! which runs.
//!
//! [`Shared`] says which Harnesses this Machine has, starts sessions on
//! each through a [`HarnessBackend`], and keeps what each one's models are
//! apart.

use std::ffi::OsString;
use std::path::Path;

use concierge_core::{Harness, SessionId, ThinkingLevel};
use ensemblr_claude::{CliBackend, CliSession};
use ensemblr_codex::{CodexBackend, CodexSession, thread_not_found};
use ensemblr_harness::{
    Backend, Event, Exit, PendingMcpStatus, PendingTitle, PermissionDecision, PermissionMode,
    PermissionRequestId, Session, SessionCapabilities, SessionError, SessionOptions, SessionStart,
    SpawnSettings, StartError,
};
use ensemblr_pi::{PiBackend, PiSession, session_not_found};

use crate::describe::describe;
use crate::options::Offered;
use crate::registry::Shared;

impl Shared {
    /// What the latest session on `harness` offered.
    pub(crate) const fn offered_by(&self, harness: Harness) -> &Offered {
        match harness {
            Harness::ClaudeCode => &self.offered,
            Harness::Codex => &self.codex_offered,
            Harness::Pi => &self.pi_offered,
        }
    }

    /// What starts sessions on `harness`, or `None` when this Machine
    /// doesn't have it.
    pub(crate) fn harness_backend(&self, harness: Harness) -> Option<HarnessBackend> {
        match harness {
            Harness::ClaudeCode => self.backend.clone().map(HarnessBackend::ClaudeCode),
            Harness::Codex => self.codex.clone().map(HarnessBackend::Codex),
            Harness::Pi => self.pi.clone().map(HarnessBackend::Pi),
        }
    }

    /// Whether this Machine has an install of `harness` to run a Task's
    /// turns on (ADR 0087).
    pub(crate) fn has_harness(&self, harness: Harness) -> bool {
        match harness {
            Harness::ClaudeCode => self.backend.is_some(),
            Harness::Codex => self.codex.is_some(),
            Harness::Pi => self.pi.is_some(),
        }
    }

    /// Whether a Task on `harness` is read-only here for want of it. Claude
    /// Code is never: a Machine without `claude` takes the message and the
    /// Task fails with the setup flow's answer (ADR 0050).
    pub(crate) fn lacks_harness(&self, harness: Harness) -> bool {
        harness != Harness::ClaudeCode && !self.has_harness(harness)
    }

    /// The `PATH` the user's login shell gave the Harness the daemon found
    /// (ADR 0013, ADR 0200): what the daemon was started with, else Claude
    /// Code's. `None` when it has none.
    pub(crate) fn login_path(&self) -> Option<&OsString> {
        self.login_path.as_ref().or_else(|| {
            self.backend
                .as_ref()
                .and_then(|backend| backend.cli().path())
        })
    }

    /// The program of each Harness installed on this Machine.
    pub(crate) fn harness_programs(&self) -> Vec<&Path> {
        let claude = self.backend.as_ref().map(|backend| backend.cli().program());
        let codex = self.codex.as_ref().map(|backend| backend.codex().program());
        let pi = self.pi.as_ref().map(|backend| backend.pi().program());
        [claude, codex, pi].into_iter().flatten().collect()
    }

    /// The Harnesses installed on this Machine, Claude Code first.
    pub(crate) fn installed_harnesses(&self) -> Vec<Harness> {
        Harness::ALL
            .into_iter()
            .filter(|harness| self.has_harness(*harness))
            .collect()
    }
}

/// What starts a Task's sessions on one Harness.
#[derive(Debug, Clone)]
pub(crate) enum HarnessBackend {
    /// The user's `claude`.
    ClaudeCode(CliBackend),
    /// The user's `codex app-server`.
    Codex(CodexBackend),
    /// The user's `pi --mode rpc`.
    Pi(PiBackend),
}

impl HarnessBackend {
    /// Starts a session as `start`, and as `fallback` if that exits
    /// straight away: a session the daemon thought was new can already
    /// exist, and one it thought existed can be gone, for example when the
    /// program died before it wrote anything down. Codex and Pi never fall
    /// back from a resume: their thread or session file is the Task's
    /// conversation, and a second one would leave the Task on one no other
    /// Machine has.
    ///
    /// # Errors
    ///
    /// Why it couldn't start, as the Task's failure says it.
    pub(crate) async fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
        fallback: SessionStart,
    ) -> Result<HarnessSession, String> {
        let started = match self {
            Self::ClaudeCode(backend) => start_either(backend, settings, start, fallback)
                .await
                .map(HarnessSession::ClaudeCode),
            Self::Codex(backend) if matches!(start, SessionStart::Resume(_)) => {
                resume_only(backend, settings, start, Harness::Codex, thread_not_found)
                    .await
                    .map(HarnessSession::Codex)
            }
            Self::Codex(backend) => start_either(backend, settings, start, fallback)
                .await
                .map(HarnessSession::Codex),
            Self::Pi(backend) if matches!(start, SessionStart::Resume(_)) => {
                resume_only(backend, settings, start, Harness::Pi, session_not_found)
                    .await
                    .map(HarnessSession::Pi)
            }
            Self::Pi(backend) => start_either(backend, settings, start, fallback)
                .await
                .map(HarnessSession::Pi),
        };
        started.map_err(|failed| match failed {
            Failed::NotLoggedIn => self.not_signed_in(),
            Failed::Other(message) => message,
        })
    }

    /// What a Task says when the user isn't signed in to the Harness.
    /// [`StartError::NotLoggedIn`]'s own text names Claude Code.
    fn not_signed_in(&self) -> String {
        match self {
            Self::ClaudeCode(_) => describe(&StartError::NotLoggedIn),
            Self::Codex(_) => {
                "Codex isn't signed in. Run `codex login`, then send your message again.".to_owned()
            }
            Self::Pi(_) => "Pi has no model set up besides Anthropic's. Add a provider in Pi, \
                            for example an API key such as `MISTRAL_API_KEY` or `/login` in \
                            `pi`, then send your message again."
                .to_owned(),
        }
    }
}

/// Why a start failed: not signed in, which each Harness words its own
/// way, or anything else, already described.
enum Failed {
    NotLoggedIn,
    Other(String),
}

async fn start_either<B: Backend>(
    backend: &B,
    settings: &SpawnSettings,
    start: SessionStart,
    fallback: SessionStart,
) -> Result<B::Session, Failed> {
    match backend.start(settings, start).await {
        Ok(session) => Ok(session),
        Err(error @ StartError::Exited { .. }) => {
            let first = describe(&error);
            tracing::info!(error = %first, ?fallback, "the harness exited while starting; trying the other way");
            backend.start(settings, fallback).await.map_err(|error| {
                Failed::Other(format!(
                    "{first}. Starting it the other way failed too: {}",
                    describe(&error)
                ))
            })
        }
        Err(StartError::NotLoggedIn) => Err(Failed::NotLoggedIn),
        Err(error) => Err(Failed::Other(describe(&error))),
    }
}

/// Resumes the session `start` names on `harness` and nothing else: a
/// failure fails the start, so a conversation that is missing or wasn't
/// restored here, as `not_found` tells, never moves the Task to a new one.
async fn resume_only<B: Backend>(
    backend: &B,
    settings: &SpawnSettings,
    start: SessionStart,
    harness: Harness,
    not_found: fn(&StartError) -> bool,
) -> Result<B::Session, Failed> {
    match backend.start(settings, start).await {
        Ok(session) => Ok(session),
        Err(StartError::NotLoggedIn) => Err(Failed::NotLoggedIn),
        Err(error) if not_found(&error) => Err(Failed::Other(format!(
            "{harness} couldn't find this Task's conversation on this computer. It may not have \
             synced here yet; send again in a moment."
        ))),
        Err(error) => Err(Failed::Other(format!(
            "{harness} couldn't resume this Task's conversation: {}",
            describe(&error)
        ))),
    }
}

/// A running session on any Harness.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "the actor keeps a session boxed, so its size doesn't matter"
)]
pub(crate) enum HarnessSession {
    /// A `claude`.
    ClaudeCode(CliSession),
    /// A `codex app-server`.
    Codex(CodexSession),
    /// A `pi --mode rpc`.
    Pi(PiSession),
}

impl From<CliSession> for HarnessSession {
    fn from(session: CliSession) -> Self {
        Self::ClaudeCode(session)
    }
}

/// Runs `$body` on whichever session `$session` holds, as `$inner`.
macro_rules! either {
    ($session:expr, $inner:ident => $body:expr) => {
        match $session {
            HarnessSession::ClaudeCode($inner) => $body,
            HarnessSession::Codex($inner) => $body,
            HarnessSession::Pi($inner) => $body,
        }
    };
}

impl Session for HarnessSession {
    fn session_id(&self) -> SessionId {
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

    /// What the running Harness supports, as its driver reports it: the
    /// trait's default would hide that an interrupt spares Subagents.
    fn capabilities(&self) -> SessionCapabilities {
        either!(self, session => session.capabilities())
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
