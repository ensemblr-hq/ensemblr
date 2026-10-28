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

mod directory;
mod meta;
mod port;
pub(super) mod remote;
mod round;
mod runner;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use ensemblr_core::{AccountId, MachineId};
use ensemblr_crypto::{AccountKey, CollaboratorKeyPair};
use ensemblr_event::BlobHash;
use ensemblr_protocol::{
    AccountView, Failure, MachineApp, MachineView, Response, SyncOverview, SyncResponse, SyncStatus,
};
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::{App, MachineInfo, MachineToken};
use tokio::sync::Mutex as AsyncMutex;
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
    /// Serializes replacing or removing the Account file with the matching
    /// in-memory session transition.
    account_transition: Mutex<()>,
    state: Mutex<Inner>,
    /// Held while a round runs, so one runs at a time.
    rounds: AsyncMutex<()>,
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
            account_transition: Mutex::new(()),
            state: Mutex::new(Inner {
                session: None,
                pending: None,
                status: SyncStatus::SignedOut,
                machines: Vec::new(),
                shares: false,
                yours: None,
                tasks: Vec::new(),
                remote: remote::Remote::default(),
            }),
            rounds: AsyncMutex::new(()),
        }
    }

    /// The Account this Machine is signed in to.
    pub(crate) fn account(&self) -> Option<AccountId> {
        lock(&self.state)
            .session
            .as_ref()
            .map(|session| session.file.account)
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

    /// The Workspace another Account's event named the blob `name` in, as
    /// the pull that took the event in kept it (`sync_meta`), so a download
    /// can ask for that Account's copy (ADR 0086) after a restart too.
    pub(super) fn blob_subject(&self, name: &BlobHash) -> Option<uuid::Uuid> {
        let shared = self.shared()?;
        let key = meta::blob_key(name);
        let kept = shared
            .state
            .store()
            .read(|connection| meta_get(connection, &key));
        kept.ok().flatten()?.parse().ok()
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

/// Sets the status only while `expected` is still the signed-in session.
/// Work from an aborted session must not overwrite a local sign-out or a
/// replacement session's status.
pub(super) fn set_status_if_current(
    shared: &Shared,
    expected: &Arc<Session>,
    status: SyncStatus,
) -> bool {
    let changed = shared.sync.engine.with(|inner| {
        let current = inner.session.as_ref()?;
        if !Arc::ptr_eq(current, expected) {
            return None;
        }
        let changed = inner.status != status;
        inner.status = status;
        Some(changed)
    });
    let Some(changed) = changed else {
        return false;
    };
    if changed {
        feed::status_changed(shared);
    }
    true
}

/// Signs this Machine in with `session`: keeps it, folds the Workspaces
/// that have no worktree here, and starts the rounds.
pub(super) fn signed_in(shared: &Arc<Shared>, session: Session, machines: Vec<MachineInfo>) {
    let transition = lock(&shared.sync.engine.account_transition);
    install_session(shared, session, machines);
    drop(transition);
}

/// Persists and installs a newly authenticated session as one Account
/// transition, so a stale callback cannot remove the replacement file.
pub(super) fn signed_in_persisted(
    shared: &Arc<Shared>,
    session: Session,
    machines: Vec<MachineInfo>,
    after_write: impl FnOnce(),
) -> std::io::Result<()> {
    let transition = lock(&shared.sync.engine.account_transition);
    session.file.write(shared.sync.engine.account_file())?;
    after_write();
    install_session(shared, session, machines);
    drop(transition);
    Ok(())
}

/// Installs `session`; the caller holds `Engine::account_transition`.
fn install_session(shared: &Arc<Shared>, session: Session, machines: Vec<MachineInfo>) {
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
    let _ = signed_out_inner(shared, None, status);
}

/// Forgets the session only when `expected` is still the signed-in one.
/// A task from an aborted session must not sign out a newer session, or
/// overwrite the status left by an explicit local sign-out.
pub(super) fn signed_out_if_current(
    shared: &Shared,
    expected: &Arc<Session>,
    status: SyncStatus,
) -> bool {
    signed_out_inner(shared, Some(expected), status)
}

fn signed_out_inner(shared: &Shared, expected: Option<&Arc<Session>>, status: SyncStatus) -> bool {
    let engine = &shared.sync.engine;
    let transition = lock(&engine.account_transition);
    let Some(tasks) = engine.with(|inner| {
        if let Some(expected) = expected {
            let current = inner.session.as_ref()?;
            if !Arc::ptr_eq(current, expected) {
                return None;
            }
        }
        // The file goes before the status changes, under the same lock, so
        // no reader sees a signed-out status with the token still on disk.
        if let Err(error) = std::fs::remove_file(engine.account_file())
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "couldn't remove the Account file");
        }
        inner.session = None;
        inner.machines.clear();
        inner.shares = false;
        inner.yours = None;
        inner.remote = remote::Remote::default();
        // Keep invalidating the session and choosing its final status one
        // operation. A local sign-out that follows a server push must win.
        inner.status = status;
        Some(std::mem::take(&mut inner.tasks))
    }) else {
        return false;
    };
    for task in tasks {
        task.abort();
    }
    drop(transition);
    // The Account went from the overview even if the status didn't change.
    feed::status_changed(shared);
    feed::workspaces_changed(shared);
    true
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ensemblr_core::paths::Places;
    use ensemblr_core::{AccountId, EmailAddress, MachineId};
    use ensemblr_crypto::AccountKey;
    use ensemblr_protocol::SyncStatus;
    use uuid::Uuid;

    use super::{Session, signed_in_persisted, signed_out, signed_out_if_current};
    use crate::config::Config;
    use crate::shared::Shared;
    use crate::sync::account::{AccountFile, session_of};

    fn session(machine: u128) -> Session {
        let key = AccountKey::from_bytes([7; 32]);
        session_of(
            AccountFile {
                server: "http://127.0.0.1:9".to_owned(),
                email: EmailAddress::parse("ada@example.com").unwrap(),
                account: AccountId::from_uuid(Uuid::from_u128(1)),
                machine: MachineId::from_uuid(Uuid::from_u128(machine)),
                token: format!("token-{machine}"),
                key: key.to_base64(),
            },
            Some(1024),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn an_ended_sessions_callback_cannot_overwrite_a_local_sign_out_or_a_replacement() {
        let directory = tempfile::tempdir().unwrap();
        let mut config = Config::new(Places::under(directory.path()));
        config.harnesses = false;
        let shared = Shared::open(config).unwrap();
        let ended = Arc::new(session(1));
        shared.sync.engine.with(|inner| {
            inner.session = Some(Arc::clone(&ended));
            inner.status = SyncStatus::Syncing;
        });

        signed_out(&shared, SyncStatus::SignedOut);
        assert!(!signed_out_if_current(
            &shared,
            &ended,
            SyncStatus::SignedOutElsewhere
        ));
        assert_eq!(shared.sync.engine.status(), SyncStatus::SignedOut);

        let replacement = Arc::new(session(2));
        shared.sync.engine.with(|inner| {
            inner.session = Some(Arc::clone(&replacement));
            inner.status = SyncStatus::Synced { at: 1 };
        });
        assert!(!signed_out_if_current(
            &shared,
            &ended,
            SyncStatus::SignedOutElsewhere
        ));
        assert_eq!(
            shared
                .sync
                .engine
                .session()
                .as_deref()
                .map(|session| session.file.machine),
            Some(replacement.file.machine)
        );
        assert_eq!(shared.sync.engine.status(), SyncStatus::Synced { at: 1 });
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_stale_sign_out_cannot_delete_a_concurrent_replacement_account_file() {
        let directory = tempfile::tempdir().unwrap();
        let mut config = Config::new(Places::under(directory.path()));
        config.harnesses = false;
        let shared = Shared::open(config).unwrap();
        let ended = Arc::new(session(1));
        let ended_machine = ended.file.machine;
        ended.file.write(shared.sync.engine.account_file()).unwrap();
        shared.sync.engine.with(|inner| {
            inner.session = Some(Arc::clone(&ended));
            inner.status = SyncStatus::Syncing;
        });

        let (written, file_is_written) = tokio::sync::oneshot::channel();
        let (finish, may_finish) = std::sync::mpsc::channel();
        let signing_in = {
            let shared = Arc::clone(&shared);
            tokio::task::spawn_blocking(move || {
                signed_in_persisted(&shared, session(2), Vec::new(), || {
                    written.send(()).unwrap();
                    may_finish.recv().unwrap();
                })
                .unwrap();
            })
        };
        file_is_written.await.unwrap();
        let file_at_boundary = AccountFile::read(shared.sync.engine.account_file())
            .ok()
            .flatten()
            .map(|file| file.machine);
        let session_at_boundary = shared
            .sync
            .engine
            .session()
            .as_deref()
            .map(|session| session.file.machine);

        let (attempted, sign_out_started) = tokio::sync::oneshot::channel();
        let mut signing_out = {
            let shared = Arc::clone(&shared);
            tokio::task::spawn_blocking(move || {
                attempted.send(()).unwrap();
                signed_out_if_current(&shared, &ended, SyncStatus::SignedOutElsewhere)
            })
        };
        sign_out_started.await.unwrap();
        let early =
            tokio::time::timeout(std::time::Duration::from_millis(100), &mut signing_out).await;
        let blocked = early.is_err();
        let _ = finish.send(());
        let signed_in = signing_in.await;
        let stale_signed_out = match early {
            Ok(joined) => joined.unwrap(),
            Err(_) => signing_out.await.unwrap(),
        };

        let file = AccountFile::read(shared.sync.engine.account_file())
            .unwrap()
            .unwrap();
        assert!(signed_in.is_ok());
        assert_eq!(
            file_at_boundary,
            Some(MachineId::from_uuid(Uuid::from_u128(2)))
        );
        assert_eq!(
            session_at_boundary,
            Some(ended_machine),
            "the replacement file is written before its session is installed"
        );
        assert!(
            blocked,
            "the stale callback waits for the replacement transition"
        );
        assert!(!stale_signed_out);
        assert_eq!(file.machine, MachineId::from_uuid(Uuid::from_u128(2)));
        assert_eq!(
            shared
                .sync
                .engine
                .session()
                .as_deref()
                .map(|session| session.file.machine),
            Some(file.machine)
        );
        shared.close();
    }
}
