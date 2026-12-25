//! A change to a Project's Folders, when the connection that asked for it is
//! lost while the change is being written down, and while it lives.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc as std_mpsc;

use concierge_client::{Client, TaskEvent, TaskSubscription};
use concierge_core::{AccessLevel, ApprovalMode};
use concierge_protocol::handshake::{Hello, HelloReply};
use concierge_protocol::{
    ClientFrame, FolderTarget, Outcome, PROTOCOL_VERSION, ProjectInfo, Request, RequestId,
    Response, ServerFrame, TurnOutcome, Update,
};
use ensemblr_claude::Cli;
use ensemblr_socket::frame;
use ensemblr_socket::server::ConnectionId;
use tempfile::TempDir;
use tokio::net::UnixStream;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::Daemon;
use crate::PATIENCE;
use crate::config::Config;
use crate::connection;
use crate::registry::Registry;

/// The fake `claude`, which `ensemblr-claude`'s tests play too.
const FAKE_CLAUDE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-claude/tests/support/fake-claude"
);

/// A turn that starts to answer and then waits to be interrupted, and obeys.
const ANSWERS_UNTIL_INTERRUPTED: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// A daemon on a temporary directory, with a Project whose one Folder is
/// writable, and a client of its own.
struct Fixture {
    daemon: Daemon,
    client: Client,
    project: ProjectInfo,
    photos: PathBuf,
    /// Holds the daemon's files until the fixture is dropped.
    _directory: TempDir,
}

impl Fixture {
    /// Starts the daemon, whose `claude` plays [`ANSWERS_UNTIL_INTERRUPTED`],
    /// and makes the Project.
    async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        fs::create_dir(path("home")).unwrap();
        fs::write(path("scenario"), ANSWERS_UNTIL_INTERRUPTED).unwrap();
        fs::write(
            path("claude"),
            format!(
                "#!/bin/sh\nFAKE_CLAUDE_SCENARIO='{}' FAKE_CLAUDE_REPLAY=1 HOME='{}' \
                 exec /bin/sh '{FAKE_CLAUDE}' \"$@\"\n",
                path("scenario").display(),
                path("home").display(),
            ),
        )
        .unwrap();
        fs::set_permissions(path("claude"), fs::Permissions::from_mode(0o755)).unwrap();
        let socket = path("run").join("concierge").join("daemon.sock");
        let daemon = Daemon::start(Config::new(
            socket.clone(),
            directory.path(),
            path("home"),
            Some(Cli::at(path("claude"))),
        ))
        .unwrap();
        let client = Client::connect(socket, "folder tests").await.unwrap();
        fs::create_dir(path("Photos")).unwrap();
        let photos = fs::canonicalize(path("Photos")).unwrap();
        let project = client
            .create_project("Album", vec![photos.clone()])
            .await
            .unwrap();
        Self {
            daemon,
            client,
            project,
            photos,
            _directory: directory,
        }
    }

    /// The daemon's registry.
    fn registry(&self) -> &Arc<Registry> {
        &self.daemon.registry
    }

    /// Makes the Project's Folder read only, as the frame `id`.
    fn read_only(&self, id: u64) -> ClientFrame {
        ClientFrame {
            id: RequestId(id),
            request: Request::SetFolderMode {
                target: FolderTarget::Project {
                    id: self.project.id,
                },
                folder: self.photos.clone(),
                read_only: true,
            },
        }
    }

    /// Starts a Task of the Project and waits until Claude is answering it.
    async fn working_task(&self) -> TaskSubscription {
        let task = self
            .client
            .create_task_at(
                AccessLevel::FullAccess,
                ApprovalMode::Auto,
                Some(self.project.id),
                Vec::new(),
            )
            .await
            .unwrap();
        let mut subscription = self.client.subscribe_task(task.id).await.unwrap();
        self.client
            .send_message(task.id, "start", Vec::new())
            .await
            .unwrap();
        until(&mut subscription, |update| {
            matches!(update, Update::Text { .. })
        })
        .await;
        subscription
    }

    /// Opens a connection the daemon serves on its own task, past the hello.
    /// The daemon stops serving it when the returned sender is dropped.
    async fn connect(&self) -> (UnixStream, JoinHandle<()>, watch::Sender<bool>) {
        let (mut mine, theirs) = UnixStream::pair().unwrap();
        let (stop, stopping) = watch::channel(false);
        let served = tokio::spawn(connection::serve(
            theirs,
            Arc::clone(self.registry()),
            ConnectionId(u64::MAX),
            stopping,
            None,
        ));
        let hello = Hello {
            protocol: PROTOCOL_VERSION,
            client: "folder tests, by hand".to_owned(),
        };
        frame::write_message(&mut mine, &hello).await.unwrap();
        let reply: HelloReply = read(&mut mine).await;
        assert!(matches!(reply, HelloReply::Welcome { .. }), "{reply:?}");
        (mine, served, stop)
    }

    /// Holds the history store's thread, so nothing appended from now on is
    /// written until the returned sender sends.
    async fn hold_the_store(&self) -> std_mpsc::Sender<()> {
        let (entered, inside) = oneshot::channel();
        let (release, held) = std_mpsc::channel::<()>();
        let store = self.registry().shared.store.clone();
        tokio::spawn(async move {
            store
                .with(move |_| {
                    let _ = entered.send(());
                    let _ = held.recv();
                    Ok(())
                })
                .await
        });
        inside.await.unwrap();
        release
    }

    /// Waits until a change to the Projects is under way.
    async fn changing_projects(&self) {
        timeout(PATIENCE, async {
            while self.registry().projects.try_lock().is_ok() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the change to start");
    }
}

/// The next frame `stream` carries.
async fn read<T: serde::de::DeserializeOwned>(stream: &mut UnixStream) -> T {
    timeout(PATIENCE, frame::read_message(stream))
        .await
        .expect("a frame in time")
        .unwrap()
        .expect("an open connection")
}

/// Reads `subscription` until an update `stop` accepts, and returns it.
async fn until(subscription: &mut TaskSubscription, stop: impl Fn(&Update) -> bool) -> Update {
    timeout(PATIENCE, async {
        loop {
            if let TaskEvent::Update(update) = subscription.next().await.unwrap()
                && stop(&update)
            {
                return update;
            }
        }
    })
    .await
    .expect("the update in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_change_reaches_the_working_task_though_its_connection_is_lost() {
    let fixture = Fixture::start().await;
    let mut working = fixture.working_task().await;
    let (mut lost, served, _stop) = fixture.connect().await;
    let watch_list = ClientFrame {
        id: RequestId(1),
        request: Request::SubscribeTaskList,
    };
    frame::write_message(&mut lost, &watch_list).await.unwrap();
    let _listed: ServerFrame = read(&mut lost).await;

    let release = fixture.hold_the_store().await;
    frame::write_message(&mut lost, &fixture.read_only(2))
        .await
        .unwrap();
    fixture.changing_projects().await;
    drop(lost);
    fixture.registry().shared.publish_projects();
    timeout(PATIENCE, served)
        .await
        .expect("the lost connection to end")
        .unwrap();
    release.send(()).unwrap();

    assert_eq!(
        until(&mut working, |update| matches!(
            update,
            Update::TurnFinished { .. }
        ))
        .await,
        Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        }
    );
    assert_eq!(
        fixture.client.list_projects().await.unwrap()[0].read_only,
        std::slice::from_ref(&fixture.photos)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_after_a_folder_change_waits_for_it() {
    let fixture = Fixture::start().await;
    let (mut live, _served, _stop) = fixture.connect().await;

    let release = fixture.hold_the_store().await;
    frame::write_message(&mut live, &fixture.read_only(1))
        .await
        .unwrap();
    let list = ClientFrame {
        id: RequestId(2),
        request: Request::ListProjects,
    };
    frame::write_message(&mut live, &list).await.unwrap();
    fixture.changing_projects().await;
    release.send(()).unwrap();

    let first: ServerFrame = read(&mut live).await;
    assert!(
        matches!(
            first,
            ServerFrame::Response {
                id: RequestId(1),
                outcome: Outcome::Ok(Response::Done)
            }
        ),
        "{first:?}"
    );
    let second: ServerFrame = read(&mut live).await;
    let ServerFrame::Response {
        id: RequestId(2),
        outcome: Outcome::Ok(Response::Projects { projects }),
    } = second
    else {
        panic!("expected the list, got {second:?}");
    };
    assert_eq!(projects[0].read_only, std::slice::from_ref(&fixture.photos));
}

/// A deletion outlives the connection that asked for it, and a stopping daemon
/// drops it with what it holds, whatever it waits for.
#[tokio::test(flavor = "multi_thread")]
async fn a_blocked_deletion_outlives_its_connection_but_not_the_daemons_tasks() {
    let fixture = Fixture::start().await;
    let registry = fixture.registry();
    let blocking = registry.shared.project_deletions.read().await;
    let (mut lost, served, _stop) = fixture.connect().await;
    let delete = ClientFrame {
        id: RequestId(1),
        request: Request::DeleteProject {
            project: fixture.project.id,
        },
    };
    frame::write_message(&mut lost, &delete).await.unwrap();
    fixture.changing_projects().await;
    drop(lost);
    timeout(PATIENCE, served).await.unwrap().unwrap();
    assert!(registry.projects.try_lock().is_err());

    registry.shared.tasks.end();
    let released = timeout(PATIENCE, registry.projects.lock()).await;
    assert!(released.is_ok(), "the deletion still holds the registry");
    drop(blocking);
    assert_eq!(registry.projects().await.unwrap().len(), 1);
}
