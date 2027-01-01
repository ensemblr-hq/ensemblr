//! Starts the Harness a Task runs on and returns its running Session (ADR 0269).

use std::ffi::OsString;
use std::path::Path;

use concierge_core::{Harness, TurnFailure};
use ensemblr_claude::{CliBackend, resume_refused};
use ensemblr_codex::{Codex, CodexBackend, OLDEST_SUPPORTED, thread_not_found};
use ensemblr_harness::{Backend, Session, SessionStart, SpawnSettings, StartError};
use ensemblr_muse::{Muse, MuseBackend};
use ensemblr_pi::{PiBackend, session_not_found};

use crate::options::Offered;
use crate::registry::Shared;
use crate::task::failed::Failed;
use ensemblr_base::describe;

impl Shared {
    /// What the latest session on `harness` offered.
    pub(crate) fn offered_by(&self, harness: Harness) -> &Offered {
        match harness {
            Harness::ClaudeCode => &self.offered,
            Harness::Codex => &self.codex_offered,
            Harness::Pi => &self.pi_offered,
            Harness::Muse => &self.muse_offered,
        }
    }

    /// What starts sessions on `harness`, or `None` when this Machine
    /// doesn't have it.
    pub(crate) fn harness_backend(&self, harness: Harness) -> Option<HarnessBackend> {
        match harness {
            Harness::ClaudeCode => self.backend.clone().map(HarnessBackend::ClaudeCode),
            Harness::Codex => self.codex.clone().map(HarnessBackend::Codex),
            Harness::Pi => self.pi.clone().map(HarnessBackend::Pi),
            Harness::Muse => self.muse.clone().map(HarnessBackend::Muse),
        }
    }

    /// Whether this Machine has an install of `harness` to run a Task's
    /// turns on (ADR 0087).
    pub(crate) fn has_harness(&self, harness: Harness) -> bool {
        match harness {
            Harness::ClaudeCode => self.backend.is_some(),
            Harness::Codex => self.codex.is_some(),
            Harness::Pi => self.pi.is_some(),
            Harness::Muse => self.muse.is_some(),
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

    /// The program of `harness`, or `None` if it isn't installed on this
    /// Machine.
    pub(crate) fn harness_program(&self, harness: Harness) -> Option<&Path> {
        match harness {
            Harness::ClaudeCode => self.backend.as_ref().map(|backend| backend.cli().program()),
            Harness::Codex => self.codex.as_ref().map(|backend| backend.codex().program()),
            Harness::Pi => self.pi.as_ref().map(|backend| backend.pi().program()),
            Harness::Muse => self.muse.as_ref().map(|backend| backend.muse().program()),
        }
    }

    /// The program of each Harness installed on this Machine.
    pub(crate) fn harness_programs(&self) -> Vec<&Path> {
        Harness::ALL
            .into_iter()
            .filter_map(|harness| self.harness_program(harness))
            .collect()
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
    /// The user's `muse serve`.
    Muse(MuseBackend),
}

impl HarnessBackend {
    /// Starts a session as `start`, and as `fallback` if that exits
    /// straight away: a session the daemon thought was new can already
    /// exist, and one it thought existed can be gone, for example when the
    /// program died before it wrote anything down. Codex, Pi and Muse Code
    /// never fall back from a resume: their thread or session file is the Task's
    /// conversation, and a second one would leave the Task on one no other
    /// Machine has.
    ///
    /// # Errors
    ///
    /// Why it couldn't start, as the Task's history keeps it.
    pub(crate) async fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
        fallback: SessionStart,
    ) -> Result<Box<dyn Session>, Failed> {
        if let Self::Codex(backend) = self {
            require_supported(backend.codex()).await?;
        }
        if let Self::Muse(backend) = self {
            require_supported_muse(backend.muse()).await?;
        }
        let started = match self {
            Self::ClaudeCode(backend) => start_either(backend, settings, start, fallback).await,
            Self::Codex(backend) if matches!(start, SessionStart::Resume(_)) => {
                resume_only(backend, settings, start, Harness::Codex, thread_not_found).await
            }
            Self::Codex(backend) => start_either(backend, settings, start, fallback).await,
            Self::Pi(backend) if matches!(start, SessionStart::Resume(_)) => {
                resume_only(backend, settings, start, Harness::Pi, session_not_found).await
            }
            Self::Pi(backend) => start_either(backend, settings, start, fallback).await,
            Self::Muse(backend) if matches!(start, SessionStart::Resume(_)) => {
                resume_only(
                    backend,
                    settings,
                    start,
                    Harness::Muse,
                    ensemblr_muse::session_not_found,
                )
                .await
            }
            Self::Muse(backend) => start_either(backend, settings, start, fallback).await,
        };
        started.map_err(|refused| match refused {
            Refused::NotLoggedIn => Failed::said(TurnFailure::NotSignedIn, self.not_signed_in()),
            Refused::Said(message) => Failed::said(TurnFailure::Other, message),
            Refused::Worded(message) => message.into(),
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
            Self::Muse(_) => "Muse Code isn't signed in. Sign in under Settings, Diagnostics, \
                              or run `muse login`, then send your message again."
                .to_owned(),
        }
    }
}

/// Refuses a `codex` older than the first release that reports the tool
/// approval hook, before a thread is started or resumed, so the user is told
/// what to do even when that release fails earlier (ADR 0299).
///
/// # Errors
///
/// Why `codex` can't be used, as the Task's failure says it.
async fn require_supported(codex: &Codex) -> Result<(), String> {
    match codex.version().await {
        Ok(version) if version >= OLDEST_SUPPORTED => Ok(()),
        Ok(version) => Err(format!(
            "Codex {version} can’t verify the tool approval hook. Update Codex to \
             {OLDEST_SUPPORTED} or later and send your message again."
        )),
        Err(error) => Err(format!(
            "Couldn't check the Codex version: {}. Codex {OLDEST_SUPPORTED} or later is required.",
            describe(&error)
        )),
    }
}

/// Refuses a `muse` older than the first release both of the gate's hooks
/// work on, before a Session starts.
///
/// # Errors
///
/// Why `muse` can't be used, as the Task's failure says it.
async fn require_supported_muse(muse: &Muse) -> Result<(), String> {
    match muse.version().await {
        Ok(version) if version >= ensemblr_muse::OLDEST_SUPPORTED => Ok(()),
        Ok(version) => Err(format!(
            "Muse Code {version} can’t verify the tool approval hook. Update Muse Code to \
             {oldest} or later and send your message again.",
            oldest = ensemblr_muse::OLDEST_SUPPORTED
        )),
        Err(error) => Err(format!(
            "Couldn't check the Muse Code version: {}. Muse Code {oldest} or later is required.",
            describe(&error),
            oldest = ensemblr_muse::OLDEST_SUPPORTED
        )),
    }
}

/// Why a start failed.
enum Refused {
    /// Nobody is signed in, which each Harness words its own way.
    NotLoggedIn,
    /// Anything else, as the Harness said it.
    Said(String),
    /// Anything else, as Concierge says it.
    Worded(String),
}

/// Starts `start` on `backend` with `settings`, retrying `fallback` on an immediate exit,
/// unless the exit is Claude Code refusing to resume another account's session: its reason
/// is then the failure, and the conversation isn't started over. When the retry meets that
/// refusal, it is the whole failure too.
/// Returns the running Session or the described start failure.
async fn start_either<B: Backend>(
    backend: &B,
    settings: &SpawnSettings,
    start: SessionStart,
    fallback: SessionStart,
) -> Result<Box<dyn Session>, Refused> {
    match backend.start(settings, start).await {
        Ok(session) => Ok(Box::new(session)),
        Err(error @ StartError::Exited { .. }) if !resume_refused(&error) => {
            let first = describe(&error);
            tracing::info!(error = %first, ?fallback, "the harness exited while starting; trying the other way");
            backend
                .start(settings, fallback)
                .await
                .map(|session| Box::new(session) as Box<dyn Session>)
                .map_err(|error| match error {
                    StartError::NotLoggedIn => Refused::NotLoggedIn,
                    error if resume_refused(&error) => Refused::Said(describe(&error)),
                    error => Refused::Said(format!(
                        "{first}. Starting it the other way failed too: {}",
                        describe(&error)
                    )),
                })
        }
        Err(StartError::NotLoggedIn) => Err(Refused::NotLoggedIn),
        Err(error) => Err(Refused::Said(describe(&error))),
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
) -> Result<Box<dyn Session>, Refused> {
    match backend.start(settings, start).await {
        Ok(session) => Ok(Box::new(session)),
        Err(StartError::NotLoggedIn) => Err(Refused::NotLoggedIn),
        Err(error) if not_found(&error) => Err(Refused::Worded(format!(
            "{harness} couldn't find this Task's conversation on this computer. It may not have \
             synced here yet; send again in a moment."
        ))),
        Err(error) => Err(Refused::Said(format!(
            "{harness} couldn't resume this Task's conversation: {}",
            describe(&error)
        ))),
    }
}
