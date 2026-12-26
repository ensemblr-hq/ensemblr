//! Machines and a Sync server in this process.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use concierge_core::{
    Access, AccessLevel, ApprovalMode, EmailAddress, MachineId, Name, Project, ProjectId,
    SessionId, Task, TaskId,
};
use concierge_event::{BlobHash, BlobRef, BlobSeal, Event, ProjectEvent, Recorded, TaskEvent};
use concierge_store::Reader;
use ensemblr_crypto::{AccountKey, blob_key};
use ensemblr_server::{ByteSize, Config, Mailer, RecordingMailer, RunningServer};
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::SignInRequest;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

use crate::account::AccountKeys;
use crate::layout::Layout;
use crate::registry::{Registry, Shared};
use crate::store::StoreHandle;
use crate::sync::ServerSession;

const EMAIL: &str = "ada@example.com";

/// A Sync server on loopback, with a database of its own.
pub(super) struct Server {
    running: RunningServer,
    mailer: Arc<RecordingMailer>,
    directory: TempDir,
}

impl Server {
    pub(super) async fn start() -> Self {
        Self::start_limited(None).await
    }

    /// A server that keeps no file larger than `file` bytes.
    pub(super) async fn start_limited(file: Option<u64>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            database: directory.path().join("server.db"),
            push_interval: Duration::from_millis(200),
            ..Config::default()
        };
        if let Some(file) = file {
            config.limits.file = ByteSize::bytes(file);
        }
        let mailer = Arc::new(RecordingMailer::new());
        let running = ensemblr_server::start(config, Arc::clone(&mailer) as Arc<dyn Mailer>)
            .await
            .unwrap();
        Self {
            running,
            mailer,
            directory,
        }
    }

    /// A session for `machine`, signed in to Ada's Account.
    async fn sign_in(&self, machine: MachineId, name: &str) -> ServerSession {
        let address =
            ServerAddress::parse(&format!("http://{}", self.running.local_addr())).unwrap();
        let client = SyncClient::new(address);
        let email = EmailAddress::parse(EMAIL).unwrap();
        client.request_code(&email).await.unwrap();
        let code = self.mailer.last_code(&email).unwrap();
        let signed_in = client
            .sign_in(&SignInRequest {
                email,
                code,
                machine,
                machine_name: name.to_owned(),
                new_account_keys: None,
            })
            .await
            .unwrap();
        // These Machines write on This Machine only's stream and pass the
        // session by hand, as one Account's stream did before there were
        // several. Every one has Ada's Account key, as her Machines do.
        ServerSession {
            client,
            token: signed_in.token,
            account: signed_in.account.id,
            stream: machine,
            keys: Some(Arc::new(AccountKeys::new(ada_key()))),
        }
    }
}

impl Server {
    /// Removes the file of the blob called `name` in `session`'s Account, so
    /// the server answers that it holds none.
    pub(super) fn lose_blob(&self, session: &ServerSession, name: &str) {
        let blobs = self.directory.path().join("blobs");
        let shard = blobs.join(session.account.to_string()).join(&name[..2]);
        fs::remove_file(shard.join(name)).unwrap();
    }

    /// `session` as it is, but through a proxy on loopback that drops every
    /// request whose request line `refused` picks, as a network that fails
    /// does. Returns the session that goes through it.
    pub(super) async fn through_fault(
        &self,
        session: &ServerSession,
        refused: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> ServerSession {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address =
            ServerAddress::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let (upstream, refused) = (self.running.local_addr(), Arc::new(refused));
        tokio::spawn(async move {
            while let Ok((down, _)) = listener.accept().await {
                tokio::spawn(forward(down, upstream, Arc::clone(&refused)));
            }
        });
        ServerSession {
            client: SyncClient::new(address),
            ..session.clone()
        }
    }
}

/// Passes one request from `down` to the server at `upstream` and its answer
/// back, or drops the connection when `refused` picks the request line.
///
/// Each connection carries one request, so every one is looked at, and a client
/// that stops reading ends it.
async fn forward(mut down: TcpStream, upstream: SocketAddr, refused: Arc<impl Fn(&str) -> bool>) {
    let mut head = Vec::new();
    let mut chunk = [0; 4096];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
        match down.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(read) => head.extend_from_slice(&chunk[..read]),
        }
    }
    let Some(end) = head.windows(2).position(|window| window == b"\r\n") else {
        return;
    };
    if refused(&String::from_utf8_lossy(&head[..end])) {
        return;
    }
    head.splice(end + 2..end + 2, b"Connection: close\r\n".iter().copied());
    let mut up = TcpStream::connect(upstream).await.unwrap();
    up.write_all(&head).await.unwrap();
    let _ = tokio::io::copy_bidirectional(&mut down, &mut up).await;
}

/// Ada's Account key.
fn ada_key() -> AccountKey {
    AccountKey::from_bytes([0xAD; 32])
}

/// What a daemon has of its own for the sync of files.
pub(super) struct Machine {
    _directory: TempDir,
    pub(super) registry: Registry,
    pub(super) shared: Arc<Shared>,
    pub(super) server: ServerSession,
    _store: JoinHandle<()>,
}

impl Machine {
    /// A daemon's store, layout and session with `server`, signed in under
    /// `name`. Returns the Machine.
    pub(super) async fn start(server: &Server, name: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let (data, home) = (root.join("data"), root.join("home"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&home).unwrap();
        let (store, thread) = StoreHandle::open(&data.join("concierge.db")).unwrap();
        let machine = store.machine();
        let shared = Shared::for_tests(
            store,
            Layout::new(data, home),
            root,
            "none in this test",
            47831,
        );
        let registry = Registry::new(shared);
        Self {
            _directory: directory,
            shared: Arc::clone(&registry.shared),
            registry,
            server: server.sign_in(machine, name).await,
            _store: thread,
        }
    }

    pub(super) fn id(&self) -> MachineId {
        self.shared.store.machine()
    }

    pub(super) fn scratch(&self, task: TaskId) -> PathBuf {
        self.shared.layout.scratch(task)
    }

    /// Writes `text` to `relative` in `task`'s Scratch.
    pub(super) fn write(&self, task: TaskId, relative: &str, text: &str) -> PathBuf {
        let path = self.scratch(task).join(relative);
        write(&path, text);
        path
    }

    pub(super) fn read(&self, task: TaskId, relative: &str) -> Option<String> {
        fs::read_to_string(self.scratch(task).join(relative)).ok()
    }

    /// Puts `text` on the server as a blob, encrypted as Ada's Machines
    /// encrypt it, and says which blob it is.
    pub(super) async fn blob(&self, text: &str) -> BlobRef {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("blob");
        let hash = BlobHash::of(text.as_bytes());
        let key = blob_key(&ada_key(), hash.as_bytes());
        let sealed = key.seal(text.as_bytes()).unwrap();
        let name = BlobHash::of(&sealed);
        fs::write(&file, sealed).unwrap();
        self.server
            .client
            .put_blob(&self.server.token, &name, &file)
            .await
            .unwrap();
        BlobRef {
            hash,
            size: text.len() as u64,
            seal: Some(BlobSeal {
                name,
                key: key.to_bytes(),
            }),
        }
    }

    pub(super) async fn append(&self, events: Vec<Event>) -> Vec<Recorded> {
        self.shared.store.append(events).await.unwrap()
    }

    /// Records the Task and, when it is in one, its Project, here.
    pub(super) async fn make(&self, task: &Task, project: Option<&Project>) {
        let mut events = Vec::new();
        if let Some(project) = project {
            events.push(Event::Project(ProjectEvent::Created(project.clone())));
        }
        events.push(Event::Task(TaskEvent::Created(task.clone())));
        self.append(events).await;
    }

    /// Takes in what `from` wrote that this Machine doesn't hold, the way
    /// a sync round would.
    pub(super) async fn take_from(&self, from: &Machine) -> Vec<Recorded> {
        let source = from.id();
        let held = self
            .shared
            .store
            .read(Reader::holds)
            .await
            .unwrap()
            .into_iter()
            .find(|(machine, _)| *machine == source)
            .map_or(0, |(_, held)| held);
        let events = from
            .shared
            .store
            .read(move |reader| reader.own_events_after(held, 100_000, usize::MAX))
            .await
            .unwrap();
        self.shared
            .store
            .with(move |store| store.ingest(events))
            .await
            .unwrap()
            .recorded
    }

    /// What `from` wrote, taken in here, and what this Machine wrote, taken
    /// in there: both hold the same log.
    pub(super) async fn exchange(&self, other: &Machine) {
        self.take_from(other).await;
        other.take_from(self).await;
    }
}

/// The sequence number of the last event `machine` wrote.
pub(super) async fn sequence(machine: &Machine) -> u64 {
    machine
        .shared
        .store
        .read(Reader::last_own_sequence)
        .await
        .unwrap()
}

/// Writes `text` to the file at `path`, making the folders above it.
pub(in crate::sync::files) fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A Task at Folder access, with no Project: it runs in its Scratch.
pub(super) fn chat(n: u128) -> Task {
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(n)),
        SessionId::from_uuid(Uuid::from_u128(n + 1000)),
        Access::new(AccessLevel::FolderAccess),
        ApprovalMode::Ask,
    )
}

pub(super) fn project(n: u128) -> Project {
    Project::new(
        ProjectId::from_uuid(Uuid::from_u128(n)),
        Name::new("Taxes").unwrap(),
    )
}
