//! `Client` against a fake daemon on a temporary socket that speaks the
//! protocol frame by frame, so each test decides exactly what arrives when.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

mod automations;
mod connection;
mod connectors;
mod folders;
mod placement;
mod queries;
mod restart;

use std::path::PathBuf;
use std::time::Duration;

use concierge_client::{
    ClaudeOptions, Entry, EntryId, EntryKind, TaskInfo, TaskState, TaskStatus, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, MachineId, TaskId};
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use concierge_protocol::{
    ClientFrame, Failure, Outcome, Request, RequestId, Response, ServerFrame,
};
use tempfile::TempDir;
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(10);

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

/// A socket nothing has connected to yet.
struct FakeDaemon {
    _directory: TempDir,
    socket: PathBuf,
    listener: UnixListener,
}

impl FakeDaemon {
    fn bind() -> Self {
        let directory = tempfile::tempdir().unwrap();
        Self::bind_in(directory)
    }

    fn bind_in(directory: TempDir) -> Self {
        let socket = directory.path().join("daemon.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        Self {
            _directory: directory,
            socket,
            listener,
        }
    }

    /// The next client, after its handshake.
    async fn accept(&self) -> Peer {
        let (mut stream, _) = self.listener.accept().await.unwrap();
        welcome(&mut stream).await;
        Peer { stream }
    }

    /// Accepts a client and answers `count` of its requests with `Done`.
    /// Returns the connection, still open, and the requests in order.
    async fn answer_done(&self, count: usize) -> (Peer, Vec<Request>) {
        let mut peer = self.accept().await;
        let mut requests = Vec::new();
        for _ in 0..count {
            let frame = peer.request().await;
            requests.push(frame.request);
            peer.respond(frame.id, Response::Done).await;
        }
        (peer, requests)
    }
}

/// Completes the fake daemon's side of the client handshake.
async fn welcome(stream: &mut UnixStream) {
    let _hello: Hello = read_message(&mut *stream).await.unwrap().unwrap();
    let welcome = HelloReply::Welcome {
        protocol: concierge_client::PROTOCOL_VERSION,
        daemon: "fake".to_owned(),
    };
    write_message(stream, &welcome).await.unwrap();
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

fn task_id() -> TaskId {
    TASK.parse().unwrap()
}

fn task_info(title: &str) -> TaskInfo {
    TaskInfo {
        id: task_id(),
        title: Some(title.to_owned()),
        archived: false,
        pinned: None,
        place: 0,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        places: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

/// The state of an idle Task called `title`, with no history. Returns it.
fn task_state(title: &str) -> TaskState {
    TaskState {
        task: task_info(title),
        last_entry: None,
        partial: None,
        answers: Vec::new(),
        prompts: Vec::new(),
        questions: Vec::new(),
        options: ClaudeOptions::default(),
        context_window: None,
        subagents: Vec::new(),
        held: Vec::new(),
        waiting: Vec::new(),
        sharing: concierge_client::Sharing::default(),
        typing: Vec::new(),
    }
}

fn entry(sequence: u64) -> Entry {
    let machine: MachineId = MACHINE.parse().unwrap();
    Entry {
        id: EntryId { machine, sequence },
        at: sequence,
        kind: EntryKind::Renamed {
            title: format!("entry {sequence}"),
        },
        subagent: None,
    }
}

fn text(delta: &str) -> Update {
    Update::Text {
        delta: delta.to_owned(),
    }
}

async fn within<T>(future: impl Future<Output = T>) -> T {
    timeout(PATIENCE, future).await.unwrap()
}
