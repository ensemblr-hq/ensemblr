//! This Machine's Accounts on Sync servers (ADR 0065, 0070, 0097): sending
//! the code, signing in to one more Account and out of one, each Account's
//! Machines, and the push socket that hears when another Machine signs
//! this one out.
//!
//! A Machine signs in to any number of Accounts, at most one per Sync
//! server. Each keeps its own token, push socket and status, and has a
//! stream of its own in the store. The signed-in Accounts live in
//! `accounts.json` in the data directory ([`saved`]); a code on its way
//! lives in memory only, one at a time. No token ever reaches the log or the
//! history store.
//!
//! No request holds a lock while it waits on a server: each takes what the
//! call needs, lets go, and checks the Account is still signed in before it
//! applies the answer, so a slow server stalls neither Settings nor a
//! sign-out, nor the other Accounts.

mod alias;
mod away;
mod keys;
mod last;
mod migrate;
mod push;
pub(crate) mod reach;
mod saved;
mod sign_in;
mod state;
mod words;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fmt, mem};

use concierge_core::{AccountChoice, AccountId, EmailAddress, MachineId, TaskId};
use concierge_protocol::{
    AccountAlias, AccountKeyRequest, AccountsStatus, Failure, FailureKind, Request, Response,
};
use ensemblr_socket::tasks::Tasks;
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{ErrorKind, Push};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use keys::Made;
pub(crate) use keys::{AccountKeys, LOCKED};
pub(crate) use migrate::migrate;
use saved::Saved;
pub(crate) use state::Account;
pub(crate) use words::explain;
use words::{invalid, not_told, sync_failure};

use concierge_store::Thing;

use crate::store::StoreHandle;

/// What a Machine signed out from elsewhere is told.
pub(crate) const SIGNED_OUT_ELSEWHERE: &str = "Another Machine of the Account, or the Sync \
    server's operator, signed this Machine out of an Account. Its Tasks and Projects stay here, \
    unsent changes included, but don't sync until you sign in again.";

/// The meta key, one per Account (`sync::account_key`), set while this
/// Machine drops what an Account it signed out of holds here. Only an
/// Account marked so loses its stream when the daemon finds it missing
/// from `accounts.json` (ADR 0097): one missing for any other reason, as a
/// file that couldn't be read, keeps its events.
pub(crate) const LEAVING_KEY: &str = "account-leaving";

/// What a daemon whose `accounts.json` couldn't be read says.
const UNREADABLE: &str = "Concierge couldn't read the Accounts this Machine is signed in to, so \
    none of them syncs. Their Tasks and Projects stay on this Machine.";

/// What a daemon that left Accounts in `accounts.json` out says.
const LEFT_OUT: &str = "Concierge couldn't read some of the Accounts this Machine is signed in \
    to, so they don't sync. Their Tasks and Projects stay on this Machine.";

/// Why a locked Account that holds things here isn't signed out: nothing
/// it holds reached its server, so signing out would delete it for good.
const LOCKED_THINGS: &str = "This Account is locked on this Machine, so nothing it holds here \
    reached its server, and signing out would delete it. Enter its Recovery key, or move its \
    Tasks, Projects and Automations to another Account or to This Machine only first.";

/// What a sign-out is refused with when the server lists no other Machine
/// of the Account now, though it did when this Machine last asked: the Sign
/// out dialog, shown from that list, didn't say the Account goes with it.
const NOW_LAST: &str = "This is now the Account's last Machine: the others signed out. Signing \
    out deletes the Account and everything it holds on the Sync server. Sign out again to do \
    that anyway.";

/// How long a sign-out waits for the server's list of the Account's
/// Machines before it goes by the one it has.
const MACHINES_PATIENCE: std::time::Duration = std::time::Duration::from_secs(2);

/// What a sign-out that was the Account's last Machine is told.
const ACCOUNT_DELETED: &str = "Signed out. This was the Account's last Machine, so the Sync \
    server deleted the Account.";

/// What an Account tells its sync engine (ADR 0073).
#[derive(Debug)]
pub(crate) enum Signal {
    /// This Machine is signed in and the Account's push task started: sync.
    SignedIn,
    /// This Machine signed out of the Account, or the server signed it out:
    /// drop what the Account holds here, and stop.
    SignedOut,
    /// The push socket is open: the server may have pushed things this
    /// Machine missed while it wasn't.
    SocketOpened,
    /// The server pushed something other than a sign-out.
    Pushed(Push),
}

/// An Account this Machine is signed in to, by id and address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Me {
    /// The Account.
    pub(crate) account: AccountId,
    /// The address it is known by.
    pub(crate) email: EmailAddress,
}

/// Every Account this Machine is signed in to.
pub(crate) struct Accounts {
    inner: Arc<Inner>,
}

/// What the push tasks and the sign-in in flight share with the requests.
struct Inner {
    /// `accounts.json`.
    file: PathBuf,
    /// The daemon's detached tasks, which a sign-out runs as.
    tasks: Tasks,
    /// The store, which makes each Account's stream.
    store: StoreHandle,
    /// The signed-in Accounts, the earliest signed in first.
    list: Mutex<Vec<Arc<Account>>>,
    /// The code on its way and what the user should know. Held only between
    /// reading it and writing it, never across a call to a server.
    sign_in: tokio::sync::Mutex<SignIn>,
    /// Held by a code being sent or a sign-in, so two of them take turns.
    attempts: tokio::sync::Mutex<()>,
    /// Held while `accounts.json` is written, so two writes can't cross.
    saving: tokio::sync::Mutex<()>,
    /// The entries of `accounts.json` this daemon couldn't load, written
    /// back as they were each time the file is written, so none is lost.
    kept: Mutex<Vec<Saved>>,
    /// The Accounts another Machine or the server's operator signed this
    /// Machine out of, kept until the user signs in again or removes them
    /// ([`away`]).
    away: Mutex<Vec<Saved>>,
    /// The Tasks a sign-in that took a stream over folded again, for the
    /// daemon to tell their actors ([`Accounts::take_taken_over`]).
    taken_over: Mutex<Vec<TaskId>>,
    /// Set when `accounts.json` couldn't be read nor moved aside: it is
    /// never written over then.
    frozen: AtomicBool,
    /// The id the next code gets.
    next_id: AtomicU64,
    /// Set once the daemon stops: no push task starts after it.
    stopped: AtomicBool,
    /// Where each Account that signs in or is loaded goes: the sync
    /// engines start one engine for each.
    added: mpsc::UnboundedSender<Arc<Account>>,
    /// What the sync engines read `added` from, until they take it.
    added_rx: Mutex<Option<mpsc::UnboundedReceiver<Arc<Account>>>>,
}

/// The sign-in on its way, and what the last sign-in or sign-out left to
/// say.
#[derive(Default)]
struct SignIn {
    pending: Option<Pending>,
    notice: Option<String>,
    /// The keys of the last sign-in that got no good answer. The server may
    /// have made the Account with them before the reply was lost, and then
    /// they hold the Account's only Recovery key.
    unanswered: Option<Unanswered>,
}

/// Keys a Machine made for a new Account whose sign-in got no good answer,
/// and which sign-in they were for.
struct Unanswered {
    server: ServerAddress,
    email: EmailAddress,
    made: Made,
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

impl fmt::Debug for Accounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Accounts")
            .field("file", &self.inner.file)
            .finish_non_exhaustive()
    }
}

impl Accounts {
    /// The Accounts `file` holds. A file that can't be read is logged and
    /// counts as none. Each one's push socket opens with
    /// [`Accounts::resume`]. A sign-out runs as one of `tasks`.
    pub(crate) fn load(file: PathBuf, store: StoreHandle, tasks: Tasks) -> Self {
        let (saved, broken, mut problem, frozen) = match saved::read_all(&file) {
            Ok((valid, broken)) => {
                let problem = (!broken.is_empty()).then(|| LEFT_OUT.to_owned());
                (valid, broken, problem, false)
            }
            Err(error) => {
                tracing::error!(%error, file = %file.display(), "couldn't read the signed-in Accounts");
                let frozen = match saved::set_aside(&file) {
                    Ok(aside) => {
                        tracing::warn!(aside = %aside.display(), "set the unreadable Accounts file aside");
                        false
                    }
                    Err(error) => {
                        tracing::error!(%error, file = %file.display(), "couldn't set the unreadable Accounts file aside, so it is never written over");
                        true
                    }
                };
                (Vec::new(), Vec::new(), Some(UNREADABLE.to_owned()), frozen)
            }
        };
        let (added, added_rx) = mpsc::unbounded_channel();
        let inner = Arc::new(Inner {
            file,
            tasks,
            store,
            list: Mutex::default(),
            sign_in: tokio::sync::Mutex::default(),
            attempts: tokio::sync::Mutex::new(()),
            saving: tokio::sync::Mutex::new(()),
            kept: Mutex::new(broken),
            away: Mutex::default(),
            taken_over: Mutex::default(),
            frozen: AtomicBool::new(frozen),
            next_id: AtomicU64::new(1),
            stopped: AtomicBool::new(false),
            added,
            added_rx: Mutex::new(Some(added_rx)),
        });
        for saved in saved {
            if saved.signed_out_elsewhere {
                lock(&inner.away).push(saved);
                continue;
            }
            if let Some(account) = Account::new(&inner, saved.clone()) {
                inner.add(account);
            } else {
                tracing::warn!(server = %saved.server, "left out an Account that couldn't be read");
                lock(&inner.kept).push(saved);
                problem.get_or_insert_with(|| LEFT_OUT.to_owned());
            }
        }
        if let Some(problem) = problem
            && let Ok(mut sign_in) = inner.sign_in.try_lock()
        {
            sign_in.notice = Some(problem);
        }
        Self { inner }
    }

    /// Leaves `notice` for Settings to show, unless another waits there.
    pub(crate) async fn note(&self, notice: String) {
        self.inner.sign_in.lock().await.notice.get_or_insert(notice);
    }

    /// What the sync engines learn of each Account from: every one loaded
    /// and every one signed in to after. Taken once; `None` after that.
    pub(crate) fn take_added(&self) -> Option<mpsc::UnboundedReceiver<Arc<Account>>> {
        lock(&self.inner.added_rx).take()
    }

    /// Every Account this Machine is signed in to, the earliest first.
    pub(crate) fn all(&self) -> Vec<Arc<Account>> {
        lock(&self.inner.list).clone()
    }

    /// The Account `account`, if this Machine is signed in to it.
    pub(crate) fn get(&self, account: AccountId) -> Option<Arc<Account>> {
        lock(&self.inner.list)
            .iter()
            .find(|known| known.id == account)
            .cloned()
    }

    /// What the user calls `choice` here: an Account by its Alias, else by
    /// its email address, and This Machine only by that name.
    pub(crate) fn name_of(&self, choice: AccountChoice) -> String {
        match choice {
            AccountChoice::ThisMachineOnly => "This Machine only".to_owned(),
            AccountChoice::Account(account) => match self.get(account) {
                Some(known) => known.alias().unwrap_or_else(|| known.email().to_string()),
                None => self
                    .away_email(account)
                    .unwrap_or_else(|| "that Account".to_owned()),
            },
        }
    }

    /// The Account of `choice`, if it names one this Machine is signed in
    /// to; `None` for This Machine only.
    pub(crate) fn of(&self, choice: AccountChoice) -> Option<Arc<Account>> {
        match choice {
            AccountChoice::Account(account) => self.get(account),
            AccountChoice::ThisMachineOnly => None,
        }
    }

    /// The first Account this Machine signed in to, or This Machine only
    /// when there is none: the Default Account until the user picks one
    /// (ADR 0097; see `remembered::account`).
    pub(crate) fn default_choice(&self) -> AccountChoice {
        lock(&self.inner.list)
            .first()
            .map_or(AccountChoice::ThisMachineOnly, |account| {
                AccountChoice::Account(account.id)
            })
    }

    /// What the Machines of this Machine's Accounts call `machine`, as their
    /// servers last said; `None` for one none of them listed.
    pub(crate) fn machine_name(&self, machine: MachineId) -> Option<String> {
        lock(&self.inner.list)
            .iter()
            .find_map(|account| account.machine_name(machine))
    }

    /// The server said the Account signed in under `account` isn't: this
    /// Machine forgets it, if it still holds it.
    pub(crate) async fn signed_out(&self, account: &Arc<Account>) {
        self.inner.forget_elsewhere(account).await;
    }

    /// Opens each Account's push socket. Call it once the daemon runs.
    pub(crate) fn resume(&self) {
        for account in self.all() {
            self.inner.start_push(&account);
        }
    }

    /// Closes every push socket for good, as the daemon stops.
    pub(crate) fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
        for account in self.all() {
            account.stop_push();
        }
    }

    /// Every Account with its Machines, the servers asked first, all at
    /// once, and the sign-in on its way.
    pub(crate) async fn status(&self) -> AccountsStatus {
        let mut refreshing = JoinSet::new();
        for account in self.all() {
            refreshing.spawn(async move { account.refresh().await });
        }
        while let Some(refreshed) = refreshing.join_next().await {
            if let Err(error) = refreshed {
                tracing::error!(%error, "asking a Sync server for its Account's Machines failed");
            }
        }
        self.view().await
    }

    /// What the clients see now, asking no server.
    async fn view(&self) -> AccountsStatus {
        let mut sign_in = self.inner.sign_in.lock().await;
        expire(&mut sign_in);
        AccountsStatus {
            accounts: self
                .all()
                .iter()
                .map(|account| account.view())
                .chain(self.away_views())
                .collect(),
            signing_in: sign_in
                .pending
                .as_ref()
                .map(|pending| concierge_protocol::PendingSignIn {
                    server: pending.client.address().to_string(),
                    email: pending.email.to_string(),
                    new_account: pending.new_account,
                    expires_at: pending.expires_at,
                }),
            notice: sign_in.notice.clone(),
        }
    }

    /// Has the server at `server` mail a code to `email`, for one more
    /// Account. A code already waiting is replaced.
    pub(crate) async fn send_code(
        &self,
        server: &str,
        email: &str,
    ) -> Result<AccountsStatus, Failure> {
        let _attempt = self.inner.attempts.lock().await;
        let address = ServerAddress::parse(server).map_err(|error| invalid(&error))?;
        let email = EmailAddress::parse(email).map_err(|error| invalid(&error))?;
        self.inner.refuse_second(&address)?;
        self.inner.refuse_beside_away(&address, &email)?;
        let client = SyncClient::new(address);
        let fail = |error: ensemblr_sync::client::SyncError| sync_failure(&error, client.address());
        client.server_info().await.map_err(fail)?;
        let sent = client.request_code(&email).await.map_err(fail)?;
        let expires_at = now() + i64::from(sent.expires_in_seconds) * 1000;
        self.inner.refuse_second(client.address())?;
        let mut sign_in = self.inner.sign_in.lock().await;
        // `unanswered` stays: a code for the same server and email may need it.
        sign_in.pending = Some(Pending {
            id: self.inner.next_id.fetch_add(1, Ordering::SeqCst),
            client,
            email,
            new_account: sent.new_account,
            expires_at,
        });
        sign_in.notice = None;
        drop(sign_in);
        Ok(self.view().await)
    }

    /// Signs in with the code that is waiting. The sign-in and the save of
    /// its token run in a task of their own, so a client that goes away
    /// mid-request can't lose a token the server already issued.
    pub(crate) async fn sign_in(&self, code: &str) -> Result<AccountsStatus, Failure> {
        // A client that closes mid-sign-in drops this guard while the
        // detached completion still runs. The end state matches the server,
        // which issued the token.
        self.sign_in_with(code, None).await
    }

    /// [`Accounts::sign_in`] with `code`, to an Account that exists when its
    /// `recovery_key` is given (ADR 0098).
    ///
    /// # Errors
    ///
    /// What the sign-in was refused with.
    async fn sign_in_with(
        &self,
        code: &str,
        recovery_key: Option<&str>,
    ) -> Result<AccountsStatus, Failure> {
        let _attempt = self.inner.attempts.lock().await;
        let account = Arc::clone(&self.inner).sign_in(code, recovery_key).await?;
        account.refresh().await;
        Ok(self.view().await)
    }

    /// Forgets the code that is waiting, if one is.
    pub(crate) async fn cancel_sign_in(&self) -> AccountsStatus {
        let mut sign_in = self.inner.sign_in.lock().await;
        sign_in.pending = None;
        sign_in.notice = None;
        drop(sign_in);
        self.view().await
    }

    /// Signs this Machine out of `account`, on the server and here, and
    /// answers where the Accounts stand then. With `force`, a server that
    /// can't be reached, or isn't a Sync server any more, or refuses, doesn't
    /// keep the Account here: it is forgotten anyway, with a notice that the
    /// server wasn't told, as the user was told it would cost. A server that
    /// no longer has this Machine counts as signed out. When the push socket
    /// hears of the sign-out first, the notice is still left, as this Machine
    /// asked for it.
    ///
    /// The list of Machines is read again first: the one only a socket that
    /// opens refreshes may be hours old, and the last Machine's sign-out
    /// deletes the Account on the server.
    pub(crate) async fn sign_out(
        &self,
        account: AccountId,
        force: bool,
    ) -> Result<AccountsStatus, Failure> {
        let account = self.signed_in(account)?;
        if !force && account.keys().is_none() && self.holds_things(account.id).await? {
            return Err(Failure::new(FailureKind::InvalidRequest, LOCKED_THINGS));
        }
        let warned = account.is_last_known();
        if tokio::time::timeout(MACHINES_PATIENCE, account.refresh())
            .await
            .is_err()
        {
            tracing::warn!(account = %account.id, "the server didn't list the Account's Machines in time; signing out by the list this Machine has");
        }
        if !warned && account.is_last_known() {
            return Err(Failure::new(FailureKind::InvalidRequest, NOW_LAST));
        }
        let inner = Arc::clone(&self.inner);
        match self
            .inner
            .tasks
            .spawn(async move { inner.leave(&account, force).await })
            .await
        {
            Ok(Some(left)) => left?,
            ended => {
                let error = ended.err();
                tracing::error!(?error, "the sign-out stopped");
                return Err(Failure::new(FailureKind::Internal, "The sign-out stopped."));
            }
        }
        Ok(self.view().await)
    }

    /// Whether a Task, Project or Automation lives in `account` here.
    async fn holds_things(&self, account: AccountId) -> Result<bool, Failure> {
        let choice = AccountChoice::Account(account);
        let lives_there = move |reader: &concierge_store::Reader, thing: Thing| {
            reader.home(&thing).map(|home| home == Some(choice))
        };
        self.inner
            .store
            .read(move |reader| {
                for summary in reader.tasks()? {
                    if lives_there(reader, Thing::Task(summary.task.id()))? {
                        return Ok(true);
                    }
                }
                for project in reader.projects()? {
                    if lives_there(reader, Thing::Project(project.id()))? {
                        return Ok(true);
                    }
                }
                for automation in reader.automations()? {
                    if lives_there(reader, Thing::Automation(automation.id()))? {
                        return Ok(true);
                    }
                }
                Ok(false)
            })
            .await
            .map_err(|error| {
                tracing::error!(%error, %account, "couldn't read what an Account holds here");
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't read what the Account holds here. ({error})"),
                )
            })
    }

    /// Signs `machine` out of `account`; this Machine's own stream signs it
    /// out as [`Accounts::sign_out`] does.
    pub(crate) async fn sign_out_machine(
        &self,
        account: AccountId,
        machine: MachineId,
    ) -> Result<AccountsStatus, Failure> {
        let account = self.signed_in(account)?;
        if machine == account.stream {
            return self.sign_out(account.id, false).await;
        }
        if let Err(error) = account
            .client()
            .sign_out_machine(account.token(), machine)
            .await
        {
            if error.is_signed_out() {
                self.signed_out(&account).await;
                return Err(Failure::new(FailureKind::SyncServer, SIGNED_OUT_ELSEWHERE));
            }
            return Err(sync_failure(&error, account.client().address()));
        }
        tracing::info!(%machine, "signed a Machine out of an Account");
        account.drop_machine(machine);
        account.refresh().await;
        Ok(self.view().await)
    }

    /// The Account `account`, or what a request about one this Machine isn't
    /// signed in to fails with.
    fn signed_in(&self, account: AccountId) -> Result<Arc<Account>, Failure> {
        self.get(account).ok_or_else(|| {
            Failure::new(
                FailureKind::InvalidRequest,
                "This Machine isn't signed in to that Account.",
            )
        })
    }
}

/// Whether `request` is about this Machine's Accounts, for [`answer`].
pub(crate) const fn is_account(request: &Request) -> bool {
    matches!(
        request,
        Request::Accounts
            | Request::SendAccountCode { .. }
            | Request::SignInAccount { .. }
            | Request::CancelAccountSignIn
            | Request::SignOutAccount { .. }
            | Request::SignOutMachine { .. }
            | Request::SetAccountAlias(_)
            | Request::AccountKey(_)
    )
}

/// Answers a request about this Machine's Accounts, each with where they
/// stand afterwards: their keys for a request about keys (ADR 0098), the
/// Accounts for the others.
pub(crate) async fn answer(accounts: &Accounts, request: Request) -> Result<Response, Failure> {
    let Request::AccountKey(request) = request else {
        return answer_status(accounts, request).await;
    };
    let keys = match request {
        AccountKeyRequest::SignInAccountWithKey { code, recovery_key } => {
            let status = accounts.sign_in_with(&code, Some(&recovery_key)).await?;
            return Ok(Response::Accounts {
                status: Box::new(status),
            });
        }
        AccountKeyRequest::UnlockAccount {
            account,
            recovery_key,
        } => accounts.unlock(account, &recovery_key).await?,
        AccountKeyRequest::AccountKeys => accounts.keys_status(),
        AccountKeyRequest::RecoveryKeySeen { account } => accounts.recovery_key_seen(account)?,
        AccountKeyRequest::NewRecoveryKey { account } => accounts.new_recovery_key(account).await?,
    };
    Ok(Response::AccountKeys { keys })
}

/// Answers a request about this Machine's Accounts with where they stand.
async fn answer_status(accounts: &Accounts, request: Request) -> Result<Response, Failure> {
    let status = match request {
        Request::SendAccountCode { server, email } => accounts.send_code(&server, &email).await?,
        Request::SignInAccount { code } => accounts.sign_in(&code).await?,
        Request::CancelAccountSignIn => accounts.cancel_sign_in().await,
        Request::SignOutAccount { account, force } => accounts.sign_out(account, force).await?,
        Request::SignOutMachine { account, machine } => {
            accounts.sign_out_machine(account, machine).await?
        }
        Request::SetAccountAlias(AccountAlias { account, alias }) => {
            accounts.set_alias(account, alias.as_deref()).await?
        }
        // `Accounts`, the one request about them left.
        _ => accounts.status().await,
    };
    Ok(Response::Accounts {
        status: Box::new(status),
    })
}

impl Inner {
    /// Takes `account` out of the signed-in ones and answers whether it was
    /// among them. The caller holds `sign_in`, so no client sees it gone
    /// without the notice that says why.
    fn unlist(&self, account: &Arc<Account>) -> bool {
        let mut list = lock(&self.list);
        let before = list.len();
        list.retain(|known| !Arc::ptr_eq(known, account));
        list.len() != before
    }

    /// Adds `account` to the signed-in ones and tells the sync engines.
    fn add(&self, account: Arc<Account>) {
        lock(&self.list).push(Arc::clone(&account));
        // Nobody listening is fine: a daemon in a test may run no engine.
        let _unheard = self.added.send(account);
    }

    /// Starts `account`'s push task, unless the daemon stops.
    fn start_push(&self, account: &Arc<Account>) {
        if self.stopped.load(Ordering::SeqCst) {
            return;
        }
        account.start_push();
    }

    /// Refuses a second Account on `server` (ADR 0097).
    fn refuse_second(&self, server: &ServerAddress) -> Result<(), Failure> {
        let list = lock(&self.list);
        match list
            .iter()
            .find(|account| account.client().address() == server)
        {
            Some(account) => Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "This Machine is signed in to {} on {server} already, and a Machine has one \
                     Account per Sync server. Sign out of it first to sign in as someone else \
                     there.",
                    account.email()
                ),
            )),
            None => Ok(()),
        }
    }

    /// Tells the server this Machine leaves `account` and forgets the
    /// Account here, for [`Accounts::sign_out`], which says what `force`
    /// does. It runs in a task of its own there, so a client that goes away
    /// mid-request can't leave an Account the server signed out listed here.
    ///
    /// # Errors
    ///
    /// The server's refusal, without `force`; the Account then stays.
    async fn leave(&self, account: &Arc<Account>, force: bool) -> Result<(), Failure> {
        account.set_leaving(true);
        let answer = account
            .client()
            .sign_out_machine(account.token(), account.stream)
            .await;
        let notice = match answer {
            Ok(true) => Some(ACCOUNT_DELETED.to_owned()),
            Ok(false) => None,
            Err(error) if error.is_signed_out() || error.kind() == Some(ErrorKind::NotFound) => {
                None
            }
            Err(error) if force => Some(not_told(&error, account.client().address())),
            Err(error) => {
                account.set_leaving(false);
                return Err(sync_failure(&error, account.client().address()));
            }
        };
        tracing::info!(account = %account.id, told = !force, "signed out of an Account");
        if !self.forget(account, notice.clone()).await {
            self.sign_in.lock().await.notice = notice;
        }
        Ok(())
    }

    /// Keeps `account`, which the server says this Machine isn't signed in
    /// to any more, as signed out elsewhere, with a notice saying so
    /// ([`away`]); unless the user is signing out of it here, which says
    /// why itself.
    async fn forget_elsewhere(&self, account: &Arc<Account>) {
        if account.is_leaving() {
            return;
        }
        self.park(account).await;
    }

    /// Forgets `account` here: takes it out of `accounts.json`, stops its
    /// push task and tells its engine, which drops what the Account holds on
    /// this Machine. Leaves `notice`. Returns whether this Machine still
    /// held it.
    ///
    /// Under the lock `view` reads the Accounts with: no client sees the
    /// Account gone without the notice that says why. Before `accounts.json`
    /// drops it: a daemon that stops in between finishes the sign-out at its
    /// next start, and only then.
    async fn forget(&self, account: &Arc<Account>, notice: Option<String>) -> bool {
        let held = {
            let mut sign_in = self.sign_in.lock().await;
            let held = self.unlist(account);
            if held {
                sign_in.notice = notice;
            }
            held
        };
        if !held {
            return false;
        }
        let leaving = vec![(
            crate::sync::account_key(LEAVING_KEY, account.id),
            "1".to_owned(),
        )];
        if let Err(error) = self.store.append_with_meta(Vec::new(), leaving).await {
            tracing::warn!(%error, account = %account.id, "couldn't note that this Machine leaves an Account");
        }
        account.retire();
        self.save().await;
        true
    }

    /// Writes the signed-in Accounts to `accounts.json`, logging a failure.
    async fn save(&self) -> bool {
        let _saving = self.saving.lock().await;
        if self.frozen.load(Ordering::SeqCst) {
            tracing::error!(file = %self.file.display(), "didn't write the signed-in Accounts over a file that couldn't be read");
            return false;
        }
        let accounts: Vec<Saved> = lock(&self.list)
            .iter()
            .map(|account| account.saved_now())
            .chain(lock(&self.kept).iter().cloned())
            .chain(lock(&self.away).iter().cloned())
            .collect();
        let file = self.file.clone();
        let written = tokio::task::spawn_blocking(move || saved::write(&file, &accounts)).await;
        match written {
            Ok(Ok(())) => true,
            Ok(Err(error)) => {
                tracing::error!(%error, file = %self.file.display(), "couldn't save the signed-in Accounts");
                false
            }
            Err(error) => {
                tracing::error!(%error, "saving the signed-in Accounts stopped");
                false
            }
        }
    }
}

/// Drops a code that has stopped working, saying so.
fn expire(sign_in: &mut SignIn) {
    if let Some(pending) = &sign_in.pending
        && pending.expires_at <= now()
    {
        let notice = format!(
            "The code sent to {} expired. Send a new one.",
            pending.email
        );
        sign_in.pending = None;
        sign_in.notice = Some(notice);
    }
}

/// Takes the code waiting out of `sign_in`, if it is still `id`.
fn take_pending(sign_in: &mut SignIn, id: u64) -> Option<Pending> {
    match &sign_in.pending {
        Some(pending) if pending.id == id => mem::take(&mut sign_in.pending),
        _ => None,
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
