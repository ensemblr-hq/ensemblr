//! Starts each Harness and gives its running Session to the actor as one object (ADR 0269).

use std::future::Future;

use ensemblr_claude::CliBackend;
use ensemblr_codex::CodexBackend;
use ensemblr_core::HarnessId;
use ensemblr_fake_harness::FakeBackend;
use ensemblr_harness::{Backend, BranchPoint, Session, SessionStart, SpawnSettings, StartError};
use ensemblr_muse::MuseBackend;
use ensemblr_pi::PiBackend;

/// Starts sessions on one Harness.
#[derive(Debug, Clone)]
pub(crate) enum HarnessBackend {
    /// The user's `claude`.
    ClaudeCode(CliBackend),
    /// The user's `codex app-server`.
    Codex(CodexBackend),
    /// The user's `pi --mode rpc`.
    Pi(PiBackend),
    /// The user's `muse serve`.
    Muse(MuseBackend),
    /// The fake, under `ENSEMBLR_FAKE_HARNESS=1` only.
    Fake(FakeBackend),
}

impl HarnessBackend {
    /// Which Harness it starts.
    pub(crate) const fn harness(&self) -> HarnessId {
        match self {
            Self::ClaudeCode(_) => HarnessId::ClaudeCode,
            Self::Codex(_) => HarnessId::Codex,
            Self::Pi(_) => HarnessId::Pi,
            Self::Muse(_) => HarnessId::Muse,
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
    ) -> Result<Box<dyn Session>, StartError> {
        match self {
            Self::ClaudeCode(backend) => boxed(backend.start(settings, start)).await,
            Self::Codex(backend) => boxed(backend.start(settings, start)).await,
            Self::Pi(backend) => boxed(backend.start(settings, start)).await,
            Self::Muse(backend) => boxed(backend.start(settings, start)).await,
            Self::Fake(backend) => boxed(backend.start(settings, start)).await,
        }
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
    ) -> Result<Box<dyn Session>, StartError> {
        match self {
            Self::ClaudeCode(backend) => boxed(backend.branch(settings, from, at, new)).await,
            Self::Codex(backend) => boxed(backend.branch(settings, from, at, new)).await,
            Self::Pi(backend) => boxed(backend.branch(settings, from, at, new)).await,
            Self::Muse(backend) => boxed(backend.branch(settings, from, at, new)).await,
            Self::Fake(backend) => boxed(backend.branch(settings, from, at, new)).await,
        }
    }

    /// Whether it can branch a session, so the app offers Branch: Claude
    /// Code forks with `--fork-session`, Codex with `thread/fork`, Muse Code
    /// with `session/fork`; Pi can't yet (phase 6 Q6).
    pub(crate) fn can_branch(&self) -> bool {
        match self {
            Self::ClaudeCode(_) | Self::Codex(_) | Self::Muse(_) => true,
            Self::Pi(_) => false,
            Self::Fake(backend) => backend.config().branches,
        }
    }

    /// Whether it picks its sessions' ids itself (Codex, and Muse Code for a
    /// branch or a version 4 id): the daemon
    /// records the id `Session::session_id` reports before the first
    /// message (Concierge ADR 0087).
    pub(crate) fn picks_id(&self) -> bool {
        match self {
            Self::Codex(_) | Self::Muse(_) => true,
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
            Self::Muse(_) => ensemblr_muse::session_not_found(error),
            Self::Fake(_) => ensemblr_fake_harness::session_not_found(error),
        }
    }
}

/// Boxes the `start` future and its resulting Session, or returns the driver's start failure.
fn boxed<S: Session + 'static>(
    start: impl Future<Output = Result<S, StartError>>,
) -> impl Future<Output = Result<Box<dyn Session>, StartError>> {
    let start = Box::pin(start);
    async move { Ok(Box::new(start.await?) as Box<dyn Session>) }
}
