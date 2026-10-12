//! Runs inside the sandbox: bridges the proxy port to the daemon's proxy
//! socket, then runs the program it was given with Unix sockets blocked.
//!
//! The sandbox has an empty network namespace, so `claude` can't reach the
//! outside. This binary listens on `127.0.0.1:<port>` in that namespace and
//! passes each connection to the proxy's Unix socket, which is bind-mounted
//! into the sandbox. `HTTPS_PROXY` and `HTTP_PROXY` point at the port.
//!
//! The ports after the proxy's are forwarded: an MCP server's exception
//! names each, for an app that listens on the machine's `127.0.0.1`. The
//! bridge listens on the same port in the namespace and passes each
//! connection on through a tunnel the proxy opens to the machine's port
//! (ADR 0054). A forwarded port it can't listen on is left out with a
//! warning, and the program starts all the same.
//!
//! The program must not open Unix sockets of its own: a tree the sandbox
//! shows can hold the socket of an SSH agent or an editor's daemon. So the
//! work is split over two processes. This one, the bridge, listens and
//! starts itself again as `--exec-filtered`. That child installs a seccomp
//! filter refusing `socket(AF_UNIX, ...)` and then becomes the program,
//! which passes the filter on to everything it starts. The bridge stays
//! unfiltered, waits for the program and exits with its code. In the
//! sandbox it is pid 1 (`bwrap --as-pid-1`), so it also reaps every orphan.
//!
//! `--pipe <port>` is the other way it runs, as a stdio MCP server
//! `claude` starts: it carries its stdio to a Connector's program the
//! daemon runs outside the sandbox, through a forwarded port (see `pipe`).
//! It takes neither the bridge's path nor the filter's; it runs under the
//! filter `claude` passed on.
//!
//! ```text
//! concierge-sandbox-init --check
//! concierge-sandbox-init --pipe <port>
//! concierge-sandbox-init <proxy-socket> <port>[,<forwarded-port>...] <program> [arguments...]
//! ```
//!
//! Exit codes: 2 for a bad command line, 125 when the proxy's port can't be
//! bound or the filter can't be installed, or when a pipe has no token or
//! can't connect, 127 when the program can't be started, otherwise the
//! program's own code, or 128 plus the signal that killed it. A pipe exits
//! 0 when its connection ends.

mod bridge;
mod filter;
mod pipe;
mod reap;

use std::env;
use std::ffi::OsString;
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::thread;

use bridge::Destination;

const USAGE: &str = "usage: concierge-sandbox-init --check\n       \
                     concierge-sandbox-init --pipe <port>\n       \
                     concierge-sandbox-init <proxy-socket> <port>[,<forwarded-port>...] <program> \
                     [arguments...]";
/// The flag that starts the second stage. Not part of the usage: only the
/// bridge passes it.
const EXEC_FILTERED: &str = "--exec-filtered";
/// The exit code when the proxy port can't be bound or the filter can't be
/// installed.
const EXIT_SETUP: u8 = 125;
/// The exit code when the program can't be started.
const EXIT_SPAWN: u8 = 127;
/// The exit code for a bad command line.
const EXIT_USAGE: u8 = 2;

/// What the command line asks for.
enum Invocation {
    /// Exit 0 if the filter installs and holds, to show the binary works in
    /// a sandbox.
    Check,
    /// Bridge the port and run the program.
    Run(Run),
    /// Install the filter and become the program.
    ExecFiltered(Program),
    /// Carry stdio to a program on this computer through this port.
    Pipe(u16),
}

struct Run {
    socket: PathBuf,
    port: u16,
    /// The ports forwarded to the machine's `127.0.0.1`.
    forwarded: Vec<u16>,
    program: Program,
}

struct Program {
    name: OsString,
    arguments: Vec<OsString>,
}

fn main() -> ExitCode {
    match parse(env::args_os().skip(1).collect()) {
        Some(Invocation::Check) => check(),
        Some(Invocation::Run(run)) => run_program(&run),
        Some(Invocation::ExecFiltered(program)) => exec_filtered(&program),
        Some(Invocation::Pipe(port)) => pipe::run(port, EXIT_SETUP),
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
    if let [flag, port] = args.as_slice()
        && flag == "--pipe"
    {
        return parse_port(port).map(Invocation::Pipe);
    }
    if args.first().is_some_and(|first| first == EXEC_FILTERED) {
        let mut rest = args.into_iter().skip(1);
        let name = rest.next()?;
        return Some(Invocation::ExecFiltered(Program {
            name,
            arguments: rest.collect(),
        }));
    }
    if args.len() < 3 {
        return None;
    }
    let arguments = args.split_off(3);
    let mut fixed = args.into_iter();
    let socket = PathBuf::from(fixed.next()?);
    let mut ports = fixed
        .next()?
        .to_str()?
        .split(',')
        .map(|port| port.parse::<u16>().ok().filter(|port| *port != 0))
        .collect::<Option<Vec<u16>>>()?
        .into_iter();
    let port = ports.next()?;
    let name = fixed.next()?;
    Some(Invocation::Run(Run {
        socket,
        port,
        forwarded: ports.collect(),
        program: Program { name, arguments },
    }))
}

/// A port other than 0.
fn parse_port(port: &OsString) -> Option<u16> {
    port.to_str()?.parse().ok().filter(|port| *port != 0)
}

/// Installs the filter in this process and checks that it refuses a Unix
/// socket, so the daemon's probe fails where seccomp can't be used.
fn check() -> ExitCode {
    match filter::verify() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("concierge-sandbox-init: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_program(run: &Run) -> ExitCode {
    let own = match env::current_exe() {
        Ok(own) => own,
        Err(error) => {
            eprintln!("concierge-sandbox-init: couldn't find its own binary: {error}");
            return ExitCode::from(EXIT_SPAWN);
        }
    };
    if let Err(error) = filter::protect_bridge() {
        eprintln!("concierge-sandbox-init: {error}");
        return ExitCode::from(EXIT_SETUP);
    }
    // Listening comes first, so the program can use the proxy from its first
    // instruction: a connection made before the bridge accepts it waits in
    // the backlog.
    let listener = match listen(run.port) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't listen on 127.0.0.1:{}: {error}",
                run.port
            );
            return ExitCode::from(EXIT_SETUP);
        }
    };
    let mut listeners = vec![(listener, Destination::Proxy)];
    for &port in &run.forwarded {
        match listen(port) {
            Ok(listener) => listeners.push((listener, Destination::Forwarded(port))),
            // The program can still start: only what needs the port fails.
            Err(error) => eprintln!(
                "concierge-sandbox-init: couldn't listen on 127.0.0.1:{port} to forward it: \
                 {error}"
            ),
        }
    }
    let spawned = Command::new(own)
        .arg(EXEC_FILTERED)
        .arg(&run.program.name)
        .args(&run.program.arguments)
        .spawn();
    let child = match spawned {
        Ok(child) => child,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't start {}: {error}",
                run.program.name.to_string_lossy()
            );
            return ExitCode::from(EXIT_SPAWN);
        }
    };
    for (listener, destination) in listeners {
        let socket = run.socket.clone();
        thread::spawn(move || bridge::accept_loop(&listener, &socket, destination));
    }
    match reap::wait_for(child) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("concierge-sandbox-init: couldn't wait for the program: {error}");
            ExitCode::from(EXIT_SETUP)
        }
    }
}

fn listen(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
}

/// The second stage: filters this process, then replaces it with the
/// program. Returns only when either step fails.
fn exec_filtered(program: &Program) -> ExitCode {
    if let Err(error) = filter::install() {
        eprintln!("concierge-sandbox-init: {error}");
        return ExitCode::from(EXIT_SETUP);
    }
    let error = Command::new(&program.name).args(&program.arguments).exec();
    eprintln!(
        "concierge-sandbox-init: couldn't start {}: {error}",
        program.name.to_string_lossy()
    );
    ExitCode::from(EXIT_SPAWN)
}
