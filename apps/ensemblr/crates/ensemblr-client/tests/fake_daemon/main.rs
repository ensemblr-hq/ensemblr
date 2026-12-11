//! `Client` against a fake daemon on a temporary socket that speaks the
//! protocol frame by frame, so each test decides exactly what arrives when
//! (as Concierge's client tests do).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

mod agent_files;
mod agent_modes;
mod blobs;
mod chat_tab;
mod connection;
mod control;
mod sessions;
mod start;
mod terminals;

use std::path::PathBuf;
use std::time::Duration;

use ensemblr_client::{ProjectInfo, SetupState, WorkState, WorkspaceDetail, WorkspaceSummary};
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{
    BoardColumn, BranchName, Lifecycle, NameState, Ownership, ProjectId, ProjectName, Source,
    WorkspaceId, WorkspaceName,
};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{ClientFrame, Failure, Outcome, RequestId, Response, ServerFrame, Update};
use tempfile::TempDir;
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(10);

/// How many updates the client holds for a subscription that isn't read.
const UPDATE_BUFFER: usize = 1024;

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const WORKSPACE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";

/// A socket nothing has connected to yet.
struct FakeDaemon {
    _directory: TempDir,
    socket: PathBuf,
    listener: UnixListener,
}

impl FakeDaemon {
    fn bind() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");
        Self {
            listener: UnixListener::bind(&socket).unwrap(),
            socket,
            _directory: directory,
        }
    }

    /// The next client, after its handshake.
    async fn accept(&self) -> Peer {
        let mut stream = self.listener.accept().await.unwrap().0;
        let hello: Hello = read_message(&mut stream).await.unwrap().unwrap();
        assert_eq!(hello.protocol, ensemblr_client::PROTOCOL_VERSION);
        let welcome = HelloReply::Welcome {
            protocol: hello.protocol,
            daemon: "fake".to_owned(),
            cutover_review_pending: false,
        };
        write_message(&mut stream, &welcome).await.unwrap();
        Peer { stream }
    }
}

/// One connected client, seen from the daemon's side.
struct Peer {
    stream: UnixStream,
}

impl Peer {
    async fn request(&mut self) -> ClientFrame {
        read_message(&mut self.stream).await.unwrap().unwrap()
    }

    async fn respond(&mut self, id: RequestId, response: Response) {
        let frame = ServerFrame::Response {
            id,
            outcome: Outcome::Ok(response),
        };
        write_message(&mut self.stream, &frame).await.unwrap();
    }

    async fn refuse(&mut self, id: RequestId, failure: Failure) {
        let frame = ServerFrame::Response {
            id,
            outcome: Outcome::Err(failure),
        };
        write_message(&mut self.stream, &frame).await.unwrap();
    }

    async fn update(&mut self, subscription: RequestId, update: Update) {
        let frame = ServerFrame::Update {
            subscription,
            update,
        };
        write_message(&mut self.stream, &frame).await.unwrap();
    }
}

fn project_id() -> ProjectId {
    PROJECT.parse().unwrap()
}

fn workspace_id() -> WorkspaceId {
    WORKSPACE.parse().unwrap()
}

fn project(name: &str) -> ProjectInfo {
    ProjectInfo {
        id: project_id(),
        name: ProjectName::new(name).unwrap(),
        remote: None,
        path: PathBuf::from("/tmp/root/repos").join(name),
        cloned: false,
        origin: None,
        origin_url: None,
        forge: None,
    }
}

/// Returns the fake daemon’s Workspace summary for `name`.
fn summary(name: &str) -> WorkspaceSummary {
    WorkspaceSummary {
        id: workspace_id(),
        project: project_id(),
        name: WorkspaceName::new(name).unwrap(),
        naming: NameState::default(),
        branch: BranchName::new(format!("me/{name}")).unwrap(),
        ownership: Ownership::Cut,
        base: None,
        column: BoardColumn::InProgress,
        rank: String::new(),
        pinned: false,
        locked: false,
        lifecycle: Lifecycle::Live,
        state: WorkState::Ready,
        setup: SetupState::NotRun,
        changes: None,
        permission_mode: ensemblr_core::PermissionMode::WorkspaceTrusted,
        activity: ensemblr_core::activity::Activity::default(),
        pr: None,
        pr_number: None,
        moved_to: None,
        children: Vec::new(),
        asked_from_another_machine: false,
        running: Vec::new(),
        linear_issue: None,
    }
}

fn detail(name: &str) -> Box<WorkspaceDetail> {
    Box::new(WorkspaceDetail {
        summary: summary(name),
        path: PathBuf::from("/tmp/root/workspaces/p").join(name),
        port: 41_001,
        source: Source::DefaultBranch,
        settings: RepoSettings::default(),
        settings_diagnostics: Vec::new(),
        files: Vec::new(),
        watch: ensemblr_client::WatchState::Watching,
        dock: ensemblr_client::Dock::default(),
    })
}

fn changed(name: &str) -> Update {
    Update::WorkspaceChanged {
        summary: Box::new(summary(name)),
    }
}

async fn within<T>(future: impl Future<Output = T>) -> T {
    timeout(PATIENCE, future).await.unwrap()
}
