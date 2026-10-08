//! `concierge-sandbox-init` as a real process: its exit codes and the bridge
//! from a local TCP port to a Unix socket.
#![expect(clippy::unwrap_used, reason = "a broken fixture should fail the test")]

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");
const WAIT: Duration = Duration::from_secs(10);

fn init() -> Command {
    Command::new(INIT)
}

/// A port nothing listens on right now.
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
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
    init()
        .arg(socket)
        .arg(port.to_string())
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
