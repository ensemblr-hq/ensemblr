//! The client against a stand-in server on loopback that answers each
//! connection with one fixed HTTP answer.

use ensemblr_base::{EmailAddress, MachineId};
use ensemblr_event::BlobHash;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use uuid::Uuid;

use super::{ServerAddress, SyncClient, SyncError};
use crate::wire::{ErrorKind, MachineToken};

const MACHINE: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

/// A server that answers one request with `status` and `body`, and hands
/// back the request it got.
async fn answering(status: &str, body: &str) -> (SyncClient, JoinHandle<String>) {
    answering_with(status, "", body).await
}

/// [`answering`] with `headers` added to the answer, each ending in
/// `\r\n`.
async fn answering_with(
    status: &str,
    headers: &str,
    body: &str,
) -> (SyncClient, JoinHandle<String>) {
    let (client, requests) = serve(&[(status, headers, body)]).await;
    let one = tokio::spawn(async move { requests.await.unwrap().remove(0) });
    (client, one)
}

/// A server that answers one connection after another with each of
/// `answers`, a status and a body, and hands back the requests it got.
async fn answering_each(answers: &[(&str, &str)]) -> (SyncClient, JoinHandle<Vec<String>>) {
    let answers: Vec<_> = answers
        .iter()
        .map(|(status, body)| (*status, "", *body))
        .collect();
    serve(&answers).await
}

/// [`answering_each`] with extra headers per answer.
async fn serve(answers: &[(&str, &str, &str)]) -> (SyncClient, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let answers: Vec<String> = answers
        .iter()
        .map(|(status, headers, body)| {
            format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{headers}\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
        })
        .collect();
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for answer in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let read = stream.read(&mut buffer).await.unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
            }
            stream.write_all(answer.as_bytes()).await.unwrap();
            stream.shutdown().await.unwrap();
            requests.push(String::from_utf8_lossy(&request).into_owned());
        }
        requests
    });
    let address = ServerAddress::parse(&format!("http://127.0.0.1:{port}")).unwrap();
    (SyncClient::new(address), server)
}

#[tokio::test]
async fn a_sync_server_speaking_this_api_is_taken() {
    let (client, server) = answering("200 OK", r#"{"api":1,"version":"0.1.0"}"#).await;
    let info = client.server_info().await.unwrap();
    assert_eq!(info.version, "0.1.0");
    assert!(server.await.unwrap().starts_with("GET /v1/server HTTP/1.1"));
}

#[tokio::test]
async fn a_server_speaking_another_api_is_refused() {
    let (client, _server) = answering("200 OK", r#"{"api":2,"version":"9.0.0"}"#).await;
    assert_eq!(
        client.server_info().await.unwrap_err(),
        SyncError::UnsupportedApi { api: 2 }
    );
}

#[tokio::test]
async fn a_web_page_is_not_a_sync_server() {
    let (client, _server) = answering("200 OK", "<html>Welcome</html>").await;
    assert_eq!(
        client.server_info().await.unwrap_err(),
        SyncError::NotSyncServer {
            status: 200,
            server: None
        }
    );
}

#[tokio::test]
async fn a_404_from_a_proxy_keeps_its_status_and_server_header() {
    let (client, _server) = answering_with("404 Not Found", "Server: cloudflare\r\n", "").await;
    assert_eq!(
        client.server_info().await.unwrap_err(),
        SyncError::NotSyncServer {
            status: 404,
            server: Some("cloudflare".to_owned())
        }
    );
}

#[tokio::test]
async fn a_404_without_a_server_header_keeps_only_its_status() {
    let (client, _server) = answering("404 Not Found", "").await;
    assert_eq!(
        client.server_info().await.unwrap_err(),
        SyncError::NotSyncServer {
            status: 404,
            server: None
        }
    );
}

#[tokio::test]
async fn a_success_that_isnt_json_keeps_its_status_and_server_header() {
    let (client, _server) =
        answering_with("200 OK", "Server: nginx\r\n", "<html>Welcome</html>").await;
    assert_eq!(
        client.server_info().await.unwrap_err(),
        SyncError::NotSyncServer {
            status: 200,
            server: Some("nginx".to_owned())
        }
    );
}

#[tokio::test]
async fn a_refusal_comes_back_with_the_servers_reason() {
    let (client, server) = answering(
        "429 Too Many Requests",
        r#"{"kind":"rate_limited","message":"Too many codes.","retry_after_seconds":300}"#,
    )
    .await;
    let email = EmailAddress::parse("ada@example.com").unwrap();
    let error = client.request_code(&email).await.unwrap_err();
    assert_eq!(error.kind(), Some(ErrorKind::RateLimited));
    let request = server.await.unwrap();
    assert!(request.starts_with("POST /v1/codes HTTP/1.1"), "{request}");
}

#[tokio::test]
async fn signed_requests_carry_the_token() {
    let (client, server) = answering("200 OK", r#"{"account_deleted":true}"#).await;
    let token = MachineToken::new("t0ken".to_owned());
    let machine: MachineId = MACHINE.parse().unwrap();
    assert!(client.sign_out_machine(&token, machine).await.unwrap());
    let request = server.await.unwrap();
    assert!(request.starts_with(&format!("DELETE /v1/machines/{MACHINE} HTTP/1.1")));
    assert!(
        request
            .to_ascii_lowercase()
            .contains("authorization: bearer t0ken"),
        "{request}"
    );
}

#[tokio::test]
async fn a_server_that_isnt_there_is_unreachable() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let address = ServerAddress::parse(&format!("http://127.0.0.1:{port}")).unwrap();
    let error = SyncClient::new(address).server_info().await.unwrap_err();
    assert!(matches!(error, SyncError::Unreachable { .. }), "{error:?}");
}

/// The error from opening the push socket at a server that answers
/// `401 Unauthorized` with `body`.
async fn refused_push(body: &str) -> SyncError {
    let (client, _server) = answering("401 Unauthorized", body).await;
    let token = MachineToken::new("t0ken".to_owned());
    client.connect_push(&token).await.unwrap_err()
}

#[tokio::test]
async fn a_push_socket_refused_with_401_means_signed_out() {
    let error = refused_push(r#"{"kind":"signed_out","message":"Signed out."}"#).await;
    assert!(error.is_signed_out(), "{error:?}");
}

#[tokio::test]
async fn a_push_socket_refused_by_a_gateway_isnt_signed_out() {
    let error = refused_push("<html>Sign in</html>").await;
    assert!(!error.is_signed_out(), "{error:?}");
    assert!(matches!(error, SyncError::Unreachable { .. }), "{error:?}");
}

#[tokio::test]
async fn a_bare_401_at_the_push_handshake_is_checked_with_the_account() {
    let signed_out = r#"{"kind":"signed_out","message":"Signed out."}"#;
    let (client, server) =
        answering_each(&[("401 Unauthorized", ""), ("401 Unauthorized", signed_out)]).await;
    let token = MachineToken::new("t0ken".to_owned());
    let error = client.connect_push(&token).await.unwrap_err();
    assert!(error.is_signed_out(), "{error:?}");
    let requests = server.await.unwrap();
    assert!(
        requests[1].starts_with("GET /v1/account HTTP/1.1"),
        "{requests:?}"
    );

    let (client, _server) = answering_each(&[
        ("401 Unauthorized", ""),
        (
            "200 OK",
            r#"{"account":{"id":"67e55044-10b1-426f-9247-bb680e5fe0c8","email":"ada@example.com"},"machines":[]}"#,
        ),
    ])
    .await;
    let error = client.connect_push(&token).await.unwrap_err();
    assert!(!error.is_signed_out(), "{error:?}");
}

/// Downloads the blob of `wanted` from a server that answers `status` and
/// `body`, which fails: the error, and how many files are left in the
/// directory it was to go to.
async fn failed_download(status: &str, body: &str, wanted: &[u8]) -> (SyncError, usize) {
    let (client, _server) = answering(status, body).await;
    let token = MachineToken::new("t0ken".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("notes.txt");
    let error = client
        .get_blob(&token, &BlobHash::of(wanted), &destination)
        .await
        .unwrap_err();
    (error, std::fs::read_dir(directory.path()).unwrap().count())
}

#[tokio::test]
async fn a_blob_whose_bytes_dont_hash_to_its_name_is_unreachable_and_leaves_no_file() {
    let (error, left) =
        failed_download("200 OK", "not what was asked for", b"what was asked for").await;
    let SyncError::Unreachable { reason } = &error else {
        panic!("{error:?}");
    };
    assert!(reason.contains("damaged"), "{reason}");
    assert_eq!(left, 0);
}

#[tokio::test]
async fn a_download_announcing_more_than_any_blob_holds_writes_nothing() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let announced = crate::wire::MAX_BLOB_BYTES + 1;
    let _server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buffer = [0; 4096];
        let _ = stream.read(&mut buffer).await.unwrap();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n\
             Content-Length: {announced}\r\nConnection: close\r\n\r\nendless"
        );
        let _ = stream.write_all(head.as_bytes()).await;
    });
    let address = ServerAddress::parse(&format!("http://127.0.0.1:{port}")).unwrap();
    let client = SyncClient::new(address);
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("notes.txt");

    let error = client
        .get_blob(
            &MachineToken::new("t0ken".to_owned()),
            &BlobHash::of(b"x"),
            &destination,
        )
        .await
        .unwrap_err();

    let SyncError::Unreachable { reason } = &error else {
        panic!("{error:?}");
    };
    assert!(reason.contains("more than"), "{reason}");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_downloaded_file_is_readable_by_the_user_alone_and_no_temporary_file_stays() {
    use std::os::unix::fs::PermissionsExt;

    let (client, _server) = answering("200 OK", "what was asked for").await;
    let token = MachineToken::new("t0ken".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("notes.txt");

    client
        .get_blob(&token, &BlobHash::of(b"what was asked for"), &destination)
        .await
        .unwrap();

    assert_eq!(
        std::fs::read_to_string(&destination).unwrap(),
        "what was asked for"
    );
    let mode = std::fs::metadata(&destination)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[tokio::test]
async fn a_download_never_writes_through_a_link_planted_where_its_temporary_file_would_go() {
    // The name has random digits, so nothing can be planted at it ahead of
    // time; a link left at the destination is replaced, not followed.
    let (client, _server) = answering("200 OK", "fresh").await;
    let token = MachineToken::new("t0ken".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let outside = directory.path().join("outside.txt");
    std::fs::write(&outside, "precious").unwrap();
    let destination = directory.path().join("notes.txt");
    std::os::unix::fs::symlink(&outside, &destination).unwrap();

    client
        .get_blob(&token, &BlobHash::of(b"fresh"), &destination)
        .await
        .unwrap();

    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "precious");
    assert_eq!(std::fs::read_to_string(&destination).unwrap(), "fresh");
    assert!(
        !std::fs::symlink_metadata(&destination)
            .unwrap()
            .is_symlink()
    );
}

#[tokio::test]
async fn a_refused_download_is_the_servers_reason_and_leaves_no_file() {
    let refusal = r#"{"kind":"not_found","message":"No such blob."}"#;
    let (error, left) = failed_download("404 Not Found", refusal, b"x").await;
    assert_eq!((error.kind(), left), (Some(ErrorKind::NotFound), 0));
}

#[tokio::test]
async fn a_blob_that_cant_be_read_is_a_local_error_that_says_which_file() {
    let (client, _server) = answering("204 No Content", "").await;
    let token = MachineToken::new("t0ken".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("gone.txt");

    let error = client
        .put_blob(&token, &BlobHash::of(b"x"), &missing)
        .await
        .unwrap_err();

    let SyncError::Local { reason } = &error else {
        panic!("{error:?}");
    };
    assert!(reason.contains("gone.txt"), "{reason}");
}

#[tokio::test]
async fn a_turn_is_claimed_renewed_and_released_with_post_put_and_delete() {
    let granted = r#"{"result":"granted","lease":3,"lease_seconds":90}"#;
    let (client, requests) = answering_each(&[
        ("200 OK", granted),
        ("200 OK", granted),
        ("204 No Content", ""),
    ])
    .await;
    let token = MachineToken::new("t0ken".to_owned());
    let task: Uuid = "00000000-0000-0000-0000-000000000001".parse().unwrap();

    client.claim_turn(&token, task).await.unwrap();
    client.renew_turn(&token, task, 3).await.unwrap();
    client.release_turn(&token, task, 3).await.unwrap();

    let requests = requests.await.unwrap();
    for (request, method) in requests.iter().zip(["POST", "PUT"]) {
        let line = format!("{method} /v1/turns/{task} HTTP/1.1");
        assert!(request.starts_with(&line), "{request}");
    }
    // A release names its lease.
    let line = format!("DELETE /v1/turns/{task}?lease=3 HTTP/1.1");
    assert!(requests[2].starts_with(&line), "{}", requests[2]);
}
