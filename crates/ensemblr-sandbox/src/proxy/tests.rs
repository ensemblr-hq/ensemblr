//! The proxy's verdicts, the addresses it tries and its connection cap.

use std::net::Ipv4Addr;

use tokio::net::TcpListener;

use super::*;

async fn listener() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    (listener, address)
}

fn resolves_to(addresses: Vec<SocketAddr>) -> std::future::Ready<io::Result<Vec<SocketAddr>>> {
    std::future::ready(Ok(addresses))
}

fn is_only_local(result: &Result<TcpStream, ConnectError>) -> bool {
    matches!(result, Err(ConnectError::OnlyLocal))
}

#[test]
fn own_addresses_include_mapped_forms() {
    for text in [
        "127.0.0.1",
        "127.8.9.10",
        "::1",
        "169.254.1.1",
        "fe80::1",
        "0.0.0.0",
        "::",
        "::ffff:127.0.0.1",
        "::ffff:169.254.0.1",
        "::ffff:0.0.0.0",
    ] {
        assert!(is_own_address(text.parse().unwrap()), "{text}");
    }
}

#[test]
fn private_and_public_addresses_are_not_own() {
    for text in [
        "10.0.0.5",
        "172.16.0.1",
        "192.168.1.20",
        "fc00::1",
        "93.184.216.34",
        "2001:db8::1",
        "::ffff:192.168.1.1",
    ] {
        assert!(!is_own_address(text.parse().unwrap()), "{text}");
    }
}

#[test]
fn only_ip_literals_and_localhost_name_this_machine() {
    for host in ["127.0.0.1", "::1", "localhost", "LocalHost", "localhost."] {
        assert!(names_this_machine(host), "{host}");
    }
    for host in ["foo.localhost", "example.com", "localhost.example.com"] {
        assert!(!names_this_machine(host), "{host}");
    }
}

#[tokio::test]
async fn name_resolving_only_to_this_machine_is_refused() {
    let (_server, address) = listener().await;
    let local = vec![
        address,
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, 80)),
        "[::1]:80".parse().unwrap(),
        "[::ffff:127.0.0.1]:80".parse().unwrap(),
    ];
    let result = connect_allowed("rebind.example.com", resolves_to(local)).await;
    assert!(is_only_local(&result));
}

#[test]
fn mixed_resolution_keeps_non_local_addresses_in_order() {
    let resolved: Vec<SocketAddr> = [
        "127.0.0.1:443",
        "10.0.0.7:443",
        "[::1]:443",
        "[2001:db8::1]:443",
        "169.254.9.9:443",
        "192.168.1.2:443",
    ]
    .iter()
    .map(|text| text.parse().unwrap())
    .collect();

    let kept = usable_addresses("nas.example.com", resolved.clone());
    let expected: Vec<SocketAddr> = ["10.0.0.7:443", "[2001:db8::1]:443", "192.168.1.2:443"]
        .iter()
        .map(|text| text.parse().unwrap())
        .collect();
    assert_eq!(kept, expected);

    assert_eq!(usable_addresses("localhost", resolved.clone()), resolved);
}

#[tokio::test]
async fn explicit_ip_literal_keeps_its_loopback_address() {
    let (_server, address) = listener().await;
    let result = connect_allowed("127.0.0.1", resolves_to(vec![address])).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn localhost_by_name_tries_addresses_in_order_until_one_works() {
    let (_server, address) = listener().await;
    let (closed, closed_address) = listener().await;
    drop(closed);
    let result = connect_allowed("Localhost.", resolves_to(vec![closed_address, address])).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn resolution_failure_is_an_io_error_not_a_refusal() {
    let failing = async { Err(io::Error::other("no such host")) };
    let result = connect_allowed("nope.example.com", failing).await;
    assert!(matches!(result, Err(ConnectError::Io(_))));
}

#[tokio::test]
async fn a_connection_beyond_the_cap_gets_a_503() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("proxy.sock");
    let config = Config {
        policy: NetworkPolicy::Open,
        forwarded: Vec::new(),
        connectors: Vec::new(),
        refusal: String::new(),
        refused: Refused::default(),
    };
    let proxy = Proxy::serve_at_most(socket.clone(), config, 2).unwrap();
    let mut held = Vec::new();
    for _ in 0..2 {
        held.push(UnixStream::connect(&socket).await.unwrap());
    }

    let mut extra = UnixStream::connect(&socket).await.unwrap();
    let mut answer = String::new();
    timeout(Duration::from_secs(60), extra.read_to_string(&mut answer))
        .await
        .unwrap()
        .unwrap();

    assert!(answer.starts_with("HTTP/1.1 503 "), "{answer}");
    assert!(answer.ends_with("Try again shortly.\n"), "{answer}");
    drop((held, proxy));
}

#[test]
fn a_forwarded_port_on_127_0_0_1_passes_any_policy() {
    let empty = NetworkPolicy::Allowlist(Vec::new());
    for policy in [&empty, &NetworkPolicy::Open] {
        assert_eq!(
            judge(policy, &[2587], &[], "127.0.0.1", 2587),
            Verdict::Allowed
        );
    }
}

#[test]
fn other_loopback_ports_and_names_stay_refused_below_home_access() {
    let localhost = NetworkPolicy::Allowlist(vec!["localhost".parse().unwrap()]);
    let empty = NetworkPolicy::Allowlist(Vec::new());

    assert_eq!(
        judge(&empty, &[2587], &[], "127.0.0.1", 2588),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&empty, &[2587], &[], "localhost", 2587),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&empty, &[2587], &[], "::1", 2587),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&empty, &[], &[], "127.0.0.1", 2587),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&localhost, &[2587], &[], "localhost", 2587),
        Verdict::PortRefused
    );
    assert_eq!(
        judge(&localhost, &[2587], &[], "localhost", 443),
        Verdict::Allowed
    );
}

#[test]
fn a_forwarded_port_on_another_host_is_judged_by_the_policy() {
    let policy = NetworkPolicy::Allowlist(vec!["example.com".parse().unwrap()]);

    assert_eq!(
        judge(&policy, &[2587], &[], "example.com", 2587),
        Verdict::PortRefused
    );
    assert_eq!(
        judge(&policy, &[2587], &[], "10.0.0.1", 2587),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&NetworkPolicy::Open, &[], &[], "127.0.0.1", 2588),
        Verdict::Allowed
    );
}

#[test]
fn a_connectors_host_passes_on_its_own_port_whatever_the_allowlist_says() {
    let empty = NetworkPolicy::Allowlist(Vec::new());
    let connectors = [("mcp.example.com".parse().unwrap(), 8443)];

    assert_eq!(
        judge(&empty, &[], &connectors, "mcp.example.com", 8443),
        Verdict::Allowed
    );
    assert_eq!(
        judge(&empty, &[], &connectors, "MCP.example.com.", 8443),
        Verdict::Allowed
    );
}

#[test]
fn a_connectors_hosts_other_ports_and_other_hosts_stay_with_the_policy() {
    let empty = NetworkPolicy::Allowlist(Vec::new());
    let listed = NetworkPolicy::Allowlist(vec!["mcp.example.com".parse().unwrap()]);
    let connectors = [("mcp.example.com".parse().unwrap(), 8443)];

    assert_eq!(
        judge(&empty, &[], &connectors, "mcp.example.com", 443),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&listed, &[], &connectors, "mcp.example.com", 22),
        Verdict::PortRefused
    );
    assert_eq!(
        judge(&listed, &[], &connectors, "mcp.example.com", 443),
        Verdict::Allowed
    );
    assert_eq!(
        judge(&empty, &[], &connectors, "other.example.com", 8443),
        Verdict::HostRefused
    );
    assert_eq!(
        judge(&empty, &[], &connectors, "127.0.0.1", 8443),
        Verdict::HostRefused
    );
}

#[tokio::test]
async fn empty_resolution_is_an_io_error() {
    let result = connect_allowed("empty.example.com", resolves_to(Vec::new())).await;
    assert!(matches!(result, Err(ConnectError::Io(_))));
}
