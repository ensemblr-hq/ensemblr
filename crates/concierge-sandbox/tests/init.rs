//! `concierge-sandbox-init` as a real process: its exit codes, the bridge
//! from a local TCP port to a Unix socket, and the filter that keeps Unix
//! sockets from the program it runs.
//!
//! The filter tests run this test binary as the program: with `INIT_PROBE`
//! set, the `probe` test tries one thing and exits 0 if it worked or 1 if it
//! was refused. The filter is seccomp's, so they run on Linux only; macOS
//! runs no init, and Seatbelt keeps Unix sockets out of reach (ADR 0055).
#![expect(clippy::unwrap_used, reason = "a broken fixture should fail the test")]

use std::env;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::net::{UnixDatagram, UnixListener, UnixStream};
use std::path::Path;
use std::process::{Child, Command, Stdio, exit};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");
const WAIT: Duration = Duration::from_secs(10);
/// What `socket(AF_UNIX, ...)` fails with under the filter.
const EPERM: i32 = 1;

fn init() -> Command {
    Command::new(INIT)
}

/// Run as the program: tries what `INIT_PROBE` says, then exits.
#[test]
fn probe() {
    let Some(action) = env::var_os("INIT_PROBE") else {
        return;
    };
    let action = action.to_str().unwrap().to_owned();
    let (verb, target) = action.split_once(':').unwrap_or((&action, ""));
    let worked = match verb {
        "unix" => refused_by_filter(UnixDatagram::unbound().map(drop)),
        "connect" => refused_by_filter(UnixStream::connect(target).map(drop)),
        "pair" => UnixStream::pair().is_ok(),
        "datagram-pair" => refused_by_filter(UnixDatagram::pair().map(drop)),
        "datagram-pair-flags" => refused_by_filter(datagram_pair_with_flags()),
        "bridge" => echoes_through_bridge(target.parse().unwrap()),
        "child" => probe_command(target).status().unwrap().success(),
        other => panic!("no probe {other}"),
    };
    exit(i32::from(!worked));
}

/// Whether a Unix socket call worked. Only the filter's `EPERM` counts as a
/// refusal; any other failure breaks the test.
fn refused_by_filter(result: std::io::Result<()>) -> bool {
    match result {
        Ok(()) => true,
        Err(error) if error.raw_os_error() == Some(EPERM) => false,
        Err(error) => panic!("the probe failed for another reason: {error}"),
    }
}

/// `socketpair(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK)`: the
/// flags must not hide a datagram from the filter.
#[cfg(target_os = "linux")]
fn datagram_pair_with_flags() -> std::io::Result<()> {
    use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};

    socketpair(
        AddressFamily::UNIX,
        SocketType::DGRAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .map(drop)
    .map_err(std::io::Error::from)
}

#[cfg(not(target_os = "linux"))]
fn datagram_pair_with_flags() -> std::io::Result<()> {
    UnixDatagram::pair().map(drop)
}

fn echoes_through_bridge(port: u16) -> bool {
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.write_all(b"filtered").unwrap();
    let mut echoed = [0_u8; 8];
    stream.read_exact(&mut echoed).is_ok() && &echoed == b"filtered"
}

/// This test binary, running only the probe for `action`.
fn probe_command(action: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--exact", "probe", "--nocapture", "--test-threads=1"])
        .env("INIT_PROBE", action)
        .stdout(Stdio::null());
    command
}

/// Init bridging `port` to `socket`, with the probe for `action` as its
/// program.
fn init_with_probe(socket: &Path, port: u16, action: &str) -> Command {
    let probe = probe_command(action);
    let mut command = init();
    command
        .arg(socket)
        .arg(port.to_string())
        .arg(probe.get_program())
        .args(probe.get_args())
        .envs(
            probe
                .get_envs()
                .filter_map(|(key, value)| Some((key, value?))),
        )
        .stdout(Stdio::null());
    command
}

/// Whether the probe for `action` worked when init ran it as the program.
fn worked_under_init(action: &str) -> bool {
    let status = init_with_probe(Path::new("/nonexistent/proxy.sock"), free_port(), action)
        .status()
        .unwrap();
    match status.code() {
        Some(0) => true,
        Some(1) => false,
        other => panic!("the probe for {action} broke under init: {other:?}"),
    }
}

/// Whether the probe for `action` worked run directly, without init.
#[cfg(target_os = "linux")]
fn worked_directly(action: &str) -> bool {
    match probe_command(action).status().unwrap().code() {
        Some(0) => true,
        Some(1) => false,
        other => panic!("the probe for {action} broke: {other:?}"),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn program_cannot_create_a_unix_socket() {
    assert!(worked_directly("unix"));
    assert!(!worked_under_init("unix"));
}

#[cfg(target_os = "linux")]
#[test]
fn program_cannot_connect_to_a_unix_socket_it_can_see() {
    let dir = TempDir::new().unwrap();
    let agent = dir.path().join("agent.sock");
    let _listener = UnixListener::bind(&agent).unwrap();
    let action = format!("connect:{}", agent.display());

    assert!(worked_directly(&action));
    assert!(!worked_under_init(&action));
}

#[cfg(target_os = "linux")]
#[test]
fn programs_the_program_starts_inherit_the_filter() {
    assert!(worked_directly("child:unix"));
    assert!(!worked_under_init("child:unix"));
}

#[test]
fn program_can_still_make_a_socket_pair() {
    assert!(worked_under_init("pair"));
}

#[cfg(target_os = "linux")]
#[test]
fn program_cannot_make_a_datagram_socket_pair() {
    assert!(worked_directly("datagram-pair"));
    assert!(!worked_under_init("datagram-pair"));
    assert!(worked_directly("datagram-pair-flags"));
    assert!(!worked_under_init("datagram-pair-flags"));
}

#[test]
fn bridge_works_while_the_program_is_filtered() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("proxy.sock");
    echo_socket(&socket);
    let port = free_port();

    let status = init_with_probe(&socket, port, &format!("bridge:{port}"))
        .status()
        .unwrap();

    assert_eq!(status.code(), Some(0));
}

#[test]
fn a_zombie_the_program_leaves_does_not_hold_up_the_exit() {
    // The shell starts a child that ends at once, never waits for it, and
    // exits with a code of its own.
    let status = init()
        .args([
            "/nonexistent/proxy.sock",
            &free_port().to_string(),
            "sh",
            "-c",
            "(sleep 0 &); sleep 0.2; exit 4",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(4));
}

#[test]
fn a_pipe_without_a_valid_port_is_bad_usage() {
    for args in [
        vec!["--pipe"],
        vec!["--pipe", "0"],
        vec!["--pipe", "mail"],
        vec!["--pipe", "70000"],
    ] {
        let output = init().args(&args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn a_pipe_without_its_token_exits_125_naming_the_variable() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let output = init()
        .args(["--pipe", &port.to_string()])
        .env_remove("CONCIERGE_PIPE_TOKEN")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(125));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("concierge-sandbox-init: "), "{stderr}");
    assert!(stderr.contains("CONCIERGE_PIPE_TOKEN"), "{stderr}");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
}

#[test]
fn a_pipe_that_cant_connect_exits_125_naming_the_port() {
    let port = free_port();

    let output = init()
        .args(["--pipe", &port.to_string()])
        .env("CONCIERGE_PIPE_TOKEN", "abc")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(125));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&format!("127.0.0.1:{port}")), "{stderr}");
}

#[test]
fn a_pipe_sends_its_token_then_carries_stdio_both_ways_and_exits_zero() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, received) = mpsc::channel();
    thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        // Ends only when the pipe half-closes after its stdin ends.
        connection.read_to_end(&mut request).unwrap();
        sent.send(request).unwrap();
        connection.write_all(b"reply\n").unwrap();
    });

    let mut child = init()
        .args(["--pipe", &port.to_string()])
        .env("CONCIERGE_PIPE_TOKEN", "abc")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"{\"jsonrpc\":\"2.0\"}\n").unwrap();
    drop(stdin);

    assert_eq!(
        received.recv_timeout(WAIT).unwrap(),
        b"abc\n{\"jsonrpc\":\"2.0\"}\n"
    );
    let output = wait_with_timeout(child);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"reply\n");
}

/// Waits for `child` and takes its output, killing it after [`WAIT`].
fn wait_with_timeout(mut child: Child) -> std::process::Output {
    let deadline = Instant::now() + WAIT;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("the pipe didn't exit");
        }
        thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn hidden_second_stage_without_a_program_is_bad_usage() {
    let output = init().arg("--exec-filtered").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

/// A port nothing listens on right now.
fn free_port() -> u16 {
    let [port] = free_ports();
    port
}

/// Different ports nothing listens on right now.
fn free_ports<const N: usize>() -> [u16; N] {
    let listeners: [TcpListener; N] =
        std::array::from_fn(|_| TcpListener::bind("127.0.0.1:0").unwrap());
    listeners.map(|listener| listener.local_addr().unwrap().port())
}

/// In place of the proxy: reads each connection's request head and sends it
/// to the receiver, answers with `answer`, then echoes until it closes.
fn tunnelling_socket(path: &Path, answer: &'static [u8]) -> mpsc::Receiver<Vec<u8>> {
    let listener = UnixListener::bind(path).unwrap();
    let (heads, received) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let heads = heads.clone();
            thread::spawn(move || {
                let mut head = Vec::new();
                let mut byte = [0_u8; 1];
                while !head.ends_with(b"\r\n\r\n") && stream.read_exact(&mut byte).is_ok() {
                    head.push(byte[0]);
                }
                let _ = heads.send(head);
                if stream.write_all(answer).is_err() {
                    return;
                }
                let mut buffer = [0_u8; 256];
                while let Ok(read) = stream.read(&mut buffer) {
                    if read == 0 || stream.write_all(&buffer[..read]).is_err() {
                        break;
                    }
                }
            });
        }
    });
    received
}

/// Echoes every connection until it closes, in place of the proxy.
fn echo_socket(path: &Path) {
    let listener = UnixListener::bind(path).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            thread::spawn(move || {
                let mut buffer = [0_u8; 256];
                while let Ok(read) = stream.read(&mut buffer) {
                    if read == 0 || stream.write_all(&buffer[..read]).is_err() {
                        break;
                    }
                }
            });
        }
    });
}

fn connect_when_ready(port: u16) -> TcpStream {
    let started = Instant::now();
    loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => return stream,
            Err(error) if started.elapsed() > WAIT => panic!("init never listened: {error}"),
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Starts init around `cat` with a piped stdin, so the program ends when the
/// test drops the pipe after killing init.
fn spawn_bridge(socket: &Path, port: u16) -> Child {
    spawn_init(socket, &port.to_string())
}

/// [`spawn_bridge`] with `ports` as init's ports argument.
fn spawn_init(socket: &Path, ports: &str) -> Child {
    init()
        .arg(socket)
        .arg(ports)
        .arg("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

fn stop(mut child: Child) {
    child.kill().unwrap();
    child.wait().unwrap();
    drop(child.stdin.take());
}

#[test]
fn check_exits_zero() {
    let status = init().arg("--check").status().unwrap();
    assert_eq!(status.code(), Some(0));
}

#[test]
fn bad_usage_exits_two_with_a_usage_line() {
    for args in [
        vec![],
        vec!["--check", "extra"],
        vec!["/tmp/proxy.sock", "1234"],
        vec!["/tmp/proxy.sock", "not-a-port", "true"],
        vec!["/tmp/proxy.sock", "0", "true"],
        vec!["/tmp/proxy.sock", "70000", "true"],
        vec!["/tmp/proxy.sock", "3128,0", "true"],
        vec!["/tmp/proxy.sock", "3128,mail", "true"],
        vec!["/tmp/proxy.sock", "3128,", "true"],
        vec!["/tmp/proxy.sock", ",3128", "true"],
    ] {
        let output = init().args(&args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("usage:"),
            "{args:?}"
        );
    }
}

#[test]
fn exit_code_of_the_program_propagates() {
    let port = free_port().to_string();
    let status = init()
        .args(["/nonexistent/proxy.sock", &port, "sh", "-c", "exit 3"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(3));
}

#[test]
fn signal_that_kills_the_program_becomes_128_plus_the_signal() {
    let port = free_port().to_string();
    let status = init()
        .args([
            "/nonexistent/proxy.sock",
            &port,
            "sh",
            "-c",
            "kill -TERM $$",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(128 + 15));
}

#[test]
fn program_that_cannot_start_exits_127_naming_it() {
    let port = free_port().to_string();
    let output = init()
        .args(["/nonexistent/proxy.sock", &port, "/nonexistent/program"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&output.stderr).contains("/nonexistent/program"));
}

#[test]
fn busy_port_exits_125_without_starting_the_program() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let dir = TempDir::new().unwrap();
    let marker = dir.path().join("ran");

    let output = init()
        .args(["/nonexistent/proxy.sock", &port, "touch"])
        .arg(&marker)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(125));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains(&format!("couldn't listen on 127.0.0.1:{port}"))
    );
    assert!(!marker.exists());
}

#[test]
fn tcp_connections_are_bridged_to_the_proxy_socket() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("proxy.sock");
    echo_socket(&socket);
    let port = free_port();
    let child = spawn_bridge(&socket, port);

    let mut stream = connect_when_ready(port);
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.write_all(b"hello through the bridge").unwrap();
    let mut echoed = [0_u8; 24];
    stream.read_exact(&mut echoed).unwrap();
    assert_eq!(&echoed, b"hello through the bridge");

    // Half-close: the echo server sees the end and closes its side too.
    stream.shutdown(Shutdown::Write).unwrap();
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).unwrap();
    assert_eq!(rest, Vec::<u8>::new());

    stop(child);
}

#[test]
fn connections_are_bridged_independently() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("proxy.sock");
    echo_socket(&socket);
    let port = free_port();
    let child = spawn_bridge(&socket, port);

    let mut first = connect_when_ready(port);
    let mut second = connect_when_ready(port);
    first.set_read_timeout(Some(WAIT)).unwrap();
    second.set_read_timeout(Some(WAIT)).unwrap();
    second.write_all(b"two").unwrap();
    first.write_all(b"one").unwrap();
    let mut buffer = [0_u8; 3];
    first.read_exact(&mut buffer).unwrap();
    assert_eq!(&buffer, b"one");
    second.read_exact(&mut buffer).unwrap();
    assert_eq!(&buffer, b"two");

    stop(child);
}

#[test]
fn a_forwarded_port_reaches_the_same_port_through_a_tunnel() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("proxy.sock");
    let heads = tunnelling_socket(
        &socket,
        b"HTTP/1.1 200 Connection Established\r\n\r\nhello\n",
    );
    let [port, forwarded] = free_ports();
    let child = spawn_init(&socket, &format!("{port},{forwarded}"));

    let mut stream = connect_when_ready(forwarded);
    stream.set_read_timeout(Some(WAIT)).unwrap();
    // What the server sent with the proxy's answer comes first.
    let mut greeting = [0_u8; 6];
    stream.read_exact(&mut greeting).unwrap();
    assert_eq!(&greeting, b"hello\n");
    stream.write_all(b"ping").unwrap();
    let mut echoed = [0_u8; 4];
    stream.read_exact(&mut echoed).unwrap();
    assert_eq!(&echoed, b"ping");
    assert_eq!(
        String::from_utf8(heads.recv_timeout(WAIT).unwrap()).unwrap(),
        format!("CONNECT 127.0.0.1:{forwarded} HTTP/1.1\r\nHost: 127.0.0.1:{forwarded}\r\n\r\n")
    );

    stop(child);
}

#[test]
fn a_tunnel_the_proxy_refuses_ends_the_connection() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("proxy.sock");
    let _heads = tunnelling_socket(
        &socket,
        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n",
    );
    let [port, forwarded] = free_ports();
    let child = spawn_init(&socket, &format!("{port},{forwarded}"));

    let mut stream = connect_when_ready(forwarded);
    stream.set_read_timeout(Some(WAIT)).unwrap();
    let mut buffer = [0_u8; 8];
    let read = stream.read(&mut buffer);

    match read {
        Ok(0) => {}
        Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
        other => panic!("the connection should end with nothing in it: {other:?}"),
    }
    stop(child);
}

#[test]
fn a_forwarded_port_that_is_taken_is_a_warning_and_the_program_still_runs() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = taken.local_addr().unwrap().port();

    let output = init()
        .args([
            "/nonexistent/proxy.sock",
            &format!("{},{busy}", free_port()),
            "sh",
            "-c",
            "exit 3",
        ])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(&format!(
            "couldn't listen on 127.0.0.1:{busy} to forward it"
        )),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn unreachable_proxy_socket_drops_the_connection() {
    let port = free_port();
    let child = spawn_bridge(Path::new("/nonexistent/proxy.sock"), port);

    let mut stream = connect_when_ready(port);
    stream.set_read_timeout(Some(WAIT)).unwrap();
    // The write may race the close; either way the read must end.
    let _ = stream.write_all(b"hello");
    let mut buffer = [0_u8; 8];
    let read = stream.read(&mut buffer);

    match read {
        Ok(0) => {}
        Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
        other => panic!("the connection should end, not hang: {other:?}"),
    }
    stop(child);
}
