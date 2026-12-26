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
        fleet: None,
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
            fleet: None,
        },
    })
}

/// Serves `responses` on one CLI connection, returning every request in order.
pub(super) async fn sequence(listener: UnixListener, responses: Vec<Outcome>) -> Vec<Request> {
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
    requests
}

/// Returns the repository row used by the CLI Workspace-creation socket tests.
fn project_info() -> ensemblr_protocol::ProjectInfo {
    ensemblr_protocol::ProjectInfo {
        id: ensemblr_core::ProjectId::from_uuid(uuid::Uuid::from_u128(3)),
        name: ensemblr_core::ProjectName::new("bach").unwrap(),
        path: "/checkout".into(),
        cloned: false,
        remote: None,
        origin: None,
        origin_url: None,
        forge: None,
    }
}

/// Converts both Kaneo link shapes into account-scoped Workspace creation requests.
#[tokio::test]
async fn workspace_create_accepts_kaneo_issue_links() {
    use ensemblr_core::integrations::KaneoAccountId;
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("kaneo.sock");
    let account = KaneoAccountId::from_uuid(uuid::Uuid::from_u128(42));
    for (url, expected) in [
        ("https://kaneo.example/acme/task/ENG-12/title", "task-id"),
        (
            "https://kaneo.example/dashboard/workspace/org/project/project/task/task-id",
            "task-id",
        ),
    ] {
        let listener = UnixListener::bind(&socket).unwrap();
        let project = project_info();
        let responses = vec![
            Outcome::Ok(overview(account)),
            Outcome::Ok(Response::Integrations(
                IntegrationsResponse::KaneoIssueResolved {
                    issue: ensemblr_core::integrations::KaneoIssueId::new("task-id"),
                },
            )),
            Outcome::Ok(Response::Projects {
                projects: vec![project],
            }),
            Outcome::Err(Failure::Internal),
        ];
        let server = tokio::spawn(sequence(listener, responses));
        let output = ensemblr(&socket, &["workspace", "create", "bach", "--issue", url]).await;
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert!(
            matches!(server.await.unwrap().into_iter().last().unwrap(), Request::CreateWorkspace(ensemblr_protocol::NewWorkspace { source: ensemblr_protocol::SourceRequest::KaneoIssue { account: id, issue }, .. }) if id == account && issue.as_str() == expected)
        );
        std::fs::remove_file(&socket).unwrap();
    }
}

/// Verifies a failed first account does not discard the link's organization or hide a later matching account.
#[tokio::test]
async fn workspace_kaneo_link_tries_all_instance_accounts_with_organization_intact() {
    use ensemblr_core::integrations::{KaneoAccountId, KaneoIssueId};
    use ensemblr_protocol::{KaneoAccountInfo, KaneoOrganization};
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("kaneo.sock");
    let first = KaneoAccountId::from_uuid(uuid::Uuid::from_u128(41));
    let second = KaneoAccountId::from_uuid(uuid::Uuid::from_u128(42));
    let url = "https://kaneo.example/acme/task/ENG-12";
    for first_organization in ["beta", "acme"] {
        let Response::Integrations(IntegrationsResponse::Info { info }) = overview(second) else {
            panic!("overview");
        };
        let first_account = KaneoAccountInfo {
            id: first,
            organizations: vec![KaneoOrganization {
                id: first_organization.into(),
                name: first_organization.into(),
                slug: first_organization.into(),
            }],
            ..info.kaneo[0].clone()
        };
        let info = ensemblr_protocol::IntegrationsInfo {
            kaneo: vec![first_account, info.kaneo[0].clone()],
            ..info
        };
        let listener = UnixListener::bind(&socket).unwrap();
        let server = tokio::spawn(sequence(
            listener,
            vec![
                Outcome::Ok(Response::Integrations(IntegrationsResponse::Info { info })),
                Outcome::Err(Failure::Internal),
                Outcome::Ok(Response::Integrations(
                    IntegrationsResponse::KaneoIssueResolved {
                        issue: KaneoIssueId::new("acme-task"),
                    },
                )),
                Outcome::Ok(Response::Projects {
                    projects: vec![project_info()],
                }),
                Outcome::Err(Failure::Internal),
            ],
        ));
        let output = ensemblr(&socket, &["workspace", "create", "bach", "--issue", url]).await;
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        let requests = server.await.unwrap();
        for (request, expected) in requests[1..3].iter().zip([first, second]) {
            assert!(
                matches!(request, Request::Integrations(IntegrationsRequest::ResolveKaneoLink { account, link }) if *account == expected && link == url)
            );
        }
        assert!(matches!(&requests[3], Request::ListProjects));
        assert!(
            matches!(&requests[4], Request::CreateWorkspace(ensemblr_protocol::NewWorkspace { source: ensemblr_protocol::SourceRequest::KaneoIssue { account, issue }, .. }) if *account == second && issue.as_str() == "acme-task")
        );
        std::fs::remove_file(&socket).unwrap();
    }
}
