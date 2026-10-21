//! This Machine's Account on a Sync server (ADR 0065, ADR 0070): sending
//! the code, signing in and out, the Account's Machines, and the push
//! socket that hears when another Machine signs this one out.
//!
//! The signed-in Account lives in `account.json` in the data directory
//! ([`saved`]); a code on its way lives in memory only. The token never
//! reaches the log or the history store.
//!
//! No request holds the state's lock while it waits on the server: each
//! takes what the call needs, lets go, and checks the state is still the
//! one it started from before it applies the answer, so a slow server
//! stalls neither Settings nor a sign-out.

mod last;
mod push;
mod saved;
mod sign_in;
mod view;
mod words;

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use concierge_core::{AccountId, EmailAddress, MachineId};
use concierge_protocol::{AccountStatus, Failure, FailureKind, Request, Response, SyncStatus};
use concierge_sync::client::{ServerAddress, SyncClient, SyncError};
use concierge_sync::wire::{AccountState, ErrorKind, MachineInfo, MachineToken, Push};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use saved::Saved;
use view::view;
pub(crate) use words::explain;
use words::{invalid, not_told, sync_failure};

/// What a Machine signed out from elsewhere is told.
pub(crate) const SIGNED_OUT_ELSEWHERE: &str = "This Machine was signed out by another of the \
    Account's Machines or by the Sync server's operator.";

/// What the Account tells the sync engine (ADR 0073).
#[derive(Debug)]
pub(crate) enum Signal {
    /// This Machine is signed in and its push task started: sync.
    SignedIn,
    /// This Machine signed out, or the server signed it out.
    SignedOut,
    /// The push socket is open: the server may have pushed things this
    /// Machine missed while it wasn't.
    SocketOpened,
    /// The server pushed something other than a sign-out.
    Pushed(Push),
}

/// This Machine's Account.
pub(crate) struct Account {
    inner: Arc<Inner>,
    /// What the engine reads [`Signal`]s from, until it takes it.
    signals: Mutex<Option<mpsc::UnboundedReceiver<Signal>>>,
}

/// What the push task and the sign-in in flight share with the requests.
struct Inner {
    /// `account.json`.
    file: PathBuf,
    /// This Machine, as the store knows it (ADR 0011).
    machine: MachineId,
    /// Held only between reading the state and writing it, never across a
    /// call to the server.
    state: tokio::sync::Mutex<State>,
    /// Held by a code being sent or a sign-in, so two of them take turns.
    attempts: tokio::sync::Mutex<()>,
    /// The id the next code or signed-in session gets.
    next_id: AtomicU64,
    /// The push task, while signed in.
    push: Mutex<Option<JoinHandle<()>>>,
    /// Set once the daemon stops: no push task starts after it.
    stopped: AtomicBool,
    /// Where [`Signal`]s go: the sync engine reads them.
    signals: mpsc::UnboundedSender<Signal>,
    /// What the Account's Machines are called, as the server last said, for
    /// the places that name a Machine without waiting on a request.
    names: Mutex<HashMap<MachineId, String>>,
    /// The signed-in Account, kept beside `state` so it can be read without
    /// waiting on it.
    me: Mutex<Option<Me>>,
}

/// This Machine's own Account, by id and address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Me {
    /// The Account.
    pub(crate) account: AccountId,
    /// The address it is known by.
    pub(crate) email: EmailAddress,
}

impl Me {
    /// The Account `saved` holds, if both its id and its address read.
    fn of(saved: &Saved) -> Option<Self> {
        Some(Self {
            account: saved.account.parse().ok()?,
            email: EmailAddress::parse(&saved.email).ok()?,
        })
    }
}

/// Where this Machine stands.
enum State {
    SignedOut { notice: Option<String> },
    CodeSent(Pending),
    SignedIn(Session),
}

/// A code on its way.
struct Pending {
    /// Which code this is, so an answer about an older one changes nothing.
    id: u64,
    client: SyncClient,
    email: EmailAddress,
    new_account: bool,
    /// When it stops working, in milliseconds since the Unix epoch.
    expires_at: i64,
}

/// A signed-in Account.
struct Session {
    /// Which sign-in this is, so an answer for an earlier one changes
    /// nothing.
    id: u64,
    client: SyncClient,
    saved: Saved,
    /// What the server last said about the Account's Machines.
    machines: Vec<MachineInfo>,
    /// Why the server couldn't be asked just now.
    problem: Option<String>,
    /// How replicating the log goes, as the sync engine last said.
    sync: Option<SyncStatus>,
}

/// What a call about the signed-in session needs, taken out of the lock.
struct Asking {
    id: u64,
    client: SyncClient,
    token: MachineToken,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("file", &self.inner.file)
            .finish_non_exhaustive()
    }
}

impl Account {
    /// This Machine's Account as `file` has it: signed in when it holds
    /// one. A file that can't be read is logged and counts as signed out.
    pub(crate) fn load(file: PathBuf, machine: MachineId) -> Self {
        let state = match saved::read(&file) {
            Ok(Some(saved)) => match saved.address() {
                Some(address) => State::SignedIn(Session {
                    id: 0,
                    client: SyncClient::new(address),
                    saved,
                    machines: Vec::new(),
                    problem: None,
                    sync: None,
                }),
                None => State::SignedOut { notice: None },
            },
            Ok(None) => State::SignedOut { notice: None },
            Err(error) => {
                tracing::warn!(%error, file = %file.display(), "couldn't read the signed-in Account");
                State::SignedOut { notice: None }
            }
        };
        let me = match &state {
            State::SignedIn(session) => Me::of(&session.saved),
            _ => None,
        };
        let (signals, received) = mpsc::unbounded_channel();
        Self {
            inner: Arc::new(Inner {
                file,
                machine,
                state: tokio::sync::Mutex::new(state),
                attempts: tokio::sync::Mutex::new(()),
                next_id: AtomicU64::new(1),
                push: Mutex::default(),
                stopped: AtomicBool::new(false),
                signals,
                names: Mutex::default(),
                me: Mutex::new(me),
            }),
            signals: Mutex::new(Some(received)),
        }
    }

    /// What the sync engine reads the Account's [`Signal`]s from. The
    /// engine takes it once; it is `None` after that.
    pub(crate) fn take_signals(&self) -> Option<mpsc::UnboundedReceiver<Signal>> {
        lock(&self.signals).take()
    }

    /// What a request to the Sync server needs, or `None` when this Machine
    /// isn't signed in to an Account.
    pub(crate) async fn session(&self) -> Option<(SyncClient, MachineToken)> {
        let state = self.inner.state.lock().await;
        asking(&state).map(|asking| (asking.client, asking.token))
    }

    /// The Account this Machine is signed in to, or `None` when it isn't.
    pub(crate) fn me(&self) -> Option<Me> {
        lock(&self.inner.me).clone()
    }

    /// What the Account's Machines call `machine`, as the server last said;
    /// `None` for one it never listed.
    pub(crate) fn machine_name(&self, machine: MachineId) -> Option<String> {
        lock(&self.inner.names).get(&machine).cloned()
    }

    /// Records how replicating the log goes, for Settings. Ignored when this
    /// Machine isn't signed in.
    pub(crate) async fn set_sync(&self, status: SyncStatus) {
        if let State::SignedIn(session) = &mut *self.inner.state.lock().await {
            session.sync = Some(status);
        }
    }

    /// The server said `token` isn't signed in: this Machine forgets it, if
    /// it is still the one held.
    pub(crate) async fn signed_out(&self, token: &MachineToken) {
        self.inner
            .forget_token(token, Some(SIGNED_OUT_ELSEWHERE.to_owned()))
            .await;
    }

    /// Opens the push socket if this Machine is signed in. Call it once
    /// the daemon runs.
    pub(crate) fn resume(&self) {
        let Ok(state) = self.inner.state.try_lock() else {
            return;
        };
        if let State::SignedIn(session) = &*state {
            self.inner
                .start_push(session.client.clone(), session.saved.token.clone());
        }
    }

    /// Closes the push socket for good, as the daemon stops.
    pub(crate) fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
        self.inner.stop_push();
    }

    /// Where this Machine stands. Signed in, the server is asked for the
    /// Account's Machines first.
    pub(crate) async fn status(&self) -> AccountStatus {
        let asking = {
            let mut state = self.inner.state.lock().await;
            expire(&mut state);
            match asking(&state) {
                Some(asking) => asking,
                None => return view(&state, self.inner.machine),
            }
        };
        let answer = asking.client.account(&asking.token).await;
        let mut state = self.inner.state.lock().await;
        self.inner.apply_refresh(&mut state, asking.id, answer);
        view(&state, self.inner.machine)
    }

    /// Has the server at `server` mail a code to `email`.
    pub(crate) async fn send_code(
        &self,
        server: &str,
        email: &str,
    ) -> Result<AccountStatus, Failure> {
        let _attempt = self.inner.attempts.lock().await;
        {
            let mut state = self.inner.state.lock().await;
            expire(&mut state);
            refuse_signed_in(&state)?;
        }
        let address = ServerAddress::parse(server).map_err(|error| invalid(&error))?;
        let email = EmailAddress::parse(email).map_err(|error| invalid(&error))?;
        let client = SyncClient::new(address);
        let fail = |error: SyncError| sync_failure(&error, client.address());
        client.server_info().await.map_err(fail)?;
        let sent = client.request_code(&email).await.map_err(fail)?;
        let expires_at = now() + i64::from(sent.expires_in_seconds) * 1000;
        let mut state = self.inner.state.lock().await;
        refuse_signed_in(&state)?;
        *state = State::CodeSent(Pending {
            id: self.inner.next_id(),
            client,
            email,
            new_account: sent.new_account,
            expires_at,
        });
        Ok(view(&state, self.inner.machine))
    }

    /// Signs in with the code that is waiting. The sign-in and the save of
    /// its token run in a task of their own, so a client that goes away
    /// mid-request can't lose a token the server already issued.
    pub(crate) async fn sign_in(&self, code: &str) -> Result<AccountStatus, Failure> {
        // A client that closes mid-sign-in drops this guard while the
        // detached completion still runs, so a sign-out sent then may
        // cancel the waiting code and the sign-in still lands afterwards.
        // That end state matches the server, which issued the token.
        let _attempt = self.inner.attempts.lock().await;
        let asking = Arc::clone(&self.inner).sign_in(code).await?;
        let answer = asking.client.account(&asking.token).await;
        let mut state = self.inner.state.lock().await;
        self.inner.apply_refresh(&mut state, asking.id, answer);
        Ok(view(&state, self.inner.machine))
    }

    /// Signs this Machine out, on the server and here, or forgets the code
    /// that is waiting. With `force`, a server that can't be reached, or
    /// isn't a Sync server any more, doesn't keep the Account here: it is
    /// forgotten anyway, with a notice that the server wasn't told.
    pub(crate) async fn sign_out(&self, force: bool) -> Result<AccountStatus, Failure> {
        let asking = {
            let mut state = self.inner.state.lock().await;
            let Some(asking) = asking(&state) else {
                *state = State::SignedOut { notice: None };
                return Ok(view(&state, self.inner.machine));
            };
            asking
        };
        let answer = asking
            .client
            .sign_out_machine(&asking.token, self.inner.machine)
            .await;
        let notice = match answer {
            Ok(()) => None,
            // Signed out already, or not signed in to the Account at all:
            // either way the server no longer has this Machine.
            Err(error) if error.is_signed_out() || error.kind() == Some(ErrorKind::NotFound) => {
                None
            }
            // The user chose to sign out here whatever the server says: it
            // is gone, broken, or refuses, and they were told what that
            // costs.
            Err(error) if force => Some(not_told(&error, asking.client.address())),
            Err(error) => return Err(sync_failure(&error, asking.client.address())),
        };
        if notice.is_some() {
            tracing::warn!("forgot the Account without telling the Sync server");
        } else {
            tracing::info!("signed out of the Account");
        }
        let mut state = self.inner.state.lock().await;
        match &*state {
            State::SignedIn(session) if session.id == asking.id => {
                self.inner.forget(&mut state, notice);
            }
            // The push socket heard of this sign-out first; this Machine
            // asked for it, so it says why itself.
            State::SignedOut { .. } => *state = State::SignedOut { notice },
            // A sign-in since then stands.
            _ => {}
        }
        Ok(view(&state, self.inner.machine))
    }

    /// Signs `machine` out of the Account; this Machine's own id signs it
    /// out as [`Account::sign_out`] does.
    pub(crate) async fn sign_out_machine(
        &self,
        machine: MachineId,
    ) -> Result<AccountStatus, Failure> {
        if machine == self.inner.machine {
            return self.sign_out(false).await;
        }
        let asking = asking(&*self.inner.state.lock().await).ok_or_else(|| {
            Failure::new(
                FailureKind::InvalidRequest,
                "This Machine isn't signed in to an Account.",
            )
        })?;
        if let Err(error) = asking.client.sign_out_machine(&asking.token, machine).await {
            if error.is_signed_out() {
                self.inner
                    .forget_token(&asking.token, Some(SIGNED_OUT_ELSEWHERE.to_owned()))
                    .await;
                return Err(Failure::new(FailureKind::SyncServer, SIGNED_OUT_ELSEWHERE));
            }
            return Err(sync_failure(&error, asking.client.address()));
        }
        tracing::info!(%machine, "signed a Machine out of the Account");
        let answer = asking.client.account(&asking.token).await;
        let mut state = self.inner.state.lock().await;
        if let State::SignedIn(session) = &mut *state
            && session.id == asking.id
        {
            session.machines.retain(|known| known.id != machine);
        }
        self.inner.apply_refresh(&mut state, asking.id, answer);
        Ok(view(&state, self.inner.machine))
    }
}

/// Whether `request` is about this Machine's Account, for [`answer`].
pub(crate) const fn is_account(request: &Request) -> bool {
    matches!(
        request,
        Request::Account
            | Request::SendAccountCode { .. }
            | Request::SignInAccount { .. }
            | Request::SignOutAccount { .. }
            | Request::SignOutMachine { .. }
    )
}

/// Answers a request about this Machine's Account, each with where the
/// Machine stands afterwards.
pub(crate) async fn answer(account: &Account, request: Request) -> Result<Response, Failure> {
    let status = match request {
        Request::SendAccountCode { server, email } => account.send_code(&server, &email).await?,
        Request::SignInAccount { code } => account.sign_in(&code).await?,
        Request::SignOutAccount { force } => account.sign_out(force).await?,
        Request::SignOutMachine { machine } => account.sign_out_machine(machine).await?,
        // `Account`, the one request about it left.
        _ => account.status().await,
    };
    Ok(Response::Account {
        status: Box::new(status),
    })
}

impl Inner {
    /// A fresh id for a code or a session.
    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Starts the push task for `token`, in place of any before it.
    fn start_push(self: &Arc<Self>, client: SyncClient, token: MachineToken) {
        if self.stopped.load(Ordering::SeqCst) {
            return;
        }
        let task = tokio::spawn(push::run(Arc::downgrade(self), client, token));
        let previous = lock(&self.push).replace(task);
        if let Some(previous) = previous {
            previous.abort();
        }
        self.signal(Signal::SignedIn);
    }

    /// Tells the sync engine. Nobody listening is fine: a daemon in a test
    /// may run none.
    fn signal(&self, signal: Signal) {
        let _unheard = self.signals.send(signal);
    }

    /// Stops the push task, unless it is the one asking.
    fn stop_push(&self) {
        let Some(task) = lock(&self.push).take() else {
            return;
        };
        if tokio::task::try_id() != Some(task.id()) {
            task.abort();
        }
    }

    /// Forgets the token, here and in `account.json`, leaving `notice`.
    fn forget(&self, state: &mut State, notice: Option<String>) {
        if let Err(error) = saved::remove(&self.file) {
            tracing::error!(%error, file = %self.file.display(), "couldn't remove the signed-in Account");
        }
        *state = State::SignedOut { notice };
        lock(&self.names).clear();
        *lock(&self.me) = None;
        self.stop_push();
        self.signal(Signal::SignedOut);
    }

    /// Forgets `token` if it is still the one this Machine holds: a sign-in
    /// since then keeps its own.
    async fn forget_token(&self, token: &MachineToken, notice: Option<String>) {
        let mut state = self.state.lock().await;
        if matches!(&*state, State::SignedIn(session) if session.saved.token == *token) {
            self.forget(&mut state, notice);
        }
    }

    /// Applies what the server said about the Account's Machines, if the
    /// session `id` asked about is still the one signed in.
    fn apply_refresh(&self, state: &mut State, id: u64, answer: Result<AccountState, SyncError>) {
        let State::SignedIn(session) = &mut *state else {
            return;
        };
        if session.id != id {
            return;
        }
        match answer {
            Ok(account) => {
                *lock(&self.names) = account
                    .machines
                    .iter()
                    .map(|machine| (machine.id, machine.name.clone()))
                    .collect();
                session.machines = account.machines;
                session.problem = None;
            }
            Err(error) if error.is_signed_out() => {
                self.forget(state, Some(SIGNED_OUT_ELSEWHERE.to_owned()));
            }
            Err(error) => session.problem = Some(explain(&error, session.client.address())),
        }
    }
}

/// What a call about the signed-in session needs, or `None` when signed
/// out or waiting for a code.
fn asking(state: &State) -> Option<Asking> {
    match state {
        State::SignedIn(session) => Some(Asking {
            id: session.id,
            client: session.client.clone(),
            token: session.saved.token.clone(),
        }),
        _ => None,
    }
}

/// Drops a code that has stopped working, saying so.
fn expire(state: &mut State) {
    if let State::CodeSent(pending) = state
        && pending.expires_at <= now()
    {
        let notice = format!(
            "The code sent to {} expired. Send a new one.",
            pending.email
        );
        *state = State::SignedOut {
            notice: Some(notice),
        };
    }
}

/// Refuses to start a sign-in while signed in.
fn refuse_signed_in(state: &State) -> Result<(), Failure> {
    match state {
        State::SignedIn(session) => Err(Failure::new(
            FailureKind::InvalidRequest,
            format!(
                "This Machine is signed in to {} on {}. Sign out first.",
                session.saved.email, session.saved.server
            ),
        )),
        _ => Ok(()),
    }
}

/// Now, in milliseconds since the Unix epoch.
fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
