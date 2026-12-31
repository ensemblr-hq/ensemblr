//! [`MuseBackend`]: the [`Backend`] over the user's `muse serve`.

mod activity;
pub(crate) mod launch;
mod mcp;
mod pipes;
mod subagents;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, Event, Exit, GroupLedger, PendingMcpStatus, PendingTitle, PermissionDecision,
    PermissionRequestId, Session, SessionCapabilities, SessionError, SessionOptions, SessionStart,
    SpawnSettings, StartError,
};
use serde_json::Value;

use crate::gate::Gate;
use crate::muse::Muse;

/// The refusal every start answers with until the driver is built.
const NOT_BUILT: &str = "Muse Code support isn't built yet";

/// The [`Backend`] over the user's `muse`: one `muse serve` per session.
#[derive(Debug, Clone)]
pub struct MuseBackend {
    muse: Muse,
    data: PathBuf,
    ledger: Option<Arc<dyn GroupLedger>>,
}

impl MuseBackend {
    /// A backend that runs `muse`. `data` is the private data folder used
    /// when a launch names none.
    #[must_use]
    pub const fn new(muse: Muse, data: PathBuf) -> Self {
        Self {
            muse,
            data,
            ledger: None,
        }
    }

    /// Tells `ledger` about the process group of every `muse` it starts, and
    /// returns the backend.
    #[must_use]
    pub fn with_ledger(mut self, ledger: Arc<dyn GroupLedger>) -> Self {
        self.ledger = Some(ledger);
        self
    }

    /// The `muse` it runs.
    #[must_use]
    pub const fn muse(&self) -> &Muse {
        &self.muse
    }

    /// What a session started with `settings` would offer.
    ///
    /// # Errors
    ///
    /// [`StartError::Handshake`] until this is built.
    pub async fn offered_with(
        &self,
        settings: &SpawnSettings,
    ) -> Result<SessionOptions, StartError> {
        let _ = settings;
        Err(not_built())
    }
}

/// The start error of a driver that isn't built yet.
fn not_built() -> StartError {
    StartError::Handshake(SessionError::Refused(NOT_BUILT.to_owned()))
}

/// Whether `error` is Muse saying it has no session to resume. Never, until
/// resuming is built.
#[must_use]
pub fn session_not_found(error: &StartError) -> bool {
    let _ = error;
    false
}

impl Backend for MuseBackend {
    type Session = MuseSession;

    /// Refuses `settings` and `start` until the driver is built.
    async fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> Result<MuseSession, StartError> {
        let _ = (settings, start);
        Err(not_built())
    }
}

/// One running `muse serve` holding one session.
#[derive(Debug)]
pub struct MuseSession {
    gate: Gate,
    id: SessionId,
    options: SessionOptions,
}

impl MuseSession {
    /// Sends the request `method` with `params` and returns its result,
    /// waiting up to `timeout`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] until requests are built.
    pub(crate) async fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, SessionError> {
        let _ = (method, params, timeout);
        Err(SessionError::Exited)
    }
}

#[async_trait::async_trait]
impl Session for MuseSession {
    /// The session's id.
    fn session_id(&self) -> SessionId {
        self.id
    }

    /// Always `None`: no process is read yet.
    async fn next_event(&mut self) -> Option<Event> {
        None
    }

    /// Refuses `text`: there is no process to take it.
    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        let _ = text;
        Err(SessionError::Exited)
    }

    /// Refuses: there is no turn to interrupt.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        Err(SessionError::Exited)
    }

    /// Refuses to stop `id`: there is no process.
    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        let _ = id;
        Err(SessionError::Exited)
    }

    /// No activity operations yet.
    fn capabilities(&self) -> SessionCapabilities {
        SessionCapabilities::default()
    }

    /// A denial's reason reaches the model as the blocked tool's result.
    fn refusal_reaches_model(&self) -> bool {
        true
    }

    /// Always retired: no turn may start.
    fn retired(&self) -> bool {
        true
    }

    /// Refuses to switch to `model`: there is no process.
    async fn set_model(&mut self, model: Option<&str>) -> Result<(), SessionError> {
        let _ = model;
        Err(SessionError::Exited)
    }

    /// Refuses to switch to `level`: there is no process.
    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        let _ = level;
        Err(SessionError::Exited)
    }

    /// The models and commands offered.
    fn options(&self) -> &SessionOptions {
        &self.options
    }

    /// Answers no title at once, whatever the `description`: Muse only makes
    /// random names.
    fn request_title(&mut self, description: &str) -> Result<PendingTitle, SessionError> {
        let _ = description;
        Ok(Box::pin(std::future::ready(Ok(None))))
    }

    /// Refuses: there is no process to ask.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        Err(SessionError::Exited)
    }

    /// Refuses `decision` on `request`: nothing is waiting.
    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        let _ = decision;
        Err(SessionError::UnknownPermissionRequest(request.clone()))
    }

    /// Always: there is no process.
    fn has_exited(&mut self) -> bool {
        true
    }

    /// Ends nothing and reports a clean end.
    async fn stop(&mut self) -> Result<Exit, SessionError> {
        Ok(Exit {
            code: None,
            stderr: String::new(),
        })
    }

    /// As [`Session::stop`].
    async fn terminate(&mut self) -> Result<Exit, SessionError> {
        self.stop().await
    }
}
