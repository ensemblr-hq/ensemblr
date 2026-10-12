//! The proxy against real sockets: a Unix or loopback TCP client, the proxy
//! and a local TCP server standing in for the internet.
#![expect(clippy::unwrap_used, reason = "a broken fixture should fail the test")]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use concierge_sandbox::{Endpoint, HostPattern, NetworkPolicy, Proxy, ProxyError};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixStream};
use tokio::time::timeout;

const REFUSAL: &str = "Add the host to this Task's allowlist.";
const WAIT: Duration = Duration::from_secs(5);

fn allow(patterns: &[&str]) -> NetworkPolicy {
    NetworkPolicy::Allowlist(
        patterns
            .iter()
            .map(|pattern| pattern.parse::<HostPattern>().unwrap())
            .collect(),
    )
}

async fn start(dir: &TempDir, policy: NetworkPolicy) -> Proxy {
    start_forwarding(dir, policy, &[]).await
}

async fn start_forwarding(dir: &TempDir, policy: NetworkPolicy, forwarded: &[u16]) -> Proxy {
    Proxy::start(
        dir.path().join("proxy.sock"),
        policy,
        forwarded,
        &[],
        REFUSAL,
    )
    .await
    .unwrap()
}

async fn local_listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Echoes everything the first client sends.
async fn echo_server() -> u16 {
    let (listener, port) = local_listener().await;
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buffer = [0_u8; 256];
        loop {
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            if read == 0 || stream.write_all(&buffer[..read]).await.is_err() {
                break;
            }
        }
    });
    port
}

/// Reads one byte at a time up to and including the blank line.
async fn read_head(stream: &mut (impl AsyncReadExt + Unpin)) -> Vec<u8> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(timeout(WAIT, stream.read_u8()).await.unwrap().unwrap());
    }
    head
}

async fn read_to_end(stream: &mut UnixStream) -> String {
    let mut bytes = Vec::new();
    timeout(WAIT, stream.read_to_end(&mut bytes))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8(bytes).unwrap()
}

async fn exchange(proxy: &Proxy, request: &[u8]) -> String {
    let mut client = UnixStream::connect(proxy.socket().unwrap()).await.unwrap();
    client.write_all(request).await.unwrap();
    read_to_end(&mut client).await
}

fn connect_request(host: &str, port: u16) -> Vec<u8> {
    format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n").into_bytes()
}

async fn assert_echo_through_tunnel(proxy: &Proxy, host: &str) {
    let port = echo_server().await;
    let mut client = UnixStream::connect(proxy.socket().unwrap()).await.unwrap();
    client
        .write_all(&connect_request(host, port))
        .await
        .unwrap();
    let head = String::from_utf8(read_head(&mut client).await).unwrap();
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");

    client.write_all(b"ping").await.unwrap();
    let mut echoed = [0_u8; 4];
    timeout(WAIT, client.read_exact(&mut echoed))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&echoed, b"ping");
}

/// The first line and the headers of the proxy's answer, without waiting for
/// the end: a tunnel that opens stays open.
async fn answer_head(proxy: &Proxy, request: &[u8]) -> String {
    let mut client = UnixStream::connect(proxy.socket().unwrap()).await.unwrap();
    client.write_all(request).await.unwrap();
    String::from_utf8(read_head(&mut client).await).unwrap()
}

#[tokio::test]
async fn connect_to_an_allowed_host_on_another_port_gets_a_403_naming_the_port() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["127.0.0.1"])).await;
    let (listener, port) = local_listener().await;

    let response = exchange(&proxy, &connect_request("127.0.0.1", port)).await;

    assert!(
        response.starts_with("HTTP/1.1 403 Forbidden\r\n"),
        "{response}"
    );
    let body = response.split_once("\r\n\r\n").unwrap().1;
    assert_eq!(
        body,
        format!(
            "Concierge's sandbox didn't let this Task reach port {port} on 127.0.0.1. \
             At this Task's Access level only ports 80 and 443 are open.\n"
        )
    );
    let reached = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(reached.is_err(), "the server saw a connection");
}

#[tokio::test]
async fn allowlist_refuses_every_port_but_80_and_443() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["*.invalid"])).await;

    for port in [22, 25, 3128, 8080, 8443] {
        let response = exchange(&proxy, &connect_request("nothing.invalid", port)).await;
        assert!(response.starts_with("HTTP/1.1 403"), "{port}: {response}");
        assert!(
            response.contains(&format!("reach port {port} on nothing.invalid")),
            "{response}"
        );
    }
    for port in [80, 443] {
        // Past the policy, the name doesn't resolve.
        let response = exchange(&proxy, &connect_request("nothing.invalid", port)).await;
        assert!(response.starts_with("HTTP/1.1 502"), "{port}: {response}");
    }
}

#[tokio::test]
async fn host_off_the_allowlist_is_refused_for_its_host_before_its_port() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["example.com"])).await;

    let response = exchange(&proxy, &connect_request("example.org", 22)).await;

    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(
        response.contains(&format!("reach example.org. {REFUSAL}")),
        "{response}"
    );
}

#[tokio::test]
async fn the_proxy_remembers_each_host_it_refused_once_in_order() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["example.com"])).await;

    for host in ["MCP.Linear.app", "example.org", "mcp.linear.app."] {
        exchange(&proxy, &connect_request(host, 443)).await;
    }
    // Refused for its port, not its host: the list can't help with that.
    exchange(&proxy, &connect_request("example.com", 22)).await;

    assert_eq!(proxy.refused_hosts(), ["mcp.linear.app", "example.org"]);
}

#[tokio::test]
async fn open_policy_allows_any_port() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    // `echo_server` listens on a port the kernel picks, never 80 or 443.
    assert_echo_through_tunnel(&proxy, "localhost").await;
}

#[tokio::test]
async fn connect_to_a_host_off_the_allowlist_gets_a_403_and_never_reaches_it() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["example.com"])).await;
    let (listener, port) = local_listener().await;

    let response = exchange(&proxy, &connect_request("127.0.0.1", port)).await;

    assert!(
        response.starts_with("HTTP/1.1 403 Forbidden\r\n"),
        "{response}"
    );
    assert!(response.contains("Connection: close"), "{response}");
    assert!(response.contains("Content-Type: text/plain"), "{response}");
    let body = response.split_once("\r\n\r\n").unwrap().1;
    assert_eq!(
        body,
        format!("Concierge's sandbox didn't let this Task reach 127.0.0.1. {REFUSAL}\n")
    );
    assert!(response.contains(&format!("Content-Length: {}", body.len())));
    let reached = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(reached.is_err(), "the server saw a connection");
}

#[tokio::test]
async fn wildcard_entry_does_not_open_the_apex() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["*.example.com"])).await;

    let response = exchange(&proxy, &connect_request("example.com", 443)).await;

    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
}

#[tokio::test]
async fn open_policy_allows_any_host() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    assert_echo_through_tunnel(&proxy, "127.0.0.1").await;
}

#[tokio::test]
async fn connect_to_an_ipv6_literal_is_checked_without_brackets() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["example.com"])).await;

    let response = exchange(&proxy, b"CONNECT [::1]:443 HTTP/1.1\r\n\r\n").await;

    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(response.contains("reach ::1."), "{response}");
}

/// Accepts one connection, returns what the client sent and answers `ok`.
async fn fake_origin(body_len: usize) -> (u16, tokio::task::JoinHandle<Vec<u8>>) {
    let (listener, port) = local_listener().await;
    let seen = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = read_head(&mut stream).await;
        let mut body = vec![0_u8; body_len];
        timeout(WAIT, stream.read_exact(&mut body))
            .await
            .unwrap()
            .unwrap();
        request.extend_from_slice(&body);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
            .await
            .unwrap();
        request
    });
    (port, seen)
}

#[tokio::test]
async fn absolute_form_request_reaches_the_origin_in_origin_form() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let (port, seen) = fake_origin(5).await;
    let request = format!(
        "POST http://127.0.0.1:{port}/a/b?x=1 HTTP/1.1\r\n\
         Host: wrong.example\r\n\
         Proxy-Connection: keep-alive\r\n\
         proxy-authorization: Basic abc\r\n\
         Connection: keep-alive\r\n\
         KEEP-ALIVE: timeout=5\r\n\
         Content-Length: 5\r\n\
         X-Kept: yes\r\n\
         \r\n\
         hello"
    );

    let response = exchange(&proxy, request.as_bytes()).await;

    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.ends_with("ok"), "{response}");
    let forwarded = String::from_utf8(seen.await.unwrap()).unwrap();
    assert!(
        forwarded.starts_with("POST /a/b?x=1 HTTP/1.1\r\n"),
        "{forwarded}"
    );
    assert_eq!(forwarded.matches("Connection: close\r\n").count(), 1);
    let lowered = forwarded.to_ascii_lowercase();
    assert!(!lowered.contains("proxy-"), "{forwarded}");
    assert!(!lowered.contains("keep-alive"), "{forwarded}");
    assert!(!lowered.contains("wrong.example"), "{forwarded}");
    assert!(forwarded.contains(&format!("Host: 127.0.0.1:{port}\r\n")));
    assert!(forwarded.contains("Content-Length: 5\r\n"));
    assert!(forwarded.contains("X-Kept: yes\r\n"));
    assert!(forwarded.ends_with("\r\n\r\nhello"), "{forwarded}");
}

#[tokio::test]
async fn absolute_form_request_without_a_path_asks_for_the_root() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let (port, seen) = fake_origin(0).await;

    let response = exchange(
        &proxy,
        format!("GET http://127.0.0.1:{port} HTTP/1.1\r\n\r\n").as_bytes(),
    )
    .await;

    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    let forwarded = String::from_utf8(seen.await.unwrap()).unwrap();
    assert!(forwarded.starts_with("GET / HTTP/1.1\r\n"), "{forwarded}");
}

#[tokio::test]
async fn absolute_form_request_to_a_host_off_the_allowlist_gets_a_403() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["example.com"])).await;
    let (listener, port) = local_listener().await;

    let response = exchange(
        &proxy,
        format!("GET http://127.0.0.1:{port}/ HTTP/1.1\r\n\r\n").as_bytes(),
    )
    .await;

    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    let reached = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(reached.is_err(), "the server saw a connection");
}

#[tokio::test]
async fn absolute_form_request_to_an_allowed_host_on_another_port_gets_a_403() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["127.0.0.1"])).await;
    let (listener, port) = local_listener().await;

    let response = exchange(
        &proxy,
        format!("GET http://127.0.0.1:{port}/ HTTP/1.1\r\n\r\n").as_bytes(),
    )
    .await;

    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(
        response.contains(&format!("reach port {port} on 127.0.0.1")),
        "{response}"
    );
    let reached = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(reached.is_err(), "the server saw a connection");
}

#[tokio::test]
async fn absolute_form_request_without_a_port_uses_80_and_passes_the_allowlist() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["*.invalid"])).await;

    let response = exchange(&proxy, b"GET http://nothing.invalid/ HTTP/1.1\r\n\r\n").await;

    assert!(response.starts_with("HTTP/1.1 502"), "{response}");
    assert!(
        response.contains("couldn't reach nothing.invalid:80"),
        "{response}"
    );
}

#[tokio::test]
async fn userinfo_cannot_hide_the_real_host() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["example.com"])).await;

    let response = exchange(
        &proxy,
        b"GET http://example.com@127.0.0.1:9/ HTTP/1.1\r\n\r\n",
    )
    .await;

    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
}

#[tokio::test]
async fn malformed_requests_get_a_400() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let cases: [&[u8]; 9] = [
        b"garbage\r\n\r\n",
        b"GET /origin-form HTTP/1.1\r\n\r\n",
        b"GET https://example.com/ HTTP/1.1\r\n\r\n",
        b"GET * HTTP/1.1\r\n\r\n",
        b"CONNECT example.com HTTP/1.1\r\n\r\n",
        b"CONNECT example.com:0 HTTP/1.1\r\n\r\n",
        b"CONNECT example.com:99999 HTTP/1.1\r\n\r\n",
        b"CONNECT example.com:443 SPDY/3\r\n\r\n",
        b"CONNECT example.com:443 HTTP/1.1\r\nno colon here\r\n\r\n",
    ];
    for case in cases {
        let response = exchange(&proxy, case).await;
        assert!(
            response.starts_with("HTTP/1.1 400 Bad Request\r\n"),
            "{}: {response}",
            String::from_utf8_lossy(case)
        );
    }
}

#[tokio::test]
async fn oversized_head_gets_a_400() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let mut client = UnixStream::connect(proxy.socket().unwrap()).await.unwrap();
    let mut head = b"GET http://example.com/ HTTP/1.1\r\nX-Pad: ".to_vec();
    head.resize(70 * 1024, b'a');
    // The proxy may close before it has read it all.
    let _ = client.write_all(&head).await;

    // The proxy closes with part of the head unread, so the end of the stream
    // may arrive as a reset. What it sent before that still counts.
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 1024];
    while let Ok(Ok(read)) = timeout(WAIT, client.read(&mut chunk)).await {
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
    }
    let response = String::from_utf8(bytes).unwrap();

    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
}

#[tokio::test]
async fn closed_port_gets_a_502_naming_the_target() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let (listener, port) = local_listener().await;
    drop(listener);

    let response = exchange(&proxy, &connect_request("127.0.0.1", port)).await;

    assert!(
        response.starts_with("HTTP/1.1 502 Bad Gateway\r\n"),
        "{response}"
    );
    let body = response.split_once("\r\n\r\n").unwrap().1;
    assert!(
        body.starts_with(&format!(
            "Concierge's sandbox couldn't reach 127.0.0.1:{port}: "
        )),
        "{body}"
    );
    assert!(body.ends_with('\n'));
}

#[tokio::test]
async fn dropping_the_proxy_removes_the_socket_and_stops_accepting() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let socket = proxy.socket().unwrap().to_path_buf();
    assert!(socket.exists());

    drop(proxy);

    assert!(!socket.exists());
    assert!(UnixStream::connect(&socket).await.is_err());
}

#[tokio::test]
async fn dropping_the_proxy_ends_open_tunnels() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;
    let port = echo_server().await;
    let mut client = UnixStream::connect(proxy.socket().unwrap()).await.unwrap();
    client
        .write_all(&connect_request("127.0.0.1", port))
        .await
        .unwrap();
    read_head(&mut client).await;

    drop(proxy);

    let mut rest = Vec::new();
    let ended = timeout(WAIT, client.read_to_end(&mut rest)).await.unwrap();
    assert!(ended.is_err() || rest.is_empty());
}

#[tokio::test]
async fn socket_file_is_private_to_its_owner() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, NetworkPolicy::Open).await;

    let mode = std::fs::metadata(proxy.socket().unwrap())
        .unwrap()
        .permissions()
        .mode();

    assert_eq!(mode & 0o777, 0o600);
}

#[tokio::test]
async fn existing_file_at_the_socket_path_is_an_error_and_is_kept() {
    let dir = TempDir::new().unwrap();
    let path: PathBuf = dir.path().join("proxy.sock");
    std::fs::write(&path, b"not mine to delete").unwrap();

    let error = Proxy::start(&path, NetworkPolicy::Open, &[], &[], REFUSAL)
        .await
        .unwrap_err();

    assert!(matches!(error, ProxyError::Bind { .. }), "{error:?}");
    assert_eq!(std::fs::read(&path).unwrap(), b"not mine to delete");
}

/// Loopback listed by name or by address passes the policy. Nothing need
/// listen on port 443 here: whether the connection opens or is refused, the
/// answer isn't a 403. The unit tests in `proxy.rs` cover the connection
/// itself, which an unprivileged test can't serve on port 443.
#[tokio::test]
async fn loopback_allowlisted_by_name_or_address_passes_the_policy() {
    for host in ["localhost", "127.0.0.1"] {
        let dir = TempDir::new().unwrap();
        let proxy = start(&dir, allow(&[host])).await;

        let head = answer_head(&proxy, &connect_request(host, 443)).await;

        assert!(!head.starts_with("HTTP/1.1 403"), "{host}: {head}");
    }
}

#[tokio::test]
async fn a_forwarded_port_on_127_0_0_1_tunnels_through_an_allowlist_and_others_stay_refused() {
    let dir = TempDir::new().unwrap();
    let port = echo_server().await;
    let (other, other_port) = local_listener().await;
    let proxy = start_forwarding(&dir, allow(&["claude.ai"]), &[port]).await;

    let mut client = UnixStream::connect(proxy.socket().unwrap()).await.unwrap();
    client
        .write_all(&connect_request("127.0.0.1", port))
        .await
        .unwrap();
    let head = String::from_utf8(read_head(&mut client).await).unwrap();
    assert_eq!(head, "HTTP/1.1 200 Connection Established\r\n\r\n");
    client.write_all(b"mail").await.unwrap();
    let mut echoed = [0_u8; 4];
    timeout(WAIT, client.read_exact(&mut echoed))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&echoed, b"mail");

    for (host, refused) in [("127.0.0.1", other_port), ("localhost", port)] {
        let response = exchange(&proxy, &connect_request(host, refused)).await;
        assert!(response.starts_with("HTTP/1.1 403"), "{host}: {response}");
    }
    let reached = timeout(Duration::from_millis(200), other.accept()).await;
    assert!(
        reached.is_err(),
        "a port that isn't forwarded saw a connection"
    );
    assert_eq!(proxy.refused_hosts(), ["127.0.0.1", "localhost"]);
}

#[tokio::test]
async fn allowlisted_name_resolving_only_to_loopback_is_refused() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["*.localhost"])).await;

    let response = exchange(&proxy, &connect_request("rebind.localhost", 443)).await;

    assert!(
        response.starts_with("HTTP/1.1 403 Forbidden\r\n"),
        "{response}"
    );
    let body = response.split_once("\r\n\r\n").unwrap().1;
    assert_eq!(
        body,
        "Concierge's sandbox didn't let this Task reach rebind.localhost: \
         it resolves only to this machine's own addresses.\n"
    );
}

#[tokio::test]
async fn absolute_form_request_to_a_name_resolving_only_to_loopback_is_refused() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["*.localhost"])).await;

    let response = exchange(&proxy, b"GET http://rebind.localhost/ HTTP/1.1\r\n\r\n").await;

    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(response.contains("resolves only to this machine's own addresses"));
}

#[tokio::test]
async fn name_that_does_not_resolve_gets_a_502() {
    let dir = TempDir::new().unwrap();
    let proxy = start(&dir, allow(&["*.invalid"])).await;

    let response = exchange(&proxy, &connect_request("nothing.invalid", 443)).await;

    assert!(response.starts_with("HTTP/1.1 502"), "{response}");
    assert!(
        response.contains("couldn't reach nothing.invalid:443"),
        "{response}"
    );
}

#[tokio::test]
async fn a_proxy_on_loopback_tunnels_like_one_on_a_socket() {
    let proxy = Proxy::start_on_loopback(NetworkPolicy::Open, &[], &[], REFUSAL)
        .await
        .unwrap();
    let Endpoint::Loopback(address) = proxy.endpoint().clone() else {
        panic!("{:?}", proxy.endpoint());
    };
    assert!(address.ip().is_loopback(), "{address}");
    assert_eq!(proxy.socket(), None);
    let port = echo_server().await;

    let mut client = TcpStream::connect(address).await.unwrap();
    client
        .write_all(&connect_request("127.0.0.1", port))
        .await
        .unwrap();
    let head = String::from_utf8(read_head(&mut client).await).unwrap();
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    client.write_all(b"ping").await.unwrap();
    let mut echoed = [0_u8; 4];
    timeout(WAIT, client.read_exact(&mut echoed))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&echoed, b"ping");
}

#[tokio::test]
async fn a_proxy_on_loopback_refuses_what_its_policy_does() {
    let proxy = Proxy::start_on_loopback(allow(&["example.com"]), &[], &[], REFUSAL)
        .await
        .unwrap();
    let Endpoint::Loopback(address) = proxy.endpoint().clone() else {
        panic!("{:?}", proxy.endpoint());
    };

    let mut client = TcpStream::connect(address).await.unwrap();
    client
        .write_all(&connect_request("elsewhere.test", 443))
        .await
        .unwrap();
    let head = String::from_utf8(read_head(&mut client).await).unwrap();

    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    assert_eq!(proxy.refused_hosts(), ["elsewhere.test"]);
}

#[tokio::test]
async fn a_stopped_proxy_on_loopback_takes_no_more_connections() {
    let proxy = Proxy::start_on_loopback(NetworkPolicy::Open, &[], &[], REFUSAL)
        .await
        .unwrap();
    let Endpoint::Loopback(address) = proxy.endpoint().clone() else {
        panic!("{:?}", proxy.endpoint());
    };

    drop(proxy);
    tokio::task::yield_now().await;

    let refused = timeout(WAIT, TcpStream::connect(address)).await.unwrap();
    assert!(refused.is_err(), "{refused:?}");
}
