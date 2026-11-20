//! One Account this Machine is signed in to: its server, token and stream,
//! what its server last said of its Machines, and its push task.
//!
//! An `Account` lives from its sign-in, or the daemon's start, to its
//! sign-out; signing in again makes a new one with a new stream. Its token
//! never changes in between, so an answer about it applies as long as the
//! Account is still signed in.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use concierge_core::{AccountId, EmailAddress, MachineId};
use concierge_protocol::{AccountEntry, AccountKeyStatus, AccountMachine, SyncStatus};
use ensemblr_crypto::{AccountKey, RecoveryKey};
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::{MachineInfo, MachineToken};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::keys::{self, AccountKeys};
use super::saved::{Saved, SecretText};
use super::{Inner, Me, Signal, explain, lock, push};

/// An Account this Machine is signed in to.
pub(crate) struct Account {
    /// The Account.
    pub(crate) id: AccountId,
    /// Its stream in the store: the Machine id its server knows this
    /// Machine by (ADR 0097).
    pub(crate) stream: MachineId,
    email: EmailAddress,
    client: SyncClient,
    saved: Saved,
    /// The registry, which a push task tells when the server signs this
    /// Machine out.
    registry: Weak<Inner>,
    /// What the server last said.
    known: Mutex<Known>,
    /// What the Account's Machines are called, as the server last said, for
    /// the places that name a Machine without waiting on a request.
    names: Mutex<HashMap<MachineId, String>>,
    /// The push task, while signed in.
    push: Mutex<Option<JoinHandle<()>>>,
    /// Where [`Signal`]s go: the Account's sync engine reads them.
    signals: mpsc::UnboundedSender<Signal>,
    /// What the engine reads [`Signal`]s from, until it takes it.
    signals_rx: Mutex<Option<mpsc::UnboundedReceiver<Signal>>>,
    /// Set once this Machine signed out of the Account.
    gone: AtomicBool,
    /// Set while the user signs this Machine out of the Account here: the
    /// sign-out says why itself, so the server pushing that it signed the
    /// Machine out changes nothing.
    leaving: AtomicBool,
    /// The Account key and what comes of it, or `None` while the Account is
    /// locked here (ADR 0098).
    keys: Mutex<Option<Arc<AccountKeys>>>,
    /// The Account key wrapped with the Recovery key, as the server keeps
    /// it.
    wrapped_key: Mutex<Option<String>>,
    /// A Recovery key the user has to see once, in memory only.
    recovery: Mutex<Option<RecoveryKey>>,
    /// The Alias the user gave the Account here (ADR 0100).
    alias: Mutex<Option<String>>,
}

/// What the server last said about the Account, and how syncing goes.
#[derive(Default)]
struct Known {
    machines: Vec<MachineInfo>,
    /// Why the server couldn't be asked just now.
    problem: Option<String>,
    /// How replicating the log goes, as the sync engine last said.
    sync: Option<SyncStatus>,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("id", &self.id)
            .field("server", &self.saved.server)
            .field("stream", &self.stream)
            .finish_non_exhaustive()
    }
}

impl Account {
    /// The Account `saved` holds, if its server, id, stream and address all
    /// read.
    pub(super) fn new(registry: &Arc<Inner>, saved: Saved) -> Option<Arc<Self>> {
        let (signals, signals_rx) = mpsc::unbounded_channel();
        let keys = saved.key.as_ref().and_then(|key| {
            AccountKey::from_base64(&key.0)
                .inspect_err(|error| {
                    tracing::warn!(%error, server = %saved.server, "an Account's key doesn't read, so it is locked");
                })
                .ok()
                .map(|key| Arc::new(AccountKeys::new(key)))
        });
        let wrapped_key = saved.wrapped_key.clone();
        let alias = saved.alias.clone();
        Some(Arc::new(Self {
            id: saved.account_id()?,
            stream: saved.stream_id()?,
            email: EmailAddress::parse(&saved.email).ok()?,
            client: SyncClient::new(saved.address()?),
            saved,
            registry: Arc::downgrade(registry),
            known: Mutex::default(),
            names: Mutex::default(),
            push: Mutex::default(),
            signals,
            signals_rx: Mutex::new(Some(signals_rx)),
            gone: AtomicBool::new(false),
            leaving: AtomicBool::new(false),
            keys: Mutex::new(keys),
            wrapped_key: Mutex::new(wrapped_key),
            recovery: Mutex::default(),
            alias: Mutex::new(alias),
        }))
    }

    /// The Account key and what comes of it, or `None` while the Account is
    /// locked here.
    pub(crate) fn keys(&self) -> Option<Arc<AccountKeys>> {
        lock(&self.keys).clone()
    }

    /// The Account key wrapped with the Recovery key, as the server keeps
    /// it.
    pub(super) fn wrapped_key(&self) -> Option<String> {
        lock(&self.wrapped_key).clone()
    }

    /// The Account's public key, as the server handed it out at sign-in.
    pub(super) fn public_key(&self) -> Option<String> {
        self.saved.public_key.clone()
    }

    /// Takes the Account key the Recovery key opened.
    pub(super) fn unlock(&self, key: AccountKey) {
        *lock(&self.keys) = Some(Arc::new(AccountKeys::new(key)));
    }

    /// Keeps `recovery` to be shown once.
    pub(super) fn show_recovery_key(&self, recovery: RecoveryKey) {
        *lock(&self.recovery) = Some(recovery);
    }

    /// Takes `wrapped`, the Account key wrapped with the new Recovery key
    /// `recovery`, which is kept to be shown once.
    pub(super) fn replace_recovery_key(&self, wrapped: String, recovery: RecoveryKey) {
        *lock(&self.wrapped_key) = Some(wrapped);
        self.show_recovery_key(recovery);
    }

    /// The Alias the user gave the Account here.
    pub(super) fn alias(&self) -> Option<String> {
        lock(&self.alias).clone()
    }

    /// Takes `alias` as the Account's Alias, or none.
    pub(super) fn set_alias(&self, alias: Option<String>) {
        *lock(&self.alias) = alias;
    }

    /// Forgets the Recovery key waiting to be shown.
    pub(super) fn forget_recovery_key(&self) {
        lock(&self.recovery).take();
    }

    /// What `accounts.json` keeps of the Account now.
    pub(super) fn saved_now(&self) -> Saved {
        Saved {
            key: self
                .keys()
                .map(|keys| SecretText(keys::to_text(keys.key()))),
            wrapped_key: self.wrapped_key(),
            alias: self.alias(),
            ..self.saved.clone()
        }
    }

    /// What the clients see of the Account's keys.
    pub(super) fn key_status(&self) -> AccountKeyStatus {
        let keys = self.keys();
        let fingerprint = keys.as_ref().map_or_else(
            || {
                self.saved
                    .public_key
                    .as_deref()
                    .map(keys::fingerprint_of)
                    .unwrap_or_default()
            },
            |keys| keys.public().fingerprint(),
        );
        AccountKeyStatus {
            account: self.id,
            fingerprint,
            locked: keys.is_none(),
            recovery_key: lock(&self.recovery).as_ref().map(ToString::to_string),
        }
    }

    /// The Account's server.
    pub(crate) const fn client(&self) -> &SyncClient {
        &self.client
    }

    /// What this Machine signs its requests to the server with.
    pub(crate) const fn token(&self) -> &MachineToken {
        &self.saved.token
    }

    /// The address the Account is known by.
    pub(crate) const fn email(&self) -> &EmailAddress {
        &self.email
    }

    /// The Account by id and address.
    pub(crate) fn me(&self) -> Me {
        Me {
            account: self.id,
            email: self.email.clone(),
        }
    }

    /// Whether this Machine is still signed in to the Account.
    pub(crate) fn is_signed_in(&self) -> bool {
        !self.gone.load(Ordering::SeqCst)
    }

    /// Whether the user is signing this Machine out of the Account here.
    pub(crate) fn is_leaving(&self) -> bool {
        self.leaving.load(Ordering::SeqCst)
    }

    /// Marks the user signing this Machine out of the Account here, or
    /// giving that up.
    pub(super) fn set_leaving(&self, leaving: bool) {
        self.leaving.store(leaving, Ordering::SeqCst);
    }

    /// What the sync engine reads the Account's [`Signal`]s from. Taken
    /// once; `None` after that.
    pub(crate) fn take_signals(&self) -> Option<mpsc::UnboundedReceiver<Signal>> {
        lock(&self.signals_rx).take()
    }

    /// What the Account's Machines call `machine`, as the server last said;
    /// `None` for one it never listed.
    pub(crate) fn machine_name(&self, machine: MachineId) -> Option<String> {
        lock(&self.names).get(&machine).cloned()
    }

    /// Records how replicating the log goes, for Settings.
    pub(crate) fn set_sync(&self, status: SyncStatus) {
        lock(&self.known).sync = Some(status);
    }

    /// Asks the server for the Account's Machines. A server that says this
    /// Machine was signed out signs it out of the Account here too.
    pub(crate) async fn refresh(self: &Arc<Self>) {
        let answer = self.client.account(self.token()).await;
        if !self.is_signed_in() {
            return;
        }
        match answer {
            Ok(account) => {
                *lock(&self.names) = account
                    .machines
                    .iter()
                    .map(|machine| (machine.id, machine.name.clone()))
                    .collect();
                let mut known = lock(&self.known);
                known.machines = account.machines;
                known.problem = None;
            }
            Err(error) if error.is_signed_out() => {
                if let Some(registry) = self.registry.upgrade() {
                    registry.forget_elsewhere(self).await;
                }
            }
            Err(error) => {
                lock(&self.known).problem = Some(explain(&error, self.client.address()));
            }
        }
    }

    /// Whether the server's list, as it last said, has no Machine of the
    /// Account but this one, or was never read: what the Sign out dialog
    /// warns of as deleting the Account.
    pub(super) fn is_last_known(&self) -> bool {
        lock(&self.known)
            .machines
            .iter()
            .all(|machine| machine.id == self.stream)
    }

    /// Leaves `machine`, which was just signed out, out of the list.
    pub(super) fn drop_machine(&self, machine: MachineId) {
        lock(&self.known)
            .machines
            .retain(|known| known.id != machine);
    }

    /// What the clients see of the Account.
    pub(super) fn view(&self) -> AccountEntry {
        let locked = self.keys().is_none();
        let known = lock(&self.known);
        // A round that found the Account locked says so until the next one
        // ends, which after an unlock can be a whole first pull away.
        let sync = known.sync.clone().map(|sync| SyncStatus {
            problem: sync
                .problem
                .filter(|problem| locked || problem != keys::LOCKED),
            ..sync
        });
        AccountEntry {
            account: self.id,
            server: self.saved.server.clone(),
            email: self.saved.email.clone(),
            alias: self.alias(),
            machines: known
                .machines
                .iter()
                .map(|machine| AccountMachine {
                    id: machine.id,
                    name: machine.name.clone(),
                    this: machine.id == self.stream,
                    signed_in: machine.signed_in,
                    last_seen: machine.last_seen,
                })
                .collect(),
            problem: known
                .problem
                .clone()
                .or_else(|| locked.then(|| keys::LOCKED.to_owned())),
            sync,
            signed_out_elsewhere: false,
        }
    }

    /// Starts the push task, in place of any before it, and tells the
    /// engine to sync.
    pub(super) fn start_push(self: &Arc<Self>) {
        if !self.is_signed_in() {
            return;
        }
        let task = tokio::spawn(push::run(Arc::downgrade(self)));
        let previous = lock(&self.push).replace(task);
        if let Some(previous) = previous {
            previous.abort();
        }
        self.signal(Signal::SignedIn);
    }

    /// Stops the push task, unless it is the one asking.
    pub(super) fn stop_push(&self) {
        let Some(task) = lock(&self.push).take() else {
            return;
        };
        if tokio::task::try_id() != Some(task.id()) {
            task.abort();
        }
    }

    /// Marks the Account signed out, stops its push task and tells its
    /// engine.
    pub(super) fn retire(&self) {
        self.gone.store(true, Ordering::SeqCst);
        lock(&self.names).clear();
        self.stop_push();
        self.signal(Signal::SignedOut);
    }

    /// Tells the sync engine. Nobody listening is fine: a daemon in a test
    /// may run none.
    pub(super) fn signal(&self, signal: Signal) {
        let _unheard = self.signals.send(signal);
    }

    /// The registry, for the push task to sign the Account out with.
    pub(super) fn registry(&self) -> Option<Arc<Inner>> {
        self.registry.upgrade()
    }
}
