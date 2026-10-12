//! `--pipe`: carries a program on this computer's stdio to `claude` inside
//! the sandbox.
//!
//! The daemon runs a Connector's program outside the sandbox and listens for
//! it on a port of the machine's `127.0.0.1`, which the sandbox forwards.
//! Claude Code starts this instead of the program, as a stdio MCP server, so
//! the program's file and socket rules can't break it. It connects to the
//! port, sends the program's token and a newline, then copies its stdin to
//! the connection and the connection to its stdout.
//!
//! It runs as one of `claude`'s children, under the filter they all share,
//! and opens only a TCP connection.

use std::env;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::process::ExitCode;
use std::thread;

/// The variable that holds the program's token.
const TOKEN: &str = "CONCIERGE_PIPE_TOKEN";
/// The most it copies at once.
const CHUNK: usize = 16 * 1024;

/// Why the pipe couldn't open.
#[derive(Debug)]
enum PipeError {
    /// [`TOKEN`] isn't set, is empty or isn't one line of text.
    Token,
    Connect(u16, io::Error),
    Send(io::Error),
}

impl std::fmt::Display for PipeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Token => write!(formatter, "{TOKEN} isn't set"),
            Self::Connect(port, error) => {
                write!(formatter, "couldn't connect to 127.0.0.1:{port}: {error}")
            }
            Self::Send(error) => write!(formatter, "couldn't send the token: {error}"),
        }
    }
}

/// Opens the pipe to `port` and carries stdio over it until the connection
/// ends. Fails with `setup` when it can't open.
pub(crate) fn run(port: u16, setup: u8) -> ExitCode {
    match open(port) {
        Ok(connection) => {
            carry(&connection);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("concierge-sandbox-init: {error}");
            ExitCode::from(setup)
        }
    }
}

fn open(port: u16) -> Result<TcpStream, PipeError> {
    let token = env::var(TOKEN)
        .ok()
        .filter(|token| !token.is_empty() && !token.contains(['\n', '\r']))
        .ok_or(PipeError::Token)?;
    let mut connection = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| PipeError::Connect(port, error))?;
    connection
        .write_all(format!("{token}\n").as_bytes())
        .and_then(|()| connection.flush())
        .map_err(PipeError::Send)?;
    Ok(connection)
}

/// Copies stdin to `connection` and `connection` to stdout. The end of stdin
/// half-closes the connection, so the program sees the end of its input and
/// can finish; the end of the connection ends the pipe, whatever stdin does.
fn carry(connection: &TcpStream) {
    match connection.try_clone() {
        Ok(outbound) => {
            thread::spawn(move || {
                pump(io::stdin().lock(), &outbound);
                // The other side may be gone already; the read below ends then.
                let _ = outbound.shutdown(Shutdown::Write);
            });
        }
        Err(error) => {
            eprintln!("concierge-sandbox-init: couldn't duplicate the connection: {error}");
            return;
        }
    }
    pump(connection, io::stdout().lock());
}

/// Copies until `from` ends or either side fails, flushing each chunk so a
/// message never waits in stdout's buffer for the next one. A reset ends a
/// pipe as often as a clean end does, so neither is worth a line on stderr.
fn pump(mut from: impl Read, mut to: impl Write) {
    let mut chunk = [0_u8; CHUNK];
    loop {
        match from.read(&mut chunk) {
            Ok(0) => return,
            Ok(read) => {
                let bytes = chunk.get(..read).unwrap_or_default();
                if to.write_all(bytes).and_then(|()| to.flush()).is_err() {
                    return;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}
