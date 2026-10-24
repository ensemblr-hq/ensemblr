//! Sessions: one Harness per running Session, its events turned into
//! timeline entries and live blocks, the entries batched into the store,
//! and both published to the Session's subscribers (phase 5 seeds it,
//! phase 6 grows it for Claude Code, Codex and Pi).
//!
//! The daemon picks the Harness from the model id (`fake/<script>`,
//! `ensemblr_core::session::resolve`, ADR 0110). The fake goes through the
//! same path as every other Harness: nothing outside the Harness enum
//! knows it is fake.

use std::sync::Arc;

use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_fake_harness::FakeBackend;
use ensemblr_protocol::{Failure, Request, Response};

use crate::config::Config;
use crate::outbox::Subscriber;
use crate::shared::Shared;

/// The Sessions this daemon runs.
#[derive(Debug)]
pub(crate) struct Sessions {
    #[expect(dead_code, reason = "step 0: part B starts sessions on it")]
    fake: Option<FakeBackend>,
}

impl Sessions {
    /// None running; the fake offered if `config` turns it on.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            fake: config.fake.clone().map(FakeBackend::new),
        }
    }
}

/// Answers `StartSession`, `SendMessage`, `InterruptSession` and
/// `Metrics`; `ops::handle` sends them here.
pub(crate) async fn handle(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::StartSession {
            workspace,
            model,
            prompt,
        } => start(shared, workspace, &model, prompt).await,
        Request::SendMessage { session, text } => send(shared, session, text).await,
        Request::InterruptSession { session } => interrupt(shared, session).await,
        Request::Metrics => Ok(Response::Metrics {
            metrics: shared.metrics.snapshot(),
        }),
        _ => Err(Failure::Unsupported),
    }
}

/// Opens a Session in `workspace` on the Harness `model` names, records
/// it, and sends it `prompt` → `SessionStarted`.
#[expect(clippy::unused_async, reason = "step 0: part B starts sessions")]
async fn start(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _model: &str,
    prompt: String,
) -> Result<Response, Failure> {
    drop(prompt);
    Err(Failure::Unsupported)
}

/// Sends `session` a message → `Done`.
#[expect(clippy::unused_async, reason = "step 0: part B sends")]
async fn send(
    _shared: &Arc<Shared>,
    _session: SessionId,
    text: String,
) -> Result<Response, Failure> {
    drop(text);
    Err(Failure::Unsupported)
}

/// Stops the turn `session` runs → `Done`.
#[expect(clippy::unused_async, reason = "step 0: part B interrupts")]
async fn interrupt(_shared: &Arc<Shared>, _session: SessionId) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// Opens a Session subscription → `SessionSubscribed`.
pub(crate) fn subscribe(
    _shared: &Arc<Shared>,
    _session: SessionId,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    drop(subscriber);
    Err(Failure::Unsupported)
}
