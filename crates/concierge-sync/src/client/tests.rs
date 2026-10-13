//! The client against a stand-in server on loopback that answers each
//! connection with one fixed HTTP answer.

use concierge_core::{EmailAddress, MachineId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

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
    let (client, server) = answering("204 No Content", "").await;
    let token = MachineToken::new("t0ken".to_owned());
    let machine: MachineId = MACHINE.parse().unwrap();
    client.sign_out_machine(&token, machine).await.unwrap();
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

#[tokio::test]
async fn a_push_socket_refused_with_401_means_signed_out() {
    let (client, _server) = answering(
        "401 Unauthorized",
        r#"{"kind":"signed_out","message":"Signed out."}"#,
    )
    .await;
    let token = MachineToken::new("t0ken".to_owned());
    let error = client.connect_push(&token).await.unwrap_err();
    assert!(error.is_signed_out(), "{error:?}");
}

#[tokio::test]
async fn a_push_socket_refused_by_a_gateway_isnt_signed_out() {
    let (client, _server) = answering("401 Unauthorized", "<html>Sign in</html>").await;
    let token = MachineToken::new("t0ken".to_owned());
    let error = client.connect_push(&token).await.unwrap_err();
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
