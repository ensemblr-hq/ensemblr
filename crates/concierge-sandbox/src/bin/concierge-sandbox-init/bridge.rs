//! The bridge from `127.0.0.1:<port>` to the proxy's Unix socket.
//!
//! On the proxy's own port the program speaks to the proxy. On a forwarded
//! port it thinks it speaks to a server on this machine, so the bridge first
//! asks the proxy for a tunnel to `127.0.0.1` on the same port, and the
//! program's bytes go through it (ADR 0054).

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::Duration;

/// The pause after a failed `accept`, so a descriptor shortage can't spin.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);
/// How long the proxy gets to answer a tunnel request. It gives up on the
/// connection behind it after 30 seconds and answers then.
const TUNNEL_TIMEOUT: Duration = Duration::from_secs(45);
/// The largest answer head the bridge reads from the proxy.
const MAX_ANSWER: usize = 8 * 1024;

/// Where a listener's connections go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    /// The proxy, which the program speaks to itself.
    Proxy,
    /// The same port on the machine's `127.0.0.1`, through a tunnel the
    /// bridge asks the proxy for.
    Forwarded(u16),
}

/// Bridges every connection `listener` accepts to `destination`, each on
/// its own threads.
pub(crate) fn accept_loop(listener: &TcpListener, socket: &Path, destination: Destination) {
    for incoming in listener.incoming() {
        match incoming {
            Ok(connection) => {
                let socket = socket.to_owned();
                thread::spawn(move || bridge(connection, &socket, destination));
            }
            Err(error) => {
                eprintln!("concierge-sandbox-init: couldn't accept a connection: {error}");
                thread::sleep(ACCEPT_BACKOFF);
            }
        }
    }
}

/// Copies both ways between one TCP connection and the proxy socket, through
/// a tunnel first for a forwarded port.
fn bridge(mut connection: TcpStream, socket: &Path, destination: Destination) {
    let mut proxy = match UnixStream::connect(socket) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't reach the proxy at {}: {error}",
                socket.display()
            );
            return;
        }
    };
    if let Destination::Forwarded(port) = destination {
        match tunnel(&mut proxy, port) {
            Ok(early) => {
                if connection.write_all(&early).is_err() {
                    return;
                }
            }
            Err(error) => {
                eprintln!("concierge-sandbox-init: couldn't forward 127.0.0.1:{port}: {error}");
                return;
            }
        }
    }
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

/// Asks the proxy for a tunnel to `port`, within [`TUNNEL_TIMEOUT`].
fn tunnel(proxy: &mut UnixStream, port: u16) -> Result<Vec<u8>, TunnelError> {
    proxy.set_read_timeout(Some(TUNNEL_TIMEOUT))?;
    let early = open_tunnel(proxy, port)?;
    proxy.set_read_timeout(None)?;
    Ok(early)
}

/// Why the proxy gave no tunnel.
#[derive(Debug)]
enum TunnelError {
    /// It answered something other than 200, with this status line.
    Refused(String),
    /// Its answer wasn't one.
    Garbled,
    Io(io::Error),
}

impl From<io::Error> for TunnelError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for TunnelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(status) => write!(formatter, "the proxy answered {status}"),
            Self::Garbled => formatter.write_str("the proxy's answer isn't HTTP"),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}

/// The request for a tunnel to `port` on the machine's `127.0.0.1`, which
/// the proxy lets through for a forwarded port at every level.
fn preface(port: u16) -> String {
    format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")
}

/// Sends the [`preface`] for `port` and reads the proxy's answer. On a 200,
/// returns what came after the answer's head: the start of what the server
/// sent, which the program must get first.
fn open_tunnel(proxy: &mut (impl Read + Write), port: u16) -> Result<Vec<u8>, TunnelError> {
    proxy.write_all(preface(port).as_bytes())?;
    proxy.flush()?;
    let mut answer = Vec::with_capacity(128);
    let mut chunk = [0_u8; 512];
    let end = loop {
        if let Some(offset) = answer.windows(4).position(|window| window == b"\r\n\r\n") {
            break offset + 4;
        }
        if answer.len() > MAX_ANSWER {
            return Err(TunnelError::Garbled);
        }
        let read = proxy.read(&mut chunk)?;
        if read == 0 {
            return Err(TunnelError::Io(io::ErrorKind::UnexpectedEof.into()));
        }
        answer.extend_from_slice(chunk.get(..read).unwrap_or_default());
    };
    let early = answer.split_off(end);
    let status = answer
        .split(|byte| *byte == b'\n')
        .next()
        .and_then(|line| std::str::from_utf8(line).ok())
        .map(str::trim_end)
        .ok_or(TunnelError::Garbled)?;
    let mut words = status.split(' ');
    match (words.next(), words.next()) {
        (Some(version), Some("200")) if version.starts_with("HTTP/1.") => Ok(early),
        (Some(version), Some(_)) if version.starts_with("HTTP/1.") => {
            Err(TunnelError::Refused(status.to_owned()))
        }
        _ => Err(TunnelError::Garbled),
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

#[cfg(test)]
mod tests {
    use std::io::{self, Read, Write};

    use super::{TunnelError, open_tunnel, preface};

    /// A proxy that answers with `answer`, at most `chunk` bytes a read, and
    /// records what it was sent.
    struct Scripted {
        answer: io::Cursor<Vec<u8>>,
        chunk: usize,
        sent: Vec<u8>,
    }

    impl Scripted {
        fn answering(answer: &[u8]) -> Self {
            Self::answering_in(answer, usize::MAX)
        }

        fn answering_in(answer: &[u8], chunk: usize) -> Self {
            Self {
                answer: io::Cursor::new(answer.to_vec()),
                chunk,
                sent: Vec::new(),
            }
        }

        fn unread(&self) -> &[u8] {
            let read = usize::try_from(self.answer.position()).unwrap();
            self.answer.get_ref().get(read..).unwrap_or_default()
        }
    }

    impl Read for Scripted {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let most = buffer.len().min(self.chunk);
            self.answer.read(buffer.get_mut(..most).unwrap_or_default())
        }
    }

    impl Write for Scripted {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.sent.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_preface_asks_for_the_same_port_on_127_0_0_1() {
        assert_eq!(
            preface(2587),
            "CONNECT 127.0.0.1:2587 HTTP/1.1\r\nHost: 127.0.0.1:2587\r\n\r\n"
        );
    }

    #[test]
    fn a_200_opens_the_tunnel_and_keeps_what_the_server_sent_first() {
        let mut proxy =
            Scripted::answering(b"HTTP/1.1 200 Connection Established\r\n\r\n* OK ready\r\n");

        let early = open_tunnel(&mut proxy, 2587).unwrap();

        assert_eq!(proxy.sent, preface(2587).into_bytes());
        assert_eq!(early, b"* OK ready\r\n");
    }

    #[test]
    fn a_head_that_arrives_a_byte_at_a_time_leaves_the_rest_unread() {
        let mut proxy = Scripted::answering_in(
            b"HTTP/1.1 200 Connection Established\r\n\r\n* OK ready\r\n",
            1,
        );

        let early = open_tunnel(&mut proxy, 2587).unwrap();

        assert_eq!(early, b"");
        assert_eq!(proxy.unread(), b"* OK ready\r\n");
    }

    #[test]
    fn any_other_answer_is_refused_with_its_status_line() {
        let mut proxy =
            Scripted::answering(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 2\r\n\r\nno");

        let error = open_tunnel(&mut proxy, 2587).unwrap_err();

        assert!(
            matches!(&error, TunnelError::Refused(status) if status == "HTTP/1.1 502 Bad Gateway"),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "the proxy answered HTTP/1.1 502 Bad Gateway"
        );
    }

    #[test]
    fn an_answer_that_ends_early_or_isnt_http_opens_nothing() {
        for answer in [
            &b"HTTP/1.1 200 Connection"[..],
            b"SSH-2.0-OpenSSH\r\n\r\n",
            b"",
        ] {
            let mut proxy = Scripted::answering(answer);
            assert!(open_tunnel(&mut proxy, 2587).is_err(), "{answer:?}");
        }
    }
}
