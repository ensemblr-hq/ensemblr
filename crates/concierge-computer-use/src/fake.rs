//! A backend and a kill switch that only remember what they're asked, for
//! tests here and in the daemon.

use std::future::pending;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::oneshot;

use crate::backend::{Backend, BackendError, BackendSession, BoxFuture, Screenshot};
use crate::kill_switch::{Armed, KillSwitch, KillSwitchError};
use crate::tool::Button;

/// A 1×1 transparent PNG. The fake reports whatever size it was given,
/// whatever this holds.
const PIXEL: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

/// The keys a [`FakeKillSwitch`] says it bound.
pub const FAKE_TRIGGER: &str = "Ctrl+Alt+Shift+Escape";

/// Something a [`FakeBackend`] was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeCall {
    /// A session started.
    StartSession,
    /// The screen was captured.
    Capture,
    /// The pointer moved.
    PointerMove {
        /// Where to.
        x: u32,
        /// Where to.
        y: u32,
    },
    /// A button went down or up.
    Button {
        /// Which.
        button: Button,
        /// Down or up.
        pressed: bool,
    },
    /// A key went down or up.
    Key {
        /// Its keysym.
        keysym: u32,
        /// Down or up.
        pressed: bool,
    },
    /// A session closed.
    Close,
}

#[derive(Debug)]
struct State {
    calls: Mutex<Vec<FakeCall>>,
    /// Why every session fails to start, if it should.
    refuse: Mutex<Option<String>>,
    /// Why every call fails, if it should.
    fail: Mutex<Option<String>>,
    /// Captures never finish while this is set.
    hang: AtomicBool,
    /// How many input calls go through before one never finishes.
    hang_input: Mutex<Option<usize>>,
    width: u32,
    height: u32,
}

/// A backend that records every call in order and answers from a screen
/// of a fixed size. Clones share what they record.
#[derive(Debug, Clone)]
pub struct FakeBackend {
    state: Arc<State>,
}

impl Default for FakeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeBackend {
    /// A backend with a 1280×800 screen.
    #[must_use]
    pub fn new() -> Self {
        Self::with_size(1280, 800)
    }

    /// A backend with a `width`×`height` screen.
    #[must_use]
    pub fn with_size(width: u32, height: u32) -> Self {
        Self {
            state: Arc::new(State {
                calls: Mutex::default(),
                refuse: Mutex::default(),
                fail: Mutex::default(),
                hang: AtomicBool::new(false),
                hang_input: Mutex::default(),
                width,
                height,
            }),
        }
    }

    /// Everything asked of it so far, in order.
    #[must_use]
    pub fn calls(&self) -> Vec<FakeCall> {
        lock(&self.state.calls).clone()
    }

    /// Makes every session from now on fail to start with `message`.
    pub fn refuse_sessions(&self, message: impl Into<String>) {
        *lock(&self.state.refuse) = Some(message.into());
    }

    /// Makes every call from now on fail with `message`.
    pub fn fail_calls(&self, message: impl Into<String>) {
        *lock(&self.state.fail) = Some(message.into());
    }

    /// Lets `after` more input calls through, then makes the next one
    /// never finish, like a portal that stops answering mid-chord. Only
    /// that one hangs; it isn't recorded.
    pub fn hang_input(&self, after: usize) {
        *lock(&self.state.hang_input) = Some(after);
    }

    /// Makes captures from now on never finish, like a stuck portal.
    pub fn hang_captures(&self) {
        self.state.hang.store(true, Ordering::Relaxed);
    }

    /// How many sessions started and haven't closed.
    #[must_use]
    pub fn open_sessions(&self) -> usize {
        let calls = lock(&self.state.calls);
        let started = calls
            .iter()
            .filter(|call| **call == FakeCall::StartSession)
            .count();
        let closed = calls
            .iter()
            .filter(|call| **call == FakeCall::Close)
            .count();
        started.saturating_sub(closed)
    }
}

impl Backend for FakeBackend {
    /// Available unless sessions are refused, with the refusal's message.
    fn availability(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            match lock(&self.state.refuse).clone() {
                Some(message) => Err(message),
                None => Ok(()),
            }
        })
    }

    fn start_session(&self) -> BoxFuture<'_, Result<Box<dyn BackendSession>, BackendError>> {
        Box::pin(async move {
            if let Some(message) = lock(&self.state.refuse).clone() {
                return Err(BackendError::Unavailable(message));
            }
            lock(&self.state.calls).push(FakeCall::StartSession);
            let session: Box<dyn BackendSession> = Box::new(FakeSession {
                state: Arc::clone(&self.state),
            });
            Ok(session)
        })
    }
}

#[derive(Debug)]
struct FakeSession {
    state: Arc<State>,
}

impl FakeSession {
    /// Records an input call, unless it is the one [`FakeBackend::hang_input`]
    /// picked, which never finishes.
    async fn input(&self, call: FakeCall) -> Result<(), BackendError> {
        let hang = {
            let mut countdown = lock(&self.state.hang_input);
            match *countdown {
                Some(0) => {
                    *countdown = None;
                    true
                }
                Some(left) => {
                    *countdown = Some(left - 1);
                    false
                }
                None => false,
            }
        };
        if hang {
            pending::<()>().await;
        }
        self.record(call)
    }

    fn record(&self, call: FakeCall) -> Result<(), BackendError> {
        if let Some(message) = lock(&self.state.fail).clone() {
            return Err(BackendError::Failed(message));
        }
        lock(&self.state.calls).push(call);
        Ok(())
    }
}

impl BackendSession for FakeSession {
    fn capture(&mut self) -> BoxFuture<'_, Result<Screenshot, BackendError>> {
        Box::pin(async move {
            if self.state.hang.load(Ordering::Relaxed) {
                pending::<()>().await;
            }
            self.record(FakeCall::Capture)?;
            Ok(Screenshot {
                png: PIXEL.to_vec(),
                width: self.state.width,
                height: self.state.height,
            })
        })
    }

    fn pointer_move(&mut self, x: u32, y: u32) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move { self.input(FakeCall::PointerMove { x, y }).await })
    }

    fn button(&mut self, button: Button, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move { self.input(FakeCall::Button { button, pressed }).await })
    }

    fn key(&mut self, keysym: u32, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move { self.input(FakeCall::Key { keysym, pressed }).await })
    }

    fn close(self: Box<Self>) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            lock(&self.state.calls).push(FakeCall::Close);
        })
    }
}

#[derive(Debug, Default)]
struct Switch {
    /// One sender per armed binding, until it fires.
    armed: Vec<oneshot::Sender<()>>,
    /// Why arming fails, if it should.
    refuse: Option<String>,
}

/// A kill switch a test fires by hand. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct FakeKillSwitch {
    state: Arc<Mutex<Switch>>,
}

impl FakeKillSwitch {
    /// A kill switch that arms and never fires by itself.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes arming fail from now on with `message`.
    pub fn refuse(&self, message: impl Into<String>) {
        lock(&self.state).refuse = Some(message.into());
    }

    /// Presses the hotkey: every armed binding fires. Returns how many did.
    #[must_use = "a test checks that the hotkey reached a session"]
    pub fn fire(&self) -> usize {
        let armed = std::mem::take(&mut lock(&self.state).armed);
        armed
            .into_iter()
            .filter_map(|sender| sender.send(()).ok())
            .count()
    }

    /// Loses every armed binding without firing, like a portal that went
    /// away. Returns how many it lost.
    #[must_use = "a test checks that a session lost its kill switch"]
    pub fn lose(&self) -> usize {
        let armed = std::mem::take(&mut lock(&self.state).armed);
        armed
            .into_iter()
            .filter(|sender| !sender.is_closed())
            .count()
    }

    /// How many bindings are armed and still held.
    #[must_use]
    pub fn armed(&self) -> usize {
        let mut state = lock(&self.state);
        state.armed.retain(|sender| !sender.is_closed());
        state.armed.len()
    }
}

impl KillSwitch for FakeKillSwitch {
    fn arm(&self) -> BoxFuture<'_, Result<Armed, KillSwitchError>> {
        Box::pin(async move {
            let mut state = lock(&self.state);
            if let Some(message) = state.refuse.clone() {
                return Err(KillSwitchError(message));
            }
            let (sender, fired) = oneshot::channel();
            state.armed.push(sender);
            Ok(Armed::new(fired, ()).with_trigger(FAKE_TRIGGER))
        })
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
