//! Builder A: the sync engine. One round runner per daemon, while signed
//! in: a round when the push socket opens, on `Push::Events`, a second
//! after this Machine writes, when a part asks ([`SyncPort::round`]), and
//! every five minutes, never two at once, with backoff after a failure;
//! and the [`SyncPort`] the lease and the hand-over use. Pulled events are
//! opened (`envelope`), inserted with the store's `ingest` and folded
//! again; a Workspace with no worktree here is kept apart from the records,
//! for its lease view ([`remote`]).
//!
//! [`SyncPort`]: super::port::SyncPort

mod meta;
mod port;
pub(super) mod remote;
mod round;
mod runner;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use ensemblr_core::MachineId;
use ensemblr_crypto::{AccountKey, CollaboratorKeyPair};
use ensemblr_event::BlobHash;
use ensemblr_protocol::{
    AccountView, Failure, MachineApp, MachineView, Response, SyncOverview, SyncResponse, SyncStatus,
};
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::{App, MachineInfo, MachineToken, Push};
use tokio::sync::{Mutex as AsyncMutex, broadcast};
use tokio::task::AbortHandle;

use super::account::AccountFile;
use super::feed;
use crate::config::Config;
use crate::shared::Shared;
use crate::state::lock;

pub(crate) use meta::{meta_get, meta_set};
pub(crate) use round::round;

/// The largest file a server that doesn't say takes: its default.
pub(super) const DEFAULT_MAX_FILE: u64 = 100 * 1024 * 1024;

/// The engine's state in `Shared.sync`.
#[derive(Debug)]
pub(crate) struct Engine {
    /// Where the Account file is.
    account_file: PathBuf,
    /// The daemon, once it started, for what runs without a request.
    shared: OnceLock<Weak<Shared>>,
    state: Mutex<Inner>,
    /// Held while a round runs, so one runs at a time.
    rounds: AsyncMutex<()>,
    /// The push socket's word of other Machines' leases, for the lease.
    turns: broadcast::Sender<Push>,
}

/// What the engine knows, behind a lock no one holds across an await.
#[derive(Debug)]
struct Inner {
    session: Option<Arc<Session>>,
    /// The code this Machine asked for, until it signs in with it.
    pending: Option<Pending>,
    status: SyncStatus,
    /// The Account's Machines, both apps', as the server last listed them.
    machines: Vec<MachineInfo>,
    /// Whether anything is shared with or by the Account.
    shares: bool,
    /// How far the server holds this Machine's own events, once a round
    /// said.
    yours: Option<u64>,
    /// The round runner and the push socket while signed in.
    tasks: Vec<AbortHandle>,
    remote: remote::Remote,
    /// The Workspace each blob another Account's event named is in, so a
    /// download can ask for that Account's copy (ADR 0086).
    blob_subjects: HashMap<BlobHash, uuid::Uuid>,
}

/// A Machine signed in to its Account.
#[derive(Debug)]
pub(super) struct Session {
    pub(super) client: SyncClient,
    pub(super) token: MachineToken,
    pub(super) file: AccountFile,
    pub(super) key: AccountKey,
    pub(super) pair: CollaboratorKeyPair,
    /// The most bytes of one file the server takes.
    pub(super) max_file: AtomicU64,
    /// Whether a round asked the server what it is since this session
    /// began.
    pub(super) checked: AtomicBool,
}

/// A code mailed to sign in with.
#[derive(Debug, Clone)]
pub(super) struct Pending {
    pub(super) server: String,
    pub(super) email: ensemblr_core::EmailAddress,
    pub(super) new_account: bool,
}

impl Engine {
    /// The engine of a daemon that runs with `config`: its Account file is
    /// in `config.places`' data directory.
    pub(super) fn new(config: &Config) -> Self {
        Self {
            account_file: config.places.data_dir.join("account.json"),
            shared: OnceLock::new(),
            state: Mutex::new(Inner {
                session: None,
                pending: None,
                status: SyncStatus::SignedOut,
                machines: Vec::new(),
                shares: false,
                yours: None,
                tasks: Vec::new(),
                remote: remote::Remote::default(),
                blob_subjects: HashMap::new(),
            }),
            rounds: AsyncMutex::new(()),
            turns: broadcast::Sender::new(64),
        }
    }

    /// The Account file's place.
    pub(super) fn account_file(&self) -> &std::path::Path {
        &self.account_file
    }

    /// The session, while signed in.
    pub(super) fn session(&self) -> Option<Arc<Session>> {
        lock(&self.state).session.clone()
    }

    /// Where sync stands.
    pub(crate) fn status(&self) -> SyncStatus {
        lock(&self.state).status
    }

    /// Other Machines' leases starting and ending, as the server pushes
    /// them (`TurnStarted`, `TurnEnded`), for the lease to follow.
    #[expect(dead_code, reason = "C's lease follows it")]
    pub(crate) fn turn_pushes(&self) -> broadcast::Receiver<Push> {
        self.turns.subscribe()
    }

    pub(super) fn pending(&self) -> Option<Pending> {
        lock(&self.state).pending.clone()
    }

    pub(super) fn set_pending(&self, pending: Pending) {
        lock(&self.state).pending = Some(pending);
    }

    /// How many of this Machine's events the server doesn't hold yet, of
    /// `last`, the highest it wrote.
    pub(super) fn unsent(&self, last: u64) -> u64 {
        last.saturating_sub(lock(&self.state).yours.unwrap_or(0))
    }

    /// The Workspace another Account's event named the blob `name` in.
    pub(super) fn blob_subject(&self, name: &BlobHash) -> Option<uuid::Uuid> {
        lock(&self.state).blob_subjects.get(name).copied()
    }

    /// Notes the Workspace each of `blobs` is in.
    pub(super) fn note_blobs(&self, blobs: impl IntoIterator<Item = (BlobHash, uuid::Uuid)>) {
        lock(&self.state).blob_subjects.extend(blobs);
    }

    fn with<T>(&self, work: impl FnOnce(&mut Inner) -> T) -> T {
        work(&mut lock(&self.state))
    }

    /// The daemon, if it still runs.
    fn shared(&self) -> Option<Arc<Shared>> {
        self.shared.get().and_then(Weak::upgrade)
    }
}

/// Now, in milliseconds since the Unix epoch.
pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// `Sync(Overview)`, after a round when `round_first`.
pub(super) async fn overview(shared: &Arc<Shared>, round_first: bool) -> Result<Response, Failure> {
    if round_first && shared.sync.engine.session().is_some() {
        // A round that fails says so in the status the overview carries.
        if let Err(problem) = round(shared).await {
            tracing::info!(%problem, "a sync round asked for didn't finish");
        }
    }
    Ok(Response::Sync(SyncResponse::Overview {
        overview: overview_now(shared),
    }))
}

/// Where sync stands now, with the Account and every Workspace's view.
pub(super) fn overview_now(shared: &Shared) -> SyncOverview {
    SyncOverview {
        status: shared.sync.engine.status(),
        account: account_view(&shared.sync.engine),
        workspaces: feed::views(shared),
    }
}

/// This Machine's Account, while signed in.
pub(super) fn account_view(engine: &Engine) -> Option<AccountView> {
    engine.with(|inner| {
        let session = inner.session.as_ref()?;
        Some(AccountView {
            server: session.file.server.clone(),
            email: session.file.email.clone(),
            fingerprint: session.pair.public().fingerprint(),
            this_machine: session.file.machine,
            machines: inner.machines.iter().map(machine_view).collect(),
        })
    })
}

/// A Machine of this Account, as the lease and Settings show it.
pub(super) fn machine_view(machine: &MachineInfo) -> MachineView {
    MachineView {
        id: machine.id,
        name: machine.name.clone(),
        app: match machine.app {
            App::Concierge => MachineApp::Concierge,
            App::Ensemblr => MachineApp::Ensemblr,
        },
        email: None,
    }
}

/// Sets where sync stands and tells the feed, if it changed.
pub(super) fn set_status(shared: &Shared, status: SyncStatus) {
    let changed = shared.sync.engine.with(|inner| {
        let changed = inner.status != status;
        inner.status = status;
        changed
    });
    if changed {
        feed::status_changed(shared);
    }
}

/// Signs this Machine in with `session`: keeps it, folds the Workspaces
/// that have no worktree here, and starts the rounds.
pub(super) fn signed_in(shared: &Arc<Shared>, session: Session, machines: Vec<MachineInfo>) {
    let session = Arc::new(session);
    let tasks = runner::spawn(shared, &session);
    let engine = &shared.sync.engine;
    let old = engine.with(|inner| {
        inner.session = Some(session);
        inner.pending = None;
        inner.machines = machines;
        std::mem::replace(&mut inner.tasks, tasks)
    });
    for task in old {
        task.abort();
    }
    remote::load(shared);
    set_status(shared, SyncStatus::Syncing);
}

/// Keeps the Account's Machines as the server lists them, telling the feed
/// when they changed.
pub(super) fn set_machines(shared: &Shared, machines: Vec<MachineInfo>) {
    let changed = shared.sync.engine.with(|inner| {
        let changed = inner.machines != machines;
        inner.machines = machines;
        changed
    });
    if changed {
        feed::status_changed(shared);
    }
}

/// Forgets the session and stops the rounds, leaving the status `status`.
/// The Account file goes too: its token no longer works.
pub(super) fn signed_out(shared: &Shared, status: SyncStatus) {
    let engine = &shared.sync.engine;
    let tasks = engine.with(|inner| {
        inner.session = None;
        inner.machines.clear();
        inner.shares = false;
        inner.yours = None;
        inner.remote = remote::Remote::default();
        inner.blob_subjects.clear();
        std::mem::take(&mut inner.tasks)
    });
    for task in tasks {
        task.abort();
    }
    if let Err(error) = std::fs::remove_file(engine.account_file())
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "couldn't remove the Account file");
    }
    // The Account went from the overview even if the status didn't change.
    set_status(shared, status);
    feed::status_changed(shared);
    feed::workspaces_changed(shared);
}

/// Signs back in from the Account file and starts the engine.
pub(super) fn started(shared: &Arc<Shared>) {
    let engine = &shared.sync.engine;
    let _ = engine.shared.set(Arc::downgrade(shared));
    let file = match AccountFile::read(engine.account_file()) {
        Ok(Some(file)) => file,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Account file; this Machine stays signed out");
            return;
        }
    };
    match super::account::session_of(file, None) {
        Ok(session) => signed_in(shared, session, Vec::new()),
        Err(error) => {
            tracing::warn!(%error, "the Account file doesn't open; this Machine stays signed out");
        }
    }
}

/// Ends the engine's tasks. The session and the Account file stay for the
/// next start.
pub(super) fn stopping(shared: &Shared) {
    let tasks = shared
        .sync
        .engine
        .with(|inner| std::mem::take(&mut inner.tasks));
    for task in tasks {
        task.abort();
    }
}

/// This Machine's id on the server, while signed in.
pub(super) fn this_machine(engine: &Engine) -> Option<MachineId> {
    engine.with(|inner| inner.session.as_ref().map(|session| session.file.machine))
}
