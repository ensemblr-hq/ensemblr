use ensemblr_core::paths::Places;
use ensemblr_core::session::HarnessId;
use ensemblr_core::{BranchName, EnvironmentId, MoveId, ProjectId, WorkspaceName};
use ensemblr_protocol::{BlobHash, MoveManifest, NewWorkspace, SourceRequest};

use super::*;
use crate::config::Config;
use crate::hub::tests::workspace_id;

/// Opens a temporary daemon fixture and returns it with its directory.
fn shared() -> (Arc<Shared>, tempfile::TempDir) {
    let top = tempfile::tempdir().unwrap();
    let config = Config {
        harnesses: false,
        ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
    };
    (Shared::open(config).unwrap(), top)
}

/// Returns an authenticated Fleet peer identity for arrival tests.
fn fleet_peer() -> Peer {
    let secret = ensemblr_fleet::MachineSecret::generate().unwrap();
    Peer::Fleet(secret.public())
}

/// Returns a default Workspace request with the optional caller-selected `id`.
fn new_workspace(id: Option<WorkspaceId>) -> NewWorkspace {
    NewWorkspace {
        id,
        project: ProjectId::from_uuid(uuid::Uuid::now_v7()),
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    }
}

/// Fleet creation records the supplied Workspace id or the one the daemon chooses.
#[tokio::test]
async fn a_fleet_peers_new_workspace_is_noted_under_the_id_it_will_have() {
    let (shared, _top) = shared();
    let picked = workspace_id(7);
    let kept = note_asker(
        &shared,
        fleet_peer(),
        Request::CreateWorkspace(new_workspace(Some(picked))),
    );
    assert!(matches!(&kept, Request::CreateWorkspace(new) if new.id == Some(picked)));
    assert!(shared.state.was_asked_from_another_machine(picked));
    let Request::CreateWorkspace(named) = note_asker(
        &shared,
        fleet_peer(),
        Request::CreateWorkspace(new_workspace(None)),
    ) else {
        panic!("the request changed kind");
    };
    let id = named.id.expect("an id was picked");
    assert!(shared.state.was_asked_from_another_machine(id));
}

/// A received Move marks its Workspace as requested by a Fleet peer.
#[tokio::test]
async fn a_move_arriving_from_a_fleet_peer_is_noted() {
    let (shared, _top) = shared();
    let manifest = MoveManifest {
        mv: MoveId::from_uuid(uuid::Uuid::now_v7()),
        workspace: workspace_id(8),
        from: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
        from_machine: "source".to_owned(),
        name: WorkspaceName::new("Moving").unwrap(),
        branch: BranchName::new("feature").unwrap(),
        origin: "example.com/a/b".to_owned(),
        origin_url: "https://example.com/a/b.git".to_owned(),
        harnesses: vec![HarnessId::Fake],
        sessions: 1,
        size: 10,
        hash: BlobHash("00".repeat(32)),
        skipped: Vec::new(),
    };
    let project = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let receive = Request::Move(MoveRequest::Receive {
        manifest: Box::new(manifest),
        project,
    });
    note_asker(&shared, fleet_peer(), receive);
    assert!(shared.state.was_asked_from_another_machine(workspace_id(8)));
}

/// Local creation leaves the Workspace outside the Fleet-requested set.
#[tokio::test]
async fn a_request_on_the_socket_is_not_noted() {
    let (shared, _top) = shared();
    let picked = workspace_id(9);
    let request = Request::CreateWorkspace(new_workspace(Some(picked)));
    let unchanged = note_asker(&shared, Peer::Local, request);
    assert!(matches!(&unchanged, Request::CreateWorkspace(new) if new.id == Some(picked)));
    assert!(!shared.state.was_asked_from_another_machine(picked));
    let Request::CreateWorkspace(local) = note_asker(
        &shared,
        Peer::Local,
        Request::CreateWorkspace(new_workspace(None)),
    ) else {
        panic!("the request changed kind");
    };
    assert_eq!(local.id, None, "the daemon picks it, as before");
}

/// Sends `frame` on `input`, reads a bounded reply from `output` and verifies its request id.
async fn exchange(
    input: &mut tokio::io::DuplexStream,
    output: &mut tokio::io::DuplexStream,
    frame: ClientFrame,
) -> Outcome {
    use ensemblr_protocol::ServerFrame;
    write_message(input, &frame).await.unwrap();
    let reply: ServerFrame = timeout(Duration::from_secs(10), read_message(output))
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    match reply {
        ServerFrame::Response { id, outcome } => {
            assert_eq!(id, frame.id);
            outcome
        }
        other => panic!("expected a response, got {other:?}"),
    }
}

/// Oversized Workspace-list snapshots and updates retire their subscription while Status still answers.
#[tokio::test]
async fn oversized_workspace_routes_are_withdrawn() {
    use ensemblr_protocol::{ProjectInfo, ServerFrame};
    for late in [false, true] {
        let (shared, _top) = shared();
        let project = ProjectInfo {
            id: ProjectId::from_uuid(uuid::Uuid::now_v7()),
            name: ensemblr_core::ProjectName::new("project").unwrap(),
            path: "/project".into(),
            remote: None,
            cloned: false,
            origin: None,
            origin_url: None,
            forge: None,
        };
        let oversized = ProjectInfo {
            path: "x"
                .repeat(ensemblr_protocol::frame::MAX_FRAME as usize + 1)
                .into(),
            ..project.clone()
        };
        shared
            .live
            .hub
            .put_project(if late { project } else { oversized.clone() });
        let (stop, stopping) = watch::channel(false);
        let server = Server {
            shared: shared.clone(),
            stop: Arc::new(stop),
            stopping,
        };
        let (reader, mut input) = tokio::io::duplex(1 << 16);
        let (writer, mut output) = tokio::io::duplex(1 << 16);
        let task = tokio::spawn(serve(
            reader,
            writer,
            server,
            ConnectionId(7),
            (Peer::Local, None),
        ));
        write_message(&mut input, &Hello::new("test"))
            .await
            .unwrap();
        let _: HelloReply = read_message(&mut output).await.unwrap().unwrap();
        let opened = exchange(
            &mut input,
            &mut output,
            ClientFrame {
                id: RequestId(1),
                request: Request::SubscribeWorkspaces,
            },
        )
        .await;
        if late {
            assert!(matches!(opened, Outcome::Ok(_)));
            shared.live.hub.put_project(oversized);
            shared.live.hub.flush();
            let ended: ServerFrame = read_message(&mut output).await.unwrap().unwrap();
            assert!(matches!(
                ended,
                ServerFrame::SubscriptionEnded {
                    subscription: RequestId(1)
                }
            ));
        } else {
            assert!(matches!(opened, Outcome::Err(Failure::Internal)));
        }
        let ended = exchange(
            &mut input,
            &mut output,
            ClientFrame {
                id: RequestId(2),
                request: Request::Unsubscribe {
                    subscription: RequestId(1),
                },
            },
        )
        .await;
        assert!(matches!(ended, Outcome::Err(Failure::UnknownSubscription)));
        let status = exchange(
            &mut input,
            &mut output,
            ClientFrame {
                id: RequestId(3),
                request: Request::Status,
            },
        )
        .await;
        assert!(matches!(status, Outcome::Ok(_)));
        drop(input);
        timeout(crate::PATIENCE, task).await.unwrap().unwrap();
        shared.close_owned();
    }
}

/// Aborting a connection closes its writer even if a full pipe stalls a frame.
#[tokio::test]
async fn an_aborted_connections_writer_stops_mid_write() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let (shared, _top) = shared();
    let (stop, stopping) = watch::channel(false);
    let server = Server {
        shared,
        stop: Arc::new(stop),
        stopping,
    };
    let (reader, mut requests) = tokio::io::duplex(1 << 16);
    let (writer, mut answers) = tokio::io::duplex(8);
    let serving = tokio::spawn(serve(
        reader,
        writer,
        server,
        ConnectionId(1),
        (Peer::Local, None),
    ));
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "test".to_owned(),
    };
    write_message(&mut requests, &hello).await.unwrap();
    let _welcome: HelloReply = read_message(&mut answers).await.unwrap().unwrap();
    let status = ClientFrame {
        id: RequestId(1),
        request: Request::Status,
    };
    write_message(&mut requests, &status).await.unwrap();
    let mut length = [0; 4];
    answers.read_exact(&mut length).await.unwrap();

    serving.abort();

    let gone = async { while answers.write_all(&[0]).await.is_ok() {} };
    assert!(timeout(crate::PATIENCE, gone).await.is_ok());
}

/// A follow-up of the forges' issues ends with its connection, so a client
/// that went away leaves nothing waiting.
#[tokio::test]
async fn a_client_that_goes_away_frees_its_follow_up_of_the_forge_issues() {
    use ensemblr_protocol::IntegrationsRequest;

    let top = tempfile::tempdir().unwrap();
    let config = Config {
        harnesses: false,
        forge_issues_follow_wait: Duration::from_secs(3600),
        ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
    };
    let shared = Shared::open(config).unwrap();
    let (stop, stopping) = watch::channel(false);
    let server = Server {
        shared: shared.clone(),
        stop: Arc::new(stop),
        stopping,
    };
    let (reader, mut input) = tokio::io::duplex(1 << 16);
    let (writer, mut output) = tokio::io::duplex(1 << 16);
    let task = tokio::spawn(serve(
        reader,
        writer,
        server,
        ConnectionId(1),
        (Peer::Local, None),
    ));
    write_message(&mut input, &Hello::new("test"))
        .await
        .unwrap();
    let _: HelloReply = read_message(&mut output).await.unwrap().unwrap();
    let following = ClientFrame {
        id: RequestId(1),
        request: Request::Integrations(IntegrationsRequest::ForgeIssues {
            force: false,
            seen: Some(0),
        }),
    };
    write_message(&mut input, &following).await.unwrap();
    let watched = async |count| {
        let reached = async {
            while shared.integrations.forge_issues.watchers() != count {
                tokio::task::yield_now().await;
            }
        };
        timeout(crate::PATIENCE, reached).await.unwrap();
    };
    watched(1).await;

    drop(input);

    timeout(crate::PATIENCE, task).await.unwrap().unwrap();
    watched(0).await;
    shared.close_owned();
}
