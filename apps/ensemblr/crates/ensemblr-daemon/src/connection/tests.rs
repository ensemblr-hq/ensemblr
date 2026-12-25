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

/// Oversized Workspace-list snapshots and updates retire their subscription while Status still answers.
#[tokio::test]
async fn oversized_workspace_routes_are_withdrawn() {
    use ensemblr_protocol::{ProjectInfo, ServerFrame};
    for late in [false, true] {
        let (shared, _top) = shared();
        let project = ProjectInfo {
            id: ProjectId::from_uuid(uuid::Uuid::now_v7()),
            name: ensemblr_core::ProjectName::new("project").unwrap(),
            path: "/project".into(), remote: None, cloned: false,
            origin: None, origin_url: None, forge: None,
        };
        let oversized = ProjectInfo { path: "x".repeat(ensemblr_protocol::frame::MAX_FRAME as usize + 1).into(), ..project.clone() };
        shared.live.hub.put_project(if late { project } else { oversized.clone() });
        let (stop, stopping) = watch::channel(false);
        let server = Server { shared: shared.clone(), stop: Arc::new(stop), stopping };
        let (reader, mut input) = tokio::io::duplex(1 << 16);
        let (writer, mut output) = tokio::io::duplex(1 << 16);
        let task = tokio::spawn(serve(reader, writer, server, ConnectionId(7), (Peer::Local, None)));
        write_message(&mut input, &Hello::new("test")).await.unwrap();
        let _: HelloReply = read_message(&mut output).await.unwrap().unwrap();
        write_message(&mut input, &ClientFrame { id: RequestId(1), request: Request::SubscribeWorkspaces }).await.unwrap();
        if late {
            let opened: ServerFrame = read_message(&mut output).await.unwrap().unwrap();
            assert!(matches!(opened, ServerFrame::Response { id: RequestId(1), outcome: Outcome::Ok(_) }));
            shared.live.hub.put_project(oversized);
            shared.live.hub.flush();
        }
        let refused: ServerFrame = read_message(&mut output).await.unwrap().unwrap();
        if late { assert!(matches!(refused, ServerFrame::SubscriptionEnded { subscription: RequestId(1) })); }
        else { assert!(matches!(refused, ServerFrame::Response { id: RequestId(1), outcome: Outcome::Err(Failure::Internal) })); }
        write_message(&mut input, &ClientFrame { id: RequestId(2), request: Request::Unsubscribe { subscription: RequestId(1) } }).await.unwrap();
        let ended: ServerFrame = read_message(&mut output).await.unwrap().unwrap();
        assert!(matches!(ended, ServerFrame::Response { id: RequestId(2), outcome: Outcome::Err(Failure::UnknownSubscription) }));
        write_message(&mut input, &ClientFrame { id: RequestId(3), request: Request::Status }).await.unwrap();
        let status: ServerFrame = read_message(&mut output).await.unwrap().unwrap();
        assert!(matches!(status, ServerFrame::Response { id: RequestId(3), outcome: Outcome::Ok(_) }));
        drop(input);
        timeout(Duration::from_secs(5), task).await.unwrap().unwrap();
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
        offer_cutover_review: false,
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
    assert!(timeout(Duration::from_secs(5), gone).await.is_ok());
}
