//! Runs inside the sandbox: bridges the proxy port to the daemon's proxy
//! socket, then runs the program it was given.
//!
//! The sandbox has an empty network namespace, so `claude` can't reach the
//! outside. This binary listens on `127.0.0.1:<port>` in that namespace and
//! passes each connection to the proxy's Unix socket, which is bind-mounted
//! into the sandbox. `HTTPS_PROXY` and `HTTP_PROXY` point at the port.
//!
//! ```text
//! concierge-sandbox-init --check
//! concierge-sandbox-init <proxy-socket> <port> <program> [arguments...]
//! ```

use std::env;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};
use std::thread;
use std::time::Duration;

const USAGE: &str = "usage: concierge-sandbox-init --check\n       \
                     concierge-sandbox-init <proxy-socket> <port> <program> [arguments...]";
/// The exit code when the proxy port can't be bound.
const EXIT_LISTEN: u8 = 125;
/// The exit code when the program can't be started.
const EXIT_SPAWN: u8 = 127;
/// The exit code for a bad command line.
const EXIT_USAGE: u8 = 2;
/// The pause after a failed `accept`, so a descriptor shortage can't spin.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);

/// What the command line asks for.
enum Invocation {
    /// Exit 0, to show the binary starts in a sandbox.
    Check,
    Run(Run),
}

struct Run {
    socket: PathBuf,
    port: u16,
    program: OsString,
    arguments: Vec<OsString>,
}

fn main() -> ExitCode {
    match parse(env::args_os().skip(1).collect()) {
        Some(Invocation::Check) => ExitCode::SUCCESS,
        Some(Invocation::Run(run)) => run_program(run),
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}

fn parse(mut args: Vec<OsString>) -> Option<Invocation> {
    if matches!(args.as_slice(), [only] if only == "--check") {
        return Some(Invocation::Check);
    }
    if args.len() < 3 {
        return None;
    }
    let arguments = args.split_off(3);
    let mut fixed = args.into_iter();
    let socket = PathBuf::from(fixed.next()?);
    let port = fixed
        .next()?
        .to_str()?
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)?;
    let program = fixed.next()?;
    Some(Invocation::Run(Run {
        socket,
        port,
        program,
        arguments,
    }))
}

fn run_program(run: Run) -> ExitCode {
    // Listening comes first, so the program can use the proxy from its first
    // instruction.
    let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, run.port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't listen on 127.0.0.1:{}: {error}",
                run.port
            );
            return ExitCode::from(EXIT_LISTEN);
        }
    };
    let mut child = match Command::new(&run.program).args(&run.arguments).spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't start {}: {error}",
                run.program.to_string_lossy()
            );
            return ExitCode::from(EXIT_SPAWN);
        }
    };
    let socket = run.socket;
    thread::spawn(move || accept_loop(&listener, &socket));
    match child.wait() {
        Ok(status) => exit_code(status),
        Err(error) => {
            eprintln!("concierge-sandbox-init: couldn't wait for the program: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The program's exit code, or 128 plus the signal that killed it.
fn exit_code(status: ExitStatus) -> ExitCode {
    let code = status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1);
    ExitCode::from(u8::try_from(code).unwrap_or(u8::MAX))
}

fn accept_loop(listener: &TcpListener, socket: &Path) {
    for incoming in listener.incoming() {
        match incoming {
            Ok(connection) => {
                let socket = socket.to_owned();
                thread::spawn(move || bridge(connection, &socket));
            }
            Err(error) => {
                eprintln!("concierge-sandbox-init: couldn't accept a connection: {error}");
                thread::sleep(ACCEPT_BACKOFF);
            }
        }
    }
}

/// Copies both ways between one TCP connection and the proxy socket.
fn bridge(connection: TcpStream, socket: &Path) {
    let proxy = match UnixStream::connect(socket) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't reach the proxy at {}: {error}",
                socket.display()
            );
            return;
        }
    };
    let (Ok(connection_in), Ok(proxy_out)) = (connection.try_clone(), proxy.try_clone()) else {
        eprintln!("concierge-sandbox-init: couldn't duplicate a connection");
        return;
    };
    let outbound = thread::spawn(move || {
        pump(connection_in, proxy_out, |proxy| {
            proxy.shutdown(Shutdown::Write)
        });
    });
    pump(proxy, connection, |connection| {
        connection.shutdown(Shutdown::Write)
    });
    if outbound.join().is_err() {
        eprintln!("concierge-sandbox-init: a bridge thread panicked");
    }
}

/// Copies until `from` ends or fails, then half-closes `to`, so the other side
/// sees the end of the stream and can finish its reply.
fn pump<R: Read, W: Write>(mut from: R, mut to: W, finish: impl FnOnce(W) -> io::Result<()>) {
    // A reset or a closed peer ends a bridged connection as often as a clean
    // end does, and neither is worth a line on the Task's stderr.
    let _ = io::copy(&mut from, &mut to).and_then(|_| to.flush());
    let _ = finish(to);
}
