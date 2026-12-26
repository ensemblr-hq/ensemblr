//! Keeping one `claude` process started ahead of time, so the next Chat
//! skips the CLI's startup (ADR 0001).

use std::fmt;
use std::sync::{Arc, Mutex};

use ensemblr_harness::{
    Backend, Exit, Session, SessionError, SessionOptions, SessionStart, SpawnSettings, StartError,
    lock,
};

/// One session started ahead of time, for the next new Task whose
/// [`SpawnSettings`] are equal to its own.
///
/// A process's working directory and flags are fixed when it starts, so a
/// spare only fits settings equal to the ones it started with. It picks its
/// own Claude Code session id; the Task that gets it learns the id from
/// [`Session::session_id`]. The daemon starts by preparing one for the
/// default Chat.
pub struct WarmSpare<B: Backend> {
    backend: Arc<B>,
    slot: Mutex<Option<Spare<B::Session>>>,
}

struct Spare<S> {
    settings: SpawnSettings,
    session: S,
}

impl<B: Backend> WarmSpare<B> {
    /// No spare yet; [`WarmSpare::prepare`] starts one.
    #[must_use]
    pub fn new(backend: Arc<B>) -> Self {
        Self {
            backend,
            slot: Mutex::default(),
        }
    }

    /// Starts a spare for `settings` and keeps it, in place of any spare
    /// kept for other settings.
    ///
    /// # Errors
    ///
    /// The [`StartError`] of the spare's process, which a new Task would
    /// hit as well.
    pub async fn prepare(&self, settings: SpawnSettings) -> Result<(), StartError> {
        let session = self
            .backend
            .start(&settings, SessionStart::new_session())
            .await?;
        let replaced = lock(&self.slot).replace(Spare { settings, session });
        drop(replaced);
        Ok(())
    }

    /// Hands over the spare if it fits `settings` and is still running,
    /// and starts nothing in its place: the caller decides what the next
    /// spare is for, because the settings it keys by change with every
    /// Task.
    ///
    /// A spare that fits but has exited is dropped, and `None` says there
    /// is none to take.
    #[must_use]
    pub fn take(&self, settings: &SpawnSettings) -> Option<B::Session> {
        let mut spare = lock(&self.slot).take_if(|spare| spare.settings == *settings)?;
        if spare.session.has_exited() {
            tracing::warn!("the warm spare had exited; there is none to take");
            return None;
        }
        Some(spare.session)
    }

    /// Whether a spare for `settings` is ready: started with them and
    /// still running.
    #[must_use]
    pub fn is_ready_for(&self, settings: &SpawnSettings) -> bool {
        lock(&self.slot)
            .as_mut()
            .is_some_and(|spare| spare.settings == *settings && !spare.session.has_exited())
    }

    /// The models and slash commands the spare's session offers, if a
    /// spare is kept: its handshake says, before any Task takes it.
    #[must_use]
    pub fn options(&self) -> Option<SessionOptions> {
        lock(&self.slot)
            .as_ref()
            .map(|spare| spare.session.options().clone())
    }

    /// Stops the spare, if there is one, and says how it exited.
    ///
    /// # Errors
    ///
    /// The [`SessionError`] of stopping it.
    pub async fn discard(&self) -> Result<Option<Exit>, SessionError> {
        let spare = lock(&self.slot).take();
        match spare {
            Some(mut spare) => spare.session.stop().await.map(Some),
            None => Ok(None),
        }
    }
}

impl<B: Backend> fmt::Debug for WarmSpare<B> {
    /// Writes to `f` which settings the spare is ready for.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slot = lock(&self.slot);
        f.debug_struct("WarmSpare")
            .field("ready_for", &slot.as_ref().map(|spare| &spare.settings))
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::future::{Future, ready};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use ensemblr_base::SessionId;
    use ensemblr_harness::{
        Backend, Event, Exit, PendingMcpStatus, PendingTitle, PermissionDecision,
        PermissionRequestId, Session, SessionError, SessionOptions, SessionStart, SpawnSettings,
        StartError,
    };

    use super::WarmSpare;

    #[derive(Debug, Default)]
    struct FakeBackend {
        started: Mutex<Vec<SessionId>>,
        sessions_exit: AtomicBool,
    }

    impl FakeBackend {
        fn started(&self) -> Vec<SessionId> {
            self.started.lock().unwrap().clone()
        }
    }

    #[derive(Debug)]
    struct FakeSession {
        id: SessionId,
        exited: bool,
        options: SessionOptions,
    }

    impl Backend for FakeBackend {
        type Session = FakeSession;

        fn start(
            &self,
            _settings: &SpawnSettings,
            start: SessionStart,
        ) -> impl Future<Output = Result<FakeSession, StartError>> + Send {
            let SessionStart::New(id) = start else {
                panic!("a spare only ever starts new sessions");
            };
            self.started.lock().unwrap().push(id);
            ready(Ok(FakeSession {
                id,
                exited: self.sessions_exit.load(Ordering::SeqCst),
                options: SessionOptions::default(),
            }))
        }
    }

    #[async_trait::async_trait]
    impl Session for FakeSession {
        /// Returns whether denial text reaches this driver's model.
        fn refusal_reaches_model(&self) -> bool {
            true
        }

        /// Returns whether this process has been retired and must start no turn.
        fn retired(&self) -> bool {
            false
        }

        /// Returns this driver's supported activity operations.
        fn capabilities(&self) -> ensemblr_harness::SessionCapabilities {
            ensemblr_harness::SessionCapabilities::default()
        }

        /// Returns the conversation id this Session holds.
        fn session_id(&self) -> SessionId {
            self.id
        }

        /// Returns the next event, or `None` after the process ends; cancellation loses no event.
        async fn next_event(&mut self) -> Option<Event> {
            None
        }

        /// Sends `text` as the next user message, or returns the delivery failure.
        async fn send_user_message(&mut self, _text: &str) -> Result<(), SessionError> {
            Ok(())
        }

        /// Interrupts the current or not-yet-started turn, or returns the control failure.
        async fn interrupt(&mut self) -> Result<(), SessionError> {
            Ok(())
        }

        /// Stops background work identified by `id`, or returns the control failure.
        async fn stop_background(&mut self, _id: &str) -> Result<(), SessionError> {
            Ok(())
        }

        /// Applies `model` to subsequent turns, or returns an invalid-model or control failure.
        async fn set_model(&mut self, _model: Option<&str>) -> Result<(), SessionError> {
            Ok(())
        }

        /// Applies `level` to subsequent turns, or returns the control failure.
        async fn set_thinking_level(
            &mut self,
            _level: ensemblr_base::ThinkingLevel,
        ) -> Result<(), SessionError> {
            Ok(())
        }

        /// Returns the models and commands offered by this Session.
        fn options(&self) -> &SessionOptions {
            &self.options
        }

        /// Requests a title for `description`, returning a detached reply or a request failure.
        fn request_title(&mut self, _description: &str) -> Result<PendingTitle, SessionError> {
            Ok(Box::pin(ready(Ok(None))))
        }

        /// Requests the loaded MCP servers, returning a detached reply or a request failure.
        fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
            Ok(Box::pin(ready(Ok(Vec::new()))))
        }

        /// Answers `request` with `decision`, or returns an unknown-request or transport failure.
        async fn answer_permission(
            &mut self,
            _request: &PermissionRequestId,
            _decision: PermissionDecision,
        ) -> Result<(), SessionError> {
            Ok(())
        }

        /// Returns whether this Session's process has exited.
        fn has_exited(&mut self) -> bool {
            self.exited
        }

        /// Stops the process and returns its exit or a process failure; the caller drops the Session next.
        async fn stop(&mut self) -> Result<Exit, SessionError> {
            Ok(Exit {
                code: Some(0),
                stderr: String::new(),
            })
        }

        /// Terminates the process group and returns its exit or a failure; the caller drops the Session next.
        async fn terminate(&mut self) -> Result<Exit, SessionError> {
            Ok(Exit {
                code: None,
                stderr: String::new(),
            })
        }
    }
    fn chat() -> SpawnSettings {
        SpawnSettings::new("/home/user")
    }

    fn cowork() -> SpawnSettings {
        SpawnSettings {
            additional_directories: vec!["/home/user/Documents".into()],
            ..chat()
        }
    }

    #[tokio::test]
    async fn preparing_for_other_settings_replaces_the_spare() {
        let spare = WarmSpare::new(Arc::new(FakeBackend::default()));
        spare.prepare(chat()).await.unwrap();

        spare.prepare(cowork()).await.unwrap();

        assert!(!spare.is_ready_for(&chat()));
        assert!(spare.is_ready_for(&cowork()));
    }

    #[tokio::test]
    async fn taking_a_spare_hands_it_over_and_starts_no_replacement() {
        let backend = Arc::new(FakeBackend::default());
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();
        let spare_id = backend.started()[0];

        let session = spare.take(&chat()).unwrap();
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }

        assert_eq!(session.session_id(), spare_id);
        assert_eq!(backend.started().len(), 1);
        assert!(!spare.is_ready_for(&chat()));
    }

    #[tokio::test]
    async fn taking_for_other_settings_leaves_the_spare_alone() {
        let spare = WarmSpare::new(Arc::new(FakeBackend::default()));
        spare.prepare(chat()).await.unwrap();

        assert!(spare.take(&cowork()).is_none());

        assert!(spare.is_ready_for(&chat()));
    }

    #[tokio::test]
    async fn a_spare_that_exited_is_neither_ready_nor_taken() {
        let backend = Arc::new(FakeBackend::default());
        backend.sessions_exit.store(true, Ordering::SeqCst);
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();

        assert!(!spare.is_ready_for(&chat()));
        assert!(spare.take(&chat()).is_none());
        assert!(!spare.is_ready_for(&chat()));
    }

    #[tokio::test]
    async fn discarding_stops_the_spare() {
        let spare = WarmSpare::new(Arc::new(FakeBackend::default()));
        spare.prepare(chat()).await.unwrap();

        let exit = spare.discard().await.unwrap();

        assert_eq!(exit.map(|exit| exit.code), Some(Some(0)));
        assert!(!spare.is_ready_for(&chat()));
        assert_eq!(spare.discard().await.unwrap(), None);
    }
}
