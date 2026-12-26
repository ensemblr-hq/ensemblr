//! Keeping one `claude` process started ahead of time, so the next Chat
//! skips the CLI's startup (ADR 0001).

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_harness::{
    Backend, Exit, Session, SessionError, SessionOptions, SessionStart, SpawnSettings, StartError,
};
use tokio::task::JoinHandle;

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
    slot: Arc<Mutex<Slot<B::Session>>>,
    /// The replacement being started in the background, if one is.
    refilling: Mutex<Option<JoinHandle<()>>>,
}

/// The spare, and which replacement may fill the slot. Every change of
/// plan bumps the generation, so a replacement started before it can't
/// land afterwards.
struct Slot<S> {
    spare: Option<Spare<S>>,
    generation: u64,
}

impl<S> Default for Slot<S> {
    fn default() -> Self {
        Self {
            spare: None,
            generation: 0,
        }
    }
}

struct Spare<S> {
    settings: SpawnSettings,
    session: S,
}

impl<B> WarmSpare<B>
where
    B: Backend + 'static,
    B::Session: 'static,
{
    /// No spare yet; [`WarmSpare::prepare`] starts one.
    #[must_use]
    pub fn new(backend: Arc<B>) -> Self {
        Self {
            backend,
            slot: Arc::default(),
            refilling: Mutex::default(),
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
        let replaced = {
            let mut slot = lock(&self.slot);
            slot.generation += 1;
            slot.spare.replace(Spare { settings, session })
        };
        drop(replaced);
        Ok(())
    }

    /// A new session with `settings`: the spare if it fits and is still
    /// running, otherwise a freshly started one. Taking a fitting spare,
    /// running or not, starts its replacement in the background.
    ///
    /// # Errors
    ///
    /// The [`StartError`] of a freshly started process.
    pub async fn start(&self, settings: &SpawnSettings) -> Result<B::Session, StartError> {
        let fitting = {
            let mut slot = lock(&self.slot);
            let fits = slot
                .spare
                .as_ref()
                .is_some_and(|spare| spare.settings == *settings);
            fits.then(|| {
                slot.generation += 1;
                (slot.spare.take(), slot.generation)
            })
        };
        if let Some((Some(mut spare), generation)) = fitting {
            self.refill(settings.clone(), generation);
            if !spare.session.has_exited() {
                return Ok(spare.session);
            }
            tracing::warn!("the warm spare had exited; starting a new claude instead");
        }
        self.backend
            .start(settings, SessionStart::new_session())
            .await
    }

    /// Hands over the spare if it fits `settings` and is still running,
    /// and starts nothing in its place. For a caller that decides itself
    /// what the next spare is for, because the settings it keys by change
    /// with every Task.
    ///
    /// A spare that fits but has exited is dropped, and `None` says there
    /// is none to take.
    #[must_use]
    pub fn take(&self, settings: &SpawnSettings) -> Option<B::Session> {
        let mut spare = {
            let mut slot = lock(&self.slot);
            if slot.spare.as_ref()?.settings != *settings {
                return None;
            }
            slot.generation += 1;
            slot.spare.take()?
        };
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
            .spare
            .as_mut()
            .is_some_and(|spare| spare.settings == *settings && !spare.session.has_exited())
    }

    /// The models and slash commands the spare's session offers, if a
    /// spare is kept: its handshake says, before any Task takes it.
    #[must_use]
    pub fn options(&self) -> Option<SessionOptions> {
        lock(&self.slot)
            .spare
            .as_ref()
            .map(|spare| spare.session.options().clone())
    }

    /// Stops the spare, if there is one, and says how it exited. A
    /// replacement still starting in the background is abandoned, so none
    /// turns up afterwards.
    ///
    /// # Errors
    ///
    /// The [`SessionError`] of stopping it.
    pub async fn discard(&self) -> Result<Option<Exit>, SessionError> {
        if let Some(refilling) = lock(&self.refilling).take() {
            refilling.abort();
        }
        let spare = {
            let mut slot = lock(&self.slot);
            slot.generation += 1;
            slot.spare.take()
        };
        match spare {
            Some(mut spare) => spare.session.stop().await.map(Some),
            None => Ok(None),
        }
    }

    /// Starts a spare for `settings` in the background. It fills the slot
    /// only if nothing has changed since `generation`.
    fn refill(&self, settings: SpawnSettings, generation: u64) {
        let backend = Arc::clone(&self.backend);
        let slot = Arc::clone(&self.slot);
        let refilling = tokio::spawn(async move {
            match backend.start(&settings, SessionStart::new_session()).await {
                Ok(session) => {
                    let spare = Spare { settings, session };
                    let unused = {
                        let mut slot = lock(&slot);
                        if slot.generation == generation && slot.spare.is_none() {
                            slot.spare = Some(spare);
                            None
                        } else {
                            Some(spare)
                        }
                    };
                    drop(unused);
                }
                Err(error) => tracing::warn!(%error, "couldn't start a warm spare"),
            }
        });
        if let Some(replaced) = lock(&self.refilling).replace(refilling) {
            replaced.abort();
        }
    }
}

impl<B: Backend> fmt::Debug for WarmSpare<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slot = lock(&self.slot);
        f.debug_struct("WarmSpare")
            .field(
                "ready_for",
                &slot.spare.as_ref().map(|spare| &spare.settings),
            )
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::future::{Future, ready};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use ensemblr_base::SessionId;
    use ensemblr_harness::{
        Backend, Event, Exit, PendingMcpStatus, PendingTitle, PermissionDecision, PermissionMode,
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

        /// Applies `mode` to subsequent operations, or returns the control failure.
        async fn set_permission_mode(&mut self, _mode: PermissionMode) -> Result<(), SessionError> {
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

    async fn wait_until_ready(spare: &WarmSpare<FakeBackend>, settings: &SpawnSettings) {
        for _ in 0..100 {
            if spare.is_ready_for(settings) {
                return;
            }
            tokio::task::yield_now().await;
        }
        panic!("no spare came back for {settings:?}");
    }

    #[tokio::test]
    async fn a_spare_with_equal_settings_is_handed_over() {
        let backend = Arc::new(FakeBackend::default());
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();
        let spare_id = backend.started()[0];

        let session = spare.start(&chat()).await.unwrap();

        assert_eq!(session.session_id(), spare_id);
    }

    #[tokio::test]
    async fn taking_the_spare_starts_its_replacement() {
        let backend = Arc::new(FakeBackend::default());
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();

        let session = spare.start(&chat()).await.unwrap();
        wait_until_ready(&spare, &chat()).await;

        let started = backend.started();
        assert_eq!(started.len(), 2);
        assert_ne!(started[1], session.session_id());
    }

    #[tokio::test]
    async fn other_settings_get_a_fresh_process_and_the_spare_stays() {
        let backend = Arc::new(FakeBackend::default());
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();

        let session = spare.start(&cowork()).await.unwrap();

        assert_eq!(backend.started().len(), 2);
        assert_ne!(session.session_id(), backend.started()[0]);
        assert!(spare.is_ready_for(&chat()));
    }

    #[tokio::test]
    async fn a_spare_that_exited_is_not_handed_over() {
        let backend = Arc::new(FakeBackend::default());
        backend.sessions_exit.store(true, Ordering::SeqCst);
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();
        let spare_id = backend.started()[0];

        let session = spare.start(&chat()).await.unwrap();

        assert_ne!(session.session_id(), spare_id);
        backend.sessions_exit.store(false, Ordering::SeqCst);
        wait_until_ready(&spare, &chat()).await;
    }

    #[tokio::test]
    async fn discarding_while_a_replacement_starts_leaves_no_spare_behind() {
        let backend = Arc::new(FakeBackend::default());
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();

        // Taking the spare queues its replacement; discarding before the
        // replacement gets to run abandons it.
        let _session = spare.start(&chat()).await.unwrap();
        spare.discard().await.unwrap();
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }

        assert!(!spare.is_ready_for(&chat()));
        assert_eq!(backend.started().len(), 1);
    }

    #[tokio::test]
    async fn a_replacement_started_before_a_prepare_does_not_displace_it() {
        let backend = Arc::new(FakeBackend::default());
        let spare = WarmSpare::new(Arc::clone(&backend));
        spare.prepare(chat()).await.unwrap();

        // The replacement for chat is queued, then cowork is prepared and
        // taken before the replacement gets to run.
        let _chat = spare.start(&chat()).await.unwrap();
        spare.prepare(cowork()).await.unwrap();
        let _cowork = spare.start(&cowork()).await.unwrap();
        wait_until_ready(&spare, &cowork()).await;

        assert!(!spare.is_ready_for(&chat()));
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
