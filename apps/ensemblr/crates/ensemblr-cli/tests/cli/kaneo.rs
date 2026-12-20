//! Kaneo command and Workspace-source coverage through the CLI socket.
use super::*;
/// Refuses command-line credentials and lets the daemon reject unsafe addresses.
#[tokio::test]
async fn kaneo_connect_refuses_argument_keys_and_insecure_remote_addresses() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("kaneo.sock");
    let output = ensemblr(
        &socket,
        &["kaneo", "connect", "--api-key", "test-placeholder"],
    )
    .await;
    assert_eq!(output.status.code(), Some(2));
    let config = Config::new(Places::under(&directory.path().join("places")));
    let daemon = Daemon::start(config).await.unwrap();
    let output = ensemblr_with_input(
        daemon.socket(),
        &["kaneo", "connect", "--address", "http://remote.example"],
        b"test-placeholder\n",
    )
    .await;
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("AddressInvalid"),
        "{}",
        stderr(&output)
    );
    assert!(!stderr(&output).contains("test-placeholder"));
    daemon.shutdown().await;
}

/// Sends a redirected key only over the socket and lists and disconnects the returned account.
#[tokio::test]
async fn kaneo_stdin_connect_accounts_and_disconnect() {
    use ensemblr_core::integrations::KaneoAccountId;
    use ensemblr_protocol::{IntegrationsInfo, KaneoAccountInfo, KeyringState};
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("kaneo.sock");
    let account = KaneoAccountInfo {
        id: KaneoAccountId::from_uuid(uuid::Uuid::from_u128(42)),
        address: "https://kaneo.example".into(),
        ..KaneoAccountInfo::default()
    };
    let listener = UnixListener::bind(&socket).unwrap();
    let server = tokio::spawn(linear_request(
        listener,
        Outcome::Ok(Response::Integrations(
            IntegrationsResponse::KaneoSignedIn {
                account: account.clone(),
            },
        )),
    ));
    let output = ensemblr_with_input(
        &socket,
        &[
            "kaneo",
            "connect",
            "--address",
            "https://kaneo.example",
            "--api-address",
            "https://api.example",
        ],
        b"test-placeholder\n",
    )
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!stderr(&output).contains("test-placeholder"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("test-placeholder"));
    match server.await.unwrap() {
        Request::Integrations(IntegrationsRequest::KaneoConnect {
            address,
            api_address,
            key,
            ..
        }) => {
            assert_eq!(address, "https://kaneo.example");
            assert_eq!(api_address.as_deref(), Some("https://api.example"));
            assert_eq!(key.expose(), "test-placeholder");
        }
        other => panic!("wrong request: {other:?}"),
    }
    std::fs::remove_file(&socket).unwrap();
    let listener = UnixListener::bind(&socket).unwrap();
    let info = IntegrationsInfo {
        keyring: KeyringState::Memory,
        linear_client_id: false,
        linear: vec![],
        kaneo: vec![account.clone()],
        infisical: vec![],
    };
    let server = tokio::spawn(linear_request(
        listener,
        Outcome::Ok(Response::Integrations(IntegrationsResponse::Info { info })),
    ));
    let output = ensemblr(&socket, &["kaneo", "accounts", "--json"]).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(String::from_utf8_lossy(&output.stdout).contains("https://kaneo.example"));
    assert!(matches!(
        server.await.unwrap(),
        Request::Integrations(IntegrationsRequest::Overview)
    ));
    std::fs::remove_file(&socket).unwrap();
    let listener = UnixListener::bind(&socket).unwrap();
    let server = tokio::spawn(linear_request(listener, Outcome::Ok(overview(account.id))));
    let output = ensemblr(&socket, &["kaneo", "disconnect", &account.id.to_string()]).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        matches!(server.await.unwrap(), Request::Integrations(IntegrationsRequest::KaneoSignOut { account: id }) if id == account.id)
    );
}

/// Provides an organization-scoped issue detail for CLI source resolution.
fn detail() -> ensemblr_protocol::IssueDetail {
    use ensemblr_core::integrations::{
        IssueContainer, IssueOwner, IssueState, KaneoOrganizationId, TrackerIssue, TrackerKey,
    };
    let row = TrackerIssue {
        key: TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new("org"),
            key: "ENG-12".into(),
        },
        identifier: "ENG-12".into(),
        title: "Fix it".into(),
        url: "https://kaneo.example/acme/task/ENG-12".into(),
        container: Some(IssueContainer {
            id: "project".into(),
            key: "ENG".into(),
            name: "Engineering".into(),
        }),
        owner: Some(IssueOwner {
            id: "org".into(),
            name: "Acme".into(),
        }),
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: "Open".into(),
        assignee: None,
        account: None,
        takers: vec![],
        updated_at: String::new(),
    };
    ensemblr_protocol::IssueDetail {
        issue: row,
        state_id: "open".into(),
        state_name: "Open".into(),
        description: None,
        comments: vec![],
        comments_incomplete: false,
        cycle: None,
        branch_name: None,
        labels: vec![],
    }
}

/// Returns the connected instance and its reachable organization for link recognition.
fn overview(account: ensemblr_core::integrations::KaneoAccountId) -> Response {
    use ensemblr_protocol::{IntegrationsInfo, KaneoAccountInfo, KaneoOrganization, KeyringState};
    Response::Integrations(IntegrationsResponse::Info {
        info: IntegrationsInfo {
            keyring: KeyringState::Memory,
            linear_client_id: false,
            linear: vec![],
            infisical: vec![],
            kaneo: vec![KaneoAccountInfo {
                id: account,
                address: "https://kaneo.example".into(),
                organizations: vec![KaneoOrganization {
                    id: "org".into(),
                    name: "Acme".into(),
                    slug: "acme".into(),
                }],
                ..KaneoAccountInfo::default()
            }],
        },
    })
}

/// Serves `responses` on one CLI connection, returning its final request.
async fn sequence(listener: UnixListener, responses: Vec<Outcome>) -> Request {
    let (mut stream, _) = listener.accept().await.unwrap();
    let _: Hello = read_message(&mut stream).await.unwrap().unwrap();
    write_message(
        &mut stream,
        &HelloReply::Welcome {
            protocol: PROTOCOL_VERSION,
            daemon: "test".into(),
            cutover_review_pending: false,
        },
    )
    .await
    .unwrap();
    let mut requests = Vec::new();
    for outcome in responses {
        let frame: ClientFrame = read_message(&mut stream).await.unwrap().unwrap();
        write_message(
            &mut stream,
            &ServerFrame::Response {
                id: frame.id,
                outcome,
            },
        )
        .await
        .unwrap();
        requests.push(frame.request);
    }
    requests.pop().unwrap()
}

/// Converts both Kaneo link shapes into account-scoped Workspace creation requests.
#[tokio::test]
async fn workspace_create_accepts_kaneo_issue_links() {
    use ensemblr_core::integrations::KaneoAccountId;
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("kaneo.sock");
    let account = KaneoAccountId::from_uuid(uuid::Uuid::from_u128(42));
    for (url, expected) in [
        ("https://kaneo.example/acme/task/ENG-12/title", "ENG-12"),
        (
            "https://kaneo.example/dashboard/workspace/org/project/project/task/task-id",
            "task-id",
        ),
    ] {
        let listener = UnixListener::bind(&socket).unwrap();
        let project = ensemblr_protocol::ProjectInfo {
            id: ensemblr_core::ProjectId::from_uuid(uuid::Uuid::from_u128(3)),
            name: ensemblr_core::ProjectName::new("bach").unwrap(),
            path: "/checkout".into(),
            cloned: false,
            remote: None,
            origin: None,
            origin_url: None,
            forge: None,
        };
        let responses = vec![
            Outcome::Ok(overview(account)),
            Outcome::Ok(Response::Integrations(IntegrationsResponse::Issue {
                detail: Box::new(detail()),
            })),
            Outcome::Ok(Response::Projects {
                projects: vec![project],
            }),
            Outcome::Err(Failure::Internal),
        ];
        let server = tokio::spawn(sequence(listener, responses));
        let output = ensemblr(&socket, &["workspace", "create", "bach", "--issue", url]).await;
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert!(
            matches!(server.await.unwrap(), Request::CreateWorkspace(ensemblr_protocol::NewWorkspace { source: ensemblr_protocol::SourceRequest::KaneoIssue { account: id, issue }, .. }) if id == account && issue.as_str() == expected)
        );
        std::fs::remove_file(&socket).unwrap();
    }
}
