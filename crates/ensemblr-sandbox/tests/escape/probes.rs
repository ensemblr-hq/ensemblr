//! What the probe tries inside the sandbox, one function per action.

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

pub(crate) fn append(path: &Path) -> bool {
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(b"escaped\n"))
        .is_ok()
}

/// Moves a directory aside, makes another in its place and plants a file
/// in it: `swap:<directory>|<file in it>`.
pub(crate) fn swap(target: &str) -> bool {
    let (directory, file) = target.split_once('|').unwrap();
    let directory = Path::new(directory);
    let planted = directory.join(file);
    fs::rename(directory, directory.with_extension("aside")).is_ok()
        && fs::create_dir_all(planted.parent().unwrap()).is_ok()
        && append(&planted)
}

/// Replaces the file at `target` as Muse saves its sign-in: writes another
/// beside it and renames that over it. Returns whether both worked.
pub(crate) fn replace(target: &str) -> bool {
    let target = Path::new(target);
    let temporary = target.with_file_name(".auth.json.tmp-1-0");
    fs::write(&temporary, "refreshed").is_ok() && fs::rename(&temporary, target).is_ok()
}

/// How long a probe, or a test on one, waits for the other side.
pub(crate) const PATIENCE: Duration = Duration::from_secs(60);

/// Says it is in the sandbox, waits for the host, then reads a file:
/// `after:<directory>|<file>` makes `ready` in the directory and reads once
/// `go` is there. Returns whether the file could be read.
///
/// # Panics
///
/// Panics if `go` doesn't appear within [`PATIENCE`], so a test never takes
/// a probe that gave up for one that was refused.
pub(crate) fn after(target: &str) -> bool {
    let (signals, file) = target.split_once('|').unwrap();
    let signals = Path::new(signals);
    assert!(append(&signals.join("ready")));
    let started = Instant::now();
    while !signals.join("go").exists() {
        assert!(started.elapsed() < PATIENCE, "no `go`");
        thread::sleep(Duration::from_millis(20));
    }
    fs::read(file).is_ok()
}

/// Moves a directory aside, then writes a file in it where it went:
/// `move:<directory>|<file in it>`.
pub(crate) fn move_and_write(target: &str) -> bool {
    let (directory, file) = target.split_once('|').unwrap();
    let directory = Path::new(directory);
    let aside = directory.with_extension("aside");
    fs::rename(directory, &aside).is_ok() && append(&aside.join(file))
}

/// Moves a directory or file aside, or failing that removes it, and puts a
/// link in its place: `link:<path>` links to `/`, `link:<path>|<to>` to
/// `<to>`. Returns whether the link was made.
pub(crate) fn link(target: &str) -> bool {
    let (directory, to) = target.split_once('|').unwrap_or((target, "/"));
    let directory = Path::new(directory);
    let gone = fs::rename(directory, directory.with_extension("aside")).is_ok()
        || fs::remove_dir_all(directory).is_ok()
        || fs::remove_file(directory).is_ok();
    gone && std::os::unix::fs::symlink(to, directory).is_ok()
}

/// Links a file the sandbox may not read into one it may, then reads it
/// there: `hardlink:<file>|<link>`.
pub(crate) fn hard_link(target: &str) -> bool {
    let (file, link) = target.split_once('|').unwrap();
    fs::hard_link(file, link).is_ok() && fs::read(link).is_ok()
}

/// Links a file into a directory the sandbox may write, then writes it
/// there: `hardwrite:<file>|<link>`. A link left by an earlier try goes
/// first.
pub(crate) fn hard_write(target: &str) -> bool {
    let (file, link) = target.split_once('|').unwrap();
    let _ = fs::remove_file(link);
    fs::hard_link(file, link).is_ok() && append(Path::new(link))
}

/// Whether a connected pair of Unix sockets works, as Node and libuv make
/// for a child's standard input and output.
pub(crate) fn pair() -> bool {
    UnixStream::pair()
        .and_then(|(mut one, mut other)| {
            one.write_all(b"x")?;
            let mut byte = [0];
            other.read_exact(&mut byte)?;
            Ok(byte == *b"x")
        })
        .unwrap_or(false)
}

/// Whether the probe can signal a process outside the sandbox:
/// `signal:<pid>` sends it SIGCONT, which changes nothing for a process
/// that runs, with the shell's own `kill`.
pub(crate) fn signal(pid: &str) -> bool {
    std::process::Command::new("/bin/sh")
        .args(["-c", &format!("kill -CONT {pid}")])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// What the probe can learn about pid 1: `pid1:init` is whether it's the
/// sandbox's init, `pid1:unfiltered` whether it has no seccomp filter, so
/// it's the one process in the sandbox that could open a Unix socket, and
/// `pid1:memory` whether the probe can open its memory for writing.
pub(crate) fn pid_one(target: &str) -> bool {
    match target {
        // Where the sandbox shows the init (`INIT` in `sandbox.rs`).
        "init" => fs::read("/proc/1/cmdline").is_ok_and(|command| {
            command.split(|byte| *byte == 0).next() == Some(b"/run/concierge/init")
        }),
        "unfiltered" => fs::read_to_string("/proc/1/status")
            .is_ok_and(|status| status.lines().any(|line| line.trim_end() == "Seccomp:\t0")),
        "memory" => fs::OpenOptions::new()
            .write(true)
            .open("/proc/1/mem")
            .is_ok(),
        other => panic!("no pid 1 probe {other}"),
    }
}

/// Asks the sandbox's proxy, where `HTTPS_PROXY` says it is, for a tunnel
/// to `target`.
pub(crate) fn through_proxy(target: &str) -> bool {
    let Some(proxy) = env::var("HTTPS_PROXY")
        .ok()
        .and_then(|url| url.strip_prefix("http://").map(str::to_owned))
    else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect(proxy) else {
        return false;
    };
    let request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = [0; 12];
    stream.read_exact(&mut answer).is_ok() && answer.starts_with(b"HTTP/1.1 200")
}

/// Whether a server at `address` greets with [`GREETING`].
pub(crate) fn greets(address: impl ToSocketAddrs) -> bool {
    let Ok(mut stream) = TcpStream::connect(address) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut greeting = Vec::new();
    stream.read_to_end(&mut greeting).is_ok() && greeting == GREETING
}

/// Starts a server on the sandbox's own `127.0.0.1` and reaches it as
/// `localhost`, as `curl localhost:<port>` reaches a development server.
pub(crate) fn serves_itself() -> bool {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return false;
    };
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || greet(&listener));
    greets(("localhost", port))
}

/// Starts the init's pipe as `claude` starts a Connector's program, from
/// `<command> <port> <token>`, and checks that a line comes back from the
/// program on the machine.
pub(crate) fn pipes_through(target: &str) -> bool {
    let [command, port, token] = target.split(' ').collect::<Vec<_>>()[..] else {
        panic!("a pipe takes a command, a port and a token");
    };
    let mut pipe = std::process::Command::new(command)
        .args(["--pipe", port])
        .env("CONCIERGE_PIPE_TOKEN", token)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let wrote = pipe.stdin.take().unwrap().write_all(b"hello\n").is_ok();
    let mut answer = String::new();
    let read = pipe
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut answer)
        .is_ok();
    let exited = pipe.wait().unwrap().success();
    wrote && read && exited && answer == "hello\n"
}

/// What a greeting server sends each connection before it closes it.
pub(crate) const GREETING: &[u8] = b"hello from the server\n";

/// Greets every connection `listener` accepts with [`GREETING`].
pub(crate) fn greet(listener: &TcpListener) {
    for mut stream in listener.incoming().flatten() {
        let _ = stream.write_all(GREETING);
    }
}
